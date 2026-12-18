// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In-app updates (#252). The app looks for a newer release on GitHub, downloads its installer,
//! checks the installer's signature against the public key in `tauri.conf.json`, and installs
//! it and starts the new version, all from the UI's own controls.
//!
//! - **Which release:** `releases.rs` picks the newest one of the user's channel from GitHub's
//!   list of releases: official releases (`v1.2.3`), or with the pre-release channel on also
//!   the ones with a hyphen in the tag (`v1.2.3-rc.1`).
//! - **What is installed:** the release's `latest.json` (made and signed by the Release
//!   workflow) names the installer per platform with its signature; Tauri's updater plugin
//!   (`tauri-plugin-updater`, Rust API only) picks the entry of the running bundle (NSIS on
//!   Windows, AppImage or .deb on Linux), downloads it and refuses it unless the signature
//!   matches, and names the version the manifest offers (`requireSignedVersion`, #612: the
//!   manifest itself isn't signed). An installer that isn't signed with our key is never run.
//! - **The steps** are the UI's: `update_check`, `update_download` (in the background, the UI
//!   polls `update_state`), `update_cancel`, and `update_install`, which the user starts
//!   with a click once the update is downloaded (nothing restarts by itself). Installing closes
//!   the songs so that their unsaved changes stay in the journals, runs the installer and
//!   starts the app again; the new version opens the songs again by itself (#661).
//!
//! Only a release build updates: not a build from source or from a pull request's CI (version
//! `0.0.0`), not a program that isn't installed from one of our bundles, and not a build
//! without the public key (`plugins.updater.pubkey`, set up with `scripts/setup-updater-key.sh`).

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager as _, State};
use tauri_plugin_updater::{Update, UpdaterExt as _};

use crate::{AppState, releases};

/// Where an update is. The UI polls this while it checks or downloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// Nothing known (not checked yet, or the last check failed: see `error`).
    #[default]
    Idle,
    Checking,
    UpToDate,
    /// A newer release is on offer (`version`).
    Available,
    Downloading,
    /// Downloaded and verified, waiting to be installed.
    Ready,
    Installing,
}

/// Why this build can't update, for the UI to say (and to hide the controls).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Unsupported {
    /// Built from source or by a pull request's CI: no version number, nothing to compare.
    NotRelease,
    /// Not installed from one of our installers (a bare program), which an update would
    /// not replace properly.
    NotInstalled,
    /// No public key in this build, so no update could be trusted.
    NoKey,
}

/// What the UI sees.
#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub phase: Phase,
    /// The running version.
    pub current: String,
    /// The version on offer (`available`, `downloading`, `ready`, `installing`).
    pub version: Option<String>,
    /// Whether it is a pre-release.
    pub prerelease: bool,
    /// Bytes downloaded and the total (0 when the server didn't say).
    pub done: u64,
    pub total: u64,
    /// What went wrong with the last step, in words.
    pub error: Option<String>,
    pub unsupported: Option<Unsupported>,
}

#[derive(Default)]
struct Inner {
    snapshot: Snapshot,
    update: Option<Update>,
    bytes: Option<Arc<Vec<u8>>>,
    task: Option<tauri::async_runtime::JoinHandle<()>>,
}

/// The app's update state, managed by Tauri.
#[derive(Default)]
pub struct Updates {
    inner: Mutex<Inner>,
}

impl Updates {
    pub fn new(app: &AppHandle) -> Updates {
        let current = app.package_info().version.clone();
        let unsupported = if !is_release(&current) {
            Some(Unsupported::NotRelease)
        } else if tauri::utils::platform::bundle_type().is_none() {
            Some(Unsupported::NotInstalled)
        } else if public_key(app).is_none() {
            Some(Unsupported::NoKey)
        } else {
            None
        };
        Updates {
            inner: Mutex::new(Inner {
                snapshot: Snapshot {
                    current: current.to_string(),
                    unsupported,
                    ..Snapshot::default()
                },
                ..Inner::default()
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn snapshot(&self) -> Snapshot {
        self.lock().snapshot.clone()
    }

    fn advance(&self, chunk: usize, total: Option<u64>) {
        let mut inner = self.lock();
        if inner.snapshot.phase == Phase::Downloading {
            inner.snapshot.done += chunk as u64;
            inner.snapshot.total = total.unwrap_or(0);
        }
    }
}

/// A version that was built as a release (the workspace's `0.0.0` is not one).
fn is_release(version: &semver::Version) -> bool {
    *version != semver::Version::new(0, 0, 0)
}

/// The public key of the update signatures, if this build has one.
fn public_key(app: &AppHandle) -> Option<String> {
    let config = app.config().plugins.0.get("updater")?;
    let key = config.get("pubkey")?.as_str()?.trim();
    (!key.is_empty()).then(|| key.to_string())
}

/// Looks for an update in the user's channel. Does nothing while a download or install runs,
/// or once an update is downloaded.
pub async fn check(app: &AppHandle, prereleases: bool) -> Snapshot {
    let updates = app.state::<Updates>();
    {
        let mut inner = updates.lock();
        let busy = matches!(
            inner.snapshot.phase,
            Phase::Checking | Phase::Downloading | Phase::Ready | Phase::Installing
        );
        if busy || inner.snapshot.unsupported.is_some() {
            return inner.snapshot.clone();
        }
        inner.snapshot.phase = Phase::Checking;
        inner.snapshot.error = None;
    }
    let found = look(app, prereleases).await;
    let mut inner = updates.lock();
    match found {
        Ok(Some(update)) => {
            inner.snapshot.prerelease = semver::Version::parse(&update.version)
                .map(|v| !v.pre.is_empty())
                .unwrap_or(false);
            inner.snapshot.version = Some(update.version.clone());
            inner.snapshot.phase = Phase::Available;
            inner.update = Some(update);
        }
        Ok(None) => {
            inner.snapshot.phase = Phase::UpToDate;
            inner.snapshot.version = None;
            inner.update = None;
        }
        Err(error) => {
            // An update found earlier stays on offer.
            inner.snapshot.phase = if inner.update.is_some() {
                Phase::Available
            } else {
                Phase::Idle
            };
            inner.snapshot.error = Some(error);
        }
    }
    inner.snapshot.clone()
}

/// The list of releases, the newest of the channel, and its manifest through the updater.
async fn look(app: &AppHandle, prereleases: bool) -> Result<Option<Update>, String> {
    let current = app.package_info().version.clone();
    let listing = tauri::async_runtime::spawn_blocking(|| {
        downloads::Installer::new().get_text(
            &releases::releases_url(),
            "application/vnd.github+json",
            4 * 1024 * 1024,
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("Couldn't look for updates: {}", reason(&e.to_string())))?;
    let Some(release) = releases::newest(&listing, prereleases)? else {
        return Ok(None);
    };
    if !releases::is_newer(&release.version, &current) {
        return Ok(None);
    }
    let manifest = tauri::Url::parse(&release.manifest).map_err(|e| e.to_string())?;
    let closing = app.clone();
    let updater = app
        .updater_builder()
        .endpoints(vec![manifest])
        .map_err(|e| e.to_string())?
        .version_comparator(|current, remote| releases::is_newer(&remote.version, &current))
        .timeout(Duration::from_secs(60))
        .on_before_exit(move || finish(&closing))
        .build()
        .map_err(|e| e.to_string())?;
    updater
        .check()
        .await
        .map_err(|e| format!("Couldn't read the update: {e}"))
}

/// The part of an error message people can act on: the status or the connection problem.
fn reason(error: &str) -> &str {
    error.split_once(": ").map_or(error, |(_, detail)| detail)
}

/// Starts downloading the update in the background; the UI polls `snapshot` for progress.
pub fn download(app: &AppHandle) -> Snapshot {
    let updates = app.state::<Updates>();
    let update = {
        let mut inner = updates.lock();
        let Some(update) = inner.update.clone() else {
            return inner.snapshot.clone();
        };
        if inner.snapshot.phase != Phase::Available {
            return inner.snapshot.clone();
        }
        inner.snapshot.phase = Phase::Downloading;
        inner.snapshot.done = 0;
        inner.snapshot.total = 0;
        inner.snapshot.error = None;
        update
    };
    let handle = app.clone();
    let task = tauri::async_runtime::spawn(async move {
        let progress = handle.clone();
        let result = update
            .download(
                move |chunk, total| progress.state::<Updates>().advance(chunk, total),
                || {},
            )
            .await;
        let updates = handle.state::<Updates>();
        let mut inner = updates.lock();
        match result {
            Ok(bytes) => {
                inner.bytes = Some(Arc::new(bytes));
                inner.snapshot.phase = Phase::Ready;
            }
            Err(error) => {
                inner.snapshot.phase = Phase::Available;
                inner.snapshot.error = Some(format!("Couldn't download the update: {error}"));
            }
        }
        inner.task = None;
    });
    let mut inner = updates.lock();
    if inner.snapshot.phase == Phase::Downloading {
        inner.task = Some(task);
    }
    inner.snapshot.clone()
}

/// Stops a running download; the update stays on offer.
pub fn cancel(app: &AppHandle) -> Snapshot {
    let updates = app.state::<Updates>();
    let mut inner = updates.lock();
    if inner.snapshot.phase == Phase::Downloading {
        if let Some(task) = inner.task.take() {
            task.abort();
        }
        inner.snapshot.phase = Phase::Available;
        inner.snapshot.done = 0;
        inner.snapshot.total = 0;
    }
    inner.snapshot.clone()
}

/// What happens to the songs before the old version goes: the plugins' state goes into the
/// songs, playback stops, and the songs close the way a crash leaves them: unsaved changes stay
/// in their journals, the session keeps the tabs and the song in front, and a mark tells the
/// new version to open them again by itself (`App::close_for_update`, #661). Nothing is asked:
/// that is why restarting is safe with unsaved changes.
fn finish(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.app.closing();
    state.app.close_for_update();
    app.cleanup_before_exit();
}

/// Installs the downloaded update and starts the new version. On Windows the installer takes
/// over and ends this process; on Linux the AppImage is replaced, or the .deb installed (a
/// system dialog asks for the password), and the app starts again. Returns only when it fails.
pub fn install(app: &AppHandle) -> Result<(), String> {
    let updates = app.state::<Updates>();
    let (update, bytes) = {
        let mut inner = updates.lock();
        let (Some(update), Some(bytes)) = (inner.update.clone(), inner.bytes.clone()) else {
            return Err("There is no downloaded update to install.".into());
        };
        if inner.snapshot.phase != Phase::Ready {
            return Err("The update isn't downloaded yet.".into());
        }
        inner.snapshot.phase = Phase::Installing;
        inner.snapshot.error = None;
        (update, bytes)
    };
    match update.install(bytes.as_slice()) {
        Ok(()) => {
            // Not Windows: the installed files are in place; leave the old version.
            finish(app);
            app.restart()
        }
        Err(error) => {
            let message = format!("Couldn't install the update: {error}");
            let mut inner = updates.lock();
            inner.snapshot.phase = Phase::Ready;
            inner.snapshot.error = Some(message.clone());
            Err(message)
        }
    }
}

#[tauri::command]
pub fn update_state(updates: State<'_, Updates>) -> Snapshot {
    updates.snapshot()
}

/// `prereleases`: whether the user wants the pre-release channel too (a setting of the UI).
#[tauri::command(async)]
pub async fn update_check(app: AppHandle, prereleases: bool) -> Snapshot {
    check(&app, prereleases).await
}

#[tauri::command]
pub fn update_download(app: AppHandle) -> Snapshot {
    download(&app)
}

#[tauri::command]
pub fn update_cancel(app: AppHandle) -> Snapshot {
    cancel(&app)
}

#[tauri::command(async)]
pub fn update_install(app: AppHandle) -> Result<(), String> {
    install(&app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_numbered_version_is_a_release() {
        assert!(!is_release(&semver::Version::new(0, 0, 0)));
        assert!(is_release(&semver::Version::new(0, 1, 0)));
        assert!(is_release(&semver::Version::parse("0.1.0-pre2").unwrap()));
    }

    /// The manifest isn't signed: without this, an old signed installer could be offered as a
    /// newer version (#612). The Release workflow signs with `--app-version` to match.
    #[test]
    fn a_signature_has_to_name_the_offered_version() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["plugins"]["updater"]["requireSignedVersion"], true);
    }

    #[test]
    fn the_reason_of_an_error_is_what_follows_the_address() {
        assert_eq!(
            reason("download of https://api.github.com/x failed: http status: 403"),
            "http status: 403"
        );
        assert_eq!(reason("no colon"), "no colon");
    }

    #[test]
    fn a_snapshot_reaches_the_ui_in_camel_case() {
        let json = serde_json::to_value(Snapshot {
            phase: Phase::UpToDate,
            unsupported: Some(Unsupported::NotRelease),
            ..Snapshot::default()
        })
        .unwrap();
        assert_eq!(json["phase"], "upToDate");
        assert_eq!(json["unsupported"], "notRelease");
        assert_eq!(json["done"], 0);
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Free instruments that Taktloft downloads for the user into the user's standard plugin folder
//! (#383, #510).
//!
//! Only Surge XT for now (owner, #339): its plugin and its factory data, from the Surge
//! team's own release on GitHub, pinned by size and SHA-256 per OS (Windows x64, Linux x64;
//! `knowledge/virtual-instruments.md`). Other systems get no offer ([`offered`] is empty).
//!
//! The plugin folder is the user's standard one ([`standard_folder`]: `~/.clap`, on Windows
//! `%LOCALAPPDATA%\Programs\Common\CLAP`), which other music programs scan too. A package
//! goes into a folder of its own there (`Surge XT/`), with the plugin file and the data it
//! finds beside itself (`SurgeXTData/`). Before #510 it went into Taktloft's own folder in the
//! app's data directory; [`migrate`] moves such an install over without downloading it again.
//! Taktloft never changes or removes what it didn't install: a folder without the marker file
//! is foreign ([`Error::Foreign`]), and [`others`] finds other copies of the plugin so the user
//! can be warned that versions may differ.
//!
//! [`Installer::install`] streams each archive into a temporary folder inside the plugin
//! folder, checks its size and SHA-256, unpacks only the files the package needs, and renames
//! the result into place. It reports progress, can be cancelled, and on any failure removes
//! everything it wrote. [`remove`] takes an installed package away again. [`Downloads`] runs
//! installs in the background for the app and the devserver and remembers whether the user
//! wants to be asked at the start ([`OFFER_AT_START`], none for now).

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

mod answers;
mod folders;
mod manager;
pub mod typescript;
mod unpack;

pub use answers::{DownloadOffer, DownloadState, OfferStage, OfferState};
pub use folders::{Migrated, migrate, others, standard_folder, standard_folders};
pub use manager::{Answer, Downloads, Fake, Job};

/// The archive formats a release comes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Archive {
    Zip,
    TarGz,
}

/// What to take out of an archive: a file (`from` without a trailing `/`) or everything
/// under a folder (`from` ending in `/`), to `to` in the package's folder. Paths use `/`;
/// a leading `./` in the archive is ignored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub from: String,
    pub to: String,
}

impl Pick {
    pub fn new(from: &str, to: &str) -> Pick {
        Pick {
            from: from.into(),
            to: to.into(),
        }
    }
}

/// One file to download: where from, its size and SHA-256 (lower-case hex), and what to take
/// out of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub url: String,
    pub size: u64,
    pub sha256: String,
    pub archive: Archive,
    pub picks: Vec<Pick>,
}

/// An instrument to download: its files, and the folder it goes into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    /// For the command line and the UI (`surge-xt`).
    pub id: String,
    pub name: String,
    pub version: String,
    /// Its folder in the plugin folder.
    pub folder: String,
    /// The plugin file in that folder, which the scan finds (`Surge XT.clap`).
    pub plugin: String,
    pub assets: Vec<Asset>,
}

impl Package {
    /// How much is downloaded, in bytes.
    pub fn size(&self) -> u64 {
        self.assets.iter().map(|a| a.size).sum()
    }

    /// Its folder in `plugin_dir`.
    pub fn folder_in(&self, plugin_dir: &Path) -> PathBuf {
        plugin_dir.join(&self.folder)
    }

    /// What the marker file of an install says: the id, the version and the hashes.
    fn stamp(&self) -> String {
        let mut text = format!("{}\n{}\n", self.id, self.version);
        for asset in &self.assets {
            text.push_str(&asset.sha256);
            text.push('\n');
        }
        text
    }
}

/// The file in a package's folder that says what was installed (written last, so a folder
/// without it is no finished install). It is also the record that Taktloft installed the
/// package: a folder without it is the user's, and is never listed, replaced or removed.
const MARKER: &str = "taktloft-download.txt";

const RELEASE: &str = "https://github.com/surge-synthesizer/releases-xt/releases/download/1.3.4";

/// Surge XT 1.3.4 for this OS: the CLAP plugin and the factory data (patches, wavetables)
/// beside it, which it finds there (`SurgeStorage.cpp`: a `SurgeXTData` folder beside the
/// plugin or in a parent folder). Not the VST3, the LV2, the standalone programs, the CLI or
/// the effects plugin. `None` where there is no pinned build (macOS, ARM).
pub fn surge_xt() -> Option<Package> {
    let plugin = if cfg!(all(windows, target_arch = "x86_64")) {
        Asset {
            url: format!("{RELEASE}/surge-xt-win64-1.3.4-pluginsonly.zip"),
            size: 49_093_875,
            sha256: "564e162c560af07ad4ed47fe1bfcd827cf97a575de30d06c48249aad2e7c35e6".into(),
            archive: Archive::Zip,
            picks: vec![Pick::new("Surge XT.clap", "Surge XT.clap")],
        }
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Asset {
            url: format!("{RELEASE}/surge-xt-linux-1.3.4-pluginsonly.tar.gz"),
            size: 97_294_804,
            sha256: "dd431b75f5fa197c4bffa6ca27ca46970f0a94c834119bb1db7decdeec4c28db".into(),
            archive: Archive::TarGz,
            picks: vec![Pick::new("Surge XT.clap", "Surge XT.clap")],
        }
    } else {
        return None;
    };
    let data = Asset {
        url: format!("{RELEASE}/surge-xt-portable-content-1.3.4.tar.gz"),
        size: 252_763_750,
        sha256: "7ed24822eab69f73101d8558222979b1bceb4882a780292bb7087309b7b101bd".into(),
        archive: Archive::TarGz,
        picks: vec![Pick::new("Surge Synth Team/SurgeXTData/", "SurgeXTData/")],
    };
    Some(Package {
        id: "surge-xt".into(),
        name: "Surge XT".into(),
        version: "1.3.4".into(),
        folder: "Surge XT".into(),
        plugin: "Surge XT.clap".into(),
        assets: vec![plugin, data],
    })
}

/// The ids of the packages the app asks about by itself at its start (a dialog with Download,
/// Not now and Don't ask again; [`Downloads::ask`]). **None for now (#583):** the Surge team
/// hasn't been asked yet whether Taktloft may offer its download unprompted, in the installer
/// or at the first start. Surge XT is still offered where the user looks for it: the
/// instrument picker, a song that needs it, the settings. Add `"surge-xt"` here to switch
/// the question back on.
pub const OFFER_AT_START: &[&str] = &[];

/// The packages this OS is offered (none on macOS).
pub fn offered() -> Vec<Package> {
    surge_xt().into_iter().collect()
}

/// The package with this id, if this OS is offered it.
pub fn find(id: &str) -> Option<Package> {
    offered().into_iter().find(|p| p.id == id)
}

/// The plugin file of `package` in `plugin_dir`, if it is installed there (by us: the
/// marker is there, so the install finished).
pub fn installed(package: &Package, plugin_dir: &Path) -> Option<PathBuf> {
    let folder = package.folder_in(plugin_dir);
    let plugin = folder.join(&package.plugin);
    (folder.join(MARKER).is_file() && plugin.exists()).then_some(plugin)
}

/// The version of `package` that Taktloft installed in `plugin_dir`, from the marker file it
/// wrote (`None` if Taktloft didn't install it there: a plugin the user installed has no
/// marker). The marker is the record of who installed what (#518).
pub fn installed_version(package: &Package, plugin_dir: &Path) -> Option<String> {
    installed(package, plugin_dir)?;
    let text = std::fs::read_to_string(package.folder_in(plugin_dir).join(MARKER)).ok()?;
    let mut lines = text.lines();
    (lines.next() == Some(package.id.as_str()))
        .then(|| lines.next().map(str::to_string))
        .flatten()
}

/// Whether what is installed is exactly this package (same version and files).
pub fn up_to_date(package: &Package, plugin_dir: &Path) -> bool {
    installed(package, plugin_dir).is_some()
        && std::fs::read_to_string(package.folder_in(plugin_dir).join(MARKER))
            .is_ok_and(|text| text == package.stamp())
}

/// Takes an installed package out of `plugin_dir` (and anything a failed install left). A
/// folder of that name that Taktloft didn't install stays ([`Error::Foreign`]).
pub fn remove(package: &Package, plugin_dir: &Path) -> Result<(), Error> {
    let folder = package.folder_in(plugin_dir);
    if folder.exists() && !folder.join(MARKER).is_file() {
        return Err(Error::Foreign(folder));
    }
    for dir in [
        staging_dir(package, plugin_dir),
        old_dir(package, plugin_dir),
    ] {
        let _ = std::fs::remove_dir_all(dir);
    }
    match std::fs::remove_dir_all(&folder) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::Io(folder, e)),
    }
}

/// Where an install is put together (a hidden folder in the plugin folder: the same disk, so
/// the last step is a rename; the scan skips hidden folders).
fn staging_dir(package: &Package, plugin_dir: &Path) -> PathBuf {
    plugin_dir.join(format!(".download-{}", package.id))
}

fn old_dir(package: &Package, plugin_dir: &Path) -> PathBuf {
    plugin_dir.join(format!(".old-{}", package.id))
}

/// What an install is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Download,
    Unpack,
}

/// How far an install is: `done` of `total` bytes of the stage (downloaded, or of the
/// archives read while unpacking).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub stage: Stage,
    pub done: u64,
    pub total: u64,
}

/// Why an install failed. Each says what happened, for the UI and the console.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cancelled")]
    Cancelled,
    #[error("{name} isn't offered on this system")]
    NotOffered { name: String },
    #[error("download of {url} failed: {detail}")]
    Http { url: String, detail: String },
    #[error("{url} has {got} bytes, not the expected {expected}: the download is wrong")]
    Size {
        url: String,
        expected: u64,
        got: u64,
    },
    #[error("{url} has SHA-256 {got}, not the pinned {expected}: the download is wrong")]
    Hash {
        url: String,
        expected: String,
        got: String,
    },
    #[error("unpacking {url} failed: {detail}")]
    Archive { url: String, detail: String },
    #[error("{path}: {source}", path = .0.display(), source = .1)]
    Io(PathBuf, std::io::Error),
    #[error("{path} exists and wasn't installed by Taktloft, so it is left as it is", path = .0.display())]
    Foreign(PathBuf),
}

/// Downloads and installs packages.
pub struct Installer {
    agent: ureq::Agent,
}

impl Default for Installer {
    fn default() -> Installer {
        Installer::new()
    }
}

impl Installer {
    /// Through the system's proxy (`HTTPS_PROXY` and the like, and on Windows the system
    /// setting), trusting the system's certificates.
    pub fn new() -> Installer {
        Installer::with_proxy(ureq::Proxy::try_from_env())
    }

    /// Without any proxy (tests against a server on this machine).
    pub fn direct() -> Installer {
        Installer::with_proxy(None)
    }

    fn with_proxy(proxy: Option<ureq::Proxy>) -> Installer {
        let tls = ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        let config = ureq::Agent::config_builder()
            .proxy(proxy)
            .tls_config(tls)
            .max_redirects(10)
            .timeout_connect(Some(std::time::Duration::from_secs(30)))
            .timeout_recv_response(Some(std::time::Duration::from_secs(60)))
            .user_agent("Taktloft")
            .build();
        Installer {
            agent: config.into(),
        }
    }

    /// Fetches a small text (a list of releases, #252) with the same proxy and certificates as
    /// the downloads; more than `limit` bytes is an error. `accept` is the `Accept` header.
    pub fn get_text(&self, url: &str, accept: &str, limit: u64) -> Result<String, Error> {
        let http = |detail: String| Error::Http {
            url: url.into(),
            detail,
        };
        let response = self
            .agent
            .get(url)
            .header("Accept", accept)
            .call()
            .map_err(|e| http(e.to_string()))?;
        response
            .into_body()
            .into_with_config()
            .limit(limit)
            .read_to_string()
            .map_err(|e| http(e.to_string()))
    }

    /// Downloads `package` and installs it into `plugin_dir`; returns its plugin file.
    /// `progress` hears how far it is; setting `cancel` stops it. On any error, nothing it
    /// wrote is left (an earlier install of the package stays as it was).
    pub fn install(
        &self,
        package: &Package,
        plugin_dir: &Path,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<PathBuf, Error> {
        // Before the download: a folder of this name that isn't ours is never replaced.
        let folder = package.folder_in(plugin_dir);
        if folder.exists() && !folder.join(MARKER).is_file() {
            return Err(Error::Foreign(folder));
        }
        std::fs::create_dir_all(plugin_dir).map_err(|e| Error::Io(plugin_dir.into(), e))?;
        let staging = staging_dir(package, plugin_dir);
        let _ = std::fs::remove_dir_all(&staging);
        std::fs::create_dir(&staging).map_err(|e| Error::Io(staging.clone(), e))?;
        let result = self.install_into(package, plugin_dir, &staging, cancel, progress);
        let _ = std::fs::remove_dir_all(&staging);
        result
    }

    fn install_into(
        &self,
        package: &Package,
        plugin_dir: &Path,
        staging: &Path,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<PathBuf, Error> {
        let total = package.size();
        let mut done = 0;
        let mut files = Vec::new();
        for (i, asset) in package.assets.iter().enumerate() {
            let file = staging.join(format!("{i}.part"));
            self.fetch(asset, &file, cancel, &mut |n| {
                progress(Progress {
                    stage: Stage::Download,
                    done: done + n,
                    total,
                })
            })?;
            done += asset.size;
            files.push(file);
        }
        let target = staging.join(&package.folder);
        std::fs::create_dir_all(&target).map_err(|e| Error::Io(target.clone(), e))?;
        let mut done = 0;
        for (asset, file) in package.assets.iter().zip(&files) {
            unpack::unpack(asset, file, &target, cancel, &mut |n| {
                progress(Progress {
                    stage: Stage::Unpack,
                    done: done + n,
                    total,
                })
            })?;
            done += asset.size;
            // Room for the next one.
            let _ = std::fs::remove_file(file);
        }
        if !target.join(&package.plugin).exists() {
            return Err(Error::Archive {
                url: package
                    .assets
                    .first()
                    .map_or_else(String::new, |a| a.url.clone()),
                detail: format!("it holds no {}", package.plugin),
            });
        }
        let marker = target.join(MARKER);
        std::fs::write(&marker, package.stamp()).map_err(|e| Error::Io(marker, e))?;
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        // Into place: an earlier install is moved aside first and removed after.
        let folder = package.folder_in(plugin_dir);
        let old = old_dir(package, plugin_dir);
        let _ = std::fs::remove_dir_all(&old);
        let had_old = folder.exists();
        if had_old {
            std::fs::rename(&folder, &old).map_err(|e| Error::Io(folder.clone(), e))?;
        }
        if let Err(e) = std::fs::rename(&target, &folder) {
            if had_old {
                let _ = std::fs::rename(&old, &folder);
            }
            return Err(Error::Io(folder, e));
        }
        let _ = std::fs::remove_dir_all(&old);
        Ok(folder.join(&package.plugin))
    }

    /// Downloads `asset` into `to`, checking its size and hash; `progress` hears the bytes so
    /// far.
    fn fetch(
        &self,
        asset: &Asset,
        to: &Path,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), Error> {
        let http = |detail: String| Error::Http {
            url: asset.url.clone(),
            detail,
        };
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let response = self
            .agent
            .get(&asset.url)
            .call()
            .map_err(|e| http(e.to_string()))?;
        let mut body = response.into_body().into_reader();
        let mut file = File::create(to).map_err(|e| Error::Io(to.into(), e))?;
        let mut hash = Sha256::new();
        let mut buffer = vec![0u8; 256 * 1024];
        let mut got = 0u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            let n = body.read(&mut buffer).map_err(|e| http(e.to_string()))?;
            if n == 0 {
                break;
            }
            got += n as u64;
            if got > asset.size {
                return Err(Error::Size {
                    url: asset.url.clone(),
                    expected: asset.size,
                    got,
                });
            }
            hash.update(&buffer[..n]);
            file.write_all(&buffer[..n])
                .map_err(|e| Error::Io(to.into(), e))?;
            progress(got);
        }
        if got != asset.size {
            return Err(Error::Size {
                url: asset.url.clone(),
                expected: asset.size,
                got,
            });
        }
        let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if got != asset.sha256 {
            return Err(Error::Hash {
                url: asset.url.clone(),
                expected: asset.sha256.clone(),
                got,
            });
        }
        file.flush().map_err(|e| Error::Io(to.into(), e))
    }
}

/// Sizes for people: "300 MB" (rounded to 10 MB from 100 MB on).
pub fn megabytes(bytes: u64) -> u64 {
    let mb = bytes as f64 / 1_000_000.0;
    if mb >= 100.0 {
        ((mb / 10.0).round() * 10.0) as u64
    } else {
        mb.round() as u64
    }
}

#[cfg(test)]
mod tests;

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `--fake-updates` (#252): pretends to update, so a browser test can go through the UI's whole
//! update flow. Nothing is downloaded or installed. The desktop app's own state and commands
//! are `apps/desktop/src/updates.rs`; this answers the same JSON.
//!
//! ```text
//! GET  /api/update                 the state: {"phase","current","version","prerelease",
//!                                  "done","total","error","unsupported"}
//! POST /api/update/check?prereleases=0|1   after a moment: the official channel offers 1.0.0,
//!                                  the pre-release channel 1.1.0-rc.1 (`--fake-updates none`:
//!                                  nothing; `fail`: the look fails)
//! POST /api/update/download        "downloads" 70 MB in two seconds
//! POST /api/update/cancel
//! POST /api/update/install         once downloaded; prints `update installed VERSION`. With
//!                                  `--session-dir` it then ends like the app does (the songs
//!                                  close keeping their unsaved changes, the program exits, #661)
//! ```

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// How the pretend update goes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Available,
    /// Always up to date.
    None,
    /// The look fails.
    Fail,
}

impl Mode {
    pub fn parse(text: &str) -> Option<Mode> {
        match text {
            "available" => Some(Mode::Available),
            "none" => Some(Mode::None),
            "fail" => Some(Mode::Fail),
            _ => None,
        }
    }
}

const CURRENT: &str = "0.9.0";
const SIZE: u64 = 70_000_000;
const DOWNLOAD: Duration = Duration::from_secs(2);
/// How long a download runs before the server "says" how large it is.
const UNKNOWN_SIZE: Duration = Duration::from_millis(600);

#[derive(PartialEq)]
enum Phase {
    Idle,
    UpToDate,
    Available,
    Downloading(Instant),
    Ready,
    Installing,
}

pub struct FakeUpdates {
    mode: Mode,
    state: Mutex<(Phase, Option<&'static str>, Option<String>)>,
}

impl FakeUpdates {
    pub fn new(mode: Mode) -> FakeUpdates {
        FakeUpdates {
            mode,
            state: Mutex::new((Phase::Idle, None, None)),
        }
    }

    /// The state as the app answers it; a download that has run its time is ready.
    pub fn state(&self) -> Value {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Phase::Downloading(started) = guard.0
            && started.elapsed() >= DOWNLOAD
        {
            guard.0 = Phase::Ready;
        }
        let (phase, version, error) = &*guard;
        let (name, done, total) = match phase {
            Phase::Idle => ("idle", 0, 0),
            Phase::UpToDate => ("upToDate", 0, 0),
            Phase::Available => ("available", 0, 0),
            // Like the app: until the first chunk arrives, the size is unknown (0).
            Phase::Downloading(started) if started.elapsed() < UNKNOWN_SIZE => {
                ("downloading", 0, 0)
            }
            Phase::Downloading(started) => (
                "downloading",
                (SIZE as f64 * started.elapsed().as_secs_f64() / DOWNLOAD.as_secs_f64()) as u64,
                SIZE,
            ),
            Phase::Ready => ("ready", SIZE, SIZE),
            Phase::Installing => ("installing", SIZE, SIZE),
        };
        json!({
            "phase": name,
            "current": CURRENT,
            "version": version,
            "prerelease": version.is_some_and(|v| v.contains('-')),
            "done": done,
            "total": total,
            "error": error,
            "unsupported": null,
        })
    }

    pub fn check(&self, prereleases: bool) -> Value {
        let busy = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            matches!(
                guard.0,
                Phase::Downloading(_) | Phase::Ready | Phase::Installing
            )
        };
        if !busy {
            // The look takes a moment, as it does.
            std::thread::sleep(Duration::from_millis(400));
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.2 = None;
            match self.mode {
                Mode::Fail => {
                    guard.0 = if guard.1.is_some() {
                        Phase::Available
                    } else {
                        Phase::Idle
                    };
                    guard.2 = Some("Couldn't look for updates: connection refused".into());
                }
                Mode::None => {
                    guard.0 = Phase::UpToDate;
                    guard.1 = None;
                }
                Mode::Available => {
                    guard.0 = Phase::Available;
                    guard.1 = Some(if prereleases { "1.1.0-rc.1" } else { "1.0.0" });
                }
            }
        }
        self.state()
    }

    pub fn download(&self) -> Value {
        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.0 == Phase::Available {
                guard.0 = Phase::Downloading(Instant::now());
                guard.2 = None;
            }
        }
        self.state()
    }

    pub fn cancel(&self) -> Value {
        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if matches!(guard.0, Phase::Downloading(_)) {
                guard.0 = Phase::Available;
            }
        }
        self.state()
    }

    /// Pretends to install; the version it would have installed, or why not.
    pub fn install(&self) -> Result<&'static str, String> {
        self.state();
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        match (&guard.0, guard.1) {
            (Phase::Ready, Some(version)) => {
                guard.0 = Phase::Installing;
                println!("update installed {version}");
                Ok(version)
            }
            _ => Err("The update isn't downloaded yet.".into()),
        }
    }
}

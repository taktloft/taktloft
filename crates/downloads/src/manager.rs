// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Downloads in the background, for the app and the devserver: one job per package, its
//! progress and outcome for the UI to poll, and whether the user wants to be asked about a
//! package they haven't installed (remembered in a small file in the app's config folder).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::{Installer, Package, Progress, Stage};

/// What the user said when asked whether to download a package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Ask again (the default).
    Ask,
    /// "Not now": not again while the app runs; asked again on the next start.
    Later,
    /// "Don't ask again" (or the installer's box was unchecked): remembered.
    Never,
}

impl Answer {
    pub fn parse(text: &str) -> Option<Answer> {
        match text {
            "ask" => Some(Answer::Ask),
            "later" => Some(Answer::Later),
            "never" => Some(Answer::Never),
            _ => None,
        }
    }
}

/// A package's download.
#[derive(Clone, Debug)]
pub enum Job {
    Running {
        progress: Progress,
        cancel: Arc<AtomicBool>,
    },
    Done,
    Cancelled,
    Failed(String),
}

/// Pretends to download, for browser tests: progress over a few seconds, then the package
/// counts as installed (no files are written).
#[derive(Default)]
pub struct Fake {
    installed: Mutex<HashSet<String>>,
}

/// The packages this system is offered, their downloads and the user's answers.
pub struct Downloads {
    /// Where packages are installed: the user's standard plugin folder.
    plugin_dir: PathBuf,
    /// Taktloft's own plugin folder before #510: an install there is moved to `plugin_dir`.
    legacy_dir: Option<PathBuf>,
    /// Where other copies of a plugin are looked for.
    search: Vec<PathBuf>,
    /// Other copies found for each installed package (the walk reads folders, so it isn't
    /// repeated while the UI polls); cleared when an install starts, ends or is removed.
    others: Arc<Mutex<HashMap<String, Vec<PathBuf>>>>,
    answers_file: Option<PathBuf>,
    packages: Vec<Package>,
    jobs: Arc<Mutex<HashMap<String, Job>>>,
    later: Mutex<HashSet<String>>,
    /// The ids of the packages the app asks about at its start ([`crate::OFFER_AT_START`]).
    /// Every other package is only offered where the user looks for it: the instrument
    /// picker, a song that needs it, the settings.
    start_offers: HashSet<String>,
    /// "Don't ask again" without a file to keep it in: only while the app runs.
    never_here: Mutex<HashSet<String>>,
    fake: Option<Arc<Fake>>,
}

const ANSWERS_HEADER: &str = "taktloft-download-answers 1";

impl Downloads {
    /// Installs into `plugin_dir` (the user's standard plugin folder, [`crate::standard_folder`]);
    /// remembers answers in `answers_file`. Warns about copies of a plugin in the standard
    /// folders of this system.
    pub fn new(plugin_dir: PathBuf, answers_file: Option<PathBuf>) -> Downloads {
        Downloads {
            plugin_dir,
            legacy_dir: None,
            search: crate::standard_folders(),
            others: Arc::default(),
            answers_file,
            packages: crate::offered(),
            jobs: Arc::default(),
            later: Mutex::default(),
            start_offers: crate::OFFER_AT_START
                .iter()
                .map(|id| id.to_string())
                .collect(),
            never_here: Mutex::default(),
            fake: None,
        }
    }

    /// Asks about these packages at the start instead of [`crate::OFFER_AT_START`]'s.
    pub fn with_start_offers(mut self, ids: &[&str]) -> Downloads {
        self.start_offers = ids.iter().map(|id| id.to_string()).collect();
        self
    }

    /// Fakes the downloads (devserver, browser tests): see [`Fake`]. Unlike the app, it asks
    /// about its package at the start, so that the browser tests cover the question
    /// (`with_start_offers` changes that).
    pub fn fake(plugin_dir: PathBuf, answers_file: Option<PathBuf>) -> Downloads {
        let packages: Vec<Package> = crate::surge_xt().into_iter().collect();
        Downloads {
            start_offers: packages.iter().map(|p| p.id.clone()).collect(),
            packages,
            fake: Some(Arc::default()),
            // Only the fake folder: a browser test can put "another copy" there.
            search: vec![plugin_dir.clone()],
            ..Downloads::new(plugin_dir, answers_file)
        }
    }

    /// Also looks in Taktloft's own plugin folder from before #510 (`dir`): an install there is
    /// moved by [`Downloads::migrate_legacy`], and removed with the package.
    pub fn with_legacy_folder(mut self, dir: PathBuf) -> Downloads {
        self.legacy_dir = Some(dir);
        self
    }

    /// Looks for other copies of a plugin in `folders` instead of the system's standard ones
    /// (tests).
    pub fn with_search_folders(mut self, folders: Vec<PathBuf>) -> Downloads {
        self.search = folders;
        self
    }

    /// Moves what an earlier version put into Taktloft's own plugin folder into the standard
    /// one, without downloading it again ([`crate::migrate`]). Returns, for each package that
    /// had something to move or failed to, its name and the result. Does nothing for fake
    /// downloads. Run it before the plugins are scanned.
    pub fn migrate_legacy(&self) -> Vec<(String, Result<crate::Migrated, crate::Error>)> {
        let Some(legacy) = self.legacy_dir.as_deref().filter(|_| self.fake.is_none()) else {
            return Vec::new();
        };
        self.others.lock().unwrap().clear();
        self.packages
            .iter()
            .map(|p| (p.name.clone(), crate::migrate(p, legacy, &self.plugin_dir)))
            .filter(|(_, r)| !matches!(r, Ok(crate::Migrated::Nothing)))
            .collect()
    }

    /// Other copies of `package`'s plugin on this system, which Taktloft didn't install:
    /// where to warn that a version may differ ([`crate::others`]). Empty unless it is
    /// installed.
    pub fn others(&self, package: &Package) -> Vec<PathBuf> {
        if !self.is_installed(package) {
            return Vec::new();
        }
        let mut cache = self.others.lock().unwrap();
        cache
            .entry(package.id.clone())
            .or_insert_with(|| crate::others(package, &self.plugin_dir, &self.search))
            .clone()
    }

    /// Offers nothing (the devserver without `--plugin-dir`).
    pub fn none() -> Downloads {
        Downloads {
            packages: Vec::new(),
            ..Downloads::new(PathBuf::new(), None)
        }
    }

    /// Whether the downloads are only pretended ([`Downloads::fake`]).
    pub fn is_fake(&self) -> bool {
        self.fake.is_some()
    }

    pub fn plugin_dir(&self) -> &Path {
        &self.plugin_dir
    }

    pub fn packages(&self) -> &[Package] {
        &self.packages
    }

    fn package(&self, id: &str) -> Result<&Package, String> {
        self.packages
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| format!("{id:?} isn't offered on this system"))
    }

    /// Whether the package is installed in the plugin folder.
    pub fn is_installed(&self, package: &Package) -> bool {
        match &self.fake {
            Some(fake) => fake.installed.lock().unwrap().contains(&package.id),
            None => crate::installed(package, &self.plugin_dir).is_some(),
        }
    }

    /// The download of a package, if one ran.
    pub fn job(&self, id: &str) -> Option<Job> {
        self.jobs.lock().unwrap().get(id).cloned()
    }

    /// Starts downloading `id` in the background (nothing happens if it already runs).
    /// `installed` runs on that thread once it is installed and before the job counts as
    /// done (the host rescans its plugins there).
    pub fn start(&self, id: &str, installed: impl FnOnce() + Send + 'static) -> Result<(), String> {
        let package = self.package(id)?.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut jobs = self.jobs.lock().unwrap();
            if matches!(jobs.get(id), Some(Job::Running { .. })) {
                return Ok(());
            }
            jobs.insert(
                package.id.clone(),
                Job::Running {
                    progress: Progress {
                        stage: Stage::Download,
                        done: 0,
                        total: package.size(),
                    },
                    cancel: Arc::clone(&cancel),
                },
            );
        }
        self.others.lock().unwrap().remove(id);
        let jobs = Arc::clone(&self.jobs);
        let others = Arc::clone(&self.others);
        let dir = self.plugin_dir.clone();
        let fake = self.fake.clone();
        std::thread::Builder::new()
            .name(format!("download {}", package.id))
            .spawn(move || {
                let mut report = |progress: Progress| {
                    if let Some(Job::Running { progress: p, .. }) =
                        jobs.lock().unwrap().get_mut(&package.id)
                    {
                        *p = progress;
                    }
                };
                let result = match &fake {
                    Some(fake) => fake_install(fake, &package, &cancel, &mut report),
                    None => Installer::new()
                        .install(&package, &dir, &cancel, &mut report)
                        .map(|_| ())
                        .map_err(|e| e.to_string()),
                };
                others.lock().unwrap().remove(&package.id);
                let job = match result {
                    Ok(()) => {
                        installed();
                        Job::Done
                    }
                    Err(_) if cancel.load(Ordering::Relaxed) => Job::Cancelled,
                    Err(error) => Job::Failed(error),
                };
                jobs.lock().unwrap().insert(package.id.clone(), job);
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Stops a running download; it removes what it wrote and then counts as cancelled.
    pub fn cancel(&self, id: &str) {
        if let Some(Job::Running { cancel, .. }) = self.jobs.lock().unwrap().get(id) {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Takes an installed package away.
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let package = self.package(id)?.clone();
        if matches!(self.job(id), Some(Job::Running { .. })) {
            return Err("it is being downloaded".into());
        }
        self.jobs.lock().unwrap().remove(id);
        self.others.lock().unwrap().remove(id);
        match &self.fake {
            Some(fake) => {
                fake.installed.lock().unwrap().remove(id);
                Ok(())
            }
            None => {
                // A copy still in Taktloft's old folder (its move failed) goes too; it is
                // ours, so nothing the user installed is touched.
                if let Some(legacy) = &self.legacy_dir {
                    let _ = crate::remove(&package, legacy);
                }
                crate::remove(&package, &self.plugin_dir).map_err(|e| e.to_string())
            }
        }
    }

    /// Remembers what the user said about downloading `id`.
    pub fn answer(&self, id: &str, answer: Answer) -> Result<(), String> {
        self.package(id)?;
        let mut later = self.later.lock().unwrap();
        match answer {
            Answer::Later => {
                later.insert(id.to_string());
            }
            Answer::Ask | Answer::Never => {
                later.remove(id);
                let mut never = self.never();
                if answer == Answer::Never {
                    never.insert(id.to_string());
                } else {
                    never.remove(id);
                }
                self.write_never(&never)?;
            }
        }
        Ok(())
    }

    /// Whether the app asks about `id` at its start now: it is one of the packages asked about
    /// at the start, and the user hasn't said "Not now" in this run or "Don't ask again".
    pub fn ask(&self, id: &str) -> bool {
        self.start_offers.contains(id)
            && !self.later.lock().unwrap().contains(id)
            && !self.never().contains(id)
    }

    fn never(&self) -> HashSet<String> {
        let Some(file) = &self.answers_file else {
            return self.never_here.lock().unwrap().clone();
        };
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let mut lines = text.lines();
        if lines.next() != Some(ANSWERS_HEADER) {
            return HashSet::new();
        }
        lines
            .filter_map(|line| line.strip_suffix("\tnever"))
            .map(str::to_string)
            .collect()
    }

    fn write_never(&self, never: &HashSet<String>) -> Result<(), String> {
        let Some(file) = &self.answers_file else {
            self.never_here.lock().unwrap().clone_from(never);
            return Ok(());
        };
        let mut ids: Vec<&String> = never.iter().collect();
        ids.sort();
        let mut text = format!("{ANSWERS_HEADER}\n");
        for id in ids {
            text.push_str(&format!("{id}\tnever\n"));
        }
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let temporary = file.with_extension("tmp");
        std::fs::write(&temporary, text)
            .and_then(|()| std::fs::rename(&temporary, file))
            .map_err(|e| format!("{}: {e}", file.display()))
    }

    /// The offers as JSON for the UI:
    ///
    /// ```text
    /// {"scanning":false,"offers":[{"id":"surge-xt","name":"Surge XT","version":"1.3.4","size":302000000,
    ///   "megabytes":300,"installed":false,"key":null,"ask":true,"state":"idle",
    ///   "stage":null,"done":0,"total":0,"cancelling":false,"error":null,"others":[]}]}
    /// ```
    ///
    /// `key` is the plugin's catalog key once the scan has found it (from `key`, which the
    /// host answers from its catalog); `state` is `idle`, `running`, `done`, `cancelled` or
    /// `failed` (with `error`); `scanning` (from the host) says a plugin scan runs. `others`
    /// lists the paths of copies of the plugin that Taktloft didn't install (see
    /// [`Downloads::others`]), for a version warning; empty unless it is installed.
    pub fn to_json(
        &self,
        scanning: bool,
        mut key: impl FnMut(&Package, &Path) -> Option<String>,
    ) -> String {
        let offers: Vec<String> = self
            .packages
            .iter()
            .map(|p| {
                let job = self.job(&p.id);
                let (state, stage, done, total, cancelling, error) = match &job {
                    None => ("idle", None, 0, 0, false, None),
                    Some(Job::Running { progress, cancel }) => (
                        "running",
                        Some(match progress.stage {
                            Stage::Download => "download",
                            Stage::Unpack => "unpack",
                        }),
                        progress.done,
                        progress.total,
                        cancel.load(Ordering::Relaxed),
                        None,
                    ),
                    Some(Job::Done) => ("done", None, 0, 0, false, None),
                    Some(Job::Cancelled) => ("cancelled", None, 0, 0, false, None),
                    Some(Job::Failed(e)) => ("failed", None, 0, 0, false, Some(e.as_str())),
                };
                format!(
                    r#"{{"id":{},"name":{},"version":{},"size":{},"megabytes":{},"installed":{},"key":{},"ask":{},"state":"{state}","stage":{},"done":{done},"total":{total},"cancelling":{cancelling},"error":{},"others":[{}]}}"#,
                    json(&p.id),
                    json(&p.name),
                    json(&p.version),
                    p.size(),
                    crate::megabytes(p.size()),
                    self.is_installed(p),
                    key(p, &self.plugin_dir).map_or("null".into(), |k| json(&k)),
                    self.ask(&p.id),
                    stage.map_or("null".into(), json),
                    error.map_or("null".into(), json),
                    self.others(p)
                        .iter()
                        .map(|path| json(&path.to_string_lossy()))
                        .collect::<Vec<_>>()
                        .join(","),
                )
            })
            .collect();
        format!(
            r#"{{"scanning":{scanning},"offers":[{}]}}"#,
            offers.join(",")
        )
    }
}

fn fake_install(
    fake: &Fake,
    package: &Package,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> Result<(), String> {
    let total = package.size();
    const STEPS: u64 = 30;
    for step in 1..=STEPS {
        std::thread::sleep(Duration::from_millis(100));
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        progress(Progress {
            stage: if step > STEPS * 4 / 5 {
                Stage::Unpack
            } else {
                Stage::Download
            },
            done: total * step / STEPS,
            total,
        });
    }
    fake.installed.lock().unwrap().insert(package.id.clone());
    Ok(())
}

fn json(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The songs opened or saved last, for the start page and the Recent menu. Both hosts keep
//! them in a small JSON file (the desktop app in its config folder, the devserver in its
//! session folder):
//!
//! ```text
//! recent.json   {"version":1,"files":[{"path":"/songs/a.tlft","opened":1764100000}, ...]}
//! ```
//!
//! The last opened comes first; `opened` is in seconds since 1970. A file that is gone stays
//! in the list (the start page shows it as missing) until it is removed or pushed out.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::answers::RecentFileEntry;

/// One song in the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: PathBuf,
    /// When it was opened or saved last, in seconds since 1970 (0: not known).
    #[serde(default)]
    pub opened: u64,
}

#[derive(Serialize, Deserialize)]
struct RecentIndex {
    version: u32,
    #[serde(default)]
    files: Vec<RecentFile>,
}

/// The recent songs' file.
pub struct RecentFiles {
    file: PathBuf,
    /// The list before `recent.json` (one path per line), read while there is no new one.
    legacy: Option<PathBuf>,
    max: usize,
    /// Two requests changing the list at once would lose one change.
    lock: Mutex<()>,
}

impl RecentFiles {
    /// How many songs are remembered.
    pub const MAX: usize = 12;

    pub fn new(file: impl Into<PathBuf>) -> RecentFiles {
        RecentFiles {
            file: file.into(),
            legacy: None,
            max: RecentFiles::MAX,
            lock: Mutex::new(()),
        }
    }

    /// The old list (plain text, one path per line) that is read until the first change.
    pub fn with_legacy(mut self, file: impl Into<PathBuf>) -> RecentFiles {
        self.legacy = Some(file.into());
        self
    }

    /// The songs, the last opened first; empty if there is no list or it can't be read.
    pub fn list(&self) -> Vec<RecentFile> {
        if let Ok(bytes) = std::fs::read(&self.file) {
            return serde_json::from_slice::<RecentIndex>(&bytes)
                .map(|index| index.files)
                .unwrap_or_default();
        }
        let Some(legacy) = &self.legacy else {
            return Vec::new();
        };
        std::fs::read_to_string(legacy)
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| RecentFile {
                path: PathBuf::from(line),
                opened: 0,
            })
            .collect()
    }

    /// Puts `path` at the top (opened now).
    pub fn remember(&self, path: &Path) -> Result<(), Error> {
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut files = self.list();
        files.retain(|f| f.path != path);
        files.insert(
            0,
            RecentFile {
                path,
                opened: now(),
            },
        );
        files.truncate(self.max);
        self.write(files)
    }

    /// Takes `path` out of the list. False if it wasn't in it.
    pub fn forget(&self, path: &Path) -> Result<bool, Error> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut files = self.list();
        let before = files.len();
        files.retain(|f| f.path != path);
        if files.len() == before {
            return Ok(false);
        }
        self.write(files)?;
        Ok(true)
    }

    /// Whether `path` is in the list. Paths are compared canonicalized, as `remember` stores
    /// them, so another spelling of a listed file counts too: on Windows the list holds the
    /// `\\?\` form while a song knows its file as it was opened (#711).
    pub fn contains(&self, path: &Path) -> bool {
        let canonical = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let wanted = canonical(path);
        self.list()
            .iter()
            .any(|f| f.path == path || canonical(&f.path) == wanted)
    }

    /// The list for the UI, the last opened first.
    pub fn entries(&self) -> Vec<RecentFileEntry> {
        self.list()
            .into_iter()
            .map(|f| RecentFileEntry {
                name: f.path.file_name().map_or_else(
                    || f.path.to_string_lossy().into_owned(),
                    |n| n.to_string_lossy().into_owned(),
                ),
                folder: f
                    .path
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                exists: f.path.is_file(),
                path: f.path.to_string_lossy().into_owned(),
                opened: f.opened,
            })
            .collect()
    }

    /// [`RecentFiles::entries`] as the JSON text the hosts pass on.
    pub fn json(&self) -> String {
        serde_json::to_string(&self.entries()).expect("the recent files serialize")
    }

    fn write(&self, files: Vec<RecentFile>) -> Result<(), Error> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let index = RecentIndex { version: 1, files };
        engine::native::write_atomic(&self.file, &serde_json::to_vec_pretty(&index)?)?;
        Ok(())
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("taktloft-recent-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_last_opened_comes_first_once_and_the_list_is_capped() {
        let dir = temp("order");
        let recent = RecentFiles::new(dir.join("config/recent.json"));
        assert!(recent.list().is_empty());
        let a = dir.join("a.tlft");
        let b = dir.join("b.gp");
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        recent.remember(&a).unwrap();
        recent.remember(&b).unwrap();
        recent.remember(&a).unwrap();
        let paths: Vec<PathBuf> = recent.list().into_iter().map(|f| f.path).collect();
        let canon = |p: &Path| std::fs::canonicalize(p).unwrap();
        assert_eq!(paths, [canon(&a), canon(&b)]);
        assert!(recent.list()[0].opened > 0);

        for n in 0..20 {
            let path = dir.join(format!("song {n}.tlft"));
            std::fs::write(&path, b"x").unwrap();
            recent.remember(&path).unwrap();
        }
        let list = recent.list();
        assert_eq!(list.len(), RecentFiles::MAX);
        assert_eq!(list[0].path, canon(&dir.join("song 19.tlft")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_files_are_listed_as_gone_and_can_be_removed() {
        let dir = temp("forget");
        let recent = RecentFiles::new(dir.join("recent.json"));
        let kept = dir.join("kept.tlft");
        let gone = dir.join("gone.tlft");
        std::fs::write(&kept, b"k").unwrap();
        std::fs::write(&gone, b"g").unwrap();
        recent.remember(&gone).unwrap();
        recent.remember(&kept).unwrap();
        let gone = std::fs::canonicalize(&gone).unwrap();
        std::fs::remove_file(&gone).unwrap();

        let json: serde_json::Value = serde_json::from_str(&recent.json()).unwrap();
        assert_eq!(json[0]["name"], "kept.tlft");
        assert_eq!(json[0]["exists"], true);
        assert_eq!(json[1]["name"], "gone.tlft");
        assert_eq!(json[1]["exists"], false);
        assert_eq!(
            json[1]["folder"],
            gone.parent().unwrap().to_string_lossy().as_ref()
        );

        assert!(recent.contains(&gone));
        assert!(recent.forget(&gone).unwrap());
        assert!(!recent.forget(&gone).unwrap());
        assert!(!recent.contains(&gone));
        assert_eq!(recent.list().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn another_spelling_of_a_listed_file_is_in_the_list() {
        // The list holds canonical paths; a song knows its file as it was opened (#711).
        let dir = temp("spelling");
        let recent = RecentFiles::new(dir.join("recent.json"));
        std::fs::create_dir_all(dir.join("uploads")).unwrap();
        let file = dir.join("uploads/song.gp");
        std::fs::write(&file, b"s").unwrap();
        let other = dir.join("uploads/../uploads/song.gp");
        recent.remember(&other).unwrap();
        assert!(recent.contains(&other));
        assert!(recent.contains(&file));
        assert!(!recent.contains(&dir.join("uploads/other.gp")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_old_plain_list_is_read_until_the_first_change() {
        let dir = temp("legacy");
        let old = dir.join("recent.txt");
        std::fs::write(&old, "/songs/one.tlft\n\n/songs/two.gp\n").unwrap();
        let recent = RecentFiles::new(dir.join("recent.json")).with_legacy(&old);
        let paths: Vec<PathBuf> = recent.list().into_iter().map(|f| f.path).collect();
        assert_eq!(
            paths,
            [
                PathBuf::from("/songs/one.tlft"),
                PathBuf::from("/songs/two.gp")
            ]
        );
        recent.forget(Path::new("/songs/one.tlft")).unwrap();
        assert!(dir.join("recent.json").is_file());
        assert_eq!(recent.list().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreadable_list_is_empty() {
        let dir = temp("broken");
        std::fs::write(dir.join("recent.json"), b"{not json").unwrap();
        let recent = RecentFiles::new(dir.join("recent.json"));
        assert!(recent.list().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

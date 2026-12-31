// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files that take the place of what was there only once all of them are complete (#874).
//!
//! Each is written under a temporary name in the folder it belongs in; [`Replacing::finish`]
//! gives them their names. Dropped before that (cancelled, failed), it removes them, and the
//! old files are as they were.

use std::io;
use std::path::{Path, PathBuf};

/// The files being written: where each belongs, and where it is until then.
#[derive(Default)]
pub(crate) struct Replacing {
    files: Vec<(PathBuf, PathBuf)>,
}

impl Replacing {
    /// The path to write the file for `path` at.
    pub fn add(&mut self, path: PathBuf) -> PathBuf {
        let temporary = beside(&path, "tmp");
        self.files.push((path, temporary.clone()));
        temporary
    }

    /// The files are written and closed: they get their names, all of them or, if one can't
    /// (its old file is open in another program), none. Returns their paths.
    pub fn finish(self) -> Result<Vec<PathBuf>, String> {
        let said = |path: &Path| {
            let path = path.display().to_string();
            move |e: io::Error| format!("{path}: {e}")
        };
        // On the disk before an old file goes.
        for (path, temporary) in &self.files {
            let file = std::fs::OpenOptions::new().write(true).open(temporary);
            file.and_then(|file| file.sync_all()).map_err(said(path))?;
        }
        // One file replaces the old one in one step; for several, the old ones are kept until
        // the last has its name.
        let keep = self.files.len() > 1;
        let mut replaced: Vec<(&Path, Option<PathBuf>)> = Vec::new();
        for (path, temporary) in &self.files {
            match replace(path, temporary, keep) {
                Ok(old) => replaced.push((path, old)),
                Err(e) => {
                    for (path, old) in replaced.iter().rev() {
                        let _ = match old {
                            Some(old) => std::fs::rename(old, path),
                            None => std::fs::remove_file(path),
                        };
                    }
                    return Err(said(path)(e));
                }
            }
        }
        for old in replaced.iter().filter_map(|(_, old)| old.as_ref()) {
            let _ = std::fs::remove_file(old);
        }
        Ok(self.files.iter().map(|(path, _)| path.clone()).collect())
    }
}

impl Drop for Replacing {
    fn drop(&mut self) {
        // After a success there are none any more.
        for (_, temporary) in &self.files {
            let _ = std::fs::remove_file(temporary);
        }
    }
}

/// Gives `temporary` the name `path`; with `keep`, answers where the old file is now.
fn replace(path: &Path, temporary: &Path, keep: bool) -> io::Result<Option<PathBuf>> {
    let old = (keep && path.is_file()).then(|| beside(path, "old"));
    if let Some(old) = &old {
        std::fs::rename(path, old)?;
    }
    if let Err(e) = std::fs::rename(temporary, path) {
        if let Some(old) = &old {
            let _ = std::fs::rename(old, path);
        }
        return Err(e);
    }
    Ok(old)
}

/// A name of this process's own beside `path`.
fn beside(path: &Path, what: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{what}-{}", std::process::id()));
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own with these files (name, content).
    fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("taktloft-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, content) in files {
            std::fs::write(dir.join(name), content).unwrap();
        }
        dir
    }

    /// The files in the folder with their contents, by name.
    fn contents(dir: &Path) -> Vec<(String, String)> {
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap())
            .filter(|e| e.path().is_file())
            .map(|e| {
                let name = e.file_name().into_string().unwrap();
                (name, std::fs::read_to_string(e.path()).unwrap())
            })
            .collect();
        files.sort();
        files
    }

    fn write(dir: &Path, names: &[&str]) -> Replacing {
        let mut files = Replacing::default();
        for name in names {
            std::fs::write(files.add(dir.join(name)), "new").unwrap();
        }
        files
    }

    fn pairs(files: &[(&str, &str)]) -> Vec<(String, String)> {
        let own = |(a, b): &(&str, &str)| (a.to_string(), b.to_string());
        files.iter().map(own).collect()
    }

    #[test]
    fn new_files_take_the_old_ones_place_only_when_finished() {
        for names in [&["a"][..], &["a", "b", "c"]] {
            let dir = folder("replace", &[("a", "old"), ("b", "old")]);
            let files = write(&dir, names);
            let old = std::fs::read_to_string(dir.join("a")).unwrap();
            assert_eq!(old, "old", "while they are written");
            drop(files);
            assert_eq!(contents(&dir), pairs(&[("a", "old"), ("b", "old")]));
            let paths = write(&dir, names).finish().unwrap();
            let want: Vec<_> = names.iter().map(|name| dir.join(name)).collect();
            assert_eq!(paths, want);
            let after: &[_] = if names.len() == 1 {
                &[("a", "new"), ("b", "old")]
            } else {
                &[("a", "new"), ("b", "new"), ("c", "new")]
            };
            assert_eq!(contents(&dir), pairs(after));
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn if_one_file_cannot_be_replaced_none_is() {
        let dir = folder("replace-none", &[("a", "old")]);
        // A folder can't be replaced by a file.
        std::fs::create_dir(dir.join("c")).unwrap();
        let error = write(&dir, &["a", "b", "c"]).finish().unwrap_err();
        assert!(error.contains(&dir.join("c").display().to_string()));
        assert_eq!(contents(&dir), pairs(&[("a", "old")]));
        assert!(dir.join("c").is_dir());
        // Nor alone.
        assert!(write(&dir, &["c"]).finish().is_err());
        assert_eq!(contents(&dir), pairs(&[("a", "old")]));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

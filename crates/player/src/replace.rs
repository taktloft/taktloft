// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files that take the place of what was there only once all of them are complete (#874).
//!
//! Each is written under a temporary name in the folder it belongs in; [`Replacing::finish`]
//! gives them their names. Dropped before that (cancelled, failed), it removes them, and the
//! old files are as they were.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::Error;

/// The files being written.
#[derive(Default)]
pub(crate) struct Replacing {
    files: Vec<File>,
}

struct File {
    /// Where it belongs, as asked for, and where that really is (behind a link).
    path: PathBuf,
    real: PathBuf,
    /// Where it is until then.
    temporary: PathBuf,
}

/// A name that has been taken: what was there, if it is kept, and where.
struct Taken<'a> {
    path: &'a Path,
    old: Option<PathBuf>,
}

impl Replacing {
    /// The path to write the file for `path` at. Fails if `path` can't be replaced (a folder,
    /// write-protected, on Windows also open in another program), before anything is rendered.
    pub fn add(&mut self, path: PathBuf) -> io::Result<PathBuf> {
        match OpenOptions::new().write(true).open(&path) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        if self.files.iter().any(|file| file.path == path) {
            return Err(ErrorKind::AlreadyExists.into());
        }
        // A link stays one, and the file it leads to is replaced.
        let real = match path.is_symlink() {
            true => path.canonicalize().unwrap_or_else(|_| path.clone()),
            false => path.clone(),
        };
        let temporary = free(&real, "tmp", |name| {
            OpenOptions::new().write(true).create_new(true).open(name)
        })?;
        self.files.push(File {
            path,
            real,
            temporary: temporary.clone(),
        });
        Ok(temporary)
    }

    /// The files are written and closed: they get their names, all of them or, if one can't,
    /// none. `cancelled` is asked until the first one does. Returns their paths.
    pub fn finish(self, cancelled: &dyn Fn() -> bool) -> Result<Vec<PathBuf>, Error> {
        let said = |file: &File, e: &io::Error| format!("{}: {e}", file.path.display());
        let go_on = || {
            if cancelled() {
                Err(Error::Cancelled)
            } else {
                Ok(())
            }
        };
        // On the disk before an old file goes. This can take seconds.
        for file in &self.files {
            go_on()?;
            let written = OpenOptions::new().write(true).open(&file.temporary);
            written
                .and_then(|written| written.sync_all())
                .map_err(|e| Error::Export(said(file, &e)))?;
            if let Ok(old) = fs::metadata(&file.real) {
                let _ = fs::set_permissions(&file.temporary, old.permissions());
            }
        }
        go_on()?;
        // One file replaces the old one in one step; for several, the old ones are kept until
        // the last has its name.
        let keep = self.files.len() > 1;
        let mut taken: Vec<Taken> = Vec::new();
        for file in &self.files {
            if let Err(e) = take(file, keep, &mut taken) {
                let mut message = said(file, &e);
                for lost in put_back(&taken) {
                    message.push_str(&lost);
                }
                return Err(Error::Export(message));
            }
        }
        for old in taken.iter().filter_map(|taken| taken.old.as_ref()) {
            let _ = fs::remove_file(old);
        }
        Ok(self.files.iter().map(|file| file.path.clone()).collect())
    }
}

impl Drop for Replacing {
    fn drop(&mut self) {
        // After a success there are none any more.
        for file in &self.files {
            let _ = fs::remove_file(&file.temporary);
        }
    }
}

/// Gives `file` its name; with `keep`, what was there is set aside.
fn take<'a>(file: &'a File, keep: bool, taken: &mut Vec<Taken<'a>>) -> io::Result<()> {
    let path = file.real.as_path();
    if keep && path.exists() {
        let old = free(path, "old", |name| match name.symlink_metadata() {
            Ok(_) => Err(ErrorKind::AlreadyExists.into()),
            Err(_) => fs::rename(path, name),
        })?;
        let old = Some(old);
        taken.push(Taken { path, old });
        fs::rename(&file.temporary, path)
    } else {
        fs::rename(&file.temporary, path)?;
        taken.push(Taken { path, old: None });
        Ok(())
    }
}

/// Everything as it was. Answers what the user has to know about old files that can't be put
/// back: where they are.
fn put_back(taken: &[Taken]) -> Vec<String> {
    let mut lost = Vec::new();
    for Taken { path, old } in taken.iter().rev() {
        match old {
            None => {
                let _ = fs::remove_file(path);
            }
            Some(old) => {
                if let Err(e) = fs::rename(old, path) {
                    let (path, old) = (path.display(), old.display());
                    lost.push(format!("; the old {path} is now {old} ({e})"));
                }
            }
        }
    }
    lost
}

/// The first name beside `path` that `make` can use: one that is there already (left by a
/// program that was killed) is never touched. Short, whatever the length of `path`'s own name.
fn free<T>(
    path: &Path,
    ending: &str,
    make: impl Fn(&Path) -> io::Result<T>,
) -> io::Result<PathBuf> {
    let mut number = 0;
    loop {
        number += 1;
        let name = format!("taktloft-{}-{number}.{ending}", std::process::id());
        let name = path.with_file_name(name);
        match make(&name) {
            Ok(_) => return Ok(name),
            Err(e) if e.kind() == ErrorKind::AlreadyExists && number < 10_000 => {}
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GO_ON: &dyn Fn() -> bool = &|| false;

    /// A folder of its own with these files (name, content).
    fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("taktloft-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for (name, content) in files {
            fs::write(dir.join(name), content).unwrap();
        }
        dir
    }

    /// The files in the folder with their contents, by name.
    fn contents(dir: &Path) -> Vec<(String, String)> {
        let mut files: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap())
            .filter(|e| e.path().is_file())
            .map(|e| {
                let name = e.file_name().into_string().unwrap();
                (name, fs::read_to_string(e.path()).unwrap())
            })
            .collect();
        files.sort();
        files
    }

    fn write(dir: &Path, names: &[&str]) -> Replacing {
        let mut files = Replacing::default();
        for name in names {
            fs::write(files.add(dir.join(name)).unwrap(), "new").unwrap();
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
            let old = fs::read_to_string(dir.join("a")).unwrap();
            assert_eq!(old, "old", "while they are written");
            drop(files);
            assert_eq!(contents(&dir), pairs(&[("a", "old"), ("b", "old")]));
            let paths = write(&dir, names).finish(GO_ON).unwrap();
            let want: Vec<_> = names.iter().map(|name| dir.join(name)).collect();
            assert_eq!(paths, want);
            let after: &[_] = if names.len() == 1 {
                &[("a", "new"), ("b", "old")]
            } else {
                &[("a", "new"), ("b", "new"), ("c", "new")]
            };
            assert_eq!(contents(&dir), pairs(after));
            fs::remove_dir_all(&dir).unwrap();
        }
    }

    /// What the user is told when the export fails.
    fn message(result: Result<Vec<PathBuf>, Error>) -> String {
        match result {
            Err(Error::Export(message)) => message,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn if_one_file_cannot_be_replaced_none_is() {
        let old = pairs(&[("a", "old"), ("b", "old")]);
        for names in [&["a", "b", "new", "c"][..], &["c"]] {
            let dir = folder("replace-none", &[("a", "old"), ("b", "old")]);
            let files = write(&dir, names);
            let error = message(blocked(files).finish(GO_ON));
            assert!(error.contains("gone"), "{error}");
            assert_eq!(contents(&dir), old);
            fs::remove_dir_all(&dir).unwrap();
        }
    }

    /// The last file belongs in a folder that is gone.
    fn blocked(mut files: Replacing) -> Replacing {
        let last = files.files.last_mut().unwrap();
        last.path = last.path.with_file_name("gone").join("c");
        last.real = last.path.clone();
        files
    }

    #[test]
    fn what_cannot_be_replaced_is_refused_at_once() {
        let dir = folder("replace-refused", &[("a", "old")]);
        fs::create_dir(dir.join("folder")).unwrap();
        let mut files = Replacing::default();
        assert!(files.add(dir.join("folder")).is_err());
        files.add(dir.join("a")).unwrap();
        assert!(files.add(dir.join("a")).is_err(), "twice");
        drop(files);
        assert_eq!(contents(&dir), pairs(&[("a", "old")]));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cancelling_counts_until_the_first_file_has_its_name() {
        let old = [("a", "old"), ("b", "old")];
        let dir = folder("replace-cancel", &old);
        // Asked before each file goes to the disk, and after the last.
        for asked in 0..=2 {
            let times = std::cell::Cell::new(0);
            let cancelled = || times.replace(times.get() + 1) == asked;
            let result = write(&dir, &["a", "b"]).finish(&cancelled);
            assert!(matches!(result, Err(Error::Cancelled)), "{asked}");
            assert_eq!(contents(&dir), pairs(&old));
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_old_file_that_cannot_be_put_back_is_named() {
        let dir = folder(
            "replace-lost",
            &[("a", "new"), ("b", "new"), ("b.old", "old")],
        );
        let (a, b, gone) = (dir.join("a"), dir.join("b"), dir.join("a.old"));
        let taken = |path, old: &Path| Taken {
            path,
            old: Some(old.to_path_buf()),
        };
        let lost = put_back(&[taken(&a, &gone), taken(&b, &dir.join("b.old"))]);
        assert_eq!(lost.len(), 1);
        assert!(lost[0].contains(&gone.display().to_string()), "{lost:?}");
        assert_eq!(contents(&dir), pairs(&[("a", "new"), ("b", "old")]));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn long_names_work_and_the_files_of_a_killed_export_are_not_touched() {
        let long = "n".repeat(251) + ".wav";
        let dir = folder("replace-long", &[(&long, "old"), ("a", "old")]);
        let left = ["tmp", "old"].map(|e| format!("taktloft-{}-1.{e}", std::process::id()));
        for name in &left {
            fs::write(dir.join(name), "left").unwrap();
        }
        write(&dir, &[&long, "a"]).finish(GO_ON).unwrap();
        let mut want = pairs(&[(&long, "new"), ("a", "new")]);
        want.extend(left.map(|name| (name, "left".to_string())));
        want.sort();
        assert_eq!(contents(&dir), want);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays_one_and_the_file_keeps_its_permissions() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        for names in [&["link"][..], &["link", "b"]] {
            let dir = folder("replace-link", &[("a", "old")]);
            fs::set_permissions(dir.join("a"), fs::Permissions::from_mode(0o600)).unwrap();
            symlink(dir.join("a"), dir.join("link")).unwrap();
            let paths = write(&dir, names).finish(GO_ON).unwrap();
            assert_eq!(paths[0], dir.join("link"));
            assert!(dir.join("link").is_symlink());
            assert_eq!(fs::read_to_string(dir.join("a")).unwrap(), "new");
            let mode = fs::metadata(dir.join("a")).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
            fs::remove_dir_all(&dir).unwrap();
        }
    }
}

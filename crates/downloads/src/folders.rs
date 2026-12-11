// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where downloaded plugins go, and what is already there (#510).
//!
//! Plugins go into the user's standard plugin folder, which other music programs scan too
//! ([`standard_folder`]). Until #510 they went into Taktloft's own folder in the app's data
//! directory; [`migrate`] moves such an install over without downloading it again. Before and
//! after an install, [`others`] finds copies of the same plugin that Taktloft didn't put there,
//! so the user can be warned that two versions exist. Taktloft never changes or removes
//! anything it didn't install: a folder without the marker file is not ours ([`Error::Foreign`]).

use std::path::{Path, PathBuf};

use crate::{Error, MARKER, Package, installed, old_dir, staging_dir};

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

fn home() -> Option<PathBuf> {
    env_path(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

/// The per-user folder for CLAP plugins, which needs no administrator rights: Windows
/// `%LOCALAPPDATA%\Programs\Common\CLAP`, macOS `~/Library/Audio/Plug-Ins/CLAP`, else
/// `~/.clap` (the places the CLAP specification names).
pub fn standard_folder() -> Option<PathBuf> {
    if cfg!(windows) {
        env_path("LOCALAPPDATA").map(|d| d.join("Programs").join("Common").join("CLAP"))
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Audio/Plug-Ins/CLAP"))
    } else {
        home().map(|h| h.join(".clap"))
    }
}

/// Every folder where another program may have installed a CLAP or VST3 plugin (the user's
/// and the machine-wide ones): where [`others`] looks. The same folders as
/// `plugins::default_paths`, which this crate may not use (ADR 0009); a test keeps them in
/// step.
pub fn standard_folders() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    for dir in ["CLAP", "VST3"] {
        if cfg!(windows) {
            if let Some(common) = env_path("COMMONPROGRAMFILES") {
                folders.push(common.join(dir));
            }
            if let Some(local) = env_path("LOCALAPPDATA") {
                folders.push(local.join("Programs").join("Common").join(dir));
            }
        } else if cfg!(target_os = "macos") {
            folders.push(PathBuf::from("/Library/Audio/Plug-Ins").join(dir));
            if let Some(home) = home() {
                folders.push(home.join("Library/Audio/Plug-Ins").join(dir));
            }
        } else {
            let lower = dir.to_lowercase();
            if let Some(home) = home() {
                folders.push(home.join(format!(".{lower}")));
            }
            folders.push(PathBuf::from("/usr/lib").join(&lower));
            folders.push(PathBuf::from("/usr/local/lib").join(&lower));
        }
    }
    folders
}

/// Copies of `package`'s plugin in `folders` that Taktloft didn't install: a `.clap` or
/// `.vst3` named like the package's plugin file, anywhere below `folders` (as deep as the
/// plugin scan looks, six levels) except in the package's own folder in `plugin_dir`. Hidden
/// folders are skipped. Sorted, each once.
///
/// It goes by the file's name and doesn't load it, so it can't say which version it is: it
/// says where another copy is, and the caller warns that its version may differ.
pub fn others(package: &Package, plugin_dir: &Path, folders: &[PathBuf]) -> Vec<PathBuf> {
    let stem = Path::new(&package.plugin)
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let ours = package.folder_in(plugin_dir);
    let mut found = Vec::new();
    for folder in folders {
        walk(folder, &stem, &ours, 0, &mut found);
    }
    found.sort();
    found.dedup();
    found
}

fn walk(dir: &Path, stem: &str, ours: &Path, depth: u32, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path == ours {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.starts_with('.') {
            continue;
        }
        if name == format!("{stem}.clap") || name == format!("{stem}.vst3") {
            found.push(path);
        } else if depth < 6 && path.is_dir() {
            walk(&path, stem, ours, depth + 1, found);
        }
    }
}

/// What [`migrate`] did.
#[derive(Debug, PartialEq, Eq)]
pub enum Migrated {
    /// Nothing of the package was in the old folder.
    Nothing,
    /// The install now lives in `plugin_dir`; this is its plugin file.
    Moved(PathBuf),
}

/// Moves an install made into Taktloft's own folder (`legacy`, before #510) into `plugin_dir`,
/// without downloading it again. Only what Taktloft installed moves (the marker file is
/// there). If `plugin_dir` already holds the package, Taktloft's own copy there is kept and
/// the old one is dropped; a folder of that name that isn't Taktloft's stops the move
/// ([`Error::Foreign`]) and nothing is changed. Where a rename can't cross disks it copies
/// first and removes the old one only when the copy is complete.
pub fn migrate(package: &Package, legacy: &Path, plugin_dir: &Path) -> Result<Migrated, Error> {
    if legacy == plugin_dir || installed(package, legacy).is_none() {
        return Ok(Migrated::Nothing);
    }
    let from = package.folder_in(legacy);
    let to = package.folder_in(plugin_dir);
    if to.exists() {
        if !to.join(MARKER).is_file() {
            return Err(Error::Foreign(to));
        }
        // Ours in both places: the newer copy stays.
        std::fs::remove_dir_all(&from).map_err(|e| Error::Io(from.clone(), e))?;
    } else {
        std::fs::create_dir_all(plugin_dir).map_err(|e| Error::Io(plugin_dir.into(), e))?;
        if std::fs::rename(&from, &to).is_err() {
            copy_then_remove(package, &from, &to, plugin_dir)?;
        }
    }
    // What a failed install left, and the folder itself when nothing else is in it.
    let _ = std::fs::remove_dir_all(staging_dir(package, legacy));
    let _ = std::fs::remove_dir_all(old_dir(package, legacy));
    let _ = std::fs::remove_dir(legacy);
    Ok(Migrated::Moved(to.join(&package.plugin)))
}

/// The slow way across disks: a copy next to the destination, renamed into place, then the
/// old folder removed.
fn copy_then_remove(
    package: &Package,
    from: &Path,
    to: &Path,
    plugin_dir: &Path,
) -> Result<(), Error> {
    let staging = plugin_dir.join(format!(".moving-{}", package.id));
    let _ = std::fs::remove_dir_all(&staging);
    let result = copy_dir(from, &staging)
        .and_then(|()| std::fs::rename(&staging, to).map_err(|e| Error::Io(to.into(), e)));
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    std::fs::remove_dir_all(from).map_err(|e| Error::Io(from.into(), e))
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), Error> {
    std::fs::create_dir_all(to).map_err(|e| Error::Io(to.into(), e))?;
    for entry in std::fs::read_dir(from).map_err(|e| Error::Io(from.into(), e))? {
        let entry = entry.map_err(|e| Error::Io(from.into(), e))?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if source.is_dir() {
            copy_dir(&source, &target)?;
        } else {
            std::fs::copy(&source, &target).map_err(|e| Error::Io(source, e))?;
        }
    }
    Ok(())
}

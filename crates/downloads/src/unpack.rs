// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Takes the files a package needs out of a downloaded archive (zip or tar.gz), and nothing
//! else. Paths that would leave the target folder (`..`, absolute paths) and links are
//! refused.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Archive, Asset, Error, Pick};

/// Unpacks what `asset.picks` name from `file` into `target`; `progress` hears how many bytes
/// of the archive have been read.
pub(crate) fn unpack(
    asset: &Asset,
    file: &Path,
    target: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<(), Error> {
    let archive_error = |detail: String| Error::Archive {
        url: asset.url.clone(),
        detail,
    };
    let opened = File::open(file).map_err(|e| Error::Io(file.into(), e))?;
    let mut found = vec![false; asset.picks.len()];
    match asset.archive {
        Archive::TarGz => {
            let counted = Counted {
                inner: opened,
                read: 0,
                progress,
            };
            let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(counted));
            let entries = archive
                .entries()
                .map_err(|e| archive_error(e.to_string()))?;
            for entry in entries {
                if cancel.load(Ordering::Relaxed) {
                    return Err(Error::Cancelled);
                }
                let mut entry = entry.map_err(|e| archive_error(e.to_string()))?;
                let kind = entry.header().entry_type();
                if !kind.is_file() {
                    continue;
                }
                let name = entry
                    .path()
                    .map_err(|e| archive_error(e.to_string()))?
                    .to_string_lossy()
                    .replace('\\', "/");
                let Some((i, to)) = destination(&asset.picks, &name) else {
                    continue;
                };
                found[i] = true;
                let executable = entry.header().mode().is_ok_and(|m| m & 0o111 != 0);
                write(&mut entry, target, &to, executable, cancel)?;
            }
        }
        Archive::Zip => {
            let size = opened.metadata().map(|m| m.len()).unwrap_or(0);
            let mut archive =
                zip::ZipArchive::new(opened).map_err(|e| archive_error(e.to_string()))?;
            let count = archive.len().max(1) as u64;
            for index in 0..archive.len() {
                if cancel.load(Ordering::Relaxed) {
                    return Err(Error::Cancelled);
                }
                let mut entry = archive
                    .by_index(index)
                    .map_err(|e| archive_error(e.to_string()))?;
                if !entry.is_file() {
                    continue;
                }
                let name = entry
                    .name()
                    .map_err(|e| archive_error(e.to_string()))?
                    .replace('\\', "/");
                if let Some((i, to)) = destination(&asset.picks, &name) {
                    found[i] = true;
                    write(&mut entry, target, &to, false, cancel)?;
                }
                // Zip entries are read one by one; the share of entries is close enough.
                drop(entry);
                progress(size * (index as u64 + 1) / count);
            }
        }
    }
    if let Some(i) = found.iter().position(|f| !f) {
        return Err(archive_error(format!(
            "it holds no {}",
            asset.picks[i].from.trim_end_matches('/')
        )));
    }
    Ok(())
}

/// Where the archive entry `name` goes, by the first pick that takes it.
fn destination(picks: &[Pick], name: &str) -> Option<(usize, String)> {
    let name = name.strip_prefix("./").unwrap_or(name);
    picks.iter().enumerate().find_map(|(i, pick)| {
        if let Some(folder) = pick.from.strip_suffix('/') {
            let rest = name.strip_prefix(folder)?.strip_prefix('/')?;
            (!rest.is_empty()).then(|| (i, format!("{}{rest}", pick.to)))
        } else {
            (name == pick.from).then(|| (i, pick.to.clone()))
        }
    })
}

/// `relative` under `target`, if it stays there (plain names only).
fn inside(target: &Path, relative: &str) -> Option<PathBuf> {
    let path = Path::new(relative);
    path.components()
        .all(|c| matches!(c, Component::Normal(_)))
        .then(|| target.join(path))
}

fn write(
    from: &mut dyn Read,
    target: &Path,
    relative: &str,
    executable: bool,
    cancel: &AtomicBool,
) -> Result<(), Error> {
    let path = inside(target, relative).ok_or_else(|| Error::Archive {
        url: String::new(),
        detail: format!("refused the path {relative:?}"),
    })?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::Io(parent.into(), e))?;
    }
    let mut file = File::create(&path).map_err(|e| Error::Io(path.clone(), e))?;
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let n = from
            .read(&mut buffer)
            .map_err(|e| Error::Io(path.clone(), e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n])
            .map_err(|e| Error::Io(path.clone(), e))?;
    }
    #[cfg(unix)]
    if executable {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = executable;
    Ok(())
}

/// A reader that reports how much has been read through it.
struct Counted<'a, R> {
    inner: R,
    read: u64,
    progress: &'a mut dyn FnMut(u64),
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buffer)?;
        self.read += n as u64;
        (self.progress)(self.read);
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_take_files_and_folders_and_nothing_else() {
        let picks = [
            Pick::new("Surge XT.clap", "Surge XT.clap"),
            Pick::new("Surge Synth Team/SurgeXTData/", "SurgeXTData/"),
        ];
        assert_eq!(
            destination(&picks, "./Surge XT.clap"),
            Some((0, "Surge XT.clap".into()))
        );
        assert_eq!(destination(&picks, "Surge XT Effects.clap"), None);
        assert_eq!(destination(&picks, "./surge-xt-cli"), None);
        assert_eq!(
            destination(
                &picks,
                "./Surge Synth Team/SurgeXTData/patches_factory/a.fxp"
            ),
            Some((1, "SurgeXTData/patches_factory/a.fxp".into()))
        );
        assert_eq!(destination(&picks, "Surge Synth Team/SurgeXTDataX/a"), None);
        assert!(inside(Path::new("/t"), "a/../../b").is_none());
        assert!(inside(Path::new("/t"), "/etc/passwd").is_none());
        assert!(inside(Path::new("/t"), "a/b").is_some());
    }
}

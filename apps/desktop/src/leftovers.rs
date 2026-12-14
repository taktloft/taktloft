// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an update leaves behind on Windows (#610): the updater plugin writes the installer to
//! `%TEMP%\<name>-<version>-updater-<random>\<name>-<version>-installer.exe` and ends the app
//! right after starting it, so nothing removes it. The next start does.

use std::path::Path;
use std::time::Duration;

/// The installer that started the app may still be running, which keeps its file: try again.
const AGAIN: Duration = Duration::from_secs(60);

/// Removes the installers of earlier updates, in the background: now, and once more later.
pub fn start(name: String) {
    if !cfg!(windows) {
        return;
    }
    std::thread::spawn(move || {
        let temp = std::env::temp_dir();
        remove(&temp, &name);
        std::thread::sleep(AGAIN);
        remove(&temp, &name);
    });
}

/// Removes from `temp` the installers that the updater of the app `name` wrote, and their
/// folders. Only a file named as the updater names it goes, and a folder only when that left it
/// empty; what can't be removed stays for another try.
fn remove(temp: &Path, name: &str) {
    let Ok(entries) = std::fs::read_dir(temp) else {
        return;
    };
    for entry in entries.flatten() {
        let folder = entry.file_name();
        let Some(version) = folder.to_str().and_then(|folder| version_of(folder, name)) else {
            continue;
        };
        // A link is not a directory here, so nothing is followed out of the temp folder.
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let installer = entry.path().join(format!("{name}-{version}-installer.exe"));
        let _ = std::fs::remove_file(installer);
        let _ = std::fs::remove_dir(entry.path());
    }
}

/// The version in the name of an updater folder of the app `name`.
fn version_of<'a>(folder: &'a str, name: &str) -> Option<&'a str> {
    let rest = folder.strip_prefix(name)?.strip_prefix('-')?;
    let (version, _random) = rest.rsplit_once("-updater-")?;
    semver::Version::parse(version).is_ok().then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_updater_s_own_folders_are_recognised() {
        let version = |folder| version_of(folder, "Taktloft");
        assert_eq!(
            version("Taktloft-0.1.0-pre3-updater-8L6b3e"),
            Some("0.1.0-pre3")
        );
        assert_eq!(version("Taktloft-1.2.0-updater-abc"), Some("1.2.0"));
        assert_eq!(version("Other-1.2.0-updater-abc"), None);
        assert_eq!(version("Taktloft-notes-updater-abc"), None);
        assert_eq!(version("Taktloft-1.2.0"), None);
    }

    #[test]
    fn the_installer_and_its_empty_folder_go_and_nothing_else() {
        let temp = std::env::temp_dir().join(format!("taktloft-leftovers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        let file = |folder: &str, name: &str| {
            let dir = temp.join(folder);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(name), "x").unwrap();
            dir.join(name)
        };
        let old = file("Taktloft-0.1.0-updater-aaa", "Taktloft-0.1.0-installer.exe");
        let mixed = file("Taktloft-0.2.0-updater-bbb", "Taktloft-0.2.0-installer.exe");
        let kept = file("Taktloft-0.2.0-updater-bbb", "notes.txt");
        let other = file("Other-0.1.0-updater-ccc", "Other-0.1.0-installer.exe");

        remove(&temp, "Taktloft");

        assert!(!old.parent().unwrap().exists());
        assert!(!mixed.exists() && kept.exists());
        assert!(other.exists());
        std::fs::remove_dir_all(&temp).unwrap();
    }
}

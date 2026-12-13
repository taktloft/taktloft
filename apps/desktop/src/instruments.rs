// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Free instruments downloaded for the user (#383): Surge XT into the user's standard plugin
//! folder (#510: `~/.clap`, on Windows `%LOCALAPPDATA%\Programs\Common\CLAP`), where other
//! music programs find it too. An install that an earlier version made in Taktloft's own folder
//! (`<app data>/plugins`) is moved over at start, or by `--fetch-instrument`, without
//! downloading it again. If another copy of the plugin is installed, which Taktloft leaves as
//! it is, the user is warned that the versions may differ. The UI offers it in the instrument
//! picker, for a song that uses it, and in the settings. It doesn't offer it by itself at the
//! first start, and the Windows installer doesn't download it, until the Surge team has
//! agreed (#583): `downloads::OFFER_AT_START` is empty and `installer-hooks.nsh` has no
//! download step. The commands below remain for an installer that does.
//!
//! ```text
//! taktloft-desktop --fetch-instrument surge-xt [--plugin-dir DIR]   download and install
//! taktloft-desktop --remove-instrument surge-xt [--plugin-dir DIR]  take it away again
//! taktloft-desktop --decline-instrument surge-xt                    don't offer it at start
//! taktloft-desktop --list-instruments FILE|-                        what Taktloft installed
//! ```
//!
//! The commands print their progress and exit (status 1 on failure, saying why; status 2 when
//! `--fetch-instrument` worked but found another copy of the plugin, see [`EXIT_OTHER_COPY`]).
//! After an install, move or removal from the command line, the cached plugin list
//! (`plugins.tsv`) is deleted, so the app scans again when it starts; in the app, the plugins
//! are scanned again at once.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use downloads::{Answer, Downloads, Migrated, Package, Progress, Stage};

/// What the command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Fetch(String),
    Remove(String),
    Decline(String),
    /// The packages Taktloft installed (the marker file is there), for the uninstaller (#518):
    /// written to this file as UTF-16, or to stdout for `-`.
    List(String),
}

/// The file that remembers "Don't ask again", in the app's config folder.
const ANSWERS_FILE: &str = "downloads.tsv";
/// The cached plugin list (`player::Catalog`), in the app's config folder.
pub const PLUGIN_CACHE: &str = "plugins.tsv";

/// The app's data and config folders, as Tauri names them (`<data>/<identifier>`).
pub fn app_dirs(identifier: &str) -> (Option<PathBuf>, Option<PathBuf>) {
    (
        dirs::data_dir().map(|d| d.join(identifier)),
        dirs::config_dir().map(|d| d.join(identifier)),
    )
}

/// The exit status of `--fetch-instrument` when the plugin is installed but another copy of it
/// is on the computer (the installer shows a note then). 1 is a failure.
pub const EXIT_OTHER_COPY: u8 = 2;

/// Where plugins are downloaded: `explicit` (`--plugin-dir`), else the user's standard plugin
/// folder (`downloads::standard_folder`).
pub fn plugin_folder(explicit: Option<&Path>) -> Option<PathBuf> {
    explicit
        .map(Path::to_path_buf)
        .or_else(downloads::standard_folder)
}

/// Taktloft's own plugin folder from before #510 (`plugins` in the app's data folder), which
/// an install is moved out of.
pub fn legacy_folder(data: Option<&Path>) -> Option<PathBuf> {
    data.map(|d| d.join("plugins"))
}

/// The folders the plugin scan reads besides the standard ones: the old own folder (what
/// couldn't be moved out of it keeps working), and `plugin_dir` unless it is a standard
/// folder already.
pub fn extra_scan_folders(plugin_dir: &Path, legacy: Option<&Path>) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = legacy.map(Path::to_path_buf).into_iter().collect();
    if !downloads::standard_folders()
        .iter()
        .any(|f| f == plugin_dir)
    {
        folders.push(plugin_dir.to_path_buf());
    }
    folders
}

/// The downloads for the app.
pub fn downloads(plugin_dir: PathBuf, legacy: Option<PathBuf>, config: Option<&Path>) -> Downloads {
    let downloads = Downloads::new(plugin_dir, config.map(|c| c.join(ANSWERS_FILE)));
    match legacy {
        Some(legacy) => downloads.with_legacy_folder(legacy),
        None => downloads,
    }
}

/// At start, before the plugins are scanned: moves an install made into Taktloft's own folder
/// by an earlier version into the standard folder, without downloading it again. Says what
/// it did on stderr (a failure leaves the old install where it works).
pub fn move_old_installs(downloads: &Downloads, config: Option<&Path>) {
    let mut moved = false;
    for (name, result) in downloads.migrate_legacy() {
        match result {
            Ok(Migrated::Moved(plugin)) => {
                eprintln!("{name} moved to {}", plugin.display());
                moved = true;
            }
            Ok(Migrated::Nothing) => {}
            Err(error) => eprintln!("{name} stays in Taktloft's old plugin folder: {error}"),
        }
    }
    if moved && let Some(config) = config {
        let _ = std::fs::remove_file(config.join(PLUGIN_CACHE));
    }
}

/// What to tell the user when `others` (paths) are other copies of `package`'s plugin, which
/// Taktloft installed beside and left as they are. One line each; none if there are none.
pub fn other_copy_warnings(package: &Package, others: &[PathBuf]) -> Vec<String> {
    if others.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = others
        .iter()
        .map(|path| {
            format!(
                "warning: another {} is installed on this computer: {}",
                package.name,
                path.display()
            )
        })
        .collect();
    lines.push(format!(
        "warning: Taktloft installed {} {} next to it and left yours as it is. If the versions \
         differ, songs can sound different, and presets saved with one may not load in the other.",
        package.name, package.version
    ));
    lines
}

/// Runs a command-line command; prints what happens.
pub fn run(command: &Command, identifier: &str, explicit: Option<&Path>) -> ExitCode {
    let (data, config) = app_dirs(identifier);
    let Some(dir) = plugin_folder(explicit) else {
        eprintln!("error: no plugin folder on this system");
        return ExitCode::FAILURE;
    };
    let legacy = legacy_folder(data.as_deref());
    let id = match command {
        Command::Fetch(id) | Command::Remove(id) | Command::Decline(id) => id,
        Command::List(file) => return list(file, &dir, legacy.as_deref()),
    };
    let Some(package) = downloads::find(id) else {
        // Also where the installer asks on a system without a build: nothing to do.
        eprintln!("error: {id:?} isn't offered on this system");
        return ExitCode::FAILURE;
    };
    let forget_plugin_list = || {
        if let Some(config) = &config {
            let _ = std::fs::remove_file(config.join(PLUGIN_CACHE));
        }
    };
    match command {
        Command::List(_) => unreachable!("answered above"),
        Command::Decline(_) => {
            match downloads(dir, None, config.as_deref()).answer(id, Answer::Never) {
                Ok(()) => {
                    println!("{} won't be offered at start", package.name);
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("error: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Remove(_) => match downloads::remove(&package, &dir) {
            Ok(()) => {
                // A copy that couldn't be moved out of the old folder goes too.
                if let Some(legacy) = &legacy {
                    let _ = downloads::remove(&package, legacy);
                }
                forget_plugin_list();
                println!("{} removed from {}", package.name, dir.display());
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        },
        Command::Fetch(_) => {
            // An install in Taktloft's old folder moves over; nothing is downloaded for it.
            if let Some(legacy) = &legacy {
                match downloads::migrate(&package, legacy, &dir) {
                    Ok(Migrated::Moved(plugin)) => {
                        forget_plugin_list();
                        println!("{} moved to {}", package.name, plugin.display());
                    }
                    Ok(Migrated::Nothing) => {}
                    Err(error) => {
                        eprintln!("error: {} not moved: {error}", package.name);
                        return ExitCode::FAILURE;
                    }
                }
            }
            if downloads::up_to_date(&package, &dir) {
                println!(
                    "{} {} is already installed in {}",
                    package.name,
                    package.version,
                    package.folder_in(&dir).display()
                );
                return finish(&package, &dir);
            }
            println!(
                "Downloading {} {} (about {} MB) into {}",
                package.name,
                package.version,
                downloads::megabytes(package.size()),
                dir.display()
            );
            let mut last = (Stage::Download, u64::MAX);
            let mut report = |p: Progress| {
                // A line every 5 %: readable in a terminal and in the installer's log.
                let percent = p.done * 100 / p.total.max(1) / 5 * 5;
                if (p.stage, percent) != last {
                    last = (p.stage, percent);
                    match p.stage {
                        Stage::Download => println!(
                            "  downloading: {percent:3} % ({} of {} MB)",
                            p.done / 1_000_000,
                            p.total / 1_000_000
                        ),
                        Stage::Unpack => println!("  unpacking: {percent:3} %"),
                    }
                }
            };
            match downloads::Installer::new().install(
                &package,
                &dir,
                &AtomicBool::new(false),
                &mut report,
            ) {
                Ok(plugin) => {
                    forget_plugin_list();
                    println!("{} installed: {}", package.name, plugin.display());
                    finish(&package, &dir)
                }
                Err(error) => {
                    eprintln!("error: {} not installed: {error}", package.name);
                    ExitCode::FAILURE
                }
            }
        }
    }
}

/// What Taktloft installed: each package's id and a description for people (name, version and
/// folder). Only what carries the marker file counts, in the plugin folder and in the old own
/// folder: a plugin the user installed is never listed.
pub fn installed_packages(dir: &Path, legacy: Option<&Path>) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    for package in downloads::offered() {
        for folder in std::iter::once(dir).chain(legacy) {
            if let Some(version) = downloads::installed_version(&package, folder) {
                lines.push((
                    package.id.clone(),
                    format!(
                        "{} {} ({})",
                        package.name,
                        version,
                        package.folder_in(folder).display()
                    ),
                ));
                break;
            }
        }
    }
    lines
}

/// `--list-instruments`: to stdout for `-` (the id, a tab and the description per line), else
/// to `file` for the Windows uninstaller (#518): two lines per package, the id and then the
/// description, as UTF-16 with a byte-order mark and CR LF, which the installer language
/// reads whatever the user's name is.
fn list(file: &str, dir: &Path, legacy: Option<&Path>) -> ExitCode {
    let packages = installed_packages(dir, legacy);
    if file == "-" {
        packages
            .iter()
            .for_each(|(id, text)| println!("{id}\t{text}"));
        return ExitCode::SUCCESS;
    }
    let text: String = packages
        .iter()
        .map(|(id, text)| format!("{id}\r\n{text}\r\n"))
        .collect();
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    match std::fs::write(file, bytes) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {file}: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The end of a successful `--fetch-instrument`: warns about other copies of the plugin
/// (they are left as they are) and picks the exit status.
fn finish(package: &Package, dir: &Path) -> ExitCode {
    let others = downloads::others(package, dir, &downloads::standard_folders());
    let lines = other_copy_warnings(package, &others);
    for line in &lines {
        eprintln!("{line}");
    }
    if lines.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_OTHER_COPY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package() -> Package {
        Package {
            id: "surge-xt".into(),
            name: "Surge XT".into(),
            version: "1.3.4".into(),
            folder: "Surge XT".into(),
            plugin: "Surge XT.clap".into(),
            assets: Vec::new(),
        }
    }

    #[test]
    fn nothing_to_warn_about_without_another_copy() {
        assert!(other_copy_warnings(&package(), &[]).is_empty());
    }

    #[test]
    fn the_warning_names_each_copy_and_says_nothing_was_changed() {
        let lines = other_copy_warnings(
            &package(),
            &[
                PathBuf::from("/usr/lib/clap/Surge XT.clap"),
                PathBuf::from("/usr/lib/vst3/Surge XT.vst3"),
            ],
        );
        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("another Surge XT") && lines[0].contains("/usr/lib/clap"));
        assert!(lines[1].contains("/usr/lib/vst3"));
        assert!(lines[2].contains("1.3.4") && lines[2].contains("left yours as it is"));
        assert!(lines[2].contains("versions"));
    }

    /// What Taktloft installed is what carries its marker file; nothing else is listed.
    #[test]
    fn only_what_taktloft_installed_is_listed() {
        let Some(package) = downloads::surge_xt() else {
            return; // no Surge XT build for this system
        };
        let root = std::env::temp_dir().join(format!("taktloft-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (dir, legacy) = (root.join("standard"), root.join("own"));
        // The user's own Surge XT: the same folder name, no marker.
        std::fs::create_dir_all(dir.join("Surge XT")).unwrap();
        std::fs::write(dir.join("Surge XT/Surge XT.clap"), "theirs").unwrap();
        assert!(installed_packages(&dir, Some(&legacy)).is_empty());
        // Ours, in the old folder.
        std::fs::create_dir_all(legacy.join("Surge XT")).unwrap();
        std::fs::write(legacy.join("Surge XT/Surge XT.clap"), "ours").unwrap();
        std::fs::write(
            legacy.join("Surge XT/taktloft-download.txt"),
            "surge-xt\n1.2.0\nabc\n",
        )
        .unwrap();
        let packages = installed_packages(&dir, Some(&legacy));
        let folder = package.folder_in(&legacy);
        assert_eq!(
            packages,
            [(
                "surge-xt".to_string(),
                format!("Surge XT 1.2.0 ({})", folder.display())
            )]
        );
        // The list file: id and description on lines of their own, UTF-16 with a byte-order
        // mark and CR LF.
        let file = root.join("list.txt");
        assert_eq!(
            list(file.to_str().unwrap(), &dir, Some(&legacy)),
            ExitCode::SUCCESS
        );
        let bytes = std::fs::read(&file).unwrap();
        assert_eq!(&bytes[..2], [0xFF, 0xFE]);
        let units: Vec<u16> = bytes[2..]
            .chunks(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(
            String::from_utf16(&units).unwrap(),
            format!("surge-xt\r\n{}\r\n", packages[0].1)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugins_go_where_asked_else_into_the_standard_folder() {
        let explicit = PathBuf::from("/tmp/p");
        assert_eq!(plugin_folder(Some(&explicit)), Some(explicit.clone()));
        assert_eq!(plugin_folder(None), downloads::standard_folder());
        assert_eq!(
            legacy_folder(Some(Path::new("/data/app"))),
            Some(PathBuf::from("/data/app/plugins"))
        );
    }

    #[test]
    fn a_standard_plugin_folder_is_not_scanned_twice() {
        let legacy = PathBuf::from("/data/app/plugins");
        if let Some(standard) = downloads::standard_folder() {
            assert_eq!(
                extra_scan_folders(&standard, Some(&legacy)),
                vec![legacy.clone()]
            );
        }
        let elsewhere = PathBuf::from("/tmp/p");
        assert_eq!(
            extra_scan_folders(&elsewhere, Some(&legacy)),
            [legacy, elsewhere]
        );
    }
}

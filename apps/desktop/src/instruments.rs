// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Free instruments downloaded for the user (#383): Surge XT into Taktloft's own plugin folder
//! (`<app data>/plugins`), never into the system's plugin folders. The UI offers it in the
//! instrument picker, at the first start, for a song that uses it, and in the settings; the
//! Windows installer runs the download with `--fetch-instrument` (`installer-hooks.nsh`).
//!
//! ```text
//! taktloft-desktop --fetch-instrument surge-xt [--plugin-dir DIR]   download and install
//! taktloft-desktop --remove-instrument surge-xt [--plugin-dir DIR]  take it away again
//! taktloft-desktop --decline-instrument surge-xt                    don't offer it at start
//! ```
//!
//! The commands print their progress and exit (status 1 on failure, saying why). After an
//! install or removal from the command line, the cached plugin list (`plugins.tsv`) is deleted,
//! so the app scans again when it starts; in the app, the plugins are scanned again at once.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use downloads::{Answer, Downloads, Progress, Stage};
use tauri::State;

use crate::AppState;

/// What the command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Fetch(String),
    Remove(String),
    Decline(String),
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

/// Taktloft's own plugin folder: `explicit` (`--plugin-dir`), else `plugins` in the app's
/// data folder.
pub fn plugin_folder(explicit: Option<&Path>, data: Option<&Path>) -> Option<PathBuf> {
    explicit
        .map(Path::to_path_buf)
        .or_else(|| data.map(|d| d.join("plugins")))
}

/// The downloads for the app.
pub fn downloads(plugin_dir: PathBuf, config: Option<&Path>) -> Downloads {
    Downloads::new(plugin_dir, config.map(|c| c.join(ANSWERS_FILE)))
}

/// Runs a command-line command; prints what happens.
pub fn run(command: &Command, identifier: &str, explicit: Option<&Path>) -> ExitCode {
    let (data, config) = app_dirs(identifier);
    let Some(dir) = plugin_folder(explicit, data.as_deref()) else {
        eprintln!("error: no folder for application data on this system");
        return ExitCode::FAILURE;
    };
    let id = match command {
        Command::Fetch(id) | Command::Remove(id) | Command::Decline(id) => id,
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
        Command::Decline(_) => match downloads(dir, config.as_deref()).answer(id, Answer::Never) {
            Ok(()) => {
                println!("{} won't be offered at start", package.name);
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        },
        Command::Remove(_) => match downloads::remove(&package, &dir) {
            Ok(()) => {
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
            if downloads::up_to_date(&package, &dir) {
                println!(
                    "{} {} is already installed in {}",
                    package.name,
                    package.version,
                    package.folder_in(&dir).display()
                );
                return ExitCode::SUCCESS;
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
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("error: {} not installed: {error}", package.name);
                    ExitCode::FAILURE
                }
            }
        }
    }
}

/// The offers as JSON (`downloads::Downloads::to_json`), with the plugins' catalog keys.
fn offers(state: &AppState) -> Result<String, String> {
    let downloads = state
        .downloads
        .get()
        .ok_or("Taktloft has no plugin folder on this system")?;
    if downloads.packages().is_empty() {
        // Nothing offered here (macOS): no plugin scan for it.
        return Ok(downloads.to_json(false, |_, _| None));
    }
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    let scanning = session.plugins_scanning();
    Ok(downloads.to_json(scanning, |package, dir| {
        session.instrument_key(&package.folder_in(dir), &package.name)
    }))
}

/// The free instruments on offer, whether they are installed and how a download goes.
#[tauri::command(async)]
pub fn downloads_state(state: State<'_, AppState>) -> Result<String, String> {
    offers(&state)
}

/// Starts downloading `id` in the background; once it is installed, the plugins are scanned
/// again so it can be chosen.
#[tauri::command(async)]
pub fn download_start(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<String, String> {
    use tauri::Manager as _;
    let downloads = state.downloads.get().ok_or("no plugin folder")?;
    downloads.start(&id, move || {
        if let Ok(mut session) = app.state::<AppState>().player.lock() {
            session.rescan_plugins();
        }
    })?;
    offers(&state)
}

#[tauri::command(async)]
pub fn download_cancel(state: State<'_, AppState>, id: String) -> Result<String, String> {
    state.downloads.get().ok_or("no plugin folder")?.cancel(&id);
    offers(&state)
}

/// Takes a downloaded instrument away and scans the plugins again.
#[tauri::command(async)]
pub fn download_remove(state: State<'_, AppState>, id: String) -> Result<String, String> {
    state
        .downloads
        .get()
        .ok_or("no plugin folder")?
        .remove(&id)?;
    if let Ok(mut session) = state.player.lock() {
        session.rescan_plugins();
    }
    offers(&state)
}

/// What the user answered when asked at start: `ask`, `later` or `never`.
#[tauri::command(async)]
pub fn download_answer(
    state: State<'_, AppState>,
    id: String,
    answer: String,
) -> Result<String, String> {
    let answer = Answer::parse(&answer).ok_or_else(|| format!("unknown answer {answer:?}"))?;
    state
        .downloads
        .get()
        .ok_or("no plugin folder")?
        .answer(&id, answer)?;
    offers(&state)
}

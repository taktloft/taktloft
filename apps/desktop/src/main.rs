// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The desktop app (spike S2, ADR 0004): a Tauri window showing the UI from `ui/`, with the
//! engine in this process. The UI asks for the atlas, a view and columns, and sends edit
//! commands; the answers are the engine's binary messages, passed through Tauri's IPC as raw
//! bytes (`tauri::ipc::Response`), never as JSON.
//!
//! ```text
//! taktloft-desktop [FILE] [--demo] [--soundfont FILE] [--kit FILE] [--bench-keys N] [--bench-ipc]
//!                  [--keyboard-test] [--report FILE] [--check-sounds] [--test-inserts PLUGINS]
//!                  [--plugin-dir DIR]
//! taktloft-desktop --fetch-instrument ID | --remove-instrument ID | --decline-instrument ID
//! ```
//!
//! Without a file it shows the start page (the UI's), which offers a new song, the open dialog,
//! the demo song, the songs of the last session (`last_session`, `restore_session`) and the
//! recent files; so it does when the file can't be opened, and the UI says why. `--demo` (and
//! the benchmarks, which need notes to type into) start with the demo song instead. Songs are
//! also opened with the open dialog (`open_dialog`, then `open_path`), from the recent files
//! (`recent.json` in the app's config directory, `workspace::RecentFiles`) or by dropping a
//! file on the window (the window's drag-and-drop events become `drop-files` events for the UI). Playback
//! uses the SoundFont given with `--soundfont`, in `TAKTLOFT_SOUNDFONT`, or
//! `sounds/MuseScore_General.sf3` next to the program or in the installer's resource folder
//! (`player::find_soundfont`); it loads in the background while the song opens.
//! The drum kit (`--kit`, `TAKTLOFT_KIT`, `sounds/Taktloft_Rock_Kit.zip`; `player::find_kit`)
//! loads next to it; drum tracks play it once it is ready. `--check-sounds` loads both without opening a
//! window, prints where they came from and how long loading took, and quits (it fails if
//! either is missing). `--bench-keys N` types N fret numbers through the UI's key handler
//! once the first page is up, prints the latencies and quits;
//! `--bench-ipc` times IPC round trips of different sizes; `--keyboard-test` puts the cursor
//! on the first note and reports every key pressed and what it did; `--report`
//! also appends every measurement to a file (handy on Windows, where the app has no console).
//! `--plugin-dir` names Taktloft's own plugin folder (default: `plugins` in the app's data
//! folder), where free instruments are downloaded; `--fetch-instrument` and the others
//! download, remove or decline one without opening a window (`instruments.rs`, #383).

// No console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use engine::Engine;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::webview::{NewWindowFeatures, NewWindowResponse};
use tauri::{
    AppHandle, DragDropEvent, Emitter as _, Manager as _, State, WebviewUrl, WebviewWindowBuilder,
    WindowEvent, Wry,
};
use tauri_plugin_dialog::DialogExt as _;
use workspace::{LastSession, RecentFiles, SessionDir, Tabs, Workspace};

mod instruments;

/// The file types the open dialog offers besides our own: what `io_gp` imports (Guitar Pro
/// 5–8).
const IMPORT_EXTENSIONS: [&str; 3] = ["gp", "gpx", "gp5"];

struct AppState {
    started: Instant,
    /// The song in front (the active tab); filled by the loading thread, and commands wait
    /// for it.
    engine: Mutex<Option<Result<Workspace, String>>>,
    /// The other songs of the window. Taken before `engine` for anything that changes which
    /// song is in front; never held with the player.
    tabs: Mutex<Option<Tabs>>,
    loaded: Condvar,
    options: Options,
    /// Never taken on the main thread (#336): whoever holds it may wait for the plugin host
    /// thread, and that thread waits for the main thread while it opens or closes a plugin
    /// window, which on Windows belongs to the main window. Commands that take it are
    /// `async` (they run on a worker thread); window events hand the work to a thread.
    player: Mutex<player::Session>,
    /// Why the file given at start couldn't be opened (the start page is shown instead).
    start_error: Mutex<Option<OpenError>>,
    /// The recent files list, in the app's config directory.
    recent: OnceLock<RecentFiles>,
    /// Whether music plays, so an edit has to be cued into it.
    playing: AtomicBool,
    /// The number of the latest edit; only the latest is cued into the music.
    latest_edit: AtomicU64,
    /// The number of the latest song opened; playback is prepared for that one only.
    latest_open: AtomicU64,
    /// The audio counters when the music started, to report the load when it stops.
    play_stats: Mutex<Option<player::StatsSnapshot>>,
    /// Numbers the windows panels were opened in (`popout-0`, `popout-1`, ...).
    popouts: AtomicU32,
    /// The session folder (autosave journal, open song and view), in the app's data folder.
    session: OnceLock<SessionDir>,
    /// The songs of the last session the start page offers, until they are restored.
    last: Mutex<LastSession>,
    /// Where the old per-song settings files are (read once for Guitar Pro songs).
    settings: OnceLock<PathBuf>,
    /// Free instruments downloaded into Taktloft's own plugin folder (#383).
    downloads: OnceLock<downloads::Downloads>,
    /// The audio export running or done last (#157). It holds the player while it renders.
    export: Mutex<Option<player::export::Job>>,
}

/// Why a song couldn't be opened. `kind` is `unreadable` (the file can't be read) or
/// `unsupported` (not a Guitar Pro file Taktloft can import); the UI words the message.
#[derive(Clone, Debug, serde::Serialize)]
struct OpenError {
    kind: &'static str,
    name: String,
    detail: String,
}

#[derive(serde::Serialize)]
struct Opened {
    /// The file name, for the window title when the song has no title.
    name: String,
}

#[derive(Clone, Default)]
struct Options {
    file: Option<PathBuf>,
    /// Start with the demo song instead of the start page.
    demo: bool,
    bench_keys: u32,
    bench_ipc: bool,
    keyboard_test: bool,
    report: Option<PathBuf>,
    soundfont: Option<PathBuf>,
    kit: Option<PathBuf>,
    check_sounds: bool,
    /// Plugins to put on every track of the song opened at start (load tests).
    test_inserts: Vec<String>,
    /// Taktloft's own plugin folder, if not the default.
    plugin_dir: Option<PathBuf>,
    /// Download, remove or decline a free instrument, then quit.
    instrument: Option<instruments::Command>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    bench_keys: u32,
    bench_ipc: bool,
    keyboard_test: bool,
}

/// What was opened at start.
#[derive(serde::Serialize)]
struct StartFile {
    /// The file name (none for the demo song or the start page).
    name: Option<String>,
    /// Why it couldn't be opened; the start page is shown instead.
    error: Option<OpenError>,
    /// Nothing is restored at start any more (the start page offers it): always false, 0 and
    /// empty; kept so the devserver and the app answer alike.
    restored: bool,
    restored_songs: usize,
    missing: Vec<String>,
}

impl AppState {
    /// The engine, once loaded.
    fn engine(&self) -> Result<MutexGuard<'_, Option<Result<Workspace, String>>>, String> {
        let mut guard = self.engine.lock().map_err(|e| e.to_string())?;
        while guard.is_none() {
            guard = self.loaded.wait(guard).map_err(|e| e.to_string())?;
        }
        if let Some(Err(error)) = guard.as_ref() {
            return Err(error.clone());
        }
        Ok(guard)
    }

    fn settings_dir(&self) -> Option<PathBuf> {
        self.settings.get().cloned()
    }

    fn print(&self, line: &str) {
        // Lines come from several threads; one lock and one write per line keep them apart
        // (`writeln!` writes the text and the newline separately).
        static REPORT: Mutex<()> = Mutex::new(());
        let _guard = REPORT.lock();
        println!("{line}");
        if let Some(path) = &self.options.report
            && let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
        {
            let _ = file.write_all(format!("{line}\n").as_bytes());
        }
    }
}

fn with_engine<T>(state: &AppState, f: impl FnOnce(&mut Engine) -> T) -> Result<T, String> {
    let mut guard = state.engine()?;
    match guard.as_mut() {
        Some(Ok(workspace)) => Ok(f(&mut workspace.engine)),
        _ => Err("no engine".into()),
    }
}

/// Runs `f` on the open song with its file side (save, session).
fn with_workspace<T>(state: &AppState, f: impl FnOnce(&mut Workspace) -> T) -> Result<T, String> {
    let mut guard = state.engine()?;
    match guard.as_mut() {
        Some(Ok(workspace)) => Ok(f(workspace)),
        _ => Err("no engine".into()),
    }
}

/// Writes what the player changed (mixer, inserts, sounds) into the song. Called after every
/// command that can change them. The player's lock is let go before the song's.
fn sync_song(state: &AppState) {
    let Some(changed) = state.player.lock().ok().and_then(|mut p| p.take_changed()) else {
        return;
    };
    let _ = with_workspace(state, |ws| ws.take_player_changes(&changed));
}

/// An undo or redo changed the song's mixer (an amp's settings, #382): the player's amps
/// take the song's settings.
fn sync_amps(state: &AppState) {
    let score = with_engine(state, |engine| {
        engine
            .take_mixer_changed()
            .then(|| engine.document().score().clone())
    });
    if let Ok(Some(score)) = score
        && let Ok(mut session) = state.player.lock()
    {
        session.sync_amps(&score);
    }
    sync_song(state);
}

#[tauri::command]
fn config(state: State<'_, AppState>) -> Config {
    Config {
        bench_keys: state.options.bench_keys,
        bench_ipc: state.options.bench_ipc,
        keyboard_test: state.options.keyboard_test,
    }
}

#[tauri::command(async)]
fn atlas() -> Response {
    Response::new(layout::glyphs::atlas_package())
}

#[tauri::command(async)]
fn view(
    state: State<'_, AppState>,
    width: f32,
    page: Option<bool>,
    keep: Option<u32>,
) -> Result<Response, String> {
    let mode = view_mode(page);
    with_engine(&state, |engine| {
        Response::new(match keep {
            // The UI kept view `keep` of this song while it was in the back.
            Some(generation) => engine.resume(generation, width, mode),
            None => engine.view(width, mode),
        })
    })
}

/// The view the UI asks for: the page view with `page`, else the horizontal one.
fn view_mode(page: Option<bool>) -> engine::ViewMode {
    if page == Some(true) {
        engine::ViewMode::Page
    } else {
        engine::ViewMode::Horizontal
    }
}

#[tauri::command(async)]
fn columns(state: State<'_, AppState>, from: usize, to: usize) -> Result<Response, String> {
    with_engine(&state, |engine| Response::new(engine.columns(from..to)))
}

/// Shows only `tracks` (all with `None`) and starts a new view `width` staff spaces wide.
#[tauri::command(async)]
fn tracks(
    state: State<'_, AppState>,
    tracks: Option<Vec<usize>>,
    width: f32,
    page: Option<bool>,
) -> Result<Response, String> {
    let mode = view_mode(page);
    with_engine(&state, |engine| {
        engine.show_tracks(tracks);
        Response::new(engine.view(width, mode))
    })
}

/// What was opened at start; waits until it is open.
#[tauri::command(async)]
fn start_file(state: State<'_, AppState>) -> Result<StartFile, String> {
    drop(state.engine()?);
    let error = state.start_error.lock().map_err(|e| e.to_string())?.clone();
    let name = match (&state.options.file, &error) {
        (Some(path), None) => Some(file_name(path)),
        _ => None,
    };
    Ok(StartFile {
        name,
        error,
        restored: false,
        restored_songs: 0,
        missing: Vec::new(),
    })
}

/// Shows the open dialog; the chosen file, or none when it was cancelled. The UI opens it
/// with `open_path`.
#[tauri::command(async)]
fn open_dialog(app: AppHandle) -> Option<PathBuf> {
    let mut extensions = vec![io_native::EXTENSION];
    extensions.extend(IMPORT_EXTENSIONS);
    let mut dialog = app
        .dialog()
        .file()
        .add_filter("Taktloft, Guitar Pro (.tlft, .gp, .gpx, .gp5)", &extensions)
        .add_filter("Taktloft (.tlft)", &[io_native::EXTENSION])
        .add_filter("Guitar Pro (.gp, .gpx, .gp5)", &IMPORT_EXTENSIONS);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.blocking_pick_file()?.into_path().ok()
}

/// Opens a song in a new tab and brings it to the front (a song that is open already just
/// comes to the front); stops playback and adds it to the recent files. An unchanged new song
/// or demo gives up its tab.
#[tauri::command(async)]
fn open_path(
    app: AppHandle,
    state: State<'_, AppState>,
    path: PathBuf,
) -> Result<Opened, OpenError> {
    let name = file_name(&path);
    let mut tabs = state.tabs.lock().map_err(|e| internal(&name, e))?;
    let tabs = tabs
        .as_mut()
        .ok_or_else(|| internal(&name, "no song yet"))?;
    let open =
        with_workspace(&state, |ws| tabs.find_file(ws, &path)).map_err(|e| internal(&name, e))?;
    if let Some(id) = open {
        if with_workspace(&state, |ws| ws.id() != id).unwrap_or(false) {
            leave_song(&state);
            let _ = with_workspace(&state, |ws| tabs.switch(ws, &id));
            enter_song(&app, &state);
        }
        remember(&state, &path);
        return Ok(Opened { name });
    }
    let (mut opened, key) = read_song(&path, state.session.get())?;
    leave_song(&state);
    // The new song's mixer and plugins are what the song says (or, for a Guitar Pro file,
    // what was saved for the file before the native format).
    {
        let mut session = state.player.lock().map_err(|e| internal(&name, e))?;
        opened.open_in_player(&mut session, state.settings_dir().as_deref(), key);
    }
    let replaced =
        with_workspace(&state, |ws| tabs.add(ws, opened)).map_err(|e| internal(&name, e))?;
    if let Some(old) = replaced {
        old.discard();
    }
    let score = with_engine(&state, |engine| engine.document().score().clone())
        .map_err(|e| internal(&name, e))?;
    let number = state.latest_open.fetch_add(1, Ordering::SeqCst) + 1;
    prepare_playback(app, score, number);
    remember(&state, &path);
    Ok(Opened { name })
}

/// Before another song comes to the front: playback stops, and what the player holds of the
/// song in front (mixer, plugins and their state, sounds) goes into it.
fn leave_song(state: &AppState) {
    state.playing.store(false, Ordering::Relaxed);
    if let Ok(mut player) = state.player.lock() {
        player.pause();
        player.save_settings();
    }
    sync_song(state);
}

/// The song now in front goes into the player, and its playback is prepared. The song is
/// let go before the player is taken.
fn enter_song(app: &AppHandle, state: &AppState) {
    let Ok((score, saved)) = with_workspace(state, |ws| ws.for_player()) else {
        return;
    };
    if let Ok(mut player) = state.player.lock() {
        player.open_song(&score, saved);
    }
    let number = state.latest_open.fetch_add(1, Ordering::SeqCst) + 1;
    prepare_playback(app.clone(), score, number);
}

/// The songs of the window, in tab order: `{"active": id, "songs": [{"id","name","file",
/// "imported","dirty"}, ...]}`.
#[tauri::command]
fn songs(state: State<'_, AppState>) -> Result<String, String> {
    let tabs = state.tabs.lock().map_err(|e| e.to_string())?;
    let tabs = tabs.as_ref().ok_or("no song yet")?;
    with_workspace(&state, |ws| tabs.json(ws))
}

/// A new, empty song in a new tab (`track`: the name of its guitar track, in the user's
/// language; `stylesheet`: the user's default stylesheet as JSON, if they saved one).
/// Answers with the tabs.
#[tauri::command(async)]
fn new_song(
    app: AppHandle,
    state: State<'_, AppState>,
    track: String,
    stylesheet: Option<String>,
) -> Result<String, String> {
    let mut tabs = state.tabs.lock().map_err(|e| e.to_string())?;
    let tabs = tabs.as_mut().ok_or("no song yet")?;
    leave_song(&state);
    let song = Workspace::blank_with_stylesheet(&track, stylesheet.as_deref(), state.session.get());
    if let Some(old) = with_workspace(&state, |ws| tabs.add(ws, song))? {
        old.discard();
    }
    enter_song(&app, &state);
    with_workspace(&state, |ws| tabs.json(ws))
}

/// The demo song in a new tab. Answers with the tabs.
#[tauri::command(async)]
fn demo_song(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let mut tabs = state.tabs.lock().map_err(|e| e.to_string())?;
    let tabs = tabs.as_mut().ok_or("no song yet")?;
    leave_song(&state);
    let song = Workspace::demo(state.session.get());
    if let Some(old) = with_workspace(&state, |ws| tabs.add(ws, song))? {
        old.discard();
    }
    enter_song(&app, &state);
    with_workspace(&state, |ws| tabs.json(ws))
}

/// The songs of the last session that the start page can restore:
/// `{"songs": [{"name","kind","unsaved"}]}`.
#[tauri::command]
fn last_session(state: State<'_, AppState>) -> Result<String, String> {
    let last = state.last.lock().map_err(|e| e.to_string())?;
    let songs = match state.session.get() {
        Some(dir) => last.json(dir),
        None => serde_json::Value::Array(Vec::new()),
    };
    Ok(serde_json::json!({ "songs": songs }).to_string())
}

/// Restores the songs of the last session in tabs (unsaved changes from their journals).
/// Answers with the tabs and `"missing"`: the songs that couldn't come back.
#[tauri::command(async)]
fn restore_session(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let mut tabs = state.tabs.lock().map_err(|e| e.to_string())?;
    let tabs = tabs.as_mut().ok_or("no song yet")?;
    let dir = state.session.get().ok_or("no session")?;
    let (restored, missing) = state.last.lock().map_err(|e| e.to_string())?.restore(dir);
    if !restored.is_empty() {
        leave_song(&state);
        if let Some(old) = with_workspace(&state, |ws| tabs.add_restored(ws, restored))? {
            old.discard();
        }
        enter_song(&app, &state);
    }
    let json = with_workspace(&state, |ws| tabs.json(ws))?;
    let mut json: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    json["missing"] = missing.into();
    Ok(json.to_string())
}

/// Brings the tab `id` to the front. Answers with the tabs.
#[tauri::command(async)]
fn switch_song(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<String, String> {
    let mut tabs = state.tabs.lock().map_err(|e| e.to_string())?;
    let tabs = tabs.as_mut().ok_or("no song yet")?;
    match with_workspace(&state, |ws| (ws.id() == id, tabs.song(ws, &id).is_some()))? {
        (_, false) => return Err("no such song".into()),
        (true, true) => {}
        (false, true) => {
            leave_song(&state);
            with_workspace(&state, |ws| tabs.switch(ws, &id))?;
            enter_song(&app, &state);
        }
    }
    with_workspace(&state, |ws| tabs.json(ws))
}

/// Closes the tab `id`; refuses with `unsaved` if the song has unsaved changes, unless
/// `discard` (the UI asks first). After the last tab the window shows the start page.
/// (`track` is no longer used; the UI still sends it.) Answers with the tabs.
#[tauri::command(async)]
fn close_song(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    discard: bool,
    track: String,
) -> Result<String, String> {
    let mut tabs = state.tabs.lock().map_err(|e| e.to_string())?;
    let tabs = tabs.as_mut().ok_or("no song yet")?;
    let in_front = with_workspace(&state, |ws| ws.id() == id)?;
    if in_front {
        // The player's changes count as changes of the song.
        if let Ok(mut player) = state.player.lock() {
            player.save_settings();
        }
        sync_song(&state);
    }
    let dirty = with_workspace(&state, |ws| tabs.song(ws, &id).map(|s| s.engine.is_dirty()))?
        .ok_or("no such song")?;
    if dirty && !discard {
        return Err("unsaved".into());
    }
    if in_front {
        leave_song(&state);
    }
    let _ = track;
    let closed = with_workspace(&state, |ws| tabs.close(ws, &id, placeholder))?;
    if let Some(closed) = closed {
        closed.song.discard();
        if closed.switched {
            enter_song(&app, &state);
        }
    }
    with_workspace(&state, |ws| tabs.json(ws))
}

/// Moves the tab `id` to position `to`. Answers with the tabs.
#[tauri::command]
fn move_song(state: State<'_, AppState>, id: String, to: usize) -> Result<String, String> {
    let mut tabs = state.tabs.lock().map_err(|e| e.to_string())?;
    let tabs = tabs.as_mut().ok_or("no song yet")?;
    if !with_workspace(&state, |ws| tabs.move_to(ws, &id, to))? {
        return Err("no such song".into());
    }
    with_workspace(&state, |ws| tabs.json(ws))
}

/// Closes every song as the app quits: the journals go (a new song's stays), the session
/// keeps the tabs.
fn close_all(state: &AppState) {
    let tabs = state.tabs.lock().ok().and_then(|mut t| t.take());
    if let Ok(mut guard) = state.engine.lock()
        && let Some(Ok(workspace)) = guard.take()
    {
        workspace.close();
    }
    if let Some(tabs) = tabs {
        tabs.close_all();
    }
}

/// Whether any song of the window has unsaved changes. Doesn't wait for a song that is busy.
fn any_dirty(state: &AppState) -> bool {
    let Ok(tabs) = state.tabs.try_lock() else {
        return false;
    };
    let Ok(guard) = state.engine.try_lock() else {
        return false;
    };
    let Some(Ok(active)) = guard.as_ref() else {
        return false;
    };
    let Some(tabs) = tabs.as_ref() else {
        return active.engine.is_dirty();
    };
    let json: serde_json::Value = serde_json::from_str(&tabs.json(active)).unwrap_or_default();
    json["songs"]
        .as_array()
        .is_some_and(|songs| songs.iter().any(|s| s["dirty"] == true))
}

/// Saves the song: to its file, else (or with `as_new`) after asking for a name in the save
/// dialog. The answer says what happened: `{"status": "saved" | "cancelled", "name", "path"}`.
/// A Guitar Pro song is saved as a `.tlft` file; the original is never written to.
#[tauri::command(async)]
fn save(app: AppHandle, state: State<'_, AppState>, as_new: bool) -> Result<SaveResult, String> {
    // The plugins' state is part of the file.
    if let Ok(mut player) = state.player.lock() {
        player.save_settings();
    }
    sync_song(&state);
    let (file, title, imported) = with_workspace(&state, |ws| {
        (
            ws.file().map(Path::to_path_buf),
            ws.engine.document().score().meta.title.clone(),
            ws.name(),
        )
    })?;
    let target = match (&file, as_new) {
        (Some(path), false) => Some(path.clone()),
        _ => {
            let stem = if title.trim().is_empty() {
                Path::new(&imported)
                    .file_stem()
                    .map_or("song".into(), |s| s.to_string_lossy().into_owned())
            } else {
                title
            };
            let mut dialog = app
                .dialog()
                .file()
                .add_filter("Taktloft (.tlft)", &[io_native::EXTENSION])
                .set_file_name(format!("{stem}.{}", io_native::EXTENSION));
            if let Some(dir) = file.as_deref().and_then(Path::parent) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(window) = app.get_webview_window("main") {
                dialog = dialog.set_parent(&window);
            }
            match dialog.blocking_save_file().and_then(|p| p.into_path().ok()) {
                Some(path) => Some(path),
                None => {
                    return Ok(SaveResult {
                        status: "cancelled",
                        name: String::new(),
                        path: String::new(),
                    });
                }
            }
        }
    };
    // The autosave thread writes the file; this thread waits for it without holding the song.
    let handle = with_workspace(&state, |ws| ws.begin_save(target.as_deref()))?
        .map_err(|e| e.to_string())?;
    let (info, revision) = handle.wait().map_err(|e| e.to_string())?;
    with_workspace(&state, |ws| ws.finish_save(&info, revision))?;
    remember(&state, &info.path);
    Ok(SaveResult {
        status: "saved",
        name: file_name(&info.path),
        path: info.path.display().to_string(),
    })
}

#[derive(serde::Serialize)]
struct SaveResult {
    status: &'static str,
    name: String,
    path: String,
}

/// The open song as JSON: `{"id","name","file","imported","dirty"}`.
#[tauri::command]
fn song_info(state: State<'_, AppState>) -> Result<String, String> {
    with_workspace(&state, |ws| ws.info_json())
}

/// What the UI remembers of the song's view (opaque JSON), for the next start.
#[tauri::command]
fn set_view_state(state: State<'_, AppState>, view: String) -> Result<(), String> {
    let view = serde_json::from_str(&view).map_err(|e| e.to_string())?;
    with_workspace(&state, |ws| ws.set_view(view))
}

/// The view the last session kept, as JSON (`null` if none).
#[tauri::command]
fn view_state(state: State<'_, AppState>) -> Result<String, String> {
    with_workspace(&state, |ws| {
        ws.view_state()
            .map_or("null".to_string(), |v| v.to_string())
    })
}

/// Quits the app after the UI asked the user about unsaved changes: the songs are closed
/// (their journals deleted, the session keeps them) and the app exits.
#[tauri::command(async)]
fn quit(app: AppHandle, state: State<'_, AppState>) {
    sync_song(&state);
    if let Ok(mut player) = state.player.lock() {
        player.pause();
    }
    close_all(&state);
    app.exit(0);
}

/// The recent files, the last opened first: `[{"path","name","folder","opened","exists"}]`.
#[tauri::command(async)]
fn recent_files(state: State<'_, AppState>) -> String {
    state
        .recent
        .get()
        .map_or_else(|| "[]".to_string(), RecentFiles::json)
}

/// Takes `path` out of the recent files. Answers with the list.
#[tauri::command(async)]
fn forget_recent(state: State<'_, AppState>, path: PathBuf) -> String {
    if let Some(recent) = state.recent.get() {
        let _ = recent.forget(&path);
    }
    recent_files(state)
}

/// Runs on the main thread (no `async`): an edit is short, and this saves a hop to a worker
/// thread and back.
#[tauri::command]
fn edit(
    app: AppHandle,
    state: State<'_, AppState>,
    request: Request<'_>,
) -> Result<Response, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("an edit command is raw bytes".into());
    };
    let response = with_engine(&state, |engine| engine.edit(bytes))?
        .map(Response::new)
        .map_err(|e| e.to_string())?;
    sync_amps(&state);
    if state.playing.load(Ordering::Relaxed) {
        cue_edit(app, state.latest_edit.fetch_add(1, Ordering::SeqCst) + 1);
    }
    Ok(response)
}

// ---- Editing (M2) ------------------------------------------------------------------------

/// Copies a selection (raw bytes, `engine::edit`) into the engine's clipboard. Answers with
/// JSON: `{"text": ASCII tab, "bars": n, "staves": n, "kinds": [..], "pieces": [..]}`.
#[tauri::command]
fn copy(state: State<'_, AppState>, request: Request<'_>) -> Result<String, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("a selection is raw bytes".into());
    };
    with_engine(&state, |engine| engine.copy(bytes))?.map_err(|e| e.to_string())
}

/// The system clipboard's text, for paste; none when it holds no text or can't be read. The
/// UI can't read it itself: WebKitGTK refuses `navigator.clipboard.readText()`.
#[tauri::command(async)]
fn read_clipboard() -> Option<String> {
    arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .ok()
}

/// What the editor needs to know about the engine, as JSON.
#[tauri::command]
fn editor_info() -> String {
    engine::editor_info()
}

/// A refusal of the editor panels' API as the error of a command: JSON `{"problem": code,
/// "detail": text}`; anything else its text.
fn api_error(error: engine::Error) -> String {
    match error {
        engine::Error::Rejected(problem, detail) => serde_json::json!({
            "problem": problem as u32,
            "detail": detail,
        })
        .to_string(),
        other => other.to_string(),
    }
}

/// The song's lyrics per track, bar and line, for the search (JSON; see `Engine::lyrics_text`).
#[tauri::command]
fn lyrics_text(state: State<'_, AppState>) -> Result<String, String> {
    with_engine(&state, |engine| engine.lyrics_text())
}

/// What the inspector shows for the cursor or the selection (JSON; see `engine::api`).
#[tauri::command]
fn inspect(state: State<'_, AppState>, request: String) -> Result<String, String> {
    with_engine(&state, |engine| engine.inspect(&request))?.map_err(api_error)
}

/// Applies the inspector's changes; the answer is the update, like an edit's. Runs on the main
/// thread like `edit`.
#[tauri::command]
fn inspect_set(
    app: AppHandle,
    state: State<'_, AppState>,
    request: String,
) -> Result<Response, String> {
    let message = with_engine(&state, |engine| engine.inspect_set(&request))?.map_err(api_error)?;
    after_write(&app, &state);
    Ok(Response::new(message))
}

/// The hits of a drum track on a grid (JSON).
#[tauri::command]
fn drum_grid(state: State<'_, AppState>, request: String) -> Result<String, String> {
    with_engine(&state, |engine| engine.drum_grid(&request))?.map_err(api_error)
}

/// Sets or clears one hit of the drum grid; the answer is the update.
#[tauri::command]
fn drum_grid_set(
    app: AppHandle,
    state: State<'_, AppState>,
    request: String,
) -> Result<Response, String> {
    let message =
        with_engine(&state, |engine| engine.drum_grid_set(&request))?.map_err(api_error)?;
    after_write(&app, &state);
    Ok(Response::new(message))
}

/// Sets or clears several hits of the drum grid as one undo step; the answer is the update.
#[tauri::command]
fn drum_grid_write(
    app: AppHandle,
    state: State<'_, AppState>,
    request: String,
) -> Result<Response, String> {
    let message =
        with_engine(&state, |engine| engine.drum_grid_write(&request))?.map_err(api_error)?;
    after_write(&app, &state);
    Ok(Response::new(message))
}

/// The automation lanes (JSON).
#[tauri::command]
fn automation(state: State<'_, AppState>) -> Result<String, String> {
    with_engine(&state, |engine| engine.automation())
}

/// Adds, changes or removes an automation lane; the answer is the update, and music that
/// plays is cued again so the change is heard.
#[tauri::command]
fn automation_set(
    app: AppHandle,
    state: State<'_, AppState>,
    request: String,
) -> Result<Response, String> {
    let message =
        with_engine(&state, |engine| engine.automation_set(&request))?.map_err(api_error)?;
    after_write(&app, &state);
    Ok(Response::new(message))
}

/// The sections of the song (JSON).
/// The track overview: which bars each track plays in, and the sections (JSON).
#[tauri::command]
fn overview(state: State<'_, AppState>) -> Result<String, String> {
    with_engine(&state, |engine| engine.overview())
}

#[tauri::command]
fn sections(state: State<'_, AppState>) -> Result<String, String> {
    with_engine(&state, |engine| engine.sections())
}

/// After a write: music that plays is cued again, so the change is heard.
fn after_write(app: &AppHandle, state: &State<'_, AppState>) {
    if state.playing.load(Ordering::Relaxed) {
        cue_edit(
            app.clone(),
            state.latest_edit.fetch_add(1, Ordering::SeqCst) + 1,
        );
    }
}

/// Cues the song as it is now into the music that plays, on another thread: the edit's answer
/// doesn't wait for the compile, and when edits come faster than it runs, only the latest is
/// compiled (`number` is this edit's).
fn cue_edit(app: AppHandle, number: u64) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let Ok(mut session) = state.player.lock() else {
            return;
        };
        if state.latest_edit.load(Ordering::SeqCst) != number {
            return;
        }
        let Ok(score) = with_engine(&state, |engine| engine.document().score().clone()) else {
            return;
        };
        let started = Instant::now();
        match session.recue(&score) {
            Ok(true) => state.print(&format!(
                "edit cued into the music in {:.1} ms",
                started.elapsed().as_secs_f64() * 1000.0
            )),
            Ok(false) => {}
            Err(error) => state.print(&format!("cueing the edit: {error}")),
        }
    });
}

/// Gets playback of the song just opened (`number`, see `AppState::latest_open`) ready in the
/// background: the instruments, the mixer and the device's stream (paused), so the first
/// play only compiles and cues the music (plan §16, "play → first sound"). Waits for the
/// SoundFont without holding the player; gives up when another song has been opened since.
fn prepare_playback(app: AppHandle, score: model::Score, number: u64) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        loop {
            let Ok(mut session) = state.player.lock() else {
                return;
            };
            if state.latest_open.load(Ordering::SeqCst) != number {
                return;
            }
            if session.font_loading() {
                drop(session);
                std::thread::sleep(std::time::Duration::from_millis(10));
                continue;
            }
            if number == 1 && !state.options.test_inserts.is_empty() {
                let started = Instant::now();
                match session.add_test_inserts(&score, &state.options.test_inserts) {
                    Ok(0) => state.print("test inserts: none added, the song already has inserts"),
                    Ok(added) => state.print(&format!(
                        "test inserts: {added} added ({} on each of {} tracks) in {:.0} ms",
                        state.options.test_inserts.join(" → "),
                        score.tracks.len(),
                        started.elapsed().as_secs_f64() * 1000.0
                    )),
                    Err(error) => state.print(&format!("test inserts: {error}")),
                }
            }
            let started = Instant::now();
            match session.prepare(&score) {
                Ok(()) => state.print(&format!(
                    "playback prepared in {:.1} ms, process start + {:.0} ms: {}",
                    started.elapsed().as_secs_f64() * 1000.0,
                    state.started.elapsed().as_secs_f64() * 1000.0,
                    session.instruments_summary()
                )),
                Err(error) => state.print(&format!("preparing playback: {error}")),
            }
            return;
        }
    });
}

/// Starts playback at master bar `bar` (0-based): at beat `beat` of it (its text ID) if
/// given, else `offset` whole notes into it. `loop_from..=loop_to` loops those bars.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
fn play(
    app: AppHandle,
    state: State<'_, AppState>,
    bar: usize,
    beat: Option<String>,
    offset: Option<f64>,
    speed: f64,
    metronome: bool,
    count_in: bool,
    loop_from: Option<usize>,
    loop_to: Option<usize>,
) -> Result<(), String> {
    let pressed = Instant::now();
    // A copy, so the document stays free for edits while the SoundFont may still be loading.
    let (score, onset) = with_engine(&state, |engine| {
        let onset = beat
            .as_deref()
            .and_then(model::Id::parse)
            .and_then(|beat| engine.beat_onset(bar, beat));
        (engine.document().score().clone(), onset)
    })?;
    let from = player::PlayFrom {
        bar,
        offset: onset.or(offset).unwrap_or(0.0),
        occurrence: None,
    };
    let copied = pressed.elapsed();
    let settings = player::Settings {
        speed,
        metronome,
        count_in,
        looping: match (loop_from, loop_to) {
            (Some(a), Some(b)) if b >= a => Some(a..b + 1),
            _ => None,
        },
        soundfont_tracks: Vec::new(),
        no_amp_tracks: Vec::new(),
        sounds: Vec::new(),
        mix: None,
    };
    let locking = Instant::now();
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    let locked = locking.elapsed();
    let font_loading = session.font_loading();
    session.play(&score, from, &settings)?;
    let times = PlayTimes {
        pressed,
        copied,
        locked,
        player: session.play_times(),
        returned: Instant::now(),
        font_loading,
    };
    let stats = session.audio_stats().map(|s| s.snapshot);
    drop(session);
    if let Ok(mut play_stats) = state.play_stats.lock() {
        *play_stats = stats;
    }
    state.playing.store(true, Ordering::Relaxed);
    report_first_sound(app, times);
    Ok(())
}

/// Where the time of a play went, for [`report_first_sound`].
struct PlayTimes {
    /// When the play command arrived.
    pressed: Instant,
    /// Copying the score.
    copied: std::time::Duration,
    /// Waiting for the player, which an opening song may hold (it restores plugins).
    locked: std::time::Duration,
    /// The player's parts (SoundFont wait, compile, device, instruments, stream, sequences).
    player: player::PlayTimes,
    /// When the player had cued the music.
    returned: Instant,
    /// Whether the SoundFont was still loading when the command arrived.
    font_loading: bool,
}

/// Prints when the SoundFont has finished loading and how long it took, to tell from the
/// report whether a play could have come while it loaded. Doesn't wait for the player while
/// something else holds it.
fn report_font_loaded(app: AppHandle) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(10));
            let mut session = match state.player.try_lock() {
                Ok(session) => session,
                Err(std::sync::TryLockError::WouldBlock) => continue,
                Err(std::sync::TryLockError::Poisoned(_)) => return,
            };
            if let Some((took, done)) = session.font_loaded() {
                drop(session);
                state.print(&format!(
                    "SoundFont loaded in {:.0} ms, process start + {:.0} ms",
                    took.as_secs_f64() * 1000.0,
                    done.duration_since(state.started).as_secs_f64() * 1000.0
                ));
                return;
            }
            if !session.font_loading() {
                return;
            }
        }
    });
}

/// How long the first sound may take to be reported before it is given up on.
const FIRST_SOUND_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Prints how long it took from the play command until its first block is heard (plan §16,
/// "play → first sound"), once the audio thread has played it, and where the time went.
fn report_first_sound(app: AppHandle, times: PlayTimes) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
        let since_start = |at: Instant| ms(at.duration_since(state.started));
        while times.pressed.elapsed() < FIRST_SOUND_TIMEOUT {
            std::thread::sleep(std::time::Duration::from_millis(1));
            let Ok(mut session) = state.player.lock() else {
                return;
            };
            let Some((heard, latency)) = session.first_sound() else {
                continue;
            };
            let font = session.font_loaded();
            drop(session);
            // `Engine::play` cleared the last play's value, so this is this play's. The
            // callback may have started a moment before the command came (saturates to 0).
            let latency = if latency > 0.0 {
                format!("{:.1} ms", latency * 1000.0)
            } else {
                "not reported".into()
            };
            let p = &times.player;
            let font = match font {
                Some((took, done)) => format!(
                    "loaded in {:.0} ms, at process start + {:.0} ms",
                    ms(took),
                    since_start(done)
                ),
                None => "not loaded".into(),
            };
            state.print(&format!(
                "play → first sound {:.1} ms, at process start + {:.0} ms: score copy {:.1}, waiting for the player {:.1}, SoundFont {:.1}, drum kit {:.1}, compile {:.1}, device {:.1}, instruments {:.1}, stream {:.1}, sequences {:.1}, first block {:.1} ms (output latency {latency}); SoundFont {} at the press, {font}",
                ms(heard.duration_since(times.pressed)),
                since_start(times.pressed),
                ms(times.copied),
                ms(times.locked),
                ms(p.font_wait),
                ms(p.kit_wait),
                ms(p.compile),
                ms(p.device),
                ms(p.instruments),
                ms(p.stream),
                ms(p.sequences),
                ms(heard.duration_since(times.returned)),
                if times.font_loading {
                    "still loading"
                } else {
                    "loaded"
                },
            ));
            return;
        }
    });
}

/// The mixer of the open song as JSON (`player::MixState::to_json`): decibels, pan, mute,
/// solo per track and the master.
#[tauri::command(async)]
fn mixer(state: State<'_, AppState>) -> Result<String, String> {
    let score = with_engine(&state, |engine| engine.document().score().clone())?;
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    Ok(session.mixer(&score).to_json())
}

/// Changes the mixer, heard at once while playing: `track` and any of `volume` (dB), `pan`,
/// `mute`, `solo`; `master` and `metronome` (dB) need no track. Returns the mixer as `mixer` does.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
fn set_mixer(
    state: State<'_, AppState>,
    track: Option<usize>,
    volume: Option<f32>,
    pan: Option<f32>,
    mute: Option<bool>,
    solo: Option<bool>,
    master: Option<f32>,
    metronome: Option<f32>,
) -> Result<String, String> {
    let score = with_engine(&state, |engine| engine.document().score().clone())?;
    let update = player::MixUpdate {
        volume_db: volume,
        pan,
        mute,
        solo,
        master_db: master,
        metronome_db: metronome,
    };
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    session.set_mixer(&score, track, &update);
    let json = session.mixer(&score).to_json();
    drop(session);
    sync_song(&state);
    Ok(json)
}

/// The installed plugins that can be inserts as JSON (`player::Catalog::to_json`); the first
/// call starts scanning in the background if there is no cache.
#[tauri::command(async)]
fn plugins(state: State<'_, AppState>) -> Result<String, String> {
    Ok(state
        .player
        .lock()
        .map_err(|e| e.to_string())?
        .plugins_json())
}

/// Scans for plugins again, in the background.
#[tauri::command(async)]
fn rescan_plugins(state: State<'_, AppState>) -> Result<(), String> {
    state
        .player
        .lock()
        .map_err(|e| e.to_string())?
        .rescan_plugins();
    Ok(())
}

/// The plugin inserts of the open song as JSON (`player::Session::inserts_json`).
#[tauri::command(async)]
fn inserts(state: State<'_, AppState>) -> Result<String, String> {
    let score = with_engine(&state, |engine| engine.document().score().clone())?;
    Ok(state
        .player
        .lock()
        .map_err(|e| e.to_string())?
        .inserts_json(&score))
}

/// Puts the plugin with catalog key `plugin` on `track` (none: the master) at `index`
/// (default: the end), heard at once while playing. Loading takes as long as the plugin
/// needs. Returns the inserts as `inserts` does.
#[tauri::command(async)]
fn insert_add(
    state: State<'_, AppState>,
    track: Option<usize>,
    index: Option<usize>,
    plugin: String,
) -> Result<String, String> {
    let score = with_engine(&state, |engine| engine.document().score().clone())?;
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    session.add_insert(&score, track, index, &plugin)?;
    let json = session.inserts_json(&score);
    drop(session);
    sync_song(&state);
    Ok(json)
}

/// Changes one insert (`action`: `remove`, `move` to `to`, `bypass` to `on`, `editor`
/// opening or closing its window with `on`, `amp` setting the built-in amp's `preset` and
/// knobs, see `amp_change`). Returns the inserts as `inserts` does.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
fn insert_change(
    state: State<'_, AppState>,
    id: u64,
    action: String,
    to: Option<usize>,
    on: Option<bool>,
    preset: Option<String>,
    knobs: Option<std::collections::HashMap<String, f32>>,
    commit: Option<bool>,
) -> Result<String, String> {
    if action == "amp" {
        let knobs = knobs.unwrap_or_default();
        return amp_change(
            &state,
            id,
            preset.as_deref(),
            |name| knobs.get(name).copied(),
            commit.unwrap_or(true),
        );
    }
    let score = with_engine(&state, |engine| engine.document().score().clone())?;
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    let found = || "no such insert".to_string();
    match action.as_str() {
        "remove" => session.remove_insert(id).then_some(()).ok_or_else(found)?,
        "move" => session
            .move_insert(id, to.unwrap_or(0))
            .then_some(())
            .ok_or_else(found)?,
        "bypass" => session
            .set_insert_bypass(id, on.unwrap_or(true))
            .then_some(())
            .ok_or_else(found)?,
        "editor" => session.set_insert_editor(id, on.unwrap_or(true))?,
        _ => return Err("unknown action".into()),
    }
    let json = session.inserts_json(&score);
    drop(session);
    sync_song(&state);
    Ok(json)
}

/// Sets the built-in amp `id` (#382): another `preset` (with its own knobs unless knobs come
/// too) and knobs by name (`gain`, `volume`, `bass`, `middle`, `treble`). Heard at once. With
/// `commit` it is one undo step of the song; without, a preview while a knob is dragged.
fn amp_change(
    state: &AppState,
    id: u64,
    preset: Option<&str>,
    knob: impl Fn(&str) -> Option<f32>,
    commit: bool,
) -> Result<String, String> {
    let score = with_engine(state, |engine| engine.document().score().clone())?;
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    let settings = session
        .amp(id)
        .ok_or("no such amp")?
        .changed(preset, knob)?;
    if commit {
        // The song holds the amp as it was (before any preview), so the step has something
        // to take back.
        session.end_amp_preview(id);
        session.save_settings();
        drop(session);
        sync_song(state);
        session = state.player.lock().map_err(|e| e.to_string())?;
    }
    let (track, ordinal) = session.set_amp(id, settings, commit)?;
    let json = session.inserts_json(&score);
    drop(session);
    if commit {
        let channel = if track == player::MASTER {
            Some(None)
        } else {
            score.tracks.get(track).map(|t| Some(t.id))
        };
        if let Some(channel) = channel {
            with_engine(state, |engine| {
                engine.set_amp(channel, ordinal, settings.to_spec())
            })?
            .map_err(|e| e.to_string())?;
        }
        sync_song(state);
    }
    Ok(json)
}

// Sounds and instruments (M2)

/// What each track of the open song plays on, and the instruments and the kit that are there
/// to choose from, as JSON (`player::Session::sounds_json`).
#[tauri::command(async)]
fn sounds(state: State<'_, AppState>) -> Result<String, String> {
    let score = with_engine(&state, |engine| engine.document().score().clone())?;
    Ok(state
        .player
        .lock()
        .map_err(|e| e.to_string())?
        .sounds_json(&score))
}

/// Makes `track` play `kind` (`auto`, `soundfont`, `guitar` (the DI guitar; the old
/// `guitar-clean` is read as it), `kit` or
/// `plugin` with the catalog key `plugin`). Loading a plugin takes as long as the plugin
/// needs; if the music plays it goes on from the current bar. Returns the sounds as `sounds`
/// does.
#[tauri::command(async)]
fn set_sound(
    state: State<'_, AppState>,
    track: usize,
    kind: String,
    plugin: Option<String>,
) -> Result<String, String> {
    let choice = player::SoundChoice::parse(&kind, plugin.as_deref())
        .ok_or_else(|| format!("unknown sound {kind:?}"))?;
    let score = with_engine(&state, |engine| engine.document().score().clone())?;
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    session.set_track_sound(&score, track, choice)?;
    let json = session.sounds_json(&score);
    drop(session);
    sync_song(&state);
    Ok(json)
}

/// Loads the song's instrument plugins that weren't installed when it opened (after a
/// download, #383). Returns the sounds.
#[tauri::command(async)]
fn restore_sounds(state: State<'_, AppState>) -> Result<String, String> {
    let score = with_engine(&state, |engine| engine.document().score().clone())?;
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    session.restore_missing_sounds(&score);
    let json = session.sounds_json(&score);
    drop(session);
    sync_song(&state);
    Ok(json)
}

/// Opens or closes the window of the instrument plugin of `track`. Returns the sounds.
#[tauri::command(async)]
fn sound_editor(state: State<'_, AppState>, track: usize, open: bool) -> Result<String, String> {
    let score = with_engine(&state, |engine| engine.document().score().clone())?;
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    session.set_sound_editor(track, open)?;
    let json = session.sounds_json(&score);
    drop(session);
    sync_song(&state);
    Ok(json)
}

/// The beat of voice `voice` of staff `staff` (text ID) that plays `offset` whole notes into
/// master bar `bar`, as its text ID (`Engine::beat_at`).
#[tauri::command]
fn beat_at(
    state: State<'_, AppState>,
    bar: usize,
    offset: f64,
    staff: String,
    voice: u8,
) -> Result<Option<String>, String> {
    let Some(staff) = model::Id::parse(&staff) else {
        return Ok(None);
    };
    with_engine(&state, |engine| {
        engine
            .beat_at(bar, offset, staff, voice)
            .map(|id| id.to_string())
    })
}

#[tauri::command(async)]
fn pause(state: State<'_, AppState>) -> Result<(), String> {
    state.playing.store(false, Ordering::Relaxed);
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    report_audio(&state, &session);
    session.pause();
    drop(session);
    // Pausing asks the plugins for their state again.
    sync_song(&state);
    Ok(())
}

/// Prints how the audio callback did since the music started (load, overruns, late
/// callbacks, driver errors), once per play: when it is paused or has ended.
fn report_audio(state: &AppState, session: &player::Session) {
    let Some(start) = state.play_stats.lock().ok().and_then(|mut s| s.take()) else {
        return;
    };
    let Some(now) = session.audio_stats() else {
        return;
    };
    let delta = now.snapshot.since(&start);
    let h = delta.load_histogram;
    let errors = if now.errors.is_empty() {
        "none".to_string()
    } else {
        now.errors.join(", ")
    };
    state.print(&format!(
        concat!(
            "audio while playing: {:.1} s, buffers {}–{} frames at {} Hz; ",
            "load {:.1} % average; callbacks by load <10% {}, <25% {}, <50% {}, <75% {}, ",
            "<100% {}, overrun {}; late callbacks {}; driver xruns {}, errors {} ",
            "(kinds since the device opened: {})"
        ),
        delta.frames as f64 / now.sample_rate,
        delta.min_frames,
        delta.max_frames,
        now.sample_rate,
        delta.average_load_percent(now.sample_rate),
        h[0],
        h[1],
        h[2],
        h[3],
        h[4],
        h[5],
        delta.late_callbacks,
        delta.xruns,
        delta.errors,
        errors,
    ));
}

/// Decides what `window.open` in the UI does: a panel in its own window (the UI's
/// `popout.html`, which dockview fills with the panel) is allowed; anything else is not, so a
/// link can't open a window inside the app.
fn popout_window(
    app: &AppHandle,
    url: tauri::Url,
    features: NewWindowFeatures,
) -> NewWindowResponse<Wry> {
    let state = app.state::<AppState>();
    let same_origin = app
        .get_webview_window("main")
        .and_then(|main| main.url().ok())
        .is_some_and(|main| {
            main.scheme() == url.scheme()
                && main.host_str() == url.host_str()
                && main.port() == url.port()
        });
    if !same_origin || !url.path().ends_with("/popout.html") {
        state.print(&format!("popout: refused {url}"));
        return NewWindowResponse::Deny;
    }
    let number = state.popouts.fetch_add(1, Ordering::Relaxed);
    // The page that asked fills the window (it loads the URL into it); the document title it
    // sets (the panel's name) becomes the window's title.
    let built = WebviewWindowBuilder::new(
        app,
        format!("popout-{number}"),
        WebviewUrl::External("about:blank".parse().expect("a valid URL")),
    )
    .window_features(features)
    .title("Taktloft")
    .on_document_title_changed(|window, title| {
        let _ = window.set_title(&title);
    });
    // Panels are dragged in and out of this window too (#105); see `page_drag_and_drop`.
    let built = page_drag_and_drop(built).build();
    match built {
        Ok(window) => {
            app_not_browser(&window);
            NewWindowResponse::Create { window }
        }
        // The UI then floats the panel in the main window instead.
        Err(error) => {
            state.print(&format!("popout: couldn't create the window: {error}"));
            NewWindowResponse::Deny
        }
    }
}

/// Switches off the webview's browser keys (#101): reload (F5, Ctrl+R), find (Ctrl+F, F3),
/// print (Ctrl+P), page zoom, back and forward, and the devtools keys. WebView2 still hands the
/// keys to the page, so Taktloft's own shortcuts keep working. Tauri has no option for it
/// (wry's `with_browser_accelerator_keys` isn't passed on), so it is set on the WebView2
/// settings directly; WebView2 applies it from the next navigation, and until then the UI's
/// own guard (`ui/src/browserkeys.ts`) blocks the same keys. Debug builds keep them for the
/// devtools. WebKitGTK (Linux) has no browser keys of its own; the page context menu is
/// blocked by the UI everywhere but in text fields, on both platforms.
#[cfg(windows)]
#[allow(unsafe_code)] // the WebView2 COM calls below; plan §8
fn app_not_browser(window: &tauri::WebviewWindow) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
    use windows_core::Interface as _;
    if cfg!(debug_assertions) {
        return;
    }
    let _ = window.with_webview(|webview| {
        // SAFETY: COM calls on the webview's own thread, which `with_webview` runs us on.
        let result = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.Settings())
                .and_then(|settings| settings.cast::<ICoreWebView2Settings3>())
                .and_then(|settings| settings.SetAreBrowserAcceleratorKeysEnabled(false))
        };
        if let Err(error) = result {
            eprintln!("couldn't switch off the browser keys: {error}");
        }
    });
}

#[cfg(not(windows))]
fn app_not_browser(_window: &tauri::WebviewWindow) {}

/// The message the UI sends with the files dropped on the window (`bridge/transport.ts`).
#[cfg(windows)]
const DROP_FILES_MESSAGE: &str = "taktloft:drop-files";

/// Lets the page see every drag and drop (#105). On Windows, Tauri's own handler of dropped
/// files takes the webview's drop target and refuses everything that isn't a file, so a panel
/// dragged by its tab could never be dropped: no docking, no splits, no tearing off. Without
/// that handler the page gets the drops, files included, and sends the paths of dropped files
/// with `DROP_FILES_MESSAGE` (see `dropped_paths`). Elsewhere Tauri's handler doesn't get in
/// the way of the page's drags and still gives the paths (`WindowEvent::DragDrop`).
fn page_drag_and_drop<'a, M: tauri::Manager<Wry>>(
    builder: WebviewWindowBuilder<'a, Wry, M>,
) -> WebviewWindowBuilder<'a, Wry, M> {
    #[cfg(windows)]
    let builder = builder.disable_drag_drop_handler();
    builder
}

/// Hands the paths of files dropped on the page to the UI as `drop-files`, as Tauri's handler
/// does elsewhere. The page can't read a dropped file's path; WebView2 can, when the page
/// passes the files along with a message (`postMessageWithAdditionalObjects`).
#[cfg(windows)]
#[allow(unsafe_code)] // the WebView2 COM calls below; plan §8
fn dropped_paths(window: &tauri::WebviewWindow) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2File, ICoreWebView2WebMessageReceivedEventArgs2,
    };
    use webview2_com::{WebMessageReceivedEventHandler, take_pwstr};
    use windows_core::{Interface as _, PWSTR};

    let target = window.clone();
    let _ = window.with_webview(move |webview| {
        let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            // SAFETY: COM calls on the webview's thread, which WebView2 calls its handlers on; the
            // strings it returns are ours to free (`take_pwstr`).
            let paths = unsafe {
                let mut text = PWSTR::null();
                // Tauri's own messages (invoke) come this way too: not ours.
                if args.TryGetWebMessageAsString(&mut text).is_err() {
                    return Ok(());
                }
                if take_pwstr(text) != DROP_FILES_MESSAGE {
                    return Ok(());
                }
                let objects = args
                    .cast::<ICoreWebView2WebMessageReceivedEventArgs2>()?
                    .AdditionalObjects()?;
                let mut count = 0;
                objects.Count(&mut count)?;
                let mut paths = Vec::new();
                for index in 0..count {
                    let Ok(file) = objects
                        .GetValueAtIndex(index)
                        .and_then(|object| object.cast::<ICoreWebView2File>())
                    else {
                        continue;
                    };
                    let mut path = PWSTR::null();
                    if file.Path(&mut path).is_ok() {
                        paths.push(std::path::PathBuf::from(take_pwstr(path)));
                    }
                }
                paths
            };
            let _ = target.emit("drop-files", paths);
            Ok(())
        }));
        let mut token = 0;
        // SAFETY: COM calls on the webview's own thread, which `with_webview` runs us on.
        let result = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.add_WebMessageReceived(&handler, &mut token))
        };
        if let Err(error) = result {
            eprintln!("couldn't listen for dropped files: {error}");
        }
    });
}

#[cfg(not(windows))]
fn dropped_paths(_window: &tauri::WebviewWindow) {}

/// Closes the panel window with this title. The UI calls it when dockview lets go of a window:
/// in a desktop webview the page's own `window.close()` may not close it.
#[tauri::command]
fn close_popout(app: AppHandle, title: String) {
    for (label, window) in app.webview_windows() {
        if label.starts_with("popout-") && window.title().is_ok_and(|t| t == title) {
            let _ = window.close();
        }
    }
}

// ---- Audio export (#157) -------------------------------------------------------------------

/// Starts an audio export of the open song (`options`: the parameters of
/// `player::export::request_from`, and `name`, the file name the save dialog suggests). Asks
/// where to save it first; answers `"cancelled"` if the user didn't say, else `"started"`. The
/// export renders on a thread of its own, with the player: `export_status` says how it goes,
/// `export_cancel` stops it. The music stops.
#[tauri::command(async)]
fn export_audio(
    app: AppHandle,
    state: State<'_, AppState>,
    options: std::collections::HashMap<String, String>,
) -> Result<String, String> {
    if let Ok(export) = state.export.lock()
        && export.as_ref().is_some_and(player::export::Job::is_running)
    {
        return Err("an export is running".into());
    }
    let (request, file_options, metronome_name) =
        player::export::request_from(|name| options.get(name).cloned())?;
    let (score, file) = with_workspace(&state, |ws| {
        (
            ws.engine.document().score().clone(),
            ws.file().map(Path::to_path_buf),
        )
    })?;
    let extension = file_options.format.extension();
    let suggested = options
        .get("name")
        .map(|n| n.trim())
        .filter(|n| !n.is_empty())
        .unwrap_or("song");
    let mut dialog = app
        .dialog()
        .file()
        .add_filter(
            format!("{} (.{extension})", file_options.format.label()),
            &[extension],
        )
        .set_file_name(format!("{suggested}.{extension}"));
    if let Some(dir) = file.as_deref().and_then(Path::parent) {
        dialog = dialog.set_directory(dir);
    }
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(path) = dialog.blocking_save_file().and_then(|p| p.into_path().ok()) else {
        return Ok("cancelled".into());
    };
    let target = player::export::Target {
        path: path.with_extension(extension),
        options: file_options,
        metronome_name,
    };
    let job = player::export::Job::new();
    if let Ok(mut export) = state.export.lock() {
        *export = Some(job.clone());
    }
    state.playing.store(false, Ordering::Relaxed);
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let started = Instant::now();
        let outcome = match state.player.lock() {
            Ok(mut session) => session.export_audio(&score, &request, &target, &job.progress),
            Err(e) => Err(player::Error::Export(e.to_string())),
        };
        match &outcome {
            Ok(files) => state.print(&format!(
                "export: {} file(s) in {:.2} s",
                files.len(),
                started.elapsed().as_secs_f64()
            )),
            Err(e) => state.print(&format!("export: {e}")),
        }
        job.finish(outcome);
    });
    Ok("started".into())
}

/// How the audio export goes, as JSON (`player::export::Job::status_json`; `{"state":"idle"}`
/// when none has run).
#[tauri::command]
fn export_status(state: State<'_, AppState>) -> String {
    state
        .export
        .lock()
        .ok()
        .and_then(|e| e.as_ref().map(player::export::Job::status_json))
        .unwrap_or_else(|| player::export::IDLE_JSON.to_string())
}

/// Cancels the audio export; its files are removed.
#[tauri::command]
fn export_cancel(state: State<'_, AppState>) {
    if let Ok(export) = state.export.lock()
        && let Some(job) = export.as_ref()
    {
        job.cancel();
    }
}

/// Where playback is, as JSON (`player::status_json`). Asked on every frame while playing;
/// `async` like every command that takes the player (see `AppState::player`).
#[tauri::command(async)]
fn playback(state: State<'_, AppState>) -> Result<String, String> {
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    let status = session.status();
    if status == player::Status::Stopped {
        state.playing.store(false, Ordering::Relaxed);
        report_audio(&state, &session);
    }
    let meters = session.meters();
    drop(session);
    with_engine(&state, |engine| {
        player::status_json(
            status,
            |bar, offset| engine.playhead_x(bar, offset),
            meters.as_ref(),
        )
    })
}

#[tauri::command]
fn report(app: AppHandle, state: State<'_, AppState>, kind: String, data: String) {
    let since_start = state.started.elapsed().as_secs_f64() * 1000.0;
    state.print(&format!(
        "report {kind} {data} (process start + {since_start:.0} ms)"
    ));
    let done = match kind.as_str() {
        "keys" => true,
        "ipc" => state.options.bench_keys == 0,
        _ => false,
    };
    if done && (state.options.bench_keys > 0 || state.options.bench_ipc) {
        app.exit(0);
    }
}

fn parse_options() -> Options {
    parse_args(std::env::args().skip(1))
}

/// The options in `args` (the command line without the program).
fn parse_args(args: impl IntoIterator<Item = String>) -> Options {
    let mut options = Options::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bench-keys" => {
                options.bench_keys = args.next().and_then(|n| n.parse().ok()).unwrap_or(1000);
            }
            "--bench-ipc" => options.bench_ipc = true,
            "--keyboard-test" => options.keyboard_test = true,
            "--demo" => options.demo = true,
            "--report" => options.report = args.next().map(PathBuf::from),
            "--soundfont" => options.soundfont = args.next().map(PathBuf::from),
            "--kit" => options.kit = args.next().map(PathBuf::from),
            "--check-sounds" => options.check_sounds = true,
            "--plugin-dir" => options.plugin_dir = args.next().map(PathBuf::from),
            "--fetch-instrument" => {
                options.instrument = args.next().map(instruments::Command::Fetch);
            }
            "--remove-instrument" => {
                options.instrument = args.next().map(instruments::Command::Remove);
            }
            "--decline-instrument" => {
                options.instrument = args.next().map(instruments::Command::Decline);
            }
            "--test-inserts" => {
                options.test_inserts = args
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            _ => options.file = Some(PathBuf::from(arg)),
        }
    }
    options
}

/// Taktloft was started again while it runs (a double click on a song, issue #302): this
/// instance's window comes to the front, and the song given on that command line opens in a
/// new tab, as a dropped file does (the UI opens it with `open_path`). `cwd` is the working
/// directory of the second start, which a relative path is relative to.
fn started_again(app: &AppHandle, argv: Vec<String>, cwd: &str) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    if let Some(path) = file_to_open(argv, Path::new(cwd)) {
        let _ = window.emit("drop-files", vec![path]);
    }
}

/// The song on a second start's command line (`argv` with the program first), made absolute.
fn file_to_open(argv: Vec<String>, cwd: &Path) -> Option<PathBuf> {
    let file = parse_args(argv.into_iter().skip(1)).file?;
    Some(if file.is_absolute() {
        file
    } else {
        cwd.join(file)
    })
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

fn internal(name: &str, error: impl ToString) -> OpenError {
    OpenError {
        kind: "unreadable",
        name: name.to_string(),
        detail: error.to_string(),
    }
}

/// Reads a song (a Taktloft file or a Guitar Pro file). The key says which file's old
/// settings (before the native format) a Guitar Pro song may take over.
fn read_song(
    path: &Path,
    session: Option<&SessionDir>,
) -> Result<(Workspace, Option<player::SongKey>), OpenError> {
    let name = file_name(path);
    let bytes = std::fs::read(path).map_err(|e| internal(&name, e))?;
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let workspace = Workspace::open(&bytes, &path, session).map_err(|e| OpenError {
        kind: match &e {
            workspace::Error::Engine(e) if e.is_newer_format() => "newer",
            _ => "unsupported",
        },
        name,
        detail: e.to_string(),
    })?;
    let key = player::SongKey {
        path: path.display().to_string(),
        hash: player::hash_bytes(&bytes),
    };
    Ok((workspace, Some(key)))
}

/// Puts `path` at the top of the recent files. Failing to save the list is not worth an
/// error message.
fn remember(state: &AppState, path: &Path) {
    if let Some(recent) = state.recent.get() {
        let _ = recent.remember(path);
    }
}

/// What the app holds while there are no songs (the start page): a new song that is no tab and
/// not in the session.
fn placeholder() -> Workspace {
    Workspace::blank("Guitar", None)
}

/// The song given on the command line, else the demo song with `--demo` (and for the
/// benchmarks), else nothing: the start page, which offers the last session's songs (they stay
/// in the session until then). A file that can't be opened leaves the reason. Returns the song
/// in front (the placeholder on the start page) and the tabs.
fn load(state: &AppState) -> (Workspace, Tabs, Option<player::SongKey>) {
    let session = state.session.get();
    if let Some(dir) = session
        && let Ok(mut last) = state.last.lock()
    {
        *last = dir.last_session();
    }
    let options = &state.options;
    let demo = options.demo || options.bench_keys > 0 || options.bench_ipc || options.keyboard_test;
    let Some(path) = &options.file else {
        if demo {
            let demo = Workspace::demo(session);
            let tabs = Tabs::new(&demo);
            return (demo, tabs, None);
        }
        return (placeholder(), Tabs::empty(), None);
    };
    match read_song(path, session) {
        Ok((workspace, key)) => {
            remember(state, path);
            let tabs = Tabs::new(&workspace);
            (workspace, tabs, key)
        }
        Err(error) => {
            state.print(&format!("can't open {}: {}", path.display(), error.detail));
            if let Ok(mut start_error) = state.start_error.lock() {
                *start_error = Some(error);
            }
            (placeholder(), Tabs::empty(), None)
        }
    }
}

/// `--check-sounds`: loads the SoundFont and the drum kit the app would use, reports them, and
/// fails if either can't be loaded.
fn check_sounds(state: &AppState, font: Option<PathBuf>, kit: Option<PathBuf>) -> ExitCode {
    let path = font.map_or_else(|| "none".into(), |p| p.display().to_string());
    state.print(&format!("SoundFont: {path}"));
    let started = Instant::now();
    let mut ok = true;
    let mut session = state.player.lock().unwrap();
    match session.wait_for_font() {
        Ok(()) => state.print(&format!(
            "loaded in {:.2} s",
            started.elapsed().as_secs_f64()
        )),
        Err(error) => {
            state.print(&format!("not usable: {error}"));
            ok = false;
        }
    }
    let path = kit.map_or_else(|| "none".into(), |p| p.display().to_string());
    match session.wait_for_kit() {
        Ok(kit) => {
            let info = kit.info();
            state.print(&format!(
                "kit: {path}, loaded in {:.2} s, {} regions, {} samples, {:.1} MB decoded",
                info.load_time.as_secs_f64(),
                info.regions,
                info.samples,
                info.bytes as f64 / 1e6
            ));
            for warning in &info.warnings {
                state.print(&format!("kit warning: {warning}"));
            }
        }
        Err(error) => {
            state.print(&format!("kit: {path}: not usable: {error}"));
            ok = false;
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn main() -> ExitCode {
    let options = parse_options();
    let context = tauri::generate_context!();
    let identifier = context.config().identifier.clone();
    if let Some(command) = &options.instrument {
        return instruments::run(command, &identifier, options.plugin_dir.as_deref());
    }
    // Where the installer put the app's resources: next to the program on Windows,
    // /usr/lib/Taktloft from the .deb, inside the AppImage.
    let resources =
        tauri::utils::platform::resource_dir(context.package_info(), &tauri::Env::default()).ok();
    let font = player::find_soundfont(options.soundfont.as_deref(), resources.as_deref());
    let kit = player::find_kit(options.kit.as_deref(), resources.as_deref());
    let mut session = player::Session::new(font.clone(), Default::default());
    // Loads in the background next to the font; drum tracks play it once it is ready (ADR 0006).
    session.load_kit(kit.clone());
    let state = AppState {
        started: Instant::now(),
        engine: Mutex::new(None),
        tabs: Mutex::new(None),
        loaded: Condvar::new(),
        player: Mutex::new(session),
        options,
        start_error: Mutex::new(None),
        recent: OnceLock::new(),
        playing: AtomicBool::new(false),
        latest_edit: AtomicU64::new(0),
        latest_open: AtomicU64::new(0),
        play_stats: Mutex::new(None),
        popouts: AtomicU32::new(0),
        session: OnceLock::new(),
        last: Mutex::new(LastSession::default()),
        settings: OnceLock::new(),
        downloads: OnceLock::new(),
        export: Mutex::new(None),
    };
    if state.options.check_sounds {
        return check_sounds(&state, font, kit);
    }
    // One instance: starting Taktloft again (a double click on a song) opens the song in a tab
    // of the window that is open (#302). The benchmarks and tests run on their own.
    let alone =
        state.options.bench_keys > 0 || state.options.bench_ipc || state.options.keyboard_test;
    let builder = tauri::Builder::default();
    let builder = if alone {
        builder
    } else {
        builder.plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            started_again(app, argv, &cwd);
        }))
    };
    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .setup(|app| {
            // The main window is made here, not from the config, to attach the handler that
            // opens panels in windows of their own (`window.open` in the UI).
            let config = app
                .config()
                .app
                .windows
                .first()
                .cloned()
                .expect("tauri.conf.json has a window");
            let opener = app.handle().clone();
            let main = WebviewWindowBuilder::from_config(app.handle(), &config)?
                .on_new_window(move |url, features| popout_window(&opener, url, features));
            let main = page_drag_and_drop(main).build()?;
            app_not_browser(&main);
            dropped_paths(&main);
            // Plugin windows belong to the main window, so Windows keeps them in front of it
            // and brings them back with it (#322). Closing the main window ends the app.
            #[cfg(windows)]
            if let Ok(hwnd) = main.hwnd() {
                player::set_plugin_window_owner(Some(player::NativeWindowId(
                    hwnd.0 as usize as u64,
                )));
            }
            // Taktloft's own plugin folder, scanned besides the standard ones (#383).
            let (data, config) = instruments::app_dirs(&app.config().identifier);
            {
                let state = app.state::<AppState>();
                let own = instruments::plugin_folder(state.options.plugin_dir.as_deref(), data.as_deref());
                if let Some(own) = own {
                    if let Ok(mut session) = state.player.lock() {
                        session.set_own_plugin_folder(own.clone());
                    }
                    let _ = state
                        .downloads
                        .set(instruments::downloads(own, config.as_deref()));
                }
            }
            if let Ok(dir) = app.path().app_config_dir() {
                let state = app.state::<AppState>();
                // `recent.txt` was the list before it remembered when a song was opened.
                let recent = RecentFiles::new(dir.join("recent.json"))
                    .with_legacy(dir.join("recent.txt"));
                let _ = state.recent.set(recent);
                if let Ok(mut session) = state.player.lock() {
                    session.set_plugin_cache(dir.join(instruments::PLUGIN_CACHE));
                }
                let _ = state.settings.set(dir.join("songs"));
            }
            // The autosave journal and the session (open song, view) live in the app's data
            // folder.
            if let Ok(dir) = app.path().app_data_dir() {
                let state = app.state::<AppState>();
                let _ = state.session.set(SessionDir::new(dir.join("session")));
            }
            report_font_loaded(app.handle().clone());
            // Open the song while the webview starts.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let state = handle.state::<AppState>();
                let started = Instant::now();
                let (engine, tabs, key) = load(&state);
                *state.tabs.lock().unwrap() = Some(tabs);
                let score = engine.document().score().clone();
                let timings = engine.open_timings();
                state.print(&format!(
                    "opened in {:.1} ms (import {:.1} ms, document {:.1} ms), process start + {:.0} ms",
                    started.elapsed().as_secs_f64() * 1000.0,
                    timings.import,
                    timings.document,
                    state.started.elapsed().as_secs_f64() * 1000.0
                ));
                *state.engine.lock().unwrap() = Some(Ok(engine));
                state.loaded.notify_all();
                // What the song says about its mixer and plugins comes back (plugins load in the
                // background of the first page, not before it).
                let number = state.latest_open.fetch_add(1, Ordering::SeqCst) + 1;
                let old = state.settings_dir();
                let score = if let Ok(mut session) = state.player.lock() {
                    let mut guard = state.engine.lock().unwrap();
                    if let Some(Ok(ws)) = guard.as_mut() {
                        ws.open_in_player(&mut session, old.as_deref(), key);
                        ws.engine.document().score().clone()
                    } else {
                        score
                    }
                } else {
                    score
                };
                prepare_playback(handle.clone(), score, number);
            });
            Ok(())
        })
        // Files dropped on the window: the UI opens the first one with `open_path`.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
            {
                // The player isn't taken on the main thread (#336), so a thread does the work
                // and then quits, or asks about unsaved changes.
                api.prevent_close();
                let app = window.app_handle().clone();
                let window = window.clone();
                std::thread::spawn(move || {
                    let state = app.state::<AppState>();
                    if let Ok(mut session) = state.player.lock() {
                        // The state of plugins is saved when the app closes.
                        session.save_settings();
                    }
                    sync_song(&state);
                    // Unsaved changes: the UI asks what to do (`close-requested`) and quits
                    // with the `quit` command. The journal keeps the changes in the meantime.
                    if any_dirty(&state) {
                        let _ = window.emit("close-requested", ());
                        return;
                    }
                    close_all(&state);
                    // Ends the app with all its windows, the panels' pop-outs too.
                    app.exit(0);
                });
            }
            if let WindowEvent::DragDrop(drop) = event {
                let _ = match drop {
                    DragDropEvent::Enter { .. } => window.emit("drag-files", true),
                    DragDropEvent::Leave => window.emit("drag-files", false),
                    DragDropEvent::Drop { paths, .. } => window
                        .emit("drag-files", false)
                        .and_then(|()| window.emit("drop-files", paths)),
                    _ => Ok(()),
                };
            }
        })
        .invoke_handler(tauri::generate_handler![
            config,
            songs,
            new_song,
            demo_song,
            last_session,
            restore_session,
            switch_song,
            close_song,
            move_song,
            atlas,
            view,
            columns,
            tracks,
            edit,
            copy,
            editor_info,
            inspect,
            inspect_set,
            lyrics_text,
            drum_grid,
            drum_grid_set,
            drum_grid_write,
            automation,
            automation_set,
            sections,
            overview,
            play,
            mixer,
            set_mixer,
            plugins,
            rescan_plugins,
            inserts,
            insert_add,
            insert_change,
            sounds,
            set_sound,
            sound_editor,
            restore_sounds,
            pause,
            export_audio,
            export_status,
            export_cancel,
            beat_at,
            playback,
            report,
            start_file,
            open_dialog,
            open_path,
            save,
            song_info,
            set_view_state,
            view_state,
            quit,
            recent_files,
            forget_recent,
            close_popout,
            read_clipboard,
            instruments::downloads_state,
            instruments::download_start,
            instruments::download_cancel,
            instruments::download_remove,
            instruments::download_answer
        ])
        .run(context)
        .expect("error while running the app");
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    /// The installer registers the file extension of our own songs: it has to be the one the
    /// code uses (`io_native::EXTENSION`), which is the only place it is written.
    #[test]
    fn the_file_association_is_the_native_extension() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.bundle.json");
        let config: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let associations = config["bundle"]["fileAssociations"].as_array().unwrap();
        assert_eq!(associations.len(), 1);
        let extensions: Vec<&str> = associations[0]["ext"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e.as_str().unwrap())
            .collect();
        assert_eq!(extensions, [io_native::EXTENSION]);
        assert_eq!(associations[0]["mimeType"], io_native::MIME);
    }

    /// The download commands of free instruments (#383) take an id; their options are not
    /// songs.
    #[test]
    fn the_instrument_commands_take_their_id() {
        use super::instruments::Command;
        let parse = |list: &[&str]| super::parse_args(list.iter().map(|a| (*a).to_string()));
        let options = parse(&["--fetch-instrument", "surge-xt", "--plugin-dir", "/tmp/p"]);
        assert_eq!(options.instrument, Some(Command::Fetch("surge-xt".into())));
        assert_eq!(options.plugin_dir, Some(std::path::PathBuf::from("/tmp/p")));
        assert_eq!(options.file, None);
        assert_eq!(
            parse(&["--decline-instrument", "surge-xt"]).instrument,
            Some(Command::Decline("surge-xt".into()))
        );
        assert_eq!(
            parse(&["--remove-instrument", "surge-xt"]).instrument,
            Some(Command::Remove("surge-xt".into()))
        );
    }

    /// A second start (a double click on a song) hands its song to the running instance, made
    /// absolute against the second start's working directory; options are not songs.
    #[test]
    fn a_second_start_hands_over_its_song() {
        let args = |list: &[&str]| list.iter().map(|a| (*a).to_string()).collect::<Vec<_>>();
        let cwd = std::env::temp_dir();
        assert_eq!(
            super::file_to_open(args(&["taktloft", "song.tlft"]), &cwd),
            Some(cwd.join("song.tlft"))
        );
        let absolute = cwd.join("other.tlft");
        assert_eq!(
            super::file_to_open(
                args(&[
                    "taktloft",
                    "--soundfont",
                    "font.sf3",
                    &absolute.to_string_lossy()
                ]),
                &cwd
            ),
            Some(absolute)
        );
        assert_eq!(super::file_to_open(args(&["taktloft"]), &cwd), None);
        assert_eq!(
            super::file_to_open(args(&["taktloft", "--kit", "kit.zip"]), &cwd),
            None
        );
    }
}

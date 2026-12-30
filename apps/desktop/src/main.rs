// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The desktop app (spike S2, ADR 0004): a Tauri window showing the UI from `ui/`, with the
//! engine in this process. The UI's commands are the table both hosts share
//! (`workspace::app::COMMANDS`, #375; `dispatch` maps Tauri's IPC onto it); the app adds only
//! its own: dialogs, windows, the clipboard and the benchmarks' reports. The engine's binary
//! messages go through Tauri's IPC as raw bytes (`tauri::ipc::Response`), never as JSON.
//!
//! ```text
//! taktloft-desktop [FILE] [--demo] [--soundfont FILE] [--kit FILE] [--bench-keys N] [--bench-ipc]
//!                  [--keyboard-test] [--report FILE] [--check-sounds] [--test-inserts PLUGINS]
//!                  [--plugin-dir DIR]
//! taktloft-desktop --fetch-instrument ID | --remove-instrument ID | --decline-instrument ID
//!                  | --list-instruments FILE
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
//! `--plugin-dir` names the folder where free instruments are downloaded (default: the user's
//! standard plugin folder, #510); `--fetch-instrument` and the others download, remove or
//! decline one without opening a window (`instruments.rs`, #383). The app updates itself from
//! GitHub's releases (`updates.rs`, `releases.rs`, #252), and removes what an update left in the
//! temp folder (`leftovers.rs`).

// No console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{Map, Value};
use tauri::ipc::{Invoke, InvokeBody, Response};
use tauri::webview::{NewWindowFeatures, NewWindowResponse};
use tauri::{
    AppHandle, DragDropEvent, Emitter as _, Manager as _, State, WebviewUrl, WebviewWindowBuilder,
    WindowEvent, Wry,
};
use tauri_plugin_dialog::DialogExt as _;
use workspace::app::{App, Failure, Host, NATIVE_EXTENSION, OpenExport, Reply, Request, SaveAsk};
use workspace::{IMPORT_EXTENSIONS, RecentFiles, SessionDir, SongData};

mod browser;
mod instruments;
mod leftovers;
mod print;
mod releases;
mod software_rendering;
mod updates;

/// What the app holds: the commands' state (`workspace::app`) and the window's own.
struct AppState {
    app: Arc<App>,
    options: Options,
    /// Numbers the windows panels were opened in (`popout-0`, `popout-1`, ...).
    popouts: AtomicU32,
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
    /// Where free instruments are downloaded, if not the user's standard plugin folder.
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
    /// The app's version; the UI's help links open the handbook of it (#597). `0.0.0` in a
    /// build that is no release.
    version: String,
}

/// What the commands need of the app: the save dialog, and the report.
struct DesktopHost {
    /// Set once Tauri runs.
    handle: Arc<OnceLock<AppHandle>>,
    report: Option<PathBuf>,
}

impl Host for DesktopHost {
    fn print(&self, line: &str) {
        // Lines come from several threads; one lock and one write per line keep them apart
        // (`writeln!` writes the text and the newline separately).
        static REPORT: Mutex<()> = Mutex::new(());
        let _guard = REPORT.lock();
        println!("{line}");
        if let Some(path) = &self.report
            && let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
        {
            let _ = file.write_all(format!("{line}\n").as_bytes());
        }
    }

    /// The save dialog, for a song or an export.
    fn save_path(&self, ask: &SaveAsk<'_>) -> Result<Option<PathBuf>, Failure> {
        let app = self
            .handle
            .get()
            .ok_or_else(|| Failure::Internal("no window yet".into()))?;
        let mut dialog = app
            .dialog()
            .file()
            .add_filter(
                format!("{} (.{})", ask.label, ask.extension),
                &[ask.extension],
            )
            .set_file_name(format!("{}.{}", ask.suggested, ask.extension));
        if let Some(dir) = ask.folder {
            dialog = dialog.set_directory(dir);
        }
        if let Some(window) = app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        Ok(dialog.blocking_save_file().and_then(|p| p.into_path().ok()))
    }

    fn export_folder(&self, start: Option<&Path>) -> Result<Option<PathBuf>, Failure> {
        let app = self
            .handle
            .get()
            .ok_or_else(|| Failure::Internal("no window yet".into()))?;
        let mut dialog = app.dialog().file();
        if let Some(dir) = start {
            dialog = dialog.set_directory(dir);
        }
        if let Some(window) = app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        let folder = dialog.blocking_pick_folder();
        Ok(folder.and_then(|p| p.into_path().ok()))
    }

    fn open_export(&self, file: &Path, how: OpenExport) -> Result<(), Failure> {
        browser::open_written(file, how).map_err(|e| Failure::Internal(e.to_string()))
    }
}

/// Runs a command of the table (`workspace::app::COMMANDS`): its arguments are the invoke's
/// JSON object, or its raw bytes (an edit, a selection); its answer goes back as raw bytes
/// (`tauri::ipc::Response`, never JSON), JSON text or a value. A quick command runs on the
/// thread the invoke came on, every other one on a worker thread (`App`'s player, #336).
fn dispatch(invoke: Invoke<Wry>, command: &'static workspace::app::Command) {
    let app = Arc::clone(&invoke.message.webview_ref().state::<AppState>().app);
    let (args, body) = match invoke.message.payload() {
        InvokeBody::Json(Value::Object(args)) => (args.clone(), Vec::new()),
        InvokeBody::Json(_) => (Map::new(), Vec::new()),
        InvokeBody::Raw(bytes) => (Map::new(), bytes.clone()),
    };
    let resolver = invoke.resolver;
    let run = move || match workspace::app::call(&app, command.name, &Request::new(&args, &body)) {
        Ok(Reply::Empty) => resolver.resolve(()),
        Ok(Reply::Bytes(bytes)) => resolver.resolve(Response::new(bytes)),
        Ok(Reply::JsonText(text)) => resolver.resolve(text),
        Ok(Reply::Value(value)) => resolver.resolve(value),
        Err(failure) => resolver.reject(failure.ipc()),
    };
    if command.quick {
        run();
    } else {
        tauri::async_runtime::spawn_blocking(run);
    }
}

#[tauri::command]
fn config(app: AppHandle, state: State<'_, AppState>) -> Config {
    Config {
        bench_keys: state.options.bench_keys,
        bench_ipc: state.options.bench_ipc,
        keyboard_test: state.options.keyboard_test,
        version: app.package_info().version.to_string(),
    }
}

/// Shows the open dialog; the chosen file, or none when it was cancelled. The UI opens it
/// with `open_path`.
#[tauri::command(async)]
fn open_dialog(app: AppHandle) -> Option<PathBuf> {
    let mut extensions = vec![NATIVE_EXTENSION];
    extensions.extend(IMPORT_EXTENSIONS);
    let mut dialog = app
        .dialog()
        .file()
        .add_filter(
            "Taktloft, Guitar Pro, TuxGuitar, MIDI, MuseScore, MusicXML",
            &extensions,
        )
        .add_filter("Taktloft (.tlft)", &[NATIVE_EXTENSION])
        .add_filter(
            "Guitar Pro (.gp, .gpx, .gp5, .gp4, .gp3)",
            &["gp", "gpx", "gp5", "gp4", "gp3"],
        )
        .add_filter("TuxGuitar (.tg)", &["tg"])
        .add_filter("MIDI (.mid, .midi)", &["mid", "midi"])
        .add_filter("MuseScore 3, 4 (.mscz, .mscx)", &["mscz", "mscx"])
        .add_filter(
            "MusicXML (.musicxml, .mxl, .xml)",
            &["musicxml", "mxl", "xml"],
        );
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.blocking_pick_file()?.into_path().ok()
}

/// Quits the app after the UI asked the user about unsaved changes: the songs are closed
/// (their journals deleted, the session keeps them) and the app exits.
#[tauri::command(async)]
fn quit(app: AppHandle, state: State<'_, AppState>) {
    state.app.prepare_quit();
    state.app.close_all();
    app.exit(0);
}

/// The system clipboard's text, for paste; none when it holds no text or can't be read. The
/// UI can't read it itself: WebKitGTK refuses `navigator.clipboard.readText()`.
#[tauri::command(async)]
fn read_clipboard() -> Option<String> {
    arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .ok()
}

/// Decides what `window.open` in the UI does: a panel in its own window (the UI's
/// `popout.html`, which dockview fills with the panel) is allowed; a page of the handbook
/// (#597) opens in the system browser; anything else is refused, so a link can't open a window
/// inside the app.
fn popout_window(
    app: &AppHandle,
    url: tauri::Url,
    features: NewWindowFeatures,
) -> NewWindowResponse<Wry> {
    let state = app.state::<AppState>();
    if browser::is_handbook(&url) {
        match browser::open(url.as_str()) {
            Ok(()) => state
                .app
                .print(&format!("handbook: opened {url} in the browser")),
            Err(error) => state
                .app
                .print(&format!("handbook: couldn't open {url}: {error}")),
        }
        return NewWindowResponse::Deny;
    }
    let same_origin = app
        .get_webview_window("main")
        .and_then(|main| main.url().ok())
        .is_some_and(|main| {
            main.scheme() == url.scheme()
                && main.host_str() == url.host_str()
                && main.port() == url.port()
        });
    if !same_origin || !url.path().ends_with("/popout.html") {
        state.app.print(&format!("popout: refused {url}"));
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
            state
                .app
                .print(&format!("popout: couldn't create the window: {error}"));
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

/// The message the UI sends with the files dropped on the window (`bridge/tauri.ts`).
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

/// Measurements from the UI (the benchmarks), printed; the benchmarks end the app when done.
#[tauri::command]
fn report(app: AppHandle, state: State<'_, AppState>, kind: String, data: String) {
    let since_start = state.app.started().elapsed().as_secs_f64() * 1000.0;
    state.app.print(&format!(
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

fn main() -> ExitCode {
    workspace::app::desktop_host();
    let options = parse_options();
    #[cfg(target_os = "linux")]
    software_rendering::wait_for_previous_instance();
    let context = tauri::generate_context!();
    let identifier = context.config().identifier.clone();
    if let Some(command) = &options.instrument {
        return instruments::run(command, &identifier, options.plugin_dir.as_deref());
    }
    // Where the installer put the app's resources: next to the program on Windows,
    // /usr/lib/Taktloft from the .deb, inside the AppImage.
    let resources =
        tauri::utils::platform::resource_dir(context.package_info(), &tauri::Env::default()).ok();
    let handle = Arc::new(OnceLock::new());
    let host = DesktopHost {
        handle: Arc::clone(&handle),
        report: options.report.clone(),
    };
    let app = Arc::new(App::new(
        workspace::app::Options {
            soundfont: options.soundfont.clone(),
            kit: options.kit.clone(),
            resources,
            prepare_playback: true,
            measure: true,
            test_inserts: options.test_inserts.clone(),
            fake_outputs: None,
            fake_inputs: None,
            test_song: false,
        },
        Box::new(host),
    ));
    if options.check_sounds {
        return if app.check_sounds() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    // One instance: starting Taktloft again (a double click on a song) opens the song in a tab
    // of the window that is open (#302). The benchmarks and tests run on their own.
    let alone = options.bench_keys > 0 || options.bench_ipc || options.keyboard_test;
    let state = AppState {
        app,
        options,
        popouts: AtomicU32::new(0),
    };
    let builder = tauri::Builder::default();
    let builder = if alone {
        builder
    } else {
        builder.plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            started_again(app, argv, &cwd);
        }))
    };
    // The window's own commands; every other one is the table's (`dispatch`).
    let own: Box<dyn Fn(Invoke<Wry>) -> bool + Send + Sync> = Box::new(tauri::generate_handler![
        config,
        open_dialog,
        quit,
        read_clipboard,
        close_popout,
        report,
        print::print_window,
        software_rendering::software_rendering,
        updates::update_state,
        updates::update_check,
        updates::update_download,
        updates::update_cancel,
        updates::update_install
    ]);
    builder
        .plugin(tauri_plugin_dialog::init())
        // In-app updates (updates.rs, #252): only its Rust API is used, no command of its own.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(state)
        .setup(move |app| {
            let _ = handle.set(app.handle().clone());
            app.manage(updates::Updates::new(app.handle()));
            leftovers::start(app.package_info().name.clone());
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
                workspace::app::set_plugin_window_owner(hwnd.0 as usize as u64);
            }
            let state = app.state::<AppState>();
            // Free instruments go into the user's standard plugin folder (#510). What an
            // earlier version put into Taktloft's own folder moves over now, before the
            // plugins are scanned; what can't move stays scanned where it is.
            let (data, config) = instruments::app_dirs(&app.config().identifier);
            let legacy = instruments::legacy_folder(data.as_deref());
            if let Some(dir) = instruments::plugin_folder(state.options.plugin_dir.as_deref()) {
                let downloads =
                    instruments::downloads(dir.clone(), legacy.clone(), config.as_deref());
                instruments::move_old_installs(&downloads, config.as_deref());
                state
                    .app
                    .set_plugin_folders(instruments::extra_scan_folders(&dir, legacy.as_deref()));
                state.app.set_downloads(downloads);
            }
            if let Ok(dir) = app.path().app_config_dir() {
                // `recent.txt` was the list before it remembered when a song was opened.
                state.app.set_recent(
                    RecentFiles::new(dir.join("recent.json")).with_legacy(dir.join("recent.txt")),
                );
                state
                    .app
                    .set_song_data(SongData::new(dir.join("song-data.json")));
                state
                    .app
                    .set_plugin_cache(dir.join(instruments::PLUGIN_CACHE));
                state.app.set_settings_dir(dir.join("songs"));
            }
            // The autosave journal and the session (open song, view) live in the app's data
            // folder.
            if let Ok(dir) = app.path().app_data_dir() {
                state
                    .app
                    .set_session_dir(SessionDir::new(dir.join("session")));
            }
            state.app.report_font_loaded();
            // Open the song while the webview starts: the song given on the command line, else
            // the demo song with `--demo` (and for the benchmarks), else the start page.
            let options = &state.options;
            let demo = options.demo
                || options.bench_keys > 0
                || options.bench_ipc
                || options.keyboard_test;
            let file = options.file.clone();
            let opening = Arc::clone(&state.app);
            std::thread::spawn(move || opening.start(file.as_deref(), demo));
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
                    // Unsaved changes: the UI asks what to do (`close-requested`) and quits
                    // with the `quit` command. The journal keeps the changes in the meantime.
                    if state.app.closing() {
                        let _ = window.emit("close-requested", ());
                        return;
                    }
                    state.app.close_all();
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
        .invoke_handler(
            move |invoke| match workspace::app::command(invoke.message.command()) {
                Some(command) => {
                    dispatch(invoke, command);
                    true
                }
                None => own(invoke),
            },
        )
        .run(context)
        .expect("error while running the app");
    ExitCode::SUCCESS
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
            "--list-instruments" => {
                options.instrument = args.next().map(instruments::Command::List);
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

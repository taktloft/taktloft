// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The desktop app (spike S2, ADR 0004): a Tauri window showing the UI from `ui/`, with the
//! engine in this process. The UI asks for the atlas, a view and columns, and sends edit
//! commands; the answers are the engine's binary messages, passed through Tauri's IPC as raw
//! bytes (`tauri::ipc::Response`), never as JSON.
//!
//! ```text
//! taktloft-desktop [FILE] [--soundfont FILE] [--bench-keys N] [--bench-ipc] [--keyboard-test]
//!                  [--report FILE] [--check-sounds]
//! ```
//!
//! Without a file it shows the demo song. Playback uses the SoundFont given with
//! `--soundfont`, in `TAKTLOFT_SOUNDFONT`, or `sounds/MuseScore_General.sf3` next to the
//! program or in the installer's resource folder (`player::find_soundfont`); it loads in the
//! background while the song opens. `--check-sounds` loads it without opening a window, prints
//! where it came from and how long loading took, and quits. `--bench-keys N` types N fret
//! numbers through the UI's key handler once the first page is up, prints the latencies and quits;
//! `--bench-ipc` times IPC round trips of different sizes; `--keyboard-test` puts the cursor
//! on the first note and reports every key pressed and what it did; `--report`
//! also appends every measurement to a file (handy on Windows, where the app has no console).

// No console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Instant;

use engine::Engine;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Manager as _, State};

struct AppState {
    started: Instant,
    /// Filled by the loading thread; commands wait for it.
    engine: Mutex<Option<Result<Engine, String>>>,
    loaded: Condvar,
    options: Options,
    player: Mutex<player::Session>,
}

#[derive(Clone, Default)]
struct Options {
    file: Option<PathBuf>,
    bench_keys: u32,
    bench_ipc: bool,
    keyboard_test: bool,
    report: Option<PathBuf>,
    soundfont: Option<PathBuf>,
    check_sounds: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    bench_keys: u32,
    bench_ipc: bool,
    keyboard_test: bool,
}

impl AppState {
    /// The engine, once loaded.
    fn engine(&self) -> Result<MutexGuard<'_, Option<Result<Engine, String>>>, String> {
        let mut guard = self.engine.lock().map_err(|e| e.to_string())?;
        while guard.is_none() {
            guard = self.loaded.wait(guard).map_err(|e| e.to_string())?;
        }
        if let Some(Err(error)) = guard.as_ref() {
            return Err(error.clone());
        }
        Ok(guard)
    }

    fn print(&self, line: &str) {
        println!("{line}");
        if let Some(path) = &self.options.report
            && let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
        {
            let _ = writeln!(file, "{line}");
        }
    }
}

fn with_engine<T>(state: &AppState, f: impl FnOnce(&mut Engine) -> T) -> Result<T, String> {
    let mut guard = state.engine()?;
    match guard.as_mut() {
        Some(Ok(engine)) => Ok(f(engine)),
        _ => Err("no engine".into()),
    }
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
fn view(state: State<'_, AppState>, width: f32) -> Result<Response, String> {
    with_engine(&state, |engine| Response::new(engine.view(width)))
}

#[tauri::command(async)]
fn columns(state: State<'_, AppState>, from: usize, to: usize) -> Result<Response, String> {
    with_engine(&state, |engine| Response::new(engine.columns(from..to)))
}

/// Runs on the main thread (no `async`): an edit is short, and this saves a hop to a worker
/// thread and back.
#[tauri::command]
fn edit(state: State<'_, AppState>, request: Request<'_>) -> Result<Response, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("an edit command is raw bytes".into());
    };
    with_engine(&state, |engine| engine.edit(bytes))?
        .map(Response::new)
        .map_err(|e| e.to_string())
}

/// Starts playback at master bar `bar` (0-based). `loop_from..=loop_to` loops those bars.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
fn play(
    state: State<'_, AppState>,
    bar: usize,
    speed: f64,
    metronome: bool,
    count_in: bool,
    loop_from: Option<usize>,
    loop_to: Option<usize>,
) -> Result<(), String> {
    // A copy, so the document stays free for edits while the SoundFont may still be loading.
    let score = with_engine(&state, |engine| engine.document().score().clone())?;
    let settings = player::Settings {
        speed,
        metronome,
        count_in,
        looping: match (loop_from, loop_to) {
            (Some(a), Some(b)) if b >= a => Some(a..b + 1),
            _ => None,
        },
    };
    let mut session = state.player.lock().map_err(|e| e.to_string())?;
    session.play(&score, bar, &settings)
}

#[tauri::command]
fn pause(state: State<'_, AppState>) -> Result<(), String> {
    state.player.lock().map_err(|e| e.to_string())?.pause();
    Ok(())
}

/// Where playback is, as JSON (`player::status_json`).
#[tauri::command]
fn playback(state: State<'_, AppState>) -> Result<String, String> {
    let status = state.player.lock().map_err(|e| e.to_string())?.status();
    with_engine(&state, |engine| {
        player::status_json(status, |bar, offset| engine.playhead_x(bar, offset))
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
    let mut options = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bench-keys" => {
                options.bench_keys = args.next().and_then(|n| n.parse().ok()).unwrap_or(1000);
            }
            "--bench-ipc" => options.bench_ipc = true,
            "--keyboard-test" => options.keyboard_test = true,
            "--report" => options.report = args.next().map(PathBuf::from),
            "--soundfont" => options.soundfont = args.next().map(PathBuf::from),
            "--check-sounds" => options.check_sounds = true,
            _ => options.file = Some(PathBuf::from(arg)),
        }
    }
    options
}

fn load(options: &Options) -> Result<Engine, String> {
    match &options.file {
        Some(path) => {
            let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            Engine::from_gp(&bytes).map_err(|e| e.to_string())
        }
        None => Ok(Engine::demo()),
    }
}

/// `--check-sounds`: loads the SoundFont the app would use, reports it, and fails if it can't.
fn check_sounds(state: &AppState, font: Option<PathBuf>) -> ExitCode {
    let path = font.map_or_else(|| "none".into(), |p| p.display().to_string());
    state.print(&format!("SoundFont: {path}"));
    let started = Instant::now();
    match state.player.lock().unwrap().wait_for_font() {
        Ok(()) => {
            state.print(&format!(
                "loaded in {:.2} s",
                started.elapsed().as_secs_f64()
            ));
            ExitCode::SUCCESS
        }
        Err(error) => {
            state.print(&format!("not usable: {error}"));
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let options = parse_options();
    let context = tauri::generate_context!();
    // Where the installer put the app's resources: next to the program on Windows,
    // /usr/lib/Taktloft from the .deb, inside the AppImage.
    let resources =
        tauri::utils::platform::resource_dir(context.package_info(), &tauri::Env::default()).ok();
    let font = player::find_soundfont(options.soundfont.as_deref(), resources.as_deref());
    let state = AppState {
        started: Instant::now(),
        engine: Mutex::new(None),
        loaded: Condvar::new(),
        player: Mutex::new(player::Session::new(font.clone(), Default::default())),
        options,
    };
    if state.options.check_sounds {
        return check_sounds(&state, font);
    }
    tauri::Builder::default()
        .manage(state)
        .setup(|app| {
            // Open the song while the webview starts.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let state = handle.state::<AppState>();
                let started = Instant::now();
                let engine = load(&state.options);
                if let Ok(engine) = &engine {
                    let timings = engine.open_timings();
                    state.print(&format!(
                        "opened in {:.1} ms (import {:.1} ms, document {:.1} ms), process start + {:.0} ms",
                        started.elapsed().as_secs_f64() * 1000.0,
                        timings.import,
                        timings.document,
                        state.started.elapsed().as_secs_f64() * 1000.0
                    ));
                }
                *state.engine.lock().unwrap() = Some(engine);
                state.loaded.notify_all();
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            config, atlas, view, columns, edit, play, pause, playback, report
        ])
        .run(context)
        .expect("error while running the app");
    ExitCode::SUCCESS
}

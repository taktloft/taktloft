// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Serves the UI (`ui/dist`) and the engine over HTTP on localhost, so the UI can run in a
//! browser: for Playwright tests and measurements in Chromium, the engine of WebView2 on
//! Windows (spike S2, ADR 0004). The desktop app does the same through Tauri's IPC.
//!
//! The API mirrors the app's commands; messages are the engine's binary formats
//! (`engine::protocol`):
//!
//! ```text
//! GET  /api/atlas                  glyph atlas
//! GET  /api/view?width=W           first page: system, offsets, columns to fill W staff spaces
//! GET  /api/columns?from=A&to=B    columns A..B
//! POST /api/tracks?width=W[&tracks=0,2]   show only these tracks (all without the
//!                                  parameter), then a new view as /api/view
//! GET  /api/start                  the file opened at start: {"name": …, "error": null}
//! POST /api/open[?name=N]          a Guitar Pro file's bytes: opens it in place of the song
//!                                  and stops playback; 204, or 422 with {"kind", "detail"};
//!                                  with `--settings-dir`, the mix and plugins saved for a
//!                                  song of that name (and content) come back
//! POST /api/edit                   52-byte edit command → update; while music plays, the
//!                                  edit is heard from the play position on (`Session::recue`,
//!                                  in the background)
//! POST /api/copy                   a selection (binary, `engine::edit`) → copies it into the
//!                                  engine's clipboard; {"text": ASCII tab, "bars": n,
//!                                  "staves": n}, or 400 if there is nothing to copy
//! GET  /api/editor-info            {"maxFret": n}
//! POST /api/inspect                {"cursor": …} or {"selection": …} → what the inspector shows,
//!                                  JSON (`engine::api`; values that differ are "mixed")
//! POST /api/inspect/set            {"target": …, "set": {…}} → update (one undo step); a refusal
//!                                  is 422 with {"problem": code, "detail": text}
//! POST /api/drums                  the drum grid of a track: JSON
//! POST /api/drums/set              one hit set or cleared → update (422 as above)
//! GET  /api/sections               the song's sections: JSON
//! POST /api/play?bar=B&speed=S&metronome=0|1&countIn=0|1[&loopFrom=A&loopTo=B]
//! POST /api/pause
//! GET  /api/mixer                  the mixer of the open song as JSON: {"master":dB,
//!                                  "metronome":dB,
//!                                  "tracks":[{"volume":dB,"pan":-1..1,"mute":false,"solo":false}]};
//!                                  it starts from the file (or what was saved for it) and is
//!                                  reset by /api/open
//! POST /api/mixer?track=N&volume=DB&pan=P&mute=0|1&solo=0|1&master=DB&metronome=DB
//!                                  changes track N (any of the four) and/or the master
//!                                  volume (`master`) and the metronome's (`metronome`; no
//!                                  track needed), heard at once; answers with the mixer as
//!                                  GET does
//! GET  /api/plugins                the installed plugins that can be inserts, scanned in the
//!                                  background the first time: {"scanning":bool,"failed":N,
//!                                  "plugins":[{"key","name","vendor","format","kind"}]}
//! POST /api/plugins/scan           scan again
//! GET  /api/inserts                the plugin inserts of the open song: {"max":8,
//!                                  "missing":["name"…],"master":[…],"tracks":[[{"id","name",
//!                                  "format","bypass","latency","editor","editorOpen"}…]…]};
//!                                  reset by /api/open (`missing`: saved plugins that are no
//!                                  longer installed)
//! POST /api/inserts/add?track=N|master&plugin=KEY[&index=I]   adds a plugin, heard at once
//! POST /api/inserts/remove?id=ID
//! POST /api/inserts/move?id=ID&to=I
//! POST /api/inserts/bypass?id=ID&on=0|1
//! POST /api/inserts/editor?id=ID&open=0|1   the plugin's own window (needs a display)
//! GET  /api/sounds                 what each track plays on, with the kit's state and the
//!                                  instrument plugins to choose from (`Session::sounds_json`)
//! POST /api/sounds/set?track=N&kind=K[&plugin=KEY]   K: auto, soundfont, guitar,
//!                                  guitar-clean, kit or plugin; answers with the sounds
//! POST /api/sounds/editor?track=N&open=0|1   the instrument plugin's own window
//!                                  each answers with the inserts as GET does (400 with a
//!                                  message if the change can't be made)
//! GET  /api/playback               where playback is, with the peak levels since the last
//!                                  poll while playing (JSON, `player::status_json`)
//! POST /api/report?kind=K          JSON measurements from the UI, printed to stdout
//! ```
//!
//! Playback plays on this machine's default audio device, with the SoundFont from
//! `--soundfont` (or where `player::find_soundfont` looks).
//!
//! Plain HTTP/1.1 with keep-alive on the standard library: one thread per connection, the
//! engine behind a mutex. Only for local testing; it binds to 127.0.0.1.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::{Context, Result};
use clap::Parser;
use engine::Engine;

#[derive(Parser)]
#[command(about = "Serves the UI and the engine over HTTP for browser tests")]
struct Args {
    /// A Guitar Pro 5–8 file (.gp5, .gpx, .gp); without one, the demo song.
    file: Option<PathBuf>,
    #[arg(long, default_value_t = 8317)]
    port: u16,
    /// The built UI.
    #[arg(long, default_value = "ui/dist")]
    ui: PathBuf,
    /// SoundFont for playback (default: TAKTLOFT_SOUNDFONT, or sounds/MuseScore_General.sf3)
    #[arg(long)]
    soundfont: Option<PathBuf>,
    /// Drum kit (default: TAKTLOFT_KIT, or sounds/Taktloft_Rock_Kit.zip); loads in the
    /// background; drum tracks play it once it is ready
    #[arg(long)]
    kit: Option<PathBuf>,
    /// Where to cache the list of installed plugins (default: none, scan on every start)
    #[arg(long)]
    plugin_cache: Option<PathBuf>,
    /// Where to keep the mix and plugins of each song (default: nowhere, nothing is saved)
    #[arg(long)]
    settings_dir: Option<PathBuf>,
}

/// What edits and playback tell each other: whether music plays (so an edit has to be cued
/// into it), and the number of the latest edit (so only the latest is cued).
#[derive(Default)]
struct Cueing {
    playing: AtomicBool,
    latest: AtomicU64,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let started = Instant::now();
    let engine = match &args.file {
        Some(path) => {
            let bytes =
                std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
            Engine::from_gp(&bytes)?
        }
        None => Engine::demo(),
    };
    let timings = engine.open_timings();
    println!(
        "opened in {:.1} ms (import {:.1} ms, document {:.1} ms)",
        started.elapsed().as_secs_f64() * 1000.0,
        timings.import,
        timings.document
    );
    let engine = Arc::new(Mutex::new(engine));
    let font = player::find_soundfont(args.soundfont.as_deref(), None);
    let mut session = player::Session::new(font, Default::default());
    session.load_kit(player::find_kit(args.kit.as_deref(), None));
    if let Some(cache) = &args.plugin_cache {
        session.set_plugin_cache(cache.clone());
    }
    if let Some(dir) = &args.settings_dir {
        session.set_settings_dir(dir.clone());
    }
    if let Some(path) = &args.file {
        let path = path.canonicalize().unwrap_or_else(|_| path.clone());
        let key = std::fs::read(&path).ok().map(|bytes| player::SongKey {
            path: path.display().to_string(),
            hash: player::hash_bytes(&bytes),
        });
        session.open_song(engine.lock().unwrap().document().score(), key);
    }
    let session = Arc::new(Mutex::new(session));
    let cueing = Arc::new(Cueing::default());
    let atlas: Arc<Vec<u8>> = Arc::new(layout::glyphs::atlas_package());
    let start: Arc<Option<String>> = Arc::new(args.file.as_ref().map(|path| {
        path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    }));
    let listener = TcpListener::bind(("127.0.0.1", args.port))?;
    println!("serving http://127.0.0.1:{}/", args.port);
    for stream in listener.incoming() {
        let stream = stream?;
        let engine = Arc::clone(&engine);
        let session = Arc::clone(&session);
        let atlas = Arc::clone(&atlas);
        let ui = args.ui.clone();
        let start = Arc::clone(&start);
        let cueing = Arc::clone(&cueing);
        std::thread::spawn(move || {
            if let Err(error) = serve(
                stream,
                &engine,
                &session,
                &cueing,
                &atlas,
                &ui,
                start.as_deref(),
            ) {
                eprintln!("connection: {error:#}");
            }
        });
    }
    Ok(())
}

/// Answers requests on one connection until the browser closes it.
fn serve(
    stream: TcpStream,
    engine: &Arc<Mutex<Engine>>,
    session: &Arc<Mutex<player::Session>>,
    cueing: &Arc<Cueing>,
    atlas: &[u8],
    ui: &Path,
    start: Option<&str>,
) -> Result<()> {
    stream.set_nodelay(true)?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    loop {
        let mut request_line = String::new();
        if reader.read_line(&mut request_line)? == 0 {
            return Ok(());
        }
        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let target = parts.next().unwrap_or("/").to_string();
        let mut length = 0usize;
        loop {
            let mut header = String::new();
            reader.read_line(&mut header)?;
            let header = header.trim_end();
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0u8; length];
        reader.read_exact(&mut body)?;

        let (path, query) = target.split_once('?').unwrap_or((&target, ""));
        let param = |name: &str| -> Option<f64> {
            query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .find(|(key, _)| *key == name)
                .and_then(|(_, value)| value.parse().ok())
        };
        let text_param = |name: &str| -> Option<&str> {
            query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value)
        };
        let (status, content_type, response) = match (method.as_str(), path) {
            ("GET", "/api/atlas") => (200, "application/octet-stream", atlas.to_vec()),
            ("GET", "/api/start") => {
                let json = match start {
                    Some(name) => format!(r#"{{"name":{},"error":null}}"#, json_string(name)),
                    None => r#"{"name":null,"error":null}"#.to_string(),
                };
                (200, "application/json", json.into_bytes())
            }
            ("POST", "/api/open") => match Engine::from_gp(&body) {
                Ok(opened) => {
                    cueing.playing.store(false, Ordering::Relaxed);
                    let key = text_param("name").map(|name| player::SongKey {
                        path: format!("upload:{}", percent_decode(name)),
                        hash: player::hash_bytes(&body),
                    });
                    let mut engine = engine.lock().unwrap();
                    engine.replace(opened);
                    session
                        .lock()
                        .unwrap()
                        .open_song(engine.document().score(), key);
                    (204, "text/plain", Vec::new())
                }
                Err(error) => {
                    let json = format!(
                        r#"{{"kind":"unsupported","detail":{}}}"#,
                        json_string(&error.to_string())
                    );
                    (422, "application/json", json.into_bytes())
                }
            },
            ("POST", "/api/tracks") => {
                let width = param("width").unwrap_or(200.0) as f32;
                let tracks = text_param("tracks").map(|list| {
                    list.split(',')
                        .filter_map(|t| t.parse().ok())
                        .collect::<Vec<usize>>()
                });
                let mode = if param("page") == Some(1.0) {
                    engine::ViewMode::Page
                } else {
                    engine::ViewMode::Horizontal
                };
                let mut engine = engine.lock().unwrap();
                engine.show_tracks(tracks);
                (200, "application/octet-stream", engine.view(width, mode))
            }
            ("GET", "/api/view") => {
                let width = param("width").unwrap_or(200.0) as f32;
                let mode = if param("page") == Some(1.0) {
                    engine::ViewMode::Page
                } else {
                    engine::ViewMode::Horizontal
                };
                let message = engine.lock().unwrap().view(width, mode);
                (200, "application/octet-stream", message)
            }
            ("GET", "/api/columns") => {
                let from = param("from").unwrap_or(0.0) as usize;
                let to = param("to").unwrap_or(0.0) as usize;
                let message = engine.lock().unwrap().columns(from..to);
                (200, "application/octet-stream", message)
            }
            ("POST", "/api/edit") => match engine.lock().unwrap().edit(&body) {
                Ok(message) => {
                    if cueing.playing.load(Ordering::Relaxed) {
                        cue_edit(engine, session, cueing);
                    }
                    (200, "application/octet-stream", message)
                }
                Err(error) => (400, "text/plain", error.to_string().into_bytes()),
            },
            // Editing (M2)
            ("POST", "/api/copy") => match engine.lock().unwrap().copy(&body) {
                Ok(json) => (200, "application/json", json.into_bytes()),
                Err(error) => (400, "text/plain", error.to_string().into_bytes()),
            },
            ("GET", "/api/editor-info") => {
                (200, "application/json", engine::editor_info().into_bytes())
            }
            ("POST", "/api/inspect") => json_answer(
                engine
                    .lock()
                    .unwrap()
                    .inspect(&String::from_utf8_lossy(&body)),
            ),
            ("POST", "/api/inspect/set") => {
                let result = engine
                    .lock()
                    .unwrap()
                    .inspect_set(&String::from_utf8_lossy(&body));
                write_answer(result, engine, session, cueing)
            }
            ("POST", "/api/drums") => json_answer(
                engine
                    .lock()
                    .unwrap()
                    .drum_grid(&String::from_utf8_lossy(&body)),
            ),
            ("POST", "/api/drums/set") => {
                let result = engine
                    .lock()
                    .unwrap()
                    .drum_grid_set(&String::from_utf8_lossy(&body));
                write_answer(result, engine, session, cueing)
            }
            ("GET", "/api/sections") => (
                200,
                "application/json",
                engine.lock().unwrap().sections().into_bytes(),
            ),
            ("POST", "/api/play") => {
                let bar = param("bar").unwrap_or(0.0) as usize;
                let settings = player::settings_from(param);
                let score = engine.lock().unwrap().document().score().clone();
                match session.lock().unwrap().play(&score, bar, &settings) {
                    Ok(()) => {
                        cueing.playing.store(true, Ordering::Relaxed);
                        (204, "text/plain", Vec::new())
                    }
                    Err(error) => (500, "text/plain", error.into_bytes()),
                }
            }
            ("GET", "/api/mixer") => {
                let engine = engine.lock().unwrap();
                let json = session
                    .lock()
                    .unwrap()
                    .mixer(engine.document().score())
                    .to_json();
                (200, "application/json", json.into_bytes())
            }
            ("POST", "/api/mixer") => {
                let (track, update) = player::update_from(param);
                let engine = engine.lock().unwrap();
                let score = engine.document().score();
                let mut session = session.lock().unwrap();
                session.set_mixer(score, track, &update);
                let json = session.mixer(score).to_json();
                (200, "application/json", json.into_bytes())
            }
            ("GET", "/api/plugins") => {
                let json = session.lock().unwrap().plugins_json();
                (200, "application/json", json.into_bytes())
            }
            ("POST", "/api/plugins/scan") => {
                session.lock().unwrap().rescan_plugins();
                (204, "text/plain", Vec::new())
            }
            ("GET", "/api/inserts") => {
                let engine = engine.lock().unwrap();
                let json = session
                    .lock()
                    .unwrap()
                    .inserts_json(engine.document().score());
                (200, "application/json", json.into_bytes())
            }
            ("POST", p) if p.starts_with("/api/inserts/") => {
                let id = param("id").map(|v| v as u64).unwrap_or(0);
                let engine = engine.lock().unwrap();
                let score = engine.document().score();
                let mut session = session.lock().unwrap();
                let result: Result<(), String> = match &p["/api/inserts/".len()..] {
                    "add" => {
                        let track = match text_param("track") {
                            Some("master") => None,
                            _ => Some(param("track").unwrap_or(0.0) as usize),
                        };
                        let key = text_param("plugin").map(percent_decode).unwrap_or_default();
                        session
                            .add_insert(score, track, param("index").map(|i| i as usize), &key)
                            .map(|_| ())
                    }
                    "remove" => session
                        .remove_insert(id)
                        .then_some(())
                        .ok_or_else(|| "no such insert".to_string()),
                    "move" => session
                        .move_insert(id, param("to").unwrap_or(0.0) as usize)
                        .then_some(())
                        .ok_or_else(|| "no such insert".to_string()),
                    "bypass" => session
                        .set_insert_bypass(id, param("on").is_some_and(|v| v != 0.0))
                        .then_some(())
                        .ok_or_else(|| "no such insert".to_string()),
                    "editor" => {
                        session.set_insert_editor(id, param("open").is_some_and(|v| v != 0.0))
                    }
                    _ => Err("unknown request".to_string()),
                };
                match result {
                    Ok(()) => {
                        let json = session.inserts_json(score);
                        (200, "application/json", json.into_bytes())
                    }
                    Err(message) => (400, "text/plain", message.into_bytes()),
                }
            }
            // Sounds and instruments (M2)
            ("GET", "/api/sounds") => {
                let engine = engine.lock().unwrap();
                let json = session
                    .lock()
                    .unwrap()
                    .sounds_json(engine.document().score());
                (200, "application/json", json.into_bytes())
            }
            ("POST", p) if p.starts_with("/api/sounds/") => {
                let track = param("track").unwrap_or(0.0) as usize;
                let engine = engine.lock().unwrap();
                let score = engine.document().score();
                let mut session = session.lock().unwrap();
                let result: Result<(), String> = match &p["/api/sounds/".len()..] {
                    "set" => {
                        let kind = text_param("kind").unwrap_or("auto");
                        let key = text_param("plugin").map(percent_decode);
                        match player::SoundChoice::parse(kind, key.as_deref()) {
                            Some(choice) => session.set_track_sound(score, track, choice),
                            None => Err(format!("unknown sound {kind:?}")),
                        }
                    }
                    "editor" => {
                        session.set_sound_editor(track, param("open").is_some_and(|v| v != 0.0))
                    }
                    _ => Err("unknown request".to_string()),
                };
                match result {
                    Ok(()) => {
                        let json = session.sounds_json(score);
                        (200, "application/json", json.into_bytes())
                    }
                    Err(message) => (400, "text/plain", message.into_bytes()),
                }
            }
            ("POST", "/api/pause") => {
                cueing.playing.store(false, Ordering::Relaxed);
                session.lock().unwrap().pause();
                (204, "text/plain", Vec::new())
            }
            ("GET", "/api/playback") => {
                let (status, meters) = {
                    let mut session = session.lock().unwrap();
                    (session.status(), session.meters())
                };
                if status == player::Status::Stopped {
                    cueing.playing.store(false, Ordering::Relaxed);
                }
                let engine = engine.lock().unwrap();
                let json = player::status_json(
                    status,
                    |bar, offset| engine.playhead_x(bar, offset),
                    meters.as_ref(),
                );
                (200, "application/json", json.into_bytes())
            }
            ("POST", "/api/report") => {
                let kind = query.strip_prefix("kind=").unwrap_or("report");
                println!("report {kind} {}", String::from_utf8_lossy(&body));
                (204, "text/plain", Vec::new())
            }
            ("GET", _) => match static_file(ui, path) {
                Some((content_type, bytes)) => (200, content_type, bytes),
                None => (404, "text/plain", b"not found".to_vec()),
            },
            _ => (405, "text/plain", Vec::new()),
        };
        let head = format!(
            "HTTP/1.1 {status} {}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: keep-alive\r\n\r\n",
            if status < 300 { "OK" } else { "Error" },
            response.len()
        );
        writer.write_all(head.as_bytes())?;
        writer.write_all(&response)?;
        writer.flush()?;
    }
}

// ---- Editing (M2) ------------------------------------------------------------------------

type Answer = (u16, &'static str, Vec<u8>);

/// The text answer of a read of the editor panels' API: JSON, or why not.
fn json_answer(result: Result<String, engine::Error>) -> Answer {
    match result {
        Ok(json) => (200, "application/json", json.into_bytes()),
        Err(error) => error_answer(&error),
    }
}

/// A refusal is 422 with `{"problem": code, "detail": text}`; a bad request 400.
fn error_answer(error: &engine::Error) -> Answer {
    match error {
        engine::Error::Rejected(problem, detail) => (
            422,
            "application/json",
            format!(
                "{{\"problem\":{},\"detail\":{}}}",
                *problem as u32,
                json_string(detail)
            )
            .into_bytes(),
        ),
        other => (400, "text/plain", other.to_string().into_bytes()),
    }
}

/// The answer to a write of the editor panels' API: the update; while music plays, the change
/// is heard from the play position on.
fn write_answer(
    result: Result<Vec<u8>, engine::Error>,
    engine: &Arc<Mutex<Engine>>,
    session: &Arc<Mutex<player::Session>>,
    cueing: &Arc<Cueing>,
) -> Answer {
    match result {
        Ok(message) => {
            if cueing.playing.load(Ordering::Relaxed) {
                cue_edit(engine, session, cueing);
            }
            (200, "application/octet-stream", message)
        }
        Err(error) => error_answer(&error),
    }
}

/// Cues the song as it is now into the music that plays, on another thread: the edit's
/// answer doesn't wait for the compile, and when edits come faster than it runs, only the
/// latest is compiled.
fn cue_edit(
    engine: &Arc<Mutex<Engine>>,
    session: &Arc<Mutex<player::Session>>,
    cueing: &Arc<Cueing>,
) {
    let number = cueing.latest.fetch_add(1, Ordering::SeqCst) + 1;
    let (engine, session, cueing) = (Arc::clone(engine), Arc::clone(session), Arc::clone(cueing));
    std::thread::spawn(move || {
        let mut session = session.lock().unwrap();
        if cueing.latest.load(Ordering::SeqCst) != number {
            return;
        }
        let score = engine.lock().unwrap().document().score().clone();
        let started = Instant::now();
        match session.recue(&score) {
            Ok(true) => println!(
                "edit cued into the music in {:.1} ms",
                started.elapsed().as_secs_f64() * 1000.0
            ),
            Ok(false) => {}
            Err(error) => eprintln!("cueing the edit: {error}"),
        }
    });
}

/// A query value with its `%XX` escapes resolved.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `text` as a JSON string.
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A file from the built UI. Paths with `..` are refused.
fn static_file(ui: &Path, path: &str) -> Option<(&'static str, Vec<u8>)> {
    let relative = path.trim_start_matches('/');
    let relative = if relative.is_empty() {
        "index.html"
    } else {
        relative
    };
    if relative
        .split('/')
        .any(|part| part == ".." || part.is_empty())
    {
        return None;
    }
    let content_type = match Path::new(relative).extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        _ => "application/octet-stream",
    };
    std::fs::read(ui.join(relative))
        .ok()
        .map(|bytes| (content_type, bytes))
}

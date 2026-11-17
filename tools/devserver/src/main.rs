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
//! POST /api/open                   a Guitar Pro file's bytes: opens it in place of the song
//!                                  and stops playback; 204, or 422 with {"kind", "detail"}
//! POST /api/edit                   52-byte edit command → update
//! POST /api/play?bar=B&speed=S&metronome=0|1&countIn=0|1[&loopFrom=A&loopTo=B]
//! POST /api/pause
//! GET  /api/mixer                  the mixer of the open song as JSON: {"master":dB,
//!                                  "tracks":[{"volume":dB,"pan":-1..1,"mute":false,"solo":false}]};
//!                                  it starts from the file and is reset by /api/open
//! POST /api/mixer?track=N&volume=DB&pan=P&mute=0|1&solo=0|1&master=DB
//!                                  changes track N (any of the four) and/or the master
//!                                  volume (`master`, no track needed), heard at once; answers
//!                                  with the mixer as GET does
//! GET  /api/playback               where playback is (JSON, `player::status_json`)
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
    let session = Arc::new(Mutex::new(player::Session::new(font, Default::default())));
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
        std::thread::spawn(move || {
            if let Err(error) = serve(stream, &engine, &session, &atlas, &ui, start.as_deref()) {
                eprintln!("connection: {error:#}");
            }
        });
    }
    Ok(())
}

/// Answers requests on one connection until the browser closes it.
fn serve(
    stream: TcpStream,
    engine: &Mutex<Engine>,
    session: &Mutex<player::Session>,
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
                    {
                        let mut session = session.lock().unwrap();
                        session.pause();
                        session.reset_mixer();
                    }
                    engine.lock().unwrap().replace(opened);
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
                Ok(message) => (200, "application/octet-stream", message),
                Err(error) => (400, "text/plain", error.to_string().into_bytes()),
            },
            ("POST", "/api/play") => {
                let bar = param("bar").unwrap_or(0.0) as usize;
                let settings = player::settings_from(param);
                let score = engine.lock().unwrap().document().score().clone();
                match session.lock().unwrap().play(&score, bar, &settings) {
                    Ok(()) => (204, "text/plain", Vec::new()),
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
            ("POST", "/api/pause") => {
                session.lock().unwrap().pause();
                (204, "text/plain", Vec::new())
            }
            ("GET", "/api/playback") => {
                let status = session.lock().unwrap().status();
                let engine = engine.lock().unwrap();
                let json =
                    player::status_json(status, |bar, offset| engine.playhead_x(bar, offset));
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

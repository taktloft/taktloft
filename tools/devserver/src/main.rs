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
//! GET  /api/view?width=W[&page=1][&keep=G]  first page: system, offsets, columns to fill W
//!                                  staff spaces; with `keep`, the UI still holds view G of
//!                                  this song: no reset if it is current (`Engine::resume`)
//! GET  /api/columns?from=A&to=B    columns A..B
//! POST /api/tracks?width=W[&tracks=0,2]   show only these tracks (all without the
//!                                  parameter), then a new view as /api/view
//! GET  /api/start                  the song opened at start: {"name": …, "error": null,
//!                                  "restored": bool, "restored_songs": n,
//!                                  "missing": [names]}. Without a file (and `--demo`) the
//!                                  window starts with no songs: the UI shows the start page
//! GET  /api/last-session           the songs of the last session (`--session-dir`) that can
//!                                  be restored: {"songs": [{"name","kind","unsaved"}]}
//! POST /api/songs/restore          restores them in tabs: the tabs, plus "missing": [names]
//! POST /api/songs/demo             the demo song in a new tab: the tabs
//! POST /api/songs/new?track=T      a new song in a new tab; the body: the user's default
//!                                  stylesheet (JSON), or empty: the tabs
//! GET  /api/recent                 the songs opened or saved last (`--session-dir`):
//!                                  [{"path","name","folder","opened","exists"}]
//! POST /api/recent/forget?path=P   takes P out of the list; answers with the list
//! POST /api/open-recent?path=P     opens P, if it is in the list (404 otherwise; 422 as
//!                                  /api/open)
//! POST /api/open[?name=N&discard=1] a Taktloft or Guitar Pro file's bytes: opens it in place
//!                                  of the song and stops playback; 204, 409 with {"kind":
//!                                  "unsaved"} if the song has unsaved changes and `discard`
//!                                  isn't 1, or 422 with {"kind", "detail"} ("newer": made by a
//!                                  newer version); with `--settings-dir`, the mix and plugins
//!                                  saved for a Guitar Pro song of that name (and content)
//!                                  come back (the one-time migration)
//! GET  /api/song                   the open song: {"id","name","file","imported","dirty"}
//! POST /api/save[?name=N]          saves the song (the equivalent of the save dialog): to its
//!                                  own file, else to `--save-dir`/N (the extension is made
//!                                  `.tlft`; a Guitar Pro file is never written to). 409 with
//!                                  {"needsName":true,"suggest":"…"} if a name is needed. The
//!                                  answer is the file's bytes with `X-Taktloft-Name`, so a
//!                                  browser can download it too; 422 {"detail"} on failure
//! GET  /api/session                {"song": …, "view": {…}|null}: what the UI keeps of the view
//! POST /api/view-state             JSON: the view (mode, zoom, scroll, cursor, shown tracks) to
//!                                  remember in the session
//! POST /api/edit                   52-byte edit command → update; while music plays, the
//!                                  edit is heard from the play position on (`Session::recue`,
//!                                  in the background)
//! POST /api/copy                   a selection (binary, `engine::edit`) → copies it into the
//!                                  engine's clipboard; {"text": ASCII tab, "bars": n,
//!                                  "staves": n, "kinds": [..], "pieces": [..]}, or 400 if
//!                                  there is nothing to copy
//! GET  /api/editor-info            {"maxFret": n, "nativeExtension": "taktloft"}
//! POST /api/inspect                {"cursor": …} or {"selection": …} → what the inspector shows,
//!                                  JSON (`engine::api`; values that differ are "mixed")
//! POST /api/inspect/set            {"target": …, "set": {…}} → update (one undo step); a refusal
//!                                  is 422 with {"problem": code, "detail": text}
//! POST /api/drums                  the drum grid of a track: JSON
//! POST /api/drums/set              one hit set or cleared → update (422 as above)
//! POST /api/drums/write            several hits set or cleared, one undo step → update
//! GET  /api/automation             the volume and pan lanes: JSON (`engine::Engine::automation`)
//! POST /api/automation/set         {"op": "add"|"set"|"put"|"remove", …} → update (one undo
//!                                  step; 422 as above); music that plays is cued again
//! GET  /api/sections               the song's sections: JSON
//! POST /api/play?bar=B[&beat=ID|&offset=O]&speed=S&metronome=0|1&countIn=0|1[&loopFrom=A&loopTo=B]
//!                                  plays from master bar B (0-based): from beat ID of it
//!                                  (its first pass), or O whole notes into it
//! POST /api/pause
//! GET  /api/beat-at?bar=B&offset=O&staff=ID&voice=V   the beat of that voice that plays O
//!                                  whole notes into bar B: {"beat":"ID"} or {"beat":null}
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
//!                                  "format","bypass","latency","editor","editorOpen","amp"}…]…]}
//!                                  (the built-in amp: format "built-in", its settings in
//!                                  "amp", see `AmpSettings::to_json`);
//!                                  reset by /api/open (`missing`: saved plugins that are no
//!                                  longer installed)
//! POST /api/inserts/add?track=N|master&plugin=KEY[&index=I]   adds a plugin (`builtin:amp`:
//!                                  the built-in amp), heard at once
//! POST /api/inserts/remove?id=ID
//! POST /api/inserts/move?id=ID&to=I
//! POST /api/inserts/bypass?id=ID&on=0|1
//! POST /api/inserts/editor?id=ID&open=0|1   the plugin's own window (needs a display)
//! POST /api/inserts/amp?id=ID[&preset=P][&gain=G&volume=DB&bass=B&middle=M&treble=T][&commit=0|1]
//!                                  sets the built-in amp: a preset (clean, crunch, high-gain,
//!                                  bass; with its own knobs unless knobs come too) and knobs
//!                                  (dials 0–10, volume in dB); one undo step unless
//!                                  `commit=0` (a preview while a knob is dragged)
//! GET  /api/sounds                 what each track plays on, with the kit's state and the
//!                                  instrument plugins to choose from (`Session::sounds_json`)
//! POST /api/sounds/set?track=N&kind=K[&plugin=KEY]   K: auto, soundfont, guitar (the DI
//!                                  guitar; `guitar-clean` is read as it), kit or plugin;
//!                                  answers with the sounds
//! POST /api/sounds/editor?track=N&open=0|1   the instrument plugin's own window
//! POST /api/sounds/restore         loads the song's instrument plugins that weren't installed
//!                                  when it opened (after a download)
//!                                  each answers with the inserts as GET does (400 with a
//!                                  message if the change can't be made)
//! GET  /api/downloads              the free instruments on offer (#383; only with
//!                                  `--plugin-dir` or `--fake-downloads`, else none):
//!                                  {"scanning":bool,"offers":[{"id","name","installed","key",
//!                                  "ask","state","done","total","error",…}]}
//!                                  (`downloads::Downloads::to_json`)
//! POST /api/downloads/start?id=ID  starts downloading; once installed, the plugins are scanned
//!                                  again
//! POST /api/downloads/cancel?id=ID
//! POST /api/downloads/remove?id=ID
//! POST /api/downloads/answer?id=ID&answer=ask|later|never   what was said when asked at start
//!                                  each answers with the offers as GET does (400 with a
//!                                  message if it can't be done)
//! POST /api/export?format=F&…&name=N  starts an audio export of the open song (the parameters
//!                                  of `player::export::request_from`) into the save folder's
//!                                  `export` (N: the file name, without extension); the music
//!                                  stops. 202, or 409 while one runs
//! GET  /api/export/status          how it goes (JSON, `player::export::Job::status_json`)
//! POST /api/export/cancel          stops it; its files are removed
//! GET  /api/export/file?n=I        file I of the finished export, with `X-Taktloft-Name`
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
use workspace::{Error as SaveError, LastSession, RecentFiles, SessionDir, Tabs, Workspace};

#[derive(Parser)]
#[command(about = "Serves the UI and the engine over HTTP for browser tests")]
struct Args {
    /// A Taktloft or Guitar Pro 5–8 file (.tlft, .gp5, .gpx, .gp); without one, the start page
    /// (or the demo song with `--demo`).
    file: Option<PathBuf>,
    /// Without a file: start with the demo song open instead of the start page (tests,
    /// screenshots). The UI does the same for `?demo` in the page's address.
    #[arg(long)]
    demo: bool,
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
    /// Where the old per-song settings of Guitar Pro files are (the mix and plugins saved
    /// before the native format); read once when such a file is opened (default: nowhere)
    #[arg(long)]
    settings_dir: Option<PathBuf>,
    /// Taktloft's own plugin folder: scanned besides the standard folders, and where free
    /// instruments are downloaded to (#383). Without it (and `--fake-downloads`), nothing is
    /// offered
    #[arg(long)]
    plugin_dir: Option<PathBuf>,
    /// Pretend to download (browser tests): progress over three seconds, then the instrument
    /// counts as installed, without files and without a plugin to load
    #[arg(long)]
    fake_downloads: bool,
    /// Where the autosave journal and the session (open song, view) are kept; without it,
    /// nothing is restored after a restart
    #[arg(long)]
    session_dir: Option<PathBuf>,
    /// Where "save" puts songs that have no file yet (default: the session folder's `saved`,
    /// else the system's temporary folder)
    #[arg(long)]
    save_dir: Option<PathBuf>,
}

/// What the server knows besides the song.
struct Shared {
    session: Option<SessionDir>,
    /// Free instruments for Taktloft's own plugin folder.
    downloads: downloads::Downloads,
    settings_dir: Option<PathBuf>,
    save_dir: PathBuf,
    /// What happened at start, for `/api/start`.
    start: Mutex<StartInfo>,
    /// The songs of the window apart from the one in front (`engine`). Taken before the song
    /// for anything that changes which song is in front.
    tabs: Mutex<Tabs>,
    /// The songs of the last session the start page offers, until they are restored.
    last: Mutex<LastSession>,
    /// The songs opened or saved last (in the session folder; none without one).
    recent: Option<RecentFiles>,
    /// The audio export running or done last.
    export: Mutex<Option<player::export::Job>>,
}

#[derive(Default)]
struct StartInfo {
    name: Option<String>,
    /// A problem opening the file given at start (JSON), or why it wasn't opened.
    error: Option<String>,
    restored: bool,
    /// How many songs came back with unsaved changes.
    restored_songs: usize,
    missing: Vec<String>,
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
    let session_dir = args.session_dir.clone().map(SessionDir::new);
    let mut start_info = StartInfo::default();
    // Nothing comes back on its own: the start page offers the last session's songs.
    let last = session_dir
        .as_ref()
        .map(SessionDir::last_session)
        .unwrap_or_default();
    let recent = session_dir
        .as_ref()
        .map(|dir| RecentFiles::new(dir.path().join("recent.json")));
    let (mut workspace, tabs) = match &args.file {
        Some(path) => {
            let path = path.canonicalize().unwrap_or_else(|_| path.clone());
            start_info.name = Some(file_name(&path));
            let bytes =
                std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
            let opened = Workspace::open(&bytes, &path, session_dir.as_ref())?;
            if let Some(recent) = &recent {
                let _ = recent.remember(&path);
            }
            let tabs = Tabs::new(&opened);
            (opened, tabs)
        }
        None if args.demo => {
            let demo = Workspace::demo(session_dir.as_ref());
            let tabs = Tabs::new(&demo);
            (demo, tabs)
        }
        None => (placeholder(), Tabs::empty()),
    };
    let timings = workspace.open_timings();
    println!(
        "opened in {:.1} ms (import {:.1} ms, document {:.1} ms)",
        started.elapsed().as_secs_f64() * 1000.0,
        timings.import,
        timings.document
    );
    let font = player::find_soundfont(args.soundfont.as_deref(), None);
    let mut session = player::Session::new(font, Default::default());
    session.load_kit(player::find_kit(args.kit.as_deref(), None));
    if let Some(cache) = &args.plugin_cache {
        session.set_plugin_cache(cache.clone());
    }
    // "Don't ask again" is kept in the session folder (nowhere without one).
    let answers = session_dir.as_ref().map(|d| d.path().join("downloads.tsv"));
    let downloads = match (&args.plugin_dir, args.fake_downloads) {
        (dir, true) => downloads::Downloads::fake(
            dir.clone()
                .unwrap_or_else(|| std::env::temp_dir().join("taktloft-fake-plugins")),
            answers,
        ),
        (Some(dir), false) => {
            session.set_own_plugin_folder(dir.clone());
            downloads::Downloads::new(dir.clone(), answers)
        }
        (None, false) => downloads::Downloads::none(),
    };
    workspace.open_in_player(&mut session, args.settings_dir.as_deref(), None);
    let engine = Arc::new(Mutex::new(workspace));
    let session = Arc::new(Mutex::new(session));
    let cueing = Arc::new(Cueing::default());
    let atlas: Arc<Vec<u8>> = Arc::new(layout::glyphs::atlas_package());
    let save_dir = args.save_dir.clone().unwrap_or_else(|| {
        session_dir
            .as_ref()
            .map_or_else(std::env::temp_dir, |d| d.path().join("saved"))
    });
    let shared = Arc::new(Shared {
        session: session_dir,
        downloads,
        settings_dir: args.settings_dir.clone(),
        save_dir,
        start: Mutex::new(start_info),
        tabs: Mutex::new(tabs),
        last: Mutex::new(last),
        recent,
        export: Mutex::new(None),
    });
    let listener = TcpListener::bind(("127.0.0.1", args.port))?;
    println!("serving http://127.0.0.1:{}/", args.port);
    for stream in listener.incoming() {
        let stream = stream?;
        let engine = Arc::clone(&engine);
        let session = Arc::clone(&session);
        let atlas = Arc::clone(&atlas);
        let ui = args.ui.clone();
        let shared = Arc::clone(&shared);
        let cueing = Arc::clone(&cueing);
        std::thread::spawn(move || {
            if let Err(error) = serve(stream, &engine, &session, &cueing, &atlas, &ui, &shared) {
                eprintln!("connection: {error:#}");
            }
        });
    }
    Ok(())
}

/// Answers requests on one connection until the browser closes it.
fn serve(
    stream: TcpStream,
    engine: &Arc<Mutex<Workspace>>,
    session: &Arc<Mutex<player::Session>>,
    cueing: &Arc<Cueing>,
    atlas: &[u8],
    ui: &Path,
    shared: &Shared,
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
                let start = shared.start.lock().unwrap();
                let json = format!(
                    r#"{{"name":{},"error":{},"restored":{},"restored_songs":{},"missing":[{}]}}"#,
                    start.name.as_deref().map_or("null".into(), json_string),
                    start.error.as_deref().unwrap_or("null"),
                    start.restored,
                    start.restored_songs,
                    start
                        .missing
                        .iter()
                        .map(|m| json_string(m))
                        .collect::<Vec<_>>()
                        .join(",")
                );
                (200, "application/json", json.into_bytes())
            }
            ("POST", "/api/open") => {
                let name = text_param("name").map(percent_decode).unwrap_or_default();
                open_song(engine, session, cueing, shared, &name, &body)
            }
            ("GET", "/api/last-session") => {
                let songs = match &shared.session {
                    Some(dir) => shared.last.lock().unwrap().json(dir),
                    None => serde_json::Value::Array(Vec::new()),
                };
                let json = serde_json::json!({ "songs": songs }).to_string();
                (200, "application/json", json.into_bytes())
            }
            ("GET", "/api/recent") => (200, "application/json", recent_json(shared)),
            ("POST", "/api/recent/forget") => {
                let path = text_param("path").map(percent_decode).unwrap_or_default();
                if let Some(recent) = &shared.recent {
                    let _ = recent.forget(Path::new(&path));
                }
                (200, "application/json", recent_json(shared))
            }
            ("POST", "/api/open-recent") => {
                let path = text_param("path").map(percent_decode).unwrap_or_default();
                open_recent(engine, session, cueing, shared, Path::new(&path))
            }
            // Tabs: the songs of the window
            ("GET", "/api/songs") => {
                let tabs = shared.tabs.lock().unwrap();
                let json = tabs.json(&engine.lock().unwrap());
                (200, "application/json", json.into_bytes())
            }
            ("POST", p) if p.starts_with("/api/songs/") => {
                let id = text_param("id").map(percent_decode).unwrap_or_default();
                let track = text_param("track")
                    .map(percent_decode)
                    .unwrap_or_else(|| "Guitar".into());
                let discard = param("discard") == Some(1.0);
                let to = param("to").map(|t| t as usize);
                // A new song: the user's default stylesheet (JSON) in the body, if any.
                let stylesheet = String::from_utf8_lossy(&body).into_owned();
                let stylesheet = (!stylesheet.trim().is_empty()).then_some(stylesheet.as_str());
                song_tab(
                    engine,
                    session,
                    cueing,
                    shared,
                    &p["/api/songs/".len()..],
                    (&id, &track, discard, to, stylesheet),
                )
            }
            ("GET", "/api/song") => (
                200,
                "application/json",
                engine.lock().unwrap().info_json().into_bytes(),
            ),
            ("POST", "/api/save") => save_song(engine, session, shared, text_param("name")),
            ("GET", "/api/session") => {
                let engine = engine.lock().unwrap();
                let view = engine
                    .view_state()
                    .map_or("null".to_string(), |v| v.to_string());
                let json = format!(r#"{{"song":{},"view":{view}}}"#, engine.info_json());
                (200, "application/json", json.into_bytes())
            }
            ("POST", "/api/view-state") => {
                match serde_json::from_slice::<serde_json::Value>(&body) {
                    Ok(view) => {
                        engine.lock().unwrap().set_view(view);
                        (204, "text/plain", Vec::new())
                    }
                    Err(error) => (400, "text/plain", error.to_string().into_bytes()),
                }
            }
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
                let message = match param("keep") {
                    Some(generation) => {
                        engine
                            .lock()
                            .unwrap()
                            .resume(generation as u32, width, mode)
                    }
                    None => engine.lock().unwrap().view(width, mode),
                };
                (200, "application/octet-stream", message)
            }
            ("GET", "/api/columns") => {
                let from = param("from").unwrap_or(0.0) as usize;
                let to = param("to").unwrap_or(0.0) as usize;
                let message = engine.lock().unwrap().columns(from..to);
                (200, "application/octet-stream", message)
            }
            ("POST", "/api/edit") => {
                // The song is let go before the amps are synced (that takes it again).
                let edited = engine.lock().unwrap().edit(&body);
                edit_answer(engine, session, cueing, edited)
            }
            // Editing (M2)
            ("POST", "/api/copy") => match engine.lock().unwrap().copy(&body) {
                Ok(json) => (200, "application/json", json.into_bytes()),
                Err(error) => (400, "text/plain", error.to_string().into_bytes()),
            },
            ("GET", "/api/editor-info") => {
                (200, "application/json", engine::editor_info().into_bytes())
            }
            ("GET", "/api/lyrics") => (
                200,
                "application/json",
                engine.lock().unwrap().lyrics_text().into_bytes(),
            ),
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
            ("POST", "/api/drums/write") => {
                let result = engine
                    .lock()
                    .unwrap()
                    .drum_grid_write(&String::from_utf8_lossy(&body));
                write_answer(result, engine, session, cueing)
            }
            ("GET", "/api/automation") => (
                200,
                "application/json",
                engine.lock().unwrap().automation().into_bytes(),
            ),
            ("POST", "/api/automation/set") => {
                let result = engine
                    .lock()
                    .unwrap()
                    .automation_set(&String::from_utf8_lossy(&body));
                write_answer(result, engine, session, cueing)
            }
            ("GET", "/api/overview") => (
                200,
                "application/json",
                engine.lock().unwrap().overview().into_bytes(),
            ),
            ("GET", "/api/sections") => (
                200,
                "application/json",
                engine.lock().unwrap().sections().into_bytes(),
            ),
            ("POST", "/api/play") => {
                let bar = param("bar").unwrap_or(0.0) as usize;
                let settings = player::settings_from(param);
                let (score, onset) = {
                    let engine = engine.lock().unwrap();
                    let onset = text_param("beat")
                        .and_then(model::Id::parse)
                        .and_then(|beat| engine.engine.beat_onset(bar, beat));
                    (engine.document().score().clone(), onset)
                };
                let from = player::PlayFrom {
                    bar,
                    offset: onset.or_else(|| param("offset")).unwrap_or(0.0),
                    occurrence: None,
                };
                match session.lock().unwrap().play(&score, from, &settings) {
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
            ("POST", "/api/inserts/amp") => {
                let id = param("id").map(|v| v as u64).unwrap_or(0);
                let preset = text_param("preset").map(percent_decode);
                let commit = param("commit").is_none_or(|v| v != 0.0);
                match amp_change(engine, session, id, preset.as_deref(), &param, commit) {
                    Ok(json) => (200, "application/json", json.into_bytes()),
                    Err(message) => (400, "text/plain", message.into_bytes()),
                }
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
                    "restore" => {
                        session.restore_missing_sounds(score);
                        Ok(())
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
            ("GET", "/api/downloads") => {
                let json = downloads_json(&shared.downloads, session);
                (200, "application/json", json.into_bytes())
            }
            ("POST", p) if p.starts_with("/api/downloads/") => {
                let downloads = &shared.downloads;
                let id = text_param("id").map(percent_decode).unwrap_or_default();
                let result = match &p["/api/downloads/".len()..] {
                    "start" => {
                        let session = Arc::clone(session);
                        downloads.start(&id, move || session.lock().unwrap().rescan_plugins())
                    }
                    "cancel" => {
                        downloads.cancel(&id);
                        Ok(())
                    }
                    "remove" => downloads.remove(&id).map(|()| {
                        session.lock().unwrap().rescan_plugins();
                    }),
                    "answer" => match text_param("answer").and_then(downloads::Answer::parse) {
                        Some(answer) => downloads.answer(&id, answer),
                        None => Err("unknown answer".to_string()),
                    },
                    _ => Err("unknown request".to_string()),
                };
                match result {
                    Ok(()) => {
                        let json = downloads_json(downloads, session);
                        (200, "application/json", json.into_bytes())
                    }
                    Err(message) => (400, "text/plain", message.into_bytes()),
                }
            }
            ("GET", "/api/beat-at") => {
                let beat = text_param("staff")
                    .and_then(model::Id::parse)
                    .and_then(|staff| {
                        engine.lock().unwrap().engine.beat_at(
                            param("bar").unwrap_or(0.0) as usize,
                            param("offset").unwrap_or(0.0),
                            staff,
                            param("voice").unwrap_or(0.0) as u8,
                        )
                    });
                let json = match beat {
                    Some(id) => format!("{{\"beat\":\"{id}\"}}"),
                    None => "{\"beat\":null}".to_string(),
                };
                (200, "application/json", json.into_bytes())
            }
            ("POST", "/api/export") => {
                let decoded = |name: &str| text_param(name).map(percent_decode);
                start_export(engine, session, cueing, shared, decoded)
            }
            ("GET", "/api/export/status") => {
                let json = shared.export.lock().unwrap().as_ref().map_or_else(
                    || player::export::IDLE_JSON.to_string(),
                    |j| j.status_json(),
                );
                (200, "application/json", json.into_bytes())
            }
            ("POST", "/api/export/cancel") => {
                if let Some(job) = shared.export.lock().unwrap().as_ref() {
                    job.cancel();
                }
                (204, "text/plain", Vec::new())
            }
            ("GET", "/api/export/file") => {
                let files = shared
                    .export
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(player::export::Job::files)
                    .unwrap_or_default();
                let file = param("n").and_then(|n| files.get(n as usize));
                match file.map(|f| (f, std::fs::read(f))) {
                    Some((path, Ok(bytes))) => {
                        SAVED_NAME.with(|n| *n.borrow_mut() = Some(file_name(path)));
                        (200, "application/octet-stream", bytes)
                    }
                    _ => (404, "text/plain", b"no such file".to_vec()),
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
        // Anything that can change the mixer, the inserts or the sounds writes them into the
        // song, so they are saved with it.
        if method == "POST"
            && (path == "/api/mixer"
                || path == "/api/pause"
                || path.starts_with("/api/inserts/")
                || path.starts_with("/api/sounds/"))
        {
            sync_song(engine, session);
        }
        let saved_name = SAVED_NAME
            .with(|n| n.borrow_mut().take())
            .map_or_else(String::new, |n| {
                format!("X-Taktloft-Name: {}\r\n", percent_encode(&n))
            });
        let head = format!(
            "HTTP/1.1 {status} {}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n{saved_name}Cache-Control: no-store\r\nConnection: keep-alive\r\n\r\n",
            if status < 300 { "OK" } else { "Error" },
            response.len()
        );
        writer.write_all(head.as_bytes())?;
        writer.write_all(&response)?;
        writer.flush()?;
    }
}

// ---- Audio export (#157) ------------------------------------------------------------------

/// `/api/export`: starts the export on a thread of its own, which holds the player while it
/// renders.
fn start_export(
    engine: &Arc<Mutex<Workspace>>,
    session: &Arc<Mutex<player::Session>>,
    cueing: &Cueing,
    shared: &Shared,
    param: impl Fn(&str) -> Option<String>,
) -> (u16, &'static str, Vec<u8>) {
    let mut export = shared.export.lock().unwrap();
    if export.as_ref().is_some_and(player::export::Job::is_running) {
        return (409, "text/plain", b"an export is running".to_vec());
    }
    let (request, options, metronome_name) = match player::export::request_from(&param) {
        Ok(parsed) => parsed,
        Err(error) => return (400, "text/plain", error.into_bytes()),
    };
    let name: String = param("name")
        .unwrap_or_default()
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '\0'))
        .collect();
    let name = if name.trim().is_empty() {
        "song".to_string()
    } else {
        name.trim().to_string()
    };
    let dir = shared.save_dir.join("export");
    if let Err(error) = std::fs::create_dir_all(&dir) {
        return (500, "text/plain", error.to_string().into_bytes());
    }
    let target = player::export::Target {
        path: dir.join(format!("{name}.{}", options.format.extension())),
        options,
        metronome_name,
    };
    let score = engine.lock().unwrap().document().score().clone();
    let job = player::export::Job::new();
    *export = Some(job.clone());
    cueing.playing.store(false, Ordering::Relaxed);
    let session = Arc::clone(session);
    std::thread::spawn(move || {
        let outcome =
            session
                .lock()
                .unwrap()
                .export_audio(&score, &request, &target, &job.progress);
        job.finish(outcome);
    });
    (202, "text/plain", Vec::new())
}

// ---- Songs: open, save, and the player's settings in the song ----------------------------------

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The answer to an edit: after an undo or redo the amps take the song's settings, and a
/// song that plays hears the edit.
fn edit_answer(
    engine: &Arc<Mutex<Workspace>>,
    session: &Arc<Mutex<player::Session>>,
    cueing: &Arc<Cueing>,
    edited: Result<Vec<u8>, engine::Error>,
) -> Answer {
    match edited {
        Ok(message) => {
            sync_amps(engine, session);
            if cueing.playing.load(Ordering::Relaxed) {
                cue_edit(engine, session, cueing);
            }
            (200, "application/octet-stream", message)
        }
        Err(error) => (400, "text/plain", error.to_string().into_bytes()),
    }
}

/// Sets the built-in amp `id` (see `/api/inserts/amp`); with `commit`, one undo step of the
/// song. Answers with the inserts.
fn amp_change(
    engine: &Arc<Mutex<Workspace>>,
    session: &Arc<Mutex<player::Session>>,
    id: u64,
    preset: Option<&str>,
    param: &dyn Fn(&str) -> Option<f64>,
    commit: bool,
) -> Result<String, String> {
    let score = engine.lock().unwrap().document().score().clone();
    let settings = session
        .lock()
        .unwrap()
        .amp(id)
        .ok_or("no such amp")?
        .changed(preset, |name| param(name).map(|v| v as f32))?;
    if commit {
        // The song holds the amp as it was (before any preview), so the step has something
        // to take back.
        let mut lock = session.lock().unwrap();
        lock.end_amp_preview(id);
        lock.save_settings();
        drop(lock);
        sync_song(engine, session);
    }
    let (track, ordinal) = session.lock().unwrap().set_amp(id, settings, commit)?;
    if commit {
        let channel = if track == player::MASTER {
            Some(None)
        } else {
            score.tracks.get(track).map(|t| Some(t.id))
        };
        if let Some(channel) = channel {
            engine
                .lock()
                .unwrap()
                .set_amp(channel, ordinal, settings.to_spec())
                .map_err(|e| e.to_string())?;
        }
        sync_song(engine, session);
    }
    Ok(session.lock().unwrap().inserts_json(&score))
}

/// An undo or redo changed the song's mixer (an amp's settings): the player's amps take the
/// song's settings.
fn sync_amps(engine: &Arc<Mutex<Workspace>>, session: &Arc<Mutex<player::Session>>) {
    let score = {
        let mut engine = engine.lock().unwrap();
        engine
            .take_mixer_changed()
            .then(|| engine.document().score().clone())
    };
    if let Some(score) = score {
        session.lock().unwrap().sync_amps(&score);
        sync_song(engine, session);
    }
}

/// The offers of free instruments, with the plugins' catalog keys.
fn downloads_json(downloads: &downloads::Downloads, session: &Mutex<player::Session>) -> String {
    if downloads.packages().is_empty() || downloads.is_fake() {
        // Nothing to look up (a fake download installs no plugin): no plugin scan for it, and
        // a Surge XT installed on this machine doesn't change what the tests see.
        return downloads.to_json(false, |_, _| None);
    }
    let mut session = session.lock().unwrap();
    let scanning = session.plugins_scanning();
    downloads.to_json(scanning, |package, dir| {
        session.instrument_key(&package.folder_in(dir), &package.name)
    })
}

/// Writes what the player changed (mixer, inserts, sounds) into the song.
fn sync_song(engine: &Arc<Mutex<Workspace>>, session: &Arc<Mutex<player::Session>>) {
    let Some(changed) = session.lock().unwrap().take_changed() else {
        return;
    };
    engine.lock().unwrap().take_player_changes(&changed);
}

fn open_song(
    engine: &Arc<Mutex<Workspace>>,
    session: &Arc<Mutex<player::Session>>,
    cueing: &Arc<Cueing>,
    shared: &Shared,
    name: &str,
    body: &[u8],
) -> Answer {
    let mut tabs = shared.tabs.lock().unwrap();
    // A browser has no path: the upload is kept in the session folder, so that a restart can
    // open it again.
    let file = Path::new(name)
        .file_name()
        .map_or_else(|| "song".into(), |n| n.to_owned());
    let uploads = shared
        .session
        .as_ref()
        .map(|dir| dir.path().join("uploads"));
    let path = uploads
        .as_ref()
        .map_or_else(|| PathBuf::from(&file), |dir| dir.join(&file));
    // The same file again: its tab comes to the front, unless it is a different file under
    // the same name.
    let open_id = tabs.find_file(&engine.lock().unwrap(), &path);
    if let Some(id) = open_id
        && std::fs::read(&path).is_ok_and(|on_disk| on_disk == body)
    {
        if engine.lock().unwrap().id() != id {
            leave_song(engine, session, cueing);
            tabs.switch(&mut engine.lock().unwrap(), &id);
            enter_song(engine, session);
        }
        return (204, "text/plain", Vec::new());
    }
    let path = match &uploads {
        Some(dir) => {
            let _ = std::fs::create_dir_all(dir);
            // A different file under the name of an open one gets a name of its own.
            let mut path = path.clone();
            let mut n = 1;
            while tabs.find_file(&engine.lock().unwrap(), &path).is_some() {
                n += 1;
                let stem = Path::new(&file)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy();
                let ext = Path::new(&file).extension().map(|e| e.to_string_lossy());
                path = dir.join(match ext {
                    Some(ext) => format!("{stem} ({n}).{ext}"),
                    None => format!("{stem} ({n})"),
                });
            }
            if std::fs::write(&path, body).is_err() {
                PathBuf::from(&file)
            } else {
                path
            }
        }
        None => path,
    };
    let key = format!("upload:{name}");
    let answer = open_bytes(engine, session, cueing, shared, &mut tabs, body, &path, key);
    // Only an upload kept in the session folder can be opened again from the list.
    if answer.0 < 300
        && uploads.is_some()
        && let Some(recent) = &shared.recent
    {
        let _ = recent.remember(&path);
    }
    answer
}

/// Opens a song from its bytes in a new tab (`path`: where they came from; `key`: what the old
/// per-song settings of a Guitar Pro file are found under).
#[allow(clippy::too_many_arguments)]
fn open_bytes(
    engine: &Arc<Mutex<Workspace>>,
    session: &Arc<Mutex<player::Session>>,
    cueing: &Arc<Cueing>,
    shared: &Shared,
    tabs: &mut Tabs,
    body: &[u8],
    path: &Path,
    key: String,
) -> Answer {
    match Workspace::open(body, path, shared.session.as_ref()) {
        Ok(mut opened) => {
            leave_song(engine, session, cueing);
            let key = player::SongKey {
                path: key,
                hash: player::hash_bytes(body),
            };
            // Old settings of a Guitar Pro file go into the song before it is in front.
            opened.open_in_player(
                &mut session.lock().unwrap(),
                shared.settings_dir.as_deref(),
                Some(key),
            );
            let replaced = tabs.add(&mut engine.lock().unwrap(), opened);
            if let Some(old) = replaced {
                old.discard();
            }
            (204, "text/plain", Vec::new())
        }
        Err(error) => {
            let kind = match &error {
                SaveError::Engine(e) if e.is_newer_format() => "newer",
                _ => "unsupported",
            };
            let json = format!(
                r#"{{"kind":"{kind}","detail":{}}}"#,
                json_string(&error.to_string())
            );
            (422, "application/json", json.into_bytes())
        }
    }
}

/// Opens a song of the recent list (only those: the browser can't name any other file), or
/// brings its tab to the front.
fn open_recent(
    engine: &Arc<Mutex<Workspace>>,
    session: &Arc<Mutex<player::Session>>,
    cueing: &Arc<Cueing>,
    shared: &Shared,
    path: &Path,
) -> Answer {
    let Some(recent) = shared.recent.as_ref().filter(|r| r.contains(path)) else {
        return (404, "text/plain", b"not a recent song".to_vec());
    };
    let mut tabs = shared.tabs.lock().unwrap();
    let open_id = tabs.find_file(&engine.lock().unwrap(), path);
    if let Some(id) = open_id {
        if engine.lock().unwrap().id() != id {
            leave_song(engine, session, cueing);
            tabs.switch(&mut engine.lock().unwrap(), &id);
            enter_song(engine, session);
        }
        let _ = recent.remember(path);
        return (204, "text/plain", Vec::new());
    }
    let body = match std::fs::read(path) {
        Ok(body) => body,
        Err(error) => {
            let json = format!(
                r#"{{"kind":"unreadable","detail":{}}}"#,
                json_string(&error.to_string())
            );
            return (422, "application/json", json.into_bytes());
        }
    };
    let answer = open_bytes(
        engine,
        session,
        cueing,
        shared,
        &mut tabs,
        &body,
        path,
        path.display().to_string(),
    );
    if answer.0 < 300 {
        let _ = recent.remember(path);
    }
    answer
}

/// What the host holds while there are no songs (the start page): a new song that is no tab
/// and not in the session.
fn placeholder() -> Workspace {
    Workspace::blank("Guitar", None)
}

fn recent_json(shared: &Shared) -> Vec<u8> {
    shared
        .recent
        .as_ref()
        .map_or_else(|| "[]".to_string(), RecentFiles::json)
        .into_bytes()
}

/// Before another song comes to the front: playback stops, and what the player holds of the
/// song in front (mixer, plugins and their state, sounds) goes into it.
fn leave_song(
    engine: &Arc<Mutex<Workspace>>,
    session: &Arc<Mutex<player::Session>>,
    cueing: &Arc<Cueing>,
) {
    cueing.playing.store(false, Ordering::Relaxed);
    {
        let mut session = session.lock().unwrap();
        session.pause();
        session.save_settings();
    }
    sync_song(engine, session);
}

/// The song now in front goes into the player. The song is let go before the player is
/// taken (the cueing thread takes them the other way round).
fn enter_song(engine: &Arc<Mutex<Workspace>>, session: &Arc<Mutex<player::Session>>) {
    let (score, saved) = engine.lock().unwrap().for_player();
    session.lock().unwrap().open_song(&score, saved);
}

/// `/api/songs/<what>`: a new song (`track`: the name of its guitar track; the body: the
/// user's default stylesheet as JSON, or empty), bringing a tab to
/// the front (`id`), closing one (`id`; refused with 409 if it has unsaved changes, unless
/// `discard`; the last tab is replaced by a new song) and moving one (`id`, `to`). The
/// answer is the tabs, as `GET /api/songs`.
fn song_tab(
    engine: &Arc<Mutex<Workspace>>,
    session: &Arc<Mutex<player::Session>>,
    cueing: &Arc<Cueing>,
    shared: &Shared,
    what: &str,
    (id, track, discard, to, stylesheet): (&str, &str, bool, Option<usize>, Option<&str>),
) -> Answer {
    let mut tabs = shared.tabs.lock().unwrap();
    let in_front = engine.lock().unwrap().id().to_string();
    match what {
        "new" => {
            leave_song(engine, session, cueing);
            let song = Workspace::blank_with_stylesheet(track, stylesheet, shared.session.as_ref());
            if let Some(old) = tabs.add(&mut engine.lock().unwrap(), song) {
                old.discard();
            }
            enter_song(engine, session);
        }
        "demo" => {
            leave_song(engine, session, cueing);
            let song = Workspace::demo(shared.session.as_ref());
            if let Some(old) = tabs.add(&mut engine.lock().unwrap(), song) {
                old.discard();
            }
            enter_song(engine, session);
        }
        "restore" => {
            let Some(dir) = &shared.session else {
                return (404, "text/plain", b"no session".to_vec());
            };
            let (restored, missing) = shared.last.lock().unwrap().restore(dir);
            if !restored.is_empty() {
                leave_song(engine, session, cueing);
                if let Some(old) = tabs.add_restored(&mut engine.lock().unwrap(), restored) {
                    old.discard();
                }
                enter_song(engine, session);
            }
            let mut json: serde_json::Value =
                serde_json::from_str(&tabs.json(&engine.lock().unwrap())).unwrap_or_default();
            json["missing"] = missing.into();
            return (200, "application/json", json.to_string().into_bytes());
        }
        "switch" => {
            if tabs.song(&engine.lock().unwrap(), id).is_none() {
                return (404, "text/plain", b"no such song".to_vec());
            }
            if id != in_front {
                leave_song(engine, session, cueing);
                tabs.switch(&mut engine.lock().unwrap(), id);
                enter_song(engine, session);
            }
        }
        "close" => {
            if id == in_front {
                // The player's changes count as changes of the song.
                session.lock().unwrap().save_settings();
                sync_song(engine, session);
            }
            let dirty = match tabs.song(&engine.lock().unwrap(), id) {
                Some(song) => song.is_dirty(),
                None => return (404, "text/plain", b"no such song".to_vec()),
            };
            if dirty && !discard {
                return (
                    409,
                    "application/json",
                    br#"{"kind":"unsaved","detail":""}"#.to_vec(),
                );
            }
            if id == in_front {
                leave_song(engine, session, cueing);
            }
            let closed = tabs.close(&mut engine.lock().unwrap(), id, placeholder);
            if let Some(closed) = closed {
                closed.song.discard();
                if closed.switched {
                    enter_song(engine, session);
                }
            }
        }
        "move" => {
            if !tabs.move_to(&engine.lock().unwrap(), id, to.unwrap_or(0)) {
                return (404, "text/plain", b"no such song".to_vec());
            }
        }
        _ => return (404, "text/plain", b"unknown request".to_vec()),
    }
    let json = tabs.json(&engine.lock().unwrap());
    (200, "application/json", json.into_bytes())
}

/// The equivalent of the save dialog: the song goes to its own file, or to `--save-dir` under
/// `name`; the answer is the file, for the browser to download.
fn save_song(
    engine: &Arc<Mutex<Workspace>>,
    session: &Arc<Mutex<player::Session>>,
    shared: &Shared,
    name: Option<&str>,
) -> Answer {
    // The plugins' state first (it is part of the file).
    session.lock().unwrap().save_settings();
    sync_song(engine, session);
    let (handle, target) = {
        let mut workspace = engine.lock().unwrap();
        let target = match (name, workspace.file()) {
            (Some(name), _) => {
                let name = percent_decode(name);
                let name = Path::new(&name).file_name().map(|n| n.to_owned());
                let Some(name) = name else {
                    return (400, "text/plain", b"no file name".to_vec());
                };
                let _ = std::fs::create_dir_all(&shared.save_dir);
                Some(workspace::native_path(&shared.save_dir.join(name)))
            }
            (None, Some(_)) => None,
            (None, None) => {
                let suggest = format!(
                    "{}.{}",
                    {
                        let title = workspace.document().score().meta.title.clone();
                        let stem = if title.trim().is_empty() {
                            "song".to_string()
                        } else {
                            title
                                .chars()
                                .map(|c| {
                                    if c.is_alphanumeric() || c == ' ' {
                                        c
                                    } else {
                                        '-'
                                    }
                                })
                                .collect()
                        };
                        stem.trim().to_string()
                    },
                    io_native::EXTENSION
                );
                return (
                    409,
                    "application/json",
                    format!(
                        r#"{{"needsName":true,"suggest":{}}}"#,
                        json_string(&suggest)
                    )
                    .into_bytes(),
                );
            }
        };
        match workspace.begin_save(target.as_deref()) {
            Ok(handle) => (handle, target),
            Err(error) => return save_error(&error),
        }
    };
    let _ = target;
    // Waiting for the autosave thread, outside the lock: typing goes on meanwhile.
    let result = handle.wait();
    let (info, revision) = match result {
        Ok(ok) => ok,
        Err(error) => return save_error(&error),
    };
    engine.lock().unwrap().finish_save(&info, revision);
    if let Some(recent) = &shared.recent {
        let _ = recent.remember(&info.path);
    }
    match std::fs::read(&info.path) {
        Ok(bytes) => {
            // The name travels in the body's first line? No: in a header; see `serve`.
            SAVED_NAME.with(|n| *n.borrow_mut() = Some(file_name(&info.path)));
            (200, "application/octet-stream", bytes)
        }
        Err(error) => (422, "application/json", save_json_error(&error.to_string())),
    }
}

thread_local! {
    /// The name of the file just saved, for the response header.
    static SAVED_NAME: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

fn save_json_error(detail: &str) -> Vec<u8> {
    format!(r#"{{"detail":{}}}"#, json_string(detail)).into_bytes()
}

fn save_error(error: &SaveError) -> Answer {
    (422, "application/json", save_json_error(&error.to_string()))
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
    engine: &Arc<Mutex<Workspace>>,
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
    engine: &Arc<Mutex<Workspace>>,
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

/// `text` with everything but letters, digits and `-_.` as `%XX`.
fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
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

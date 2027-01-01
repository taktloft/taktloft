// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Serves the UI (`ui/dist`) and the engine over HTTP on localhost, so the UI can run in a
//! browser: for Playwright tests and measurements in Chromium, the engine of WebView2 on
//! Windows (spike S2, ADR 0004). The desktop app does the same through Tauri's IPC.
//!
//! Every route is a command of the table both hosts share (`workspace::app::COMMANDS`, #375):
//! the query's parameters and the body are its arguments, its answer the response. Messages
//! are the engine's binary formats (`engine::protocol`):
//!
//! ```text
//! GET  /api/atlas                  glyph atlas
//! GET  /api/view?width=W[&page=1][&keep=G][&room=R]  first page: system, offsets, columns to
//!                                  fill W staff spaces, every track at least R staff spaces
//!                                  tall; with `keep`, the UI still holds view G of
//!                                  this song: no reset if it is current (`Engine::resume`)
//! GET  /api/columns?from=A&to=B    columns A..B
//! POST /api/checks?bars=0|1&notes=0|1
//!                                  what the score marks as probably wrong, from the next view on
//! POST /api/tracks?width=W[&tracks=0,2][&room=R]   show only these tracks (all without the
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
//! GET  /api/song-data              what is remembered about the song: `{"view": …}`
//! POST /api/song-data?key=K        remembers the body (JSON) about it under K
//! POST /api/recent/forget?path=P   takes P out of the list; answers with the list
//! POST /api/open-recent?path=P     opens P, if it is in the list (404 otherwise; 422 as
//!                                  /api/open)
//! POST /api/open[?name=N&discard=1] a Taktloft or importable file's bytes: opens it in place
//!                                  of the song and stops playback; 204, 409 with {"kind":
//!                                  "unsaved"} if the song has unsaved changes and `discard`
//!                                  isn't 1, or 422 with {"kind", "detail"} ("newer": made by a
//!                                  newer version); with `--settings-dir`, the mix and plugins
//!                                  saved for a Guitar Pro song of that name (and content)
//!                                  come back (the one-time migration)
//! GET  /api/song                   the open song: {"id","name","file","imported","dirty",
//!                                  "import_report"}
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
//! POST /api/status-bar             {"cursor": …} or {"selection": …} → what the status bar
//!                                  shows (#723)
//! POST /api/inspect/set            {"target": …, "set": {…}} → update (one undo step); a refusal
//!                                  is 422 with {"problem": code, "detail": text}
//! POST /api/drums                  the drum grid of a track: JSON
//! POST /api/drums/set              one hit set or cleared → update (422 as above)
//! POST /api/drums/write            several hits set or cleared, one undo step → update
//! GET  /api/automation             the volume and pan lanes: JSON (`engine::Engine::automation`)
//! POST /api/automation/set         {"op": "add"|"set"|"put"|"remove", …} → update (one undo
//!                                  step; 422 as above); music that plays is cued again
//! GET  /api/sections               the song's sections: JSON
//! POST /api/play?bar=B[&beat=ID|&offset=O]&speed=S&metronome=0|1&countIn=0..4[&silentCountIn=1][&keep=1][&loopFrom=A[&loopFromBeat=ID]&loopTo=B[&loopToBeat=ID]]
//!                                  plays from master bar B (0-based): from beat ID of it
//!                                  (its first pass), or O whole notes into it; keep=1: the
//!                                  music that plays goes on with these settings instead.
//!                                  &trainerFrom=S&trainerTo=S&trainerStep=S&trainerRepeats=N
//!                                  [&trainerAt=K] turns the speed trainer on (K: its step,
//!                                  0-based)
//! POST /api/pause
//! GET  /api/beat-at?bar=B&offset=O&staff=ID&voice=V   the beat of that voice that plays O
//!                                  whole notes into bar B: {"beat":"ID"} or {"beat":null}
//! GET  /api/audio-output           the output devices and what is wrong with the choice
//! POST /api/audio-output?id=I&name=N&buffer=F&exclusive=0|1
//!                                  plays there from now on (without: the system's default)
//! POST /api/audio-output/test      plays a few notes; 409 while music plays
//! GET  /api/audio-inputs           the input devices (`player::api::AudioInputs`)
//! GET  /api/tuner?strings=40,45[&id=I&name=N][&channel=C][&a4=440][&one=1]
//!                                  what the tuner hears of these strings (`player::api::TunerStatus`); the input is
//!                                  open while this is asked again and again
//! POST /api/tuner/stop             closes it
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
//!                                  longer installed); after a change "step" is its undo step
//! POST /api/inserts/add?track=N|master&plugin=KEY[&index=I][&preset=P]   adds a plugin
//!                                  (`builtin:amp`: the built-in amp, starting with the preset
//!                                  P if given: clean, crunch, high-gain, bass), heard at once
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
//! POST /api/sounds/set?track=N&kind=K[&plugin=KEY]   K: soundfont, guitar (the DI guitar;
//!                                  `guitar-clean` is read as it), kit or plugin (no `auto`,
//!                                  #482); answers with the sounds
//! GET  /api/sounds/presets         the SoundFont's presets a track can be given: bank, program
//!                                  and name, without the "… Expr." ones (#487); a track's
//!                                  variation or kit is set with `/api/inspect/set`
//!                                  (`{"track":{"bank":N}}`)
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
//! GET  /api/print?tracks=0,2       the pages of these tracks (all without it): how many, and
//!                                  their size (JSON, `workspace::answers::PrintLayout`)
//! GET  /api/print/page?tracks=0,2&page=N   one of them (0-based) as an SVG drawing
//! POST /api/print/done             the pages aren't needed any more
//! GET  /api/export/issues?format=musicxml&tracks=0,2   what of them the format can't hold
//!                                  as it is (JSON, `workspace::answers::ExportReport`)
//! POST /api/export/score?format=pdf&files=one|parts|both&tracks=0,2&name=N&replace=1   writes
//!                                  the notes into the same folder; the body are the format's
//!                                  own options (JSON). Answers with an `ExportStart`; then as
//!                                  with an audio export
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
//! GET  /api/update, POST /api/update/{check,download,cancel,install}   in-app updates, pretended
//!                                  with `--fake-updates` (updates.rs, #252), else not found
//! ```
//!
//! Playback plays on this machine's default audio device, with the SoundFont from
//! `--soundfont` (or where `player::find_soundfont` looks).
//!
//! Plain HTTP/1.1 with keep-alive on the standard library: one thread per connection, the
//! song behind a mutex (`workspace::app::App`). Only for local testing; it binds to 127.0.0.1.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Result;

mod fakeaudio;
mod updates;
use clap::Parser;
use serde_json::{Map, Value};
use workspace::app::{App, Failure, Host, OpenExport, Options, Reply, Request, SaveAsk, SaveKind};
use workspace::{RecentFiles, SessionDir, SongData};

#[derive(Parser)]
#[command(about = "Serves the UI and the engine over HTTP for browser tests")]
struct Args {
    /// A Taktloft song or a file it imports (Guitar Pro, TuxGuitar, MIDI, MuseScore, MusicXML); without one, the start page
    /// (or the demo song with `--demo`).
    file: Option<PathBuf>,
    /// Without a file: start with the demo song open instead of the start page (tests,
    /// screenshots). The UI does the same for `?demo` in the page's address.
    #[arg(long)]
    demo: bool,
    /// The demo song is the small song of the tests, whose bars and notes they know (#849)
    #[arg(long)]
    test_song: bool,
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
    /// The plugin folder free instruments are downloaded into (#383, #510; the app uses the
    /// user's standard plugin folder), scanned besides the standard folders. Without it (and
    /// `--fake-downloads`), nothing is offered
    #[arg(long)]
    plugin_dir: Option<PathBuf>,
    /// Pretend to download (browser tests): progress over three seconds, then the instrument
    /// counts as installed, without files and without a plugin to load
    #[arg(long)]
    fake_downloads: bool,
    /// Pretend to update (browser tests, #252): `available` (the default: 1.0.0, or 1.1.0-rc.1
    /// with the pre-release channel), `none` (always up to date) or `fail` (looking fails)
    #[arg(long, num_args = 0..=1, default_missing_value = "available", value_parser = parse_fake_updates)]
    fake_updates: Option<updates::Mode>,
    /// Play on and record from pretend devices (browser tests, #203, #202): "Speakers" and
    /// "Headphones", "Microphone" and "USB interface". `POST /api/fake-audio` changes them
    /// (`?unplug=1|0` the headphones, `?input=unplugged|denied|back` the interface,
    /// `?strings=40:21,45:-3` the strings strummed on it: MIDI note and cents)
    #[arg(long)]
    fake_audio: bool,
    /// Where the autosave journal and the session (open song, view) are kept; without it,
    /// nothing is restored after a restart
    #[arg(long)]
    session_dir: Option<PathBuf>,
    /// Where "save" puts songs that have no file yet (default: the session folder's `saved`,
    /// else the system's temporary folder)
    #[arg(long)]
    save_dir: Option<PathBuf>,
}

/// What only the devserver does: no save dialog (songs go to `--save-dir` under the name the
/// request gives, exports to its `export` folder), and lines go to stdout.
struct DevHost {
    save_dir: PathBuf,
}

impl Host for DevHost {
    fn print(&self, line: &str) {
        println!("{line}");
    }

    fn save_path(&self, ask: &SaveAsk<'_>) -> Result<Option<PathBuf>, Failure> {
        match ask.kind {
            SaveKind::Song => {
                let Some(name) = ask.chosen else {
                    // The browser has no save dialog: the UI asks for a name and tries again.
                    let stem: String = ask
                        .suggested
                        .chars()
                        .map(|c| {
                            if c.is_alphanumeric() || c == ' ' {
                                c
                            } else {
                                '-'
                            }
                        })
                        .collect();
                    let stem = stem.trim();
                    let stem = if stem.is_empty() { "song" } else { stem };
                    return Err(Failure::NeedsName(format!("{stem}.{}", ask.extension)));
                };
                let name = Path::new(name)
                    .file_name()
                    .ok_or_else(|| Failure::Invalid("no file name".into()))?;
                let _ = std::fs::create_dir_all(&self.save_dir);
                Ok(Some(workspace::native_path(&self.save_dir.join(name))))
            }
            SaveKind::Export => {
                let name: String = ask
                    .chosen
                    .unwrap_or_default()
                    .chars()
                    .filter(|c| !matches!(c, '/' | '\\' | ':' | '\0'))
                    .collect();
                let name = match name.trim() {
                    "" => "song",
                    name => name,
                };
                let folder = self.export_folder(None)?;
                Ok(folder.map(|dir| dir.join(format!("{name}.{}", ask.extension))))
            }
        }
    }

    /// There is no dialog that asks: the page does, before a song is replaced. A single export
    /// goes into the server's own folder and is downloaded from there.
    fn asks_to_replace(&self, kind: SaveKind) -> bool {
        kind == SaveKind::Export
    }

    fn export_folder(&self, _: Option<&Path>) -> Result<Option<PathBuf>, Failure> {
        let dir = self.save_dir.join("export");
        std::fs::create_dir_all(&dir).map_err(|e| Failure::Internal(e.to_string()))?;
        Ok(Some(dir))
    }

    /// The browser downloads the files instead; no request leads here.
    fn open_export(&self, _: &Path, _: OpenExport) -> Result<(), Failure> {
        Ok(())
    }
}

fn parse_fake_updates(text: &str) -> Result<updates::Mode, String> {
    updates::Mode::parse(text).ok_or_else(|| "one of available, none, fail".to_string())
}

/// The pretend updates, when asked for.
static FAKE_UPDATES: std::sync::OnceLock<updates::FakeUpdates> = std::sync::OnceLock::new();

/// The pretend sound devices, when asked for.
static FAKE_AUDIO: std::sync::OnceLock<fakeaudio::FakeAudio> = std::sync::OnceLock::new();

fn main() -> Result<()> {
    // Match the desktop's plugin isolation, also for the browser integration tests.
    workspace::app::desktop_host();
    let args = Args::parse();
    let fake_audio = args
        .fake_audio
        .then(|| FAKE_AUDIO.get_or_init(fakeaudio::FakeAudio::new));
    if let Some(mode) = args.fake_updates {
        let _ = FAKE_UPDATES.set(updates::FakeUpdates::new(mode));
    }
    let session_dir = args.session_dir.clone().map(SessionDir::new);
    let save_dir = args.save_dir.clone().unwrap_or_else(|| {
        session_dir
            .as_ref()
            .map_or_else(std::env::temp_dir, |d| d.path().join("saved"))
    });
    let options = Options {
        soundfont: args.soundfont.clone(),
        kit: args.kit.clone(),
        fake_outputs: fake_audio.map(|a| a.outputs.clone()),
        fake_inputs: fake_audio.map(|a| a.inputs.clone()),
        test_song: args.test_song,
        ..Options::default()
    };
    let app = Arc::new(App::new(
        options,
        Box::new(DevHost {
            save_dir: save_dir.clone(),
        }),
    ));
    if let Some(cache) = &args.plugin_cache {
        app.set_plugin_cache(cache.clone());
    }
    if let Some(dir) = &args.settings_dir {
        app.set_settings_dir(dir.clone());
    }
    // "Don't ask again" is kept in the session folder (nowhere without one).
    let answers = session_dir.as_ref().map(|d| d.path().join("downloads.tsv"));
    app.set_downloads(match (&args.plugin_dir, args.fake_downloads) {
        (dir, true) => downloads::Downloads::fake(
            dir.clone()
                .unwrap_or_else(|| std::env::temp_dir().join("taktloft-fake-plugins")),
            answers,
        ),
        (Some(dir), false) => {
            app.set_plugin_folders(vec![dir.clone()]);
            downloads::Downloads::new(dir.clone(), answers)
        }
        (None, false) => downloads::Downloads::none(),
    });
    if let Some(dir) = session_dir {
        // The songs opened or saved last are kept in the session folder (none without one).
        app.set_recent(RecentFiles::new(dir.path().join("recent.json")));
        app.set_song_data(SongData::new(dir.path().join("song-data.json")));
        app.set_session_dir(dir);
    }
    if let Some(error) = app.start(args.file.as_deref(), args.demo) {
        anyhow::bail!("{}: {}", error.name, error.detail);
    }
    let listener = TcpListener::bind(("127.0.0.1", args.port))?;
    println!("serving http://127.0.0.1:{}/", args.port);
    for stream in listener.incoming() {
        let stream = stream?;
        let app = Arc::clone(&app);
        let ui = args.ui.clone();
        std::thread::spawn(move || {
            if let Err(error) = serve(stream, &app, &ui) {
                eprintln!("connection: {error:#}");
            }
        });
    }
    Ok(())
}

/// The routes onto the command table: method, path, command. A path that ends in `/` takes
/// the rest of the path as the argument `action` (`/api/inserts/bypass`); the first route
/// that matches wins.
const ROUTES: &[(&str, &str, &str)] = &[
    ("GET", "/api/atlas", "atlas"),
    ("GET", "/api/view", "view"),
    ("GET", "/api/columns", "columns"),
    ("POST", "/api/tracks", "tracks"),
    ("POST", "/api/checks", "set_checks"),
    ("POST", "/api/audition", "set_audition"),
    ("GET", "/api/start", "start_file"),
    ("GET", "/api/last-session", "last_session"),
    ("GET", "/api/recent", "recent_files"),
    ("POST", "/api/recent/forget", "forget_recent"),
    ("POST", "/api/open", "open_bytes"),
    ("POST", "/api/open-recent", "open_path"),
    ("GET", "/api/songs", "songs"),
    ("POST", "/api/songs/new", "new_song"),
    ("POST", "/api/songs/demo", "demo_song"),
    ("POST", "/api/songs/restore", "restore_session"),
    ("POST", "/api/songs/switch", "switch_song"),
    ("POST", "/api/songs/close", "close_song"),
    ("POST", "/api/songs/move", "move_song"),
    ("GET", "/api/song", "song_info"),
    ("POST", "/api/save", "save"),
    ("GET", "/api/session", "session_state"),
    ("POST", "/api/view-state", "set_view_state"),
    ("GET", "/api/song-data", "song_data"),
    ("POST", "/api/song-data", "set_song_data"),
    ("POST", "/api/edit", "edit"),
    ("POST", "/api/copy", "copy"),
    ("GET", "/api/editor-info", "editor_info"),
    ("GET", "/api/instruments", "instruments"),
    ("GET", "/api/lyrics", "lyrics_text"),
    ("GET", "/api/texts", "beat_texts"),
    ("POST", "/api/inspect", "inspect"),
    ("POST", "/api/inspect/set", "inspect_set"),
    ("POST", "/api/status-bar", "status_bar"),
    ("POST", "/api/drums", "drum_grid"),
    ("POST", "/api/drums/set", "drum_grid_set"),
    ("POST", "/api/drums/write", "drum_grid_write"),
    ("POST", "/api/instrument", "instrument_notes"),
    ("GET", "/api/automation", "automation"),
    ("POST", "/api/automation/set", "automation_set"),
    ("GET", "/api/overview", "overview"),
    ("GET", "/api/history", "history"),
    ("GET", "/api/sections", "sections"),
    ("POST", "/api/play", "play"),
    ("POST", "/api/pause", "pause"),
    ("GET", "/api/beat-at", "beat_at"),
    ("GET", "/api/playback", "playback"),
    ("GET", "/api/audio-output", "audio_output"),
    ("POST", "/api/audio-output", "set_audio_output"),
    ("POST", "/api/audio-output/test", "test_sound"),
    ("GET", "/api/audio-inputs", "audio_inputs"),
    ("GET", "/api/tuner", "tuner"),
    ("POST", "/api/tuner/stop", "tuner_stop"),
    ("GET", "/api/mixer", "mixer"),
    ("POST", "/api/mixer", "set_mixer"),
    ("POST", "/api/mixer/step", "mixer_step"),
    ("GET", "/api/plugins", "plugins"),
    ("POST", "/api/plugins/scan", "rescan_plugins"),
    ("GET", "/api/inserts", "inserts"),
    ("POST", "/api/inserts/add", "insert_add"),
    ("POST", "/api/inserts/", "insert_change"),
    ("GET", "/api/sounds", "sounds"),
    ("POST", "/api/sounds/set", "set_sound"),
    ("GET", "/api/sounds/presets", "soundfont_presets"),
    ("POST", "/api/sounds/editor", "sound_editor"),
    ("POST", "/api/sounds/restore", "restore_sounds"),
    ("POST", "/api/mixer/join", "join_mixer"),
    ("GET", "/api/downloads", "downloads_state"),
    ("POST", "/api/downloads/start", "download_start"),
    ("POST", "/api/downloads/cancel", "download_cancel"),
    ("POST", "/api/downloads/remove", "download_remove"),
    ("POST", "/api/downloads/answer", "download_answer"),
    ("GET", "/api/print", "print_layout"),
    ("GET", "/api/print/page", "print_page"),
    ("POST", "/api/print/done", "print_done"),
    ("GET", "/api/export/issues", "export_issues"),
    ("POST", "/api/export/score", "export_score"),
    ("POST", "/api/export", "export_audio"),
    ("GET", "/api/export/status", "export_status"),
    ("POST", "/api/export/cancel", "export_cancel"),
];

/// The command for a request, with the argument the path gives (`action`), if any.
fn route(method: &str, path: &str) -> Option<(&'static str, Option<String>)> {
    ROUTES.iter().find_map(|&(m, p, command)| {
        if m != method {
            return None;
        }
        if p.ends_with('/') {
            let rest = path.strip_prefix(p)?;
            (!rest.is_empty() && !rest.contains('/')).then(|| (command, Some(rest.to_string())))
        } else {
            (p == path).then_some((command, None))
        }
    })
}

/// An HTTP answer: status, content type, body, and the file name for `X-Taktloft-Name`.
struct Answer {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
    name: Option<String>,
}

impl From<(u16, &'static str, Vec<u8>)> for Answer {
    fn from((status, content_type, body): (u16, &'static str, Vec<u8>)) -> Answer {
        Answer {
            status,
            content_type,
            body,
            name: None,
        }
    }
}

/// Answers one request: a command of the table, one of the devserver's own (the export's
/// files, the UI's reports) or a file of the UI.
fn answer(app: &Arc<App>, ui: &Path, method: &str, target: &str, body: &[u8]) -> Answer {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut args: Map<String, Value> = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(key, value)| (key.to_string(), Value::String(percent_decode(value))))
        .collect();
    match (method, path) {
        ("GET", "/api/export/file") => {
            let files = app.export_files();
            let file = args
                .get("n")
                .and_then(|n| n.as_str()?.parse::<usize>().ok())
                .and_then(|n| files.get(n));
            return match file.map(|f| (f, std::fs::read(f))) {
                Some((path, Ok(bytes))) => Answer {
                    name: Some(workspace::app::file_name(path)),
                    ..(200, "application/octet-stream", bytes).into()
                },
                _ => (404, "text/plain", b"no such file".to_vec()).into(),
            };
        }
        (
            "GET" | "POST",
            "/api/update"
            | "/api/update/check"
            | "/api/update/download"
            | "/api/update/cancel"
            | "/api/update/install",
        ) => {
            let Some(fake) = FAKE_UPDATES.get() else {
                return (404, "text/plain", b"no updates".to_vec()).into();
            };
            let json =
                |value: Value| (200, "application/json", value.to_string().into_bytes()).into();
            return match path {
                "/api/update" => json(fake.state()),
                "/api/update/check" => {
                    json(fake.check(args.get("prereleases").and_then(|v| v.as_str()) == Some("1")))
                }
                "/api/update/download" => json(fake.download()),
                "/api/update/cancel" => json(fake.cancel()),
                _ => match fake.install() {
                    Ok(_) => {
                        // With a session folder, the pretend install does what the app does
                        // (`apps/desktop/src/updates.rs`, #661): the songs close so that their
                        // unsaved changes stay, the next start opens them by itself, and the
                        // program ends; the test starts it again. Without one (the update
                        // flow's own test) nothing ends.
                        if app.session_dir().is_some() {
                            app.closing();
                            app.close_for_update();
                            std::thread::spawn(|| {
                                std::thread::sleep(std::time::Duration::from_millis(300));
                                std::process::exit(0);
                            });
                        }
                        (204, "text/plain", Vec::new()).into()
                    }
                    Err(message) => (400, "text/plain", message.into_bytes()).into(),
                },
            };
        }
        ("POST", "/api/fake-audio") => {
            let Some(fake) = FAKE_AUDIO.get() else {
                return (404, "text/plain", b"no pretend devices".to_vec()).into();
            };
            let recording = format!("{{\"recording\":{}}}", fake.change(&args));
            return (200, "application/json", recording.into_bytes()).into();
        }
        ("POST", "/api/report") => {
            let kind = query.strip_prefix("kind=").unwrap_or("report");
            println!("report {kind} {}", String::from_utf8_lossy(body));
            return (204, "text/plain", Vec::new()).into();
        }
        _ => {}
    }
    let Some((command, action)) = route(method, path) else {
        return match (method, static_file(ui, path)) {
            ("GET", Some((content_type, bytes))) => (200, content_type, bytes).into(),
            ("GET", None) => (404, "text/plain", b"not found".to_vec()).into(),
            _ => (405, "text/plain", Vec::new()).into(),
        };
    };
    if let Some(action) = action {
        args.insert("action".into(), Value::String(action));
    }
    // The browser can't name a file: only those of the recent list can be opened by path.
    if command == "open_path"
        && !args
            .get("path")
            .and_then(Value::as_str)
            .is_some_and(|p| app.is_recent(Path::new(p)))
    {
        return (404, "text/plain", b"not a recent song".to_vec()).into();
    }
    let result = workspace::app::call(app, command, &Request::new(&args, body));
    match (command, result) {
        // The saved file is the answer, so a browser can download it too.
        ("save", Ok(Reply::Value(asks))) if asks["status"] == "exists" => {
            (409, "application/json", asks.to_string().into_bytes()).into()
        }
        ("save", Ok(Reply::Value(saved))) => {
            let path = PathBuf::from(saved["path"].as_str().unwrap_or_default());
            match std::fs::read(&path) {
                Ok(bytes) => Answer {
                    name: Some(workspace::app::file_name(&path)),
                    ..(200, "application/octet-stream", bytes).into()
                },
                Err(error) => Failure::Save(error.to_string()).http().into(),
            }
        }
        ("beat_at", Ok(Reply::Value(beat))) => Reply::Value(serde_json::json!({ "beat": beat }))
            .http()
            .into(),
        (_, Ok(reply)) => reply.http().into(),
        (_, Err(failure)) => failure.http().into(),
    }
}

/// Answers requests on one connection until the browser closes it.
fn serve(stream: TcpStream, app: &Arc<App>, ui: &Path) -> Result<()> {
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
        let answer = answer(app, ui, &method, &target, &body);
        let name = answer.name.map_or_else(String::new, |n| {
            format!("X-Taktloft-Name: {}\r\n", percent_encode(&n))
        });
        let head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{name}Cache-Control: no-store\r\nConnection: keep-alive\r\n\r\n",
            answer.status,
            if answer.status < 300 { "OK" } else { "Error" },
            answer.content_type,
            answer.body.len()
        );
        writer.write_all(head.as_bytes())?;
        writer.write_all(&answer.body)?;
        writer.flush()?;
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_route_names_a_command_of_the_table() {
        for (_, _, command) in ROUTES {
            assert!(
                workspace::app::command(command).is_some(),
                "{command} is not in the table"
            );
        }
    }

    #[test]
    fn a_route_ending_in_a_slash_passes_the_rest_as_the_action() {
        assert_eq!(
            route("POST", "/api/inserts/add"),
            Some(("insert_add", None))
        );
        assert_eq!(
            route("POST", "/api/inserts/bypass"),
            Some(("insert_change", Some("bypass".into())))
        );
        assert_eq!(route("GET", "/api/inserts/bypass"), None);
        assert_eq!(route("POST", "/api/inserts/a/b"), None);
    }
}

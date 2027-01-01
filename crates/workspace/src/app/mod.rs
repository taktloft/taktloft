// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The UI's commands, once for both hosts (#375): the desktop app maps Tauri's IPC onto
//! [`call`], the devserver maps HTTP onto it. A command takes its arguments as a JSON object
//! (or raw bytes, `Request::body`) and answers with a [`Reply`] or a [`Failure`]; the hosts
//! turn those into their own answers (an IPC value or error, an HTTP status and body).
//!
//! [`App`] holds what the commands work on: the song in front and the other tabs, the player,
//! the session folder, the recent files, the downloads, print and export. What only a host
//! can do (the save dialog, printing measurements) goes through [`Host`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

use serde_json::{Map, Value};

use crate::{LastSession, RecentFiles, SessionDir, SongData, Tabs, Workspace};

mod audition;
mod export;
mod knobs;
mod request;
mod songs;
mod sound;
mod table;

pub use request::{Failure, OpenError, Reply, Request};
pub use table::{COMMANDS, Command, call, command};

/// The extension of Taktloft's own songs, without the dot (for the hosts' dialogs).
pub const NATIVE_EXTENSION: &str = engine::native::EXTENSION;

/// What only the host can do.
pub trait Host: Send + Sync {
    /// Prints a line: measurements and messages (the app also appends them to its report).
    fn print(&self, line: &str);
    /// Where to save a song or an export: `Ok(None)` if the user cancelled.
    fn save_path(&self, ask: &SaveAsk<'_>) -> Result<Option<PathBuf>, Failure>;
    /// Whether [`Host::save_path`] has asked before it answers with a file of this kind that
    /// exists, as a system's save dialog does.
    fn asks_to_replace(&self, kind: SaveKind) -> bool {
        let _ = kind;
        true
    }
    /// The folder for an export of several files, starting in `start`: `Ok(None)` if the user
    /// cancelled.
    fn export_folder(&self, start: Option<&Path>) -> Result<Option<PathBuf>, Failure>;
    /// Opens a file an export has written with the program the system has for it, or shows it
    /// in its folder (#812).
    fn open_export(&self, file: &Path, how: OpenExport) -> Result<(), Failure>;
}

/// What was chosen before the question whether files may be replaced.
#[derive(Clone, Debug)]
struct Asked {
    /// The song's ID: another one doesn't inherit the answer.
    song: String,
    /// The file or folder chosen.
    path: PathBuf,
    /// The files the question names, of an audio export.
    files: Vec<PathBuf>,
}

impl Asked {
    /// The question the user has just answered with yes: `request` has `replace`. Any other
    /// request takes the question back.
    fn answered(slot: &Mutex<Option<Asked>>, request: &Request, song: &str) -> Option<Asked> {
        let asked = lock(slot).take();
        let yes = request.grouped_flag("options", "replace") == Some(true);
        asked.filter(|asked| yes && asked.song == song)
    }
}

/// What [`Host::open_export`] opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenExport {
    File,
    Folder,
}

/// What is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveKind {
    Song,
    Export,
}

/// A question for [`Host::save_path`].
#[derive(Debug)]
pub struct SaveAsk<'a> {
    pub kind: SaveKind,
    /// The file name to suggest, without extension.
    pub suggested: &'a str,
    /// The name the request already gives (`name`), if any.
    pub chosen: Option<&'a str>,
    /// The extension of the file, without the dot.
    pub extension: &'a str,
    /// What kind of file it is, for the dialog's filter ("Taktloft", "WAV", ...).
    pub label: &'a str,
    /// The folder to start in: the song's own.
    pub folder: Option<&'a Path>,
}

/// How the app is set up; the folders the host only knows later have setters on [`App`].
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The SoundFont for playback (`player::find_soundfont` looks for one without it).
    pub soundfont: Option<PathBuf>,
    /// The drum kit (`player::find_kit`).
    pub kit: Option<PathBuf>,
    /// The installer's resource folder, where the sounds are looked for too.
    pub resources: Option<PathBuf>,
    /// Gets playback of every song opened ready in the background (the desktop app).
    pub prepare_playback: bool,
    /// Prints where the time of a play goes and how the audio did (the desktop app).
    pub measure: bool,
    /// Output devices without a sound card, for tests.
    pub fake_outputs: Option<player::FakeOutputs>,
    /// Input devices without a sound card, for tests.
    pub fake_inputs: Option<player::FakeInputs>,
    /// Plugins to put on every track of the song opened at start (load tests).
    pub test_inserts: Vec<String>,
    /// The demo song is the small song of the tests ([`engine::demo`], #849).
    pub test_song: bool,
}

/// What was opened at start.
#[derive(Default)]
struct StartInfo {
    name: Option<String>,
    error: Option<OpenError>,
}

/// The song in front, once loaded.
#[derive(Default)]
struct Front {
    loaded: bool,
    song: Option<Workspace>,
}

/// What the player still has to follow of the song in front ([`App::follow_song`]).
enum Step {
    /// It holds another song.
    OtherSong,
    /// The tracks changed places ([`Workspace::for_player`]).
    Tracks(Box<(model::Score, Option<player::SavedSong>)>),
    /// An undo changed the mixer ([`Workspace::mixer_for_player`]).
    Mixer(
        engine::MixerChanges,
        Box<(model::Score, HashMap<model::BlobHash, Vec<u8>>)>,
    ),
    Done,
}

/// The state the commands work on. Shared between threads as `Arc<App>`.
pub struct App {
    started: Instant,
    host: Box<dyn Host>,
    options: Options,
    /// The SoundFont and kit the player uses (for `check_sounds`).
    font: Option<PathBuf>,
    kit: Option<PathBuf>,
    /// The song in front (the active tab). Commands wait until the host has loaded it.
    front: Mutex<Front>,
    loaded: Condvar,
    /// The other songs of the window. Taken before `front` for anything that changes which
    /// song is in front, and before the player. Held for a whole change of songs, which closes
    /// the plugins of the song that leaves: not taken on the main thread either.
    tabs: Mutex<Option<Tabs>>,
    /// Never taken on the desktop app's main thread (#336): whoever holds it may wait for the
    /// plugin host thread, which waits for the main thread while it opens or closes a plugin
    /// window. The hosts run commands that take it on worker threads; what a quick command
    /// leaves to do with it, another thread does ([`App::follow_soon`], #859). The song in
    /// front is never held while something waits for the player or its plugins.
    player: Mutex<player::Session>,
    /// The ID of the song the player holds the settings of; none while another song comes to
    /// the front. Changed with the player held.
    in_player: Mutex<Option<String>>,
    /// The tuner (#202); its own lock, so it works while the player is busy.
    tuner: Mutex<player::Tuner>,
    start: Mutex<StartInfo>,
    recent: OnceLock<RecentFiles>,
    song_data: OnceLock<SongData>,
    session: OnceLock<SessionDir>,
    /// Where the old per-song settings files are (read once for Guitar Pro songs).
    settings: OnceLock<PathBuf>,
    /// Free instruments downloaded into the standard plugin folder (#383, #510).
    downloads: OnceLock<downloads::Downloads>,
    /// The songs of the last session the start page offers, until they are restored.
    last: Mutex<LastSession>,
    /// The export running or done last (#152, #157). An audio export holds the player while it
    /// renders.
    export: Mutex<Option<player::export::Job>>,
    /// The export, and the save, that ask before they replace files (#881, #883): the same
    /// request with `replace` goes on with what the user chose then.
    export_asked: Mutex<Option<Asked>>,
    save_asked: Mutex<Option<Asked>>,
    /// The pages of the print preview.
    printouts: Mutex<export::Printouts>,
    /// What every song's score marks as probably wrong (#203).
    checks: Mutex<engine::Checks>,
    /// Whether music plays, so an edit has to be cued into it.
    playing: AtomicBool,
    /// Whether a thread waits for the player to follow the edits ([`App::follow_soon`]).
    follow_waits: AtomicBool,
    /// Whether edits are heard (`audition.rs`), as the UI's setting says.
    hear_edits: AtomicBool,
    /// Where the next edit to be heard is, while a thread waits to play it.
    audition_next: Mutex<Option<model::BeatPlace>>,
    /// The number of the latest song opened; playback is prepared for that one only.
    latest_open: AtomicU64,
    /// The audio counters when the music started, to report the load when it stops.
    play_stats: Mutex<Option<player::StatsSnapshot>>,
}

/// A lock, also when another thread panicked while holding it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The file name of `path`, for messages and titles.
pub fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// What the app holds while there are no songs (the start page): a new song that is no tab
/// and not in the session.
fn placeholder() -> Workspace {
    Workspace::blank("Guitar", None)
}

pub use player::desktop_host;

/// Makes plugin windows belong to the host's main window (`id`: its native handle), so
/// Windows keeps them in front of it (#322).
pub fn set_plugin_window_owner(id: u64) {
    player::set_plugin_window_owner(Some(player::NativeWindowId(id)));
}

impl App {
    /// The app with its player; the SoundFont and the kit start loading in the background.
    /// No song yet: [`App::start`] opens one.
    pub fn new(options: Options, host: Box<dyn Host>) -> App {
        let resources = options.resources.as_deref();
        let font = player::find_soundfont(options.soundfont.as_deref(), resources);
        let kit = player::find_kit(options.kit.as_deref(), resources);
        let mut session = player::Session::new(
            font.clone(),
            player::OutputRequest {
                fake: options.fake_outputs.clone(),
                ..Default::default()
            },
        );
        // Loads next to the font; drum tracks play it once it is ready (ADR 0006).
        session.load_kit(kit.clone());
        let fake_inputs = options.fake_inputs.clone();
        App {
            started: Instant::now(),
            host,
            options,
            font,
            kit,
            front: Mutex::new(Front::default()),
            loaded: Condvar::new(),
            tabs: Mutex::new(None),
            player: Mutex::new(session),
            in_player: Mutex::new(None),
            tuner: Mutex::new(player::Tuner::new(fake_inputs)),
            start: Mutex::new(StartInfo::default()),
            recent: OnceLock::new(),
            song_data: OnceLock::new(),
            session: OnceLock::new(),
            settings: OnceLock::new(),
            downloads: OnceLock::new(),
            last: Mutex::new(LastSession::default()),
            export: Mutex::new(None),
            export_asked: Mutex::new(None),
            save_asked: Mutex::new(None),
            printouts: Mutex::new(export::Printouts::default()),
            checks: Mutex::default(),
            playing: AtomicBool::new(false),
            follow_waits: AtomicBool::new(false),
            hear_edits: AtomicBool::new(false),
            audition_next: Mutex::new(None),
            latest_open: AtomicU64::new(0),
            play_stats: Mutex::new(None),
        }
    }

    pub fn print(&self, line: &str) {
        self.host.print(line);
    }

    /// When the app started, for measurements.
    pub fn started(&self) -> Instant {
        self.started
    }

    /// The recent files list. Set once.
    pub fn set_recent(&self, recent: RecentFiles) {
        let _ = self.recent.set(recent);
    }

    /// What is remembered about each song for the person using it. Set once.
    pub fn set_song_data(&self, data: SongData) {
        let _ = self.song_data.set(data);
    }

    /// The session folder (autosave journal, open songs and view). Set once, before `start`.
    pub fn set_session_dir(&self, dir: SessionDir) {
        let _ = self.session.set(dir);
    }

    pub fn session_dir(&self) -> Option<&SessionDir> {
        self.session.get()
    }

    /// Where the old per-song settings of Guitar Pro files are. Set once.
    pub fn set_settings_dir(&self, dir: PathBuf) {
        let _ = self.settings.set(dir);
    }

    /// The free instruments on offer. Set once.
    pub fn set_downloads(&self, downloads: downloads::Downloads) {
        let _ = self.downloads.set(downloads);
    }

    /// Where the list of installed plugins is cached.
    pub fn set_plugin_cache(&self, path: PathBuf) {
        lock(&self.player).set_plugin_cache(path);
    }

    /// Plugin folders scanned besides the standard ones: Taktloft's old own folder (#383) and
    /// a `--plugin-dir` that isn't a standard one.
    pub fn set_plugin_folders(&self, folders: Vec<PathBuf>) {
        lock(&self.player).set_plugin_folders(folders);
    }

    /// Whether `path` is in the recent files list.
    pub fn is_recent(&self, path: &Path) -> bool {
        self.recent.get().is_some_and(|r| r.contains(path))
    }

    /// The files of the finished export (none while it runs or if it failed).
    pub fn export_files(&self) -> Vec<PathBuf> {
        lock(&self.export)
            .as_ref()
            .and_then(player::export::Job::files)
            .unwrap_or_default()
    }

    /// The demo song, or the tests' song in its place ([`Options::test_song`]).
    fn demo(&self) -> Workspace {
        let session = self.session.get();
        if self.options.test_song {
            Workspace::demo(session)
        } else {
            Workspace::showcase(session)
        }
    }

    /// Opens the song at start: `file`, else the demo song with `demo`, else nothing (the
    /// start page, which offers the last session's songs). A file that can't be opened leaves
    /// the reason for `start_file` and is returned. What the song says about its mixer and
    /// plugins goes into the player.
    pub fn start(self: &Arc<Self>, file: Option<&Path>, demo: bool) -> Option<OpenError> {
        let started = Instant::now();
        let session = self.session.get();
        if let Some(dir) = session {
            *lock(&self.last) = dir.last_session();
        }
        let (song, tabs, key, error) = match file {
            Some(path) => match songs::read_song(path, session) {
                Ok((song, key)) => {
                    self.remember(path);
                    lock(&self.start).name = Some(file_name(path));
                    let tabs = Tabs::new(&song);
                    (song, tabs, key, None)
                }
                Err(error) => {
                    self.print(&format!("can't open {}: {}", path.display(), error.detail));
                    lock(&self.start).error = Some(error.clone());
                    (placeholder(), Tabs::empty(), None, Some(error))
                }
            },
            None if demo => {
                let song = self.demo();
                let tabs = Tabs::new(&song);
                (song, tabs, None, None)
            }
            None => (placeholder(), Tabs::empty(), None, None),
        };
        let timings = song.open_timings();
        self.print(&format!(
            "opened in {:.1} ms (import {:.1} ms, document {:.1} ms), process start + {:.0} ms",
            started.elapsed().as_secs_f64() * 1000.0,
            timings.import,
            timings.document,
            self.started.elapsed().as_secs_f64() * 1000.0
        ));
        *lock(&self.tabs) = Some(tabs);
        // Taken before the song can be asked for: what changes the player waits until the song
        // is in it.
        let mut player = lock(&self.player);
        {
            let mut front = lock(&self.front);
            front.song = Some(song);
            front.loaded = true;
        }
        self.loaded.notify_all();
        // What the song says about its mixer and plugins comes back (plugins load in the
        // background of the first page, not before it).
        let number = self.latest_open.fetch_add(1, Ordering::SeqCst) + 1;
        let settings = self.settings.get().map(PathBuf::as_path);
        let _ = self.with_song(|song| song.take_old_settings(settings, key));
        // The song is free again while its plugins load.
        let entered = self.put_in_player(&mut player);
        drop(player);
        if entered.is_ok() {
            self.prepare_playback(number);
        }
        error
    }

    /// The song in front; waits until it has been loaded.
    fn front(&self) -> MutexGuard<'_, Front> {
        let mut front = lock(&self.front);
        while !front.loaded {
            front = self
                .loaded
                .wait(front)
                .unwrap_or_else(PoisonError::into_inner);
        }
        front
    }

    /// Runs `f` on the song in front with its file side (save, session).
    fn with_song<T>(&self, f: impl FnOnce(&mut Workspace) -> T) -> Result<T, Failure> {
        let mut front = self.front();
        match front.song.as_mut() {
            Some(song) => Ok(f(song)),
            None => Err(Failure::Internal("no song".into())),
        }
    }

    /// Runs `f` on the engine of the song in front.
    fn with_engine<T>(&self, f: impl FnOnce(&mut engine::Engine) -> T) -> Result<T, Failure> {
        self.with_song(|song| f(&mut song.engine))
    }

    /// A copy of the score of the song in front, so the song stays free while the player
    /// works with it.
    fn score(&self) -> Result<model::Score, Failure> {
        self.with_engine(|engine| engine.document().score().clone())
    }

    /// Writes what the player changed (mixer, inserts, sounds) into the song, so it is saved
    /// with it. The player is held until it is written, so that no other song can come to the
    /// front in between and get these settings (#856).
    ///
    /// The settings are by the tracks' positions: if an edit has changed the tracks and the
    /// player hasn't followed yet, they are not written but told again after it has (#848).
    fn sync_song(&self) {
        self.tell_song(&mut lock(&self.player));
    }

    /// [`App::sync_song`] for who holds the player: nothing can come between a change of the
    /// player and its way into the song. False if the song has moved on: the player is to
    /// follow it and tell again.
    fn tell_song(&self, player: &mut player::Session) -> bool {
        match player.take_changed() {
            Some(changed) => self.write_settings(player, &changed),
            None => true,
        }
    }

    /// The plugins' state and all other settings of the player go into the song. Also with the
    /// tabs held.
    fn save_player(&self, player: &mut player::Session) {
        self.take_knobs(player);
        // An edit just before can have changed the tracks or the mixer, and so can one while
        // the plugins say their state: then it is told again. (Not without end, if edits come
        // faster than that.)
        for _ in 0..5 {
            if !matches!(self.follow_song(player, &mut |_| ()), Ok(true)) {
                break;
            }
            player.save_settings();
            if self.tell_song(player) {
                break;
            }
        }
    }

    /// Writes the player's settings `changed` into the song if it is the player's and has the
    /// tracks the player knows, and no undo has just changed its mixer (this would undo the
    /// undo); otherwise the player tells them again after it has followed.
    fn write_settings(&self, session: &mut player::Session, changed: &player::SavedSong) -> bool {
        self.write_with(session, |song| {
            song.take_player_changes(changed);
        })
    }

    /// [`App::write_settings`] with `write` for the writing.
    fn write_with(
        &self,
        session: &mut player::Session,
        write: impl FnOnce(&mut Workspace),
    ) -> bool {
        let written = self.with_song(|song| {
            let tracks = &song.engine.document().score().tracks;
            let same = lock(&self.in_player).as_deref() == Some(song.id())
                && tracks.iter().map(|t| &t.id).eq(session.known_tracks())
                && !song.engine.mixer_changed();
            if same {
                write(song);
            }
            same
        });
        if written == Ok(false) {
            session.untold();
        }
        written == Ok(true)
    }

    /// After an edit, an undo or a redo: the player follows the song ([`App::follow_song`]),
    /// tells it what that changed, and music that plays is cued again, so the edit is heard.
    ///
    /// Another thread does it: the edit's answer waits neither for that nor for the player,
    /// which the desktop app's main thread must never wait for (#336, #859). Until then the
    /// player is behind the song, so whatever uses both goes through [`App::in_step`]. One
    /// thread at most waits for the player, for all edits up to the moment it gets it.
    fn follow_soon(self: &Arc<Self>) {
        if self.follow_waits.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = Arc::clone(self);
        std::thread::spawn(move || {
            let player = lock(&app.player);
            // Before the song is looked at: a later edit asks for another thread.
            app.follow_waits.store(false, Ordering::SeqCst);
            drop(player);
            app.follow();
        });
    }

    /// What [`App::follow_soon`] does.
    fn follow(&self) {
        let playing = || self.playing.load(Ordering::Relaxed);
        let copy = |song: &mut Workspace| playing().then(|| song.engine.document().score().clone());
        let Ok((score, mut player)) = self.in_step(copy) else {
            return;
        };
        self.tell_song(&mut player);
        let Some(score) = score else {
            return;
        };
        let started = Instant::now();
        match player.recue(&score) {
            Ok(true) => self.print(&format!(
                "edit cued into the music in {:.1} ms",
                started.elapsed().as_secs_f64() * 1000.0
            )),
            Ok(false) => {}
            Err(error) => self.print(&format!("cueing the edit: {error}")),
        }
    }

    /// The player, following the tracks of the song in front, and what `read` takes from the
    /// song at that moment. For everything that names a track by its position in the song: as
    /// long as the player is held, the position is the same track in both, whatever edit has
    /// let the song go just before (#856). Afterwards [`App::tell_song`] is to be called.
    ///
    /// While another song comes to the front ([`App::leave_song`] to [`App::enter_song`]), the
    /// player must neither follow the wrong song's tracks (their settings would mix) nor take
    /// changes that are lost when the next song enters it: so this waits until the change is
    /// done. Not to be called with the tabs, the player or the song held.
    fn in_step<T>(
        &self,
        read: impl FnOnce(&mut Workspace) -> T,
    ) -> Result<(T, MutexGuard<'_, player::Session>), Failure> {
        drop(self.front());
        let mut read = Some(read);
        let mut answer = None;
        let mut read = |song: &mut Workspace| answer = read.take().map(|read| read(song));
        let mut player = lock(&self.player);
        if !self.follow_song(&mut player, &mut read)? {
            drop(player);
            // The tabs are held for the whole change of songs, and here until the player is
            // ours: the next change needs it to begin.
            let _tabs = lock(&self.tabs);
            player = lock(&self.player);
            if !self.follow_song(&mut player, &mut read)? {
                // The change of songs failed half-way: the song in front enters now.
                self.put_in_player(&mut player)?;
                self.follow_song(&mut player, &mut read)?;
            }
        }
        let answer = answer.ok_or_else(|| Failure::Internal("no song".into()))?;
        Ok((answer, player))
    }

    /// If `player` holds the song in front, it follows that song, and the answer is true;
    /// `read` gets the song at the moment they agree. The song is let go while the player
    /// follows: that can load plugins.
    ///
    /// - The tracks changed places (one was added above others, moved or removed, #579): the
    ///   settings follow their tracks, and the music stops (its graph is for the old order).
    /// - An undo or redo changed the song's mixer (an amp's settings, #382; the sound and amp
    ///   of a track whose instrument changed, #523; a fader, #863): the player takes these from the song and
    ///   keeps the rest, which may be newer than the song's.
    fn follow_song(
        &self,
        player: &mut player::Session,
        read: &mut dyn FnMut(&mut Workspace),
    ) -> Result<bool, Failure> {
        loop {
            let step = self.with_song(|song| {
                if lock(&self.in_player).as_deref() != Some(song.id()) {
                    return Step::OtherSong;
                }
                let tracks = &song.engine.document().score().tracks;
                let ids: Vec<_> = tracks.iter().map(|t| t.id).collect();
                if player.tracks_changed(&ids) {
                    return Step::Tracks(Box::new(song.for_player()));
                }
                if let Some(changes) = song.engine.take_mixer_changed() {
                    let song = Box::new(song.mixer_for_player(&changes));
                    return Step::Mixer(changes, song);
                }
                read(song);
                Step::Done
            })?;
            match step {
                Step::OtherSong => return Ok(false),
                Step::Done => return Ok(true),
                Step::Tracks(song) => {
                    self.playing.store(false, Ordering::Relaxed);
                    let (score, saved) = *song;
                    player.follow_tracks(&score, saved);
                }
                Step::Mixer(changes, song) => {
                    let (score, blobs) = *song;
                    let blob = |hash: &model::BlobHash| blobs.get(hash).cloned();
                    player.sync_sounds(&score, &blob, &changes.sounds);
                    let saved = player::saved::from_mixer(&score, &blob);
                    player.sync_mixer(&score, saved, &changes.chains, &changes.routing);
                    player.sync_levels(&score, &changes.levels);
                    player.set_knobs(knobs::settings(changes.knobs));
                }
            }
        }
    }

    /// The song in front goes into `player`.
    fn put_in_player(&self, player: &mut player::Session) -> Result<(), Failure> {
        let (id, (score, saved)) = self.with_song(|song| {
            // The player gets the mixer as it is now.
            song.engine.take_mixer_changed();
            (song.id().to_string(), song.for_player())
        })?;
        player.open_song(&score, saved);
        self.set_in_player(&id);
        if let Some(settings) = player.take_migrated() {
            self.with_song(|song| song.take_migrated(&settings))?;
        }
        Ok(())
    }

    /// Notes that the player holds the song `id` now. Called with the player held.
    fn set_in_player(&self, id: &str) {
        *lock(&self.in_player) = Some(id.to_string());
    }

    /// Puts `path` at the top of the recent files. Failing to save the list is not worth an
    /// error message.
    fn remember(&self, path: &Path) {
        if let Some(recent) = self.recent.get() {
            let _ = recent.remember(path);
        }
    }

    /// Before another song comes to the front: playback stops, and what the player holds of
    /// the song in front (mixer, plugins and their state, sounds) goes into it.
    fn leave_song(&self) {
        self.playing.store(false, Ordering::Relaxed);
        let mut player = lock(&self.player);
        player.pause();
        self.save_player(&mut player);
        // From here on nothing changes in the player until the next song is in it
        // ([`App::in_step`]).
        *lock(&self.in_player) = None;
    }

    /// The song now in front goes into the player, and its playback is prepared.
    fn enter_song(self: &Arc<Self>) {
        if self.put_in_player(&mut lock(&self.player)).is_err() {
            return;
        }
        let number = self.latest_open.fetch_add(1, Ordering::SeqCst) + 1;
        self.prepare_playback(number);
    }

    /// Before the host quits: the player's state goes into the song and playback stops.
    pub fn prepare_quit(&self) {
        self.sync_song();
        lock(&self.player).pause();
    }

    /// When the window is to close: the plugins' state is saved into the songs. Whether any
    /// song of the window has unsaved changes (then the UI asks first).
    pub fn closing(&self) -> bool {
        // Waited for before the player is taken: [`App::start`] needs it to load the song.
        drop(self.front());
        self.save_player(&mut lock(&self.player));
        self.any_dirty()
    }

    /// Whether any song of the window has unsaved changes. Doesn't wait for a song that is
    /// busy.
    fn any_dirty(&self) -> bool {
        let Ok(tabs) = self.tabs.try_lock() else {
            return false;
        };
        let Ok(front) = self.front.try_lock() else {
            return false;
        };
        let Some(active) = front.song.as_ref() else {
            return false;
        };
        let Some(tabs) = tabs.as_ref() else {
            return active.engine.is_dirty();
        };
        tabs.answer(active).songs.iter().any(|s| s.dirty)
    }

    /// Closes every song as the app quits: the journals go (a new song's stays), the session
    /// keeps the tabs that are open, and only those (#667).
    pub fn close_all(&self) {
        let tabs = lock(&self.tabs).take();
        if let Some(song) = lock(&self.front).song.take() {
            song.close();
        }
        if let Some(tabs) = tabs {
            tabs.close_all();
        }
        self.settle_session();
    }

    /// The run ends: the session is what was open (#667). A start that opened nothing leaves
    /// no offer behind, except songs with unsaved changes that a crash left.
    fn settle_session(&self) {
        if let Some(session) = self.session.get() {
            session.settle();
        }
    }

    /// Ends the window's songs for an update that restarts the app (#661): the unsaved changes
    /// stay in their journals and the session keeps the tabs and the song in front, and the
    /// next start brings them back by itself, with the changes. Nothing is asked: the journal
    /// is what a crash would leave, written in full first. Playback stops and the plugins'
    /// state goes into the songs first, as for a quit.
    pub fn close_for_update(&self) {
        self.prepare_quit();
        let tabs = lock(&self.tabs).take();
        if let Some(song) = lock(&self.front).song.take() {
            song.close_keeping_changes();
        }
        if let Some(tabs) = tabs {
            tabs.close_all_keeping_changes();
        }
        self.settle_session();
        // After the songs: the mark says the session is complete.
        if let Some(session) = self.session.get() {
            session.mark_restart();
        }
    }

    /// Opens a song by its path, as the open command does (a file dropped on the window, a
    /// file given when the app is started again).
    pub fn open_path(self: &Arc<Self>, path: &Path) -> Result<Reply, Failure> {
        songs::open_path(self, path)
    }
}

/// An object of named arguments, for hosts that build one.
pub fn args(pairs: impl IntoIterator<Item = (String, Value)>) -> Map<String, Value> {
    pairs.into_iter().collect()
}

#[cfg(test)]
mod audition_tests;
#[cfg(test)]
mod mixer_undo_tests;
#[cfg(test)]
mod sound_tests;
#[cfg(test)]
mod tests;

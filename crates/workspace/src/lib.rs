// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The open song of a window (ADR 0007): where it came from, saving it, the autosave
//! journal and the session folder that lets the app bring the song back after a crash or a
//! restart. Both hosts (the desktop app and `tools/devserver`) use it.
//!
//! ```text
//! <session folder>/session.json         {"version":1,"active":"<id>","songs":[{id, file,
//!                                        imported, demo, blank, title, view}]}
//! <session folder>/songs/<id>/journal.tkj   the song's autosave journal (engine::native::journal)
//! ```
//!
//! A song comes from a Taktloft file ([`Source::Native`]), a Guitar Pro file that was
//! imported ([`Source::Imported`]; it stays an import until it is saved under a Taktloft
//! name, and saving never writes to the Guitar Pro file), the demo ([`Source::Demo`]) or the
//! "New song" command ([`Source::New`]).
//!
//! A window has several songs, one per tab ([`Tabs`]): the index lists them in tab order and
//! names the active one. A window can also have no songs: then it shows the start page, and
//! the host holds a placeholder song that is no tab.
//!
//! At start nothing is restored on its own: the start page offers the songs of the last
//! session ([`LastSession`]), exactly those that were open when the last run ended. The index
//! holds the open songs and nothing else (#667): it keeps the offer only until this run opens
//! a song of its own (or ends), so it never collects the songs of many runs. The one thing it
//! keeps beyond that is a song with unsaved changes that a crash left and that the user did
//! not restore: its journal is the only place its work is. The songs opened or saved last are
//! kept by [`RecentFiles`].

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

pub use engine::IMPORT_EXTENSIONS;
use engine::native::{self, journal};
use engine::{Engine, JournalEvent, Opened};
use model::ImportReport;
pub use player::{FakeDevice, FakeInput, FakeInputs, FakeOutputs, FakeString, pitch, strum};
use serde::{Deserialize, Serialize};

mod answers;
pub mod app;
mod player_glue;
mod recent;
mod song_data;
mod tabs;
pub mod typescript;
mod worker;

pub use answers::{
    LastSessionKind, LastSessionSong, LastSessionSongs, RecentFileEntry, SongInfo, SongTabs,
};
pub use recent::{RecentFile, RecentFiles};
pub use song_data::{SongData, SongDataMap};
pub use tabs::Tabs;
pub use worker::SaveInfo;
use worker::{Msg, SaveJob, Start, Worker};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Engine(#[from] engine::Error),
    #[error(transparent)]
    Native(#[from] native::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// A save has no name yet (a Guitar Pro import, the demo): the host asks for one.
    #[error("this song has no file yet")]
    NeedsName,
    /// The target is a file that isn't a Taktloft song; saving there would destroy it.
    #[error("{0} is not a Taktloft song and is not overwritten")]
    WouldOverwrite(String),
    #[error("saving failed: {0}")]
    Save(String),
}

/// Where the song in a workspace came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Opened from (and saved to) this Taktloft file.
    Native(PathBuf),
    /// Imported from this file of another program.
    Imported(PathBuf),
    /// The demo song.
    Demo,
    /// A new song, made with "New song"; it has no file until it is saved.
    New,
}

/// One song in `session.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionSong {
    pub id: String,
    /// The Taktloft file, if it has one.
    #[serde(default)]
    pub file: Option<String>,
    /// The file of another program it was imported from, if it is an import.
    #[serde(default)]
    pub imported: Option<String>,
    #[serde(default)]
    pub demo: bool,
    /// A new song ("New song") that has no file yet: it comes back from its journal.
    #[serde(default)]
    pub blank: bool,
    #[serde(default)]
    pub title: String,
    /// What the UI keeps of the view (mode, zoom, scroll position, cursor, shown tracks):
    /// opaque to us.
    #[serde(default)]
    pub view: Option<serde_json::Value>,
    /// What is remembered about a song that has no file yet ([`SongData`] has the others').
    #[serde(default, skip_serializing_if = "SongDataMap::is_empty")]
    pub data: SongDataMap,
}

/// `session.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionIndex {
    pub version: u32,
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub songs: Vec<SessionSong>,
}

impl Default for SessionIndex {
    fn default() -> SessionIndex {
        SessionIndex {
            version: 1,
            active: None,
            songs: Vec::new(),
        }
    }
}

/// The session folder. Clones share the index the songs of the window write into.
#[derive(Clone, Debug)]
pub struct SessionDir {
    dir: PathBuf,
    /// The index as the open songs left it; written whole on every change.
    index: Arc<Mutex<SessionIndex>>,
    /// The songs of the last run that the start page still offers (#667).
    offer: Arc<Mutex<Offer>>,
}

/// The songs of the last run that are still on offer ([`SessionDir::last_session`]).
#[derive(Debug, Default)]
struct Offer {
    /// The songs' IDs, in the order of the last run's tabs.
    ids: Vec<String>,
    /// This run has opened songs of its own (or ended): what was on offer without unsaved
    /// changes is gone from the session.
    settled: bool,
}

impl SessionDir {
    pub fn new(dir: impl Into<PathBuf>) -> SessionDir {
        SessionDir {
            dir: dir.into(),
            index: Arc::new(Mutex::new(SessionIndex::default())),
            offer: Arc::new(Mutex::new(Offer::default())),
        }
    }

    pub fn path(&self) -> &Path {
        &self.dir
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("session.json")
    }

    fn journal_path(&self, id: &str) -> PathBuf {
        self.dir.join("songs").join(id).join("journal.tkj")
    }

    /// Changes the index the open songs keep, then writes it. Losing it is not worth an
    /// error to the user: it is logged.
    fn change(&self, f: impl FnOnce(&mut SessionIndex)) {
        let index = {
            let mut index = self.index.lock().unwrap_or_else(|e| e.into_inner());
            f(&mut index);
            index.clone()
        };
        if let Err(error) = self.write(&index) {
            eprintln!("the session couldn't be written: {error}");
        }
    }

    /// Puts a song's entry into the index (in place of its old one, else at the end); the
    /// first song becomes the active one.
    fn upsert(&self, song: SessionSong) {
        self.settle_unless_offered(&song.id);
        self.change(|index| {
            if index.active.is_none() {
                index.active = Some(song.id.clone());
            }
            match index.songs.iter_mut().find(|s| s.id == song.id) {
                Some(entry) => *entry = song,
                None => index.songs.push(song),
            }
        });
    }

    /// Takes a song out of the index.
    fn remove(&self, id: &str) {
        self.change(|index| {
            index.songs.retain(|s| s.id != id);
            if index.active.as_deref() == Some(id) {
                index.active = index.songs.first().map(|s| s.id.clone());
            }
        });
    }

    /// The songs in tab order and the active one. Songs not in `order` (one that is being
    /// opened) go after them.
    fn arrange(&self, order: &[String], active: &str) {
        self.change(|index| {
            let rank = |id: &str| order.iter().position(|o| o == id).unwrap_or(order.len());
            index.songs.sort_by_key(|s| rank(&s.id));
            index.active = Some(active.to_string());
        });
    }

    /// The index; empty if there is none or it can't be read.
    pub fn read(&self) -> SessionIndex {
        self.read_checked().unwrap_or_default()
    }

    /// The index, or none if there is no index file or it can't be read (damaged, or written
    /// by a newer version): then it says nothing about which songs there are.
    fn read_checked(&self) -> Option<SessionIndex> {
        std::fs::read(self.index_path())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .filter(|index: &SessionIndex| index.version <= 1)
    }

    /// Writes the index through a temporary file. Losing it is not worth an error to the
    /// user: it returns the error for the caller to log.
    pub fn write(&self, index: &SessionIndex) -> Result<(), Error> {
        std::fs::create_dir_all(&self.dir)?;
        native::write_atomic(&self.index_path(), &serde_json::to_vec_pretty(index)?)?;
        Ok(())
    }

    /// The songs the last run left, for the start page to offer: exactly the songs that were
    /// open when it ended (or crashed). The index keeps them until this run opens a song of its
    /// own or ends ([`SessionDir::settle`]), so a crash right after a crash brings back the
    /// same tabs, while the songs of many runs never pile up (#667).
    ///
    /// The restart mark of an update (#661) is read here, once, and used up: this start brings
    /// the songs back by itself or not at all (the app was given a file, the window was
    /// closed first), and a later start shows the start page's offer.
    pub fn last_session(&self) -> LastSession {
        let checked = self.read_checked();
        // Only an index that was read says which folders belong to no song: with none, or a
        // damaged one, every journal would look like an orphan, and the journals are all
        // there is of the unsaved changes.
        if let Some(index) = &checked {
            self.remove_orphans(index);
        }
        let index = checked.unwrap_or_default();
        *self.index.lock().unwrap_or_else(|e| e.into_inner()) = index.clone();
        *self.offer.lock().unwrap_or_else(|e| e.into_inner()) = Offer {
            ids: index.songs.iter().map(|s| s.id.clone()).collect(),
            settled: false,
        };
        let after_update = self.restart_marked();
        self.clear_restart_mark();
        LastSession {
            songs: index.songs,
            active: index.active,
            after_update,
            offer: self.offer.clone(),
        }
    }

    /// This run opens a song of its own (`id`; a song that is on offer being restored is none):
    /// the offer no longer counts as the last session, so the clean songs on it leave the
    /// session. The ones with unsaved changes (a crash left them, and the user didn't restore
    /// them) stay on offer: their journal is the only place the work is.
    fn settle_unless_offered(&self, id: &str) {
        let first = {
            let offer = self.offer.lock().unwrap_or_else(|e| e.into_inner());
            if offer.settled || offer.ids.iter().any(|o| o == id) {
                return;
            }
            offer.ids.is_empty()
        };
        if first {
            self.offer.lock().unwrap_or_else(|e| e.into_inner()).settled = true;
        } else {
            self.settle();
        }
    }

    /// The run ends, or opens songs of its own: what was on offer without unsaved changes
    /// leaves the session (see [`SessionDir::settle_unless_offered`]).
    pub fn settle(&self) {
        let ids = {
            let mut offer = self.offer.lock().unwrap_or_else(|e| e.into_inner());
            if offer.settled {
                return;
            }
            offer.settled = true;
            offer.ids.clone()
        };
        let (keep, gone): (Vec<String>, Vec<String>) =
            ids.into_iter().partition(|id| self.has_unsaved(id));
        self.offer.lock().unwrap_or_else(|e| e.into_inner()).ids = keep;
        if gone.is_empty() {
            return;
        }
        self.change(|index| {
            index.songs.retain(|s| !gone.contains(&s.id));
            if index
                .active
                .as_ref()
                .is_some_and(|active| gone.contains(active))
            {
                index.active = index.songs.first().map(|s| s.id.clone());
            }
        });
        for id in &gone {
            let _ = std::fs::remove_dir_all(self.dir.join("songs").join(id));
        }
    }

    /// Deletes the song folders no entry of the index points to: nothing can restore what is
    /// in them (a crash between making the folder and writing the index, or an older version
    /// left them), and nobody would ever delete them.
    fn remove_orphans(&self, index: &SessionIndex) {
        let Ok(entries) = std::fs::read_dir(self.dir.join("songs")) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !index.songs.iter().any(|s| s.id == name) {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }

    /// Nothing is on offer any more (the songs were restored).
    fn stop_offering(&self) {
        *self.offer.lock().unwrap_or_else(|e| e.into_inner()) = Offer {
            ids: Vec::new(),
            settled: true,
        };
    }

    fn restart_mark_path(&self) -> PathBuf {
        self.dir.join("restart-after-update")
    }

    /// Notes that the app ends to install an update (#661): the next start brings the songs
    /// back by itself, without the start page's offer. The mark is the time, so one that a
    /// failed update left behind doesn't surprise a start long after.
    pub fn mark_restart(&self) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        if let Err(error) = std::fs::create_dir_all(&self.dir)
            .and_then(|()| std::fs::write(self.restart_mark_path(), now.to_string()))
        {
            eprintln!("the restart couldn't be noted: {error}");
        }
    }

    /// Whether the last run ended to install an update, a short while ago.
    pub fn restart_marked(&self) -> bool {
        let Ok(text) = std::fs::read_to_string(self.restart_mark_path()) else {
            return false;
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        text.trim()
            .parse::<u64>()
            .is_ok_and(|then| now.saturating_sub(then) <= RESTART_MARK_SECONDS)
    }

    /// Forgets the mark (the songs are back, or there is nothing to bring back).
    pub fn clear_restart_mark(&self) {
        let _ = std::fs::remove_file(self.restart_mark_path());
    }

    /// Whether the song `id` has unsaved changes in its journal.
    fn has_unsaved(&self, id: &str) -> bool {
        journal::recover(&self.journal_path(id)).is_ok_and(|r| !r.clean)
    }
}

/// How long a restart mark counts: installing takes a while (a password dialog on Linux, the
/// installer on Windows), but not an hour.
const RESTART_MARK_SECONDS: u64 = 60 * 60;

/// The songs of the last session that have not been restored yet ([`SessionDir::last_session`]).
#[derive(Clone, Debug, Default)]
pub struct LastSession {
    songs: Vec<SessionSong>,
    active: Option<String>,
    /// The last run ended to install an update: the UI brings the songs back without asking.
    after_update: bool,
    /// Which of the songs are still on offer ([`SessionDir::last_session`]).
    offer: Arc<Mutex<Offer>>,
}

impl LastSession {
    /// The songs still on offer, in tab order.
    fn offered(&self) -> Vec<&SessionSong> {
        let offer = self.offer.lock().unwrap_or_else(|e| e.into_inner());
        self.songs
            .iter()
            .filter(|song| offer.ids.contains(&song.id))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.offered().is_empty()
    }

    pub fn len(&self) -> usize {
        self.offered().len()
    }

    /// The songs for the start page, in tab order. A new song without a title has an empty
    /// name.
    pub fn songs(&self, session: &SessionDir) -> LastSessionSongs {
        let songs: Vec<LastSessionSong> = self
            .offered()
            .into_iter()
            .map(|song| {
                let (kind, name) = match (&song.file, &song.imported) {
                    (Some(path), _) => (LastSessionKind::File, file_name(path)),
                    (None, Some(path)) => (LastSessionKind::Imported, file_name(path)),
                    _ if song.demo => (LastSessionKind::Demo, song.title.clone()),
                    _ => (LastSessionKind::New, song.title.clone()),
                };
                LastSessionSong {
                    name,
                    kind,
                    unsaved: session.has_unsaved(&song.id),
                }
            })
            .collect();
        LastSessionSongs {
            after_update: self.after_update && !songs.is_empty(),
            songs,
        }
    }

    /// Brings the songs back, like [`Workspace::restore`]; afterwards there is nothing left to
    /// restore. Songs that can't come back leave the session; their names are returned.
    pub fn restore(&mut self, session: &SessionDir) -> (Vec<Restored>, Vec<String>) {
        let songs: Vec<SessionSong> = self.offered().into_iter().cloned().collect();
        self.songs.clear();
        let active = self.active.take();
        self.after_update = false;
        // The songs coming back are the session, not songs of the run's own.
        session.stop_offering();
        restore_entries(session, &songs, active.as_deref())
    }
}

/// A song that was restored, or why it wasn't.
pub struct Restored {
    pub workspace: Workspace,
    /// Whether the unsaved changes came back from the journal.
    pub from_journal: bool,
    /// Whether it was the song in front (the active tab).
    pub active: bool,
}

/// The song of a window.
pub struct Workspace {
    pub engine: Engine,
    id: String,
    source: Source,
    session: Option<SessionDir>,
    worker: Worker,
    view: Option<serde_json::Value>,
    /// What is remembered about the song, once it was asked for ([`Workspace::data`]).
    data: Option<SongDataMap>,
    /// What the import left out or guessed; not kept over a restart, the person has read it.
    import_report: ImportReport,
}

/// A workspace is used as its engine for everything that isn't about the file.
impl std::ops::Deref for Workspace {
    type Target = Engine;
    fn deref(&self) -> &Engine {
        &self.engine
    }
}

impl std::ops::DerefMut for Workspace {
    fn deref_mut(&mut self) -> &mut Engine {
        &mut self.engine
    }
}

/// A save under way: wait for it outside of any lock ([`SaveJob::wait`]), then give the
/// result to [`Workspace::finish_save`].
pub struct SaveHandle {
    reply: Receiver<Result<SaveInfo, String>>,
    revision: u64,
}

impl SaveHandle {
    pub fn wait(self) -> Result<(SaveInfo, u64), Error> {
        let info = self
            .reply
            .recv()
            .map_err(|_| Error::Save("the autosave thread is gone".into()))?
            .map_err(Error::Save)?;
        Ok((info, self.revision))
    }
}

fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(
        "{:016x}",
        nanos ^ (u64::from(std::process::id()) << 40) ^ (n << 20)
    )
}

fn sniff_native(path: &Path) -> bool {
    use std::io::Read;
    let mut head = vec![0u8; 128];
    match std::fs::File::open(path).and_then(|mut f| f.read(&mut head)) {
        Ok(n) => {
            head.truncate(n);
            native::is_native(&head)
        }
        Err(_) => false,
    }
}

/// The path a save goes to: with the Taktloft extension (a name without it gets it; the name
/// of a file Taktloft imports, like Guitar Pro's, gets it instead of its own), so a save can
/// never overwrite a Guitar Pro file. Anything else after a dot belongs to the name: the ".2"
/// of "Song v1.2" (#877).
pub fn native_path(path: &Path) -> PathBuf {
    let extension = path.extension().and_then(|e| e.to_str());
    let is = |other: &str| extension.is_some_and(|e| e.eq_ignore_ascii_case(other));
    if is(native::EXTENSION) {
        return path.to_path_buf();
    }
    // Empty: "Song." ends in a dot.
    if is("") || engine::IMPORT_EXTENSIONS.into_iter().any(is) {
        return path.with_extension(native::EXTENSION);
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(native::EXTENSION);
    name.into()
}

impl Workspace {
    fn start(
        engine: Engine,
        source: Source,
        session: Option<&SessionDir>,
        id: Option<String>,
        clean: bool,
        blobs: Vec<(model::BlobHash, Vec<u8>)>,
    ) -> Workspace {
        let mut engine = engine;
        let id = id.unwrap_or_else(new_id);
        let clean_as = clean.then(|| match &source {
            Source::Native(path) => path.to_string_lossy().into_owned(),
            _ => String::new(),
        });
        let worker = Worker::spawn(Start {
            handle: engine.document().store_handle(),
            journal: session.map(|s| s.journal_path(&id)),
            clean_as,
            blobs,
        });
        let tx = worker.tx.clone();
        engine.set_journal(Some(Box::new(move |event| {
            let _ = tx.send(match event {
                JournalEvent::Updates(bytes) => Msg::Updates(bytes),
                JournalEvent::Blob(hash, data) => Msg::Blob(hash, data),
            });
        })));
        let workspace = Workspace {
            engine,
            id,
            source,
            session: session.cloned(),
            worker,
            view: None,
            data: None,
            import_report: ImportReport::default(),
        };
        workspace.write_index();
        workspace
    }

    /// Opens a song from its bytes (a Taktloft file or one the engine imports). `path` is where
    /// the bytes came from.
    pub fn open(
        bytes: &[u8],
        path: &Path,
        session: Option<&SessionDir>,
    ) -> Result<Workspace, Error> {
        let (engine, opened) = Engine::from_bytes(bytes)?;
        let (source, report) = match opened {
            Opened::Native => (Source::Native(path.to_path_buf()), ImportReport::default()),
            Opened::Imported(report) => (Source::Imported(path.to_path_buf()), report),
        };
        let mut workspace = Workspace::start(engine, source, session, None, true, Vec::new());
        workspace.import_report = report;
        Ok(workspace)
    }

    /// A new, empty song ([`Engine::blank`]) with one guitar track named `track`.
    pub fn blank(track: &str, session: Option<&SessionDir>) -> Workspace {
        Workspace::start(
            Engine::blank(track),
            Source::New,
            session,
            None,
            true,
            Vec::new(),
        )
    }

    /// A new, empty song like [`Workspace::blank`], with the user's default stylesheet (a
    /// JSON object of settings, [`Engine::blank_with_stylesheet`]).
    pub fn blank_with_stylesheet(
        track: &str,
        stylesheet: Option<&str>,
        session: Option<&SessionDir>,
    ) -> Workspace {
        Workspace::start(
            Engine::blank_with_stylesheet(track, stylesheet),
            Source::New,
            session,
            None,
            true,
            Vec::new(),
        )
    }

    /// The demo song.
    pub fn showcase(session: Option<&SessionDir>) -> Workspace {
        let engine = Engine::showcase();
        Workspace::start(engine, Source::Demo, session, None, true, Vec::new())
    }

    /// The small song of the tests in place of the demo song ([`engine::demo`]).
    pub fn demo(session: Option<&SessionDir>) -> Workspace {
        Workspace::start(
            Engine::demo(),
            Source::Demo,
            session,
            None,
            true,
            Vec::new(),
        )
    }

    /// A workspace around an engine that was opened some other way (tests, tools).
    pub fn with_engine(engine: Engine, source: Source, session: Option<&SessionDir>) -> Workspace {
        Workspace::start(engine, source, session, None, true, Vec::new())
    }

    /// Brings back the songs of the last session: unsaved changes from the journal, else the
    /// file the song came from. Returns the workspaces in tab order (one is marked active,
    /// if any came back) and the names of songs that could not be restored.
    pub fn restore(session: &SessionDir) -> (Vec<Restored>, Vec<String>) {
        let index = session.read();
        session.stop_offering();
        // The index is written again from what comes back.
        session.change(|kept| *kept = SessionIndex::default());
        restore_entries(session, &index.songs, index.active.as_deref())
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn source(&self) -> &Source {
        &self.source
    }

    /// The song's name for the title bar: the file's name, else the song's title.
    pub fn name(&self) -> String {
        match &self.source {
            Source::Native(path) | Source::Imported(path) => file_name(&path.to_string_lossy()),
            Source::Demo | Source::New => self.engine.document().score().meta.title.clone(),
        }
    }

    /// The Taktloft file the song is saved in, if it has one.
    pub fn file(&self) -> Option<&Path> {
        match &self.source {
            Source::Native(path) => Some(path),
            _ => None,
        }
    }

    /// The song as JSON for the UI (a [`SongInfo`]); a new song that has no title yet has an
    /// empty name (the UI calls it "Untitled").
    pub fn info_json(&self) -> String {
        serde_json::to_string(&self.info()).expect("the song's info serializes")
    }

    pub(crate) fn info(&self) -> SongInfo {
        SongInfo {
            id: self.id.clone(),
            name: self.name(),
            file: self.file().map(|p| p.to_string_lossy().into_owned()),
            imported: match &self.source {
                Source::Imported(p) => Some(p.to_string_lossy().into_owned()),
                _ => None,
            },
            dirty: self.engine.is_dirty(),
            import_report: (&self.import_report).into(),
        }
    }

    /// Whether the song is a new one or the demo that nobody has changed: opening a file
    /// takes its tab.
    pub fn is_untouched(&self) -> bool {
        matches!(self.source, Source::New | Source::Demo)
            && !self.engine.is_dirty()
            && self.engine.revision() == 0
    }

    fn song_entry(&self) -> SessionSong {
        SessionSong {
            id: self.id.clone(),
            file: self.file().map(|p| p.to_string_lossy().into_owned()),
            imported: match &self.source {
                Source::Imported(p) => Some(p.to_string_lossy().into_owned()),
                _ => None,
            },
            demo: self.source == Source::Demo,
            blank: self.source == Source::New,
            title: self.engine.document().score().meta.title.clone(),
            view: self.view.clone(),
            data: self.session_data(),
        }
    }

    /// Takes what the session kept of the song besides its content.
    fn take_over(&mut self, song: &SessionSong) {
        self.view = song.view.clone();
        self.data = (!song.data.is_empty()).then(|| song.data.clone());
        self.write_index();
    }

    fn write_index(&self) {
        if let Some(session) = &self.session {
            session.upsert(self.song_entry());
        }
    }

    pub(crate) fn session(&self) -> Option<&SessionDir> {
        self.session.as_ref()
    }

    /// Remembers the UI's view of the song (opaque JSON) in the session.
    pub fn set_view(&mut self, view: serde_json::Value) {
        self.view = Some(view);
        self.write_index();
    }

    /// The view the UI remembered.
    pub fn view_state(&self) -> Option<&serde_json::Value> {
        self.view.as_ref()
    }

    /// Starts saving. `path` is where to (`None`: the song's own file); a song that has no
    /// file yet needs one ([`Error::NeedsName`]). The target gets the Taktloft extension, and
    /// an existing file that isn't a Taktloft song is never overwritten.
    ///
    /// Everything the document has been told is on its way to the autosave thread already;
    /// the thread writes its own copy, so this returns at once and the engine isn't locked
    /// while the file is written. Wait for the result with [`SaveHandle::wait`], outside any
    /// lock, then call [`Workspace::finish_save`].
    pub fn begin_save(&mut self, path: Option<&Path>) -> Result<SaveHandle, Error> {
        let target = match (path, &self.source) {
            (Some(path), _) => native_path(path),
            (None, Source::Native(path)) => path.clone(),
            (None, _) => return Err(Error::NeedsName),
        };
        if target.exists() && !sniff_native(&target) {
            return Err(Error::WouldOverwrite(file_name(&target.to_string_lossy())));
        }
        self.engine.flush_journal();
        let (reply, wait) = channel();
        let extras = self.engine.native_extras();
        let job = SaveJob {
            path: target,
            title: self.engine.document().score().meta.title.clone(),
            level: native::FORMAT_LEVEL,
            blobs: self.engine.referenced_blobs(),
            extra_manifest: extras.manifest.clone(),
            extra_entries: extras.entries.clone(),
            reply,
        };
        self.worker
            .tx
            .send(Msg::Save(Box::new(job)))
            .map_err(|_| Error::Save("the autosave thread is gone".into()))?;
        Ok(SaveHandle {
            reply: wait,
            revision: self.engine.revision(),
        })
    }

    /// A save has finished: the song is clean unless it changed since [`Workspace::begin_save`],
    /// and it belongs to the file now.
    pub fn finish_save(&mut self, info: &SaveInfo, revision: u64) {
        self.engine.mark_saved(revision);
        self.source = Source::Native(info.path.clone());
        self.write_index();
    }

    /// Saves and waits, for callers that don't mind holding the workspace (tests, tools).
    pub fn save_blocking(&mut self, path: Option<&Path>) -> Result<SaveInfo, Error> {
        let (info, revision) = self.begin_save(path)?.wait()?;
        self.finish_save(&info, revision);
        Ok(info)
    }

    /// Waits until the autosave thread has handled everything sent so far.
    pub fn flush(&mut self) {
        self.engine.flush_journal();
        self.worker.flush();
    }

    /// Closes the song as the app quits (the user has decided about unsaved changes): the
    /// journal is deleted, and the session keeps the song, so that the next start opens its
    /// file again. Dropping a workspace instead leaves the journal, as after a crash.
    ///
    /// A new song that is still empty keeps its journal, the only place it is kept; one whose
    /// changes the user threw away goes with them.
    pub fn close(mut self) {
        if self.source == Source::New && self.engine.is_dirty() {
            return self.discard();
        }
        self.write_index();
        self.engine.set_journal(None);
        let keep = self.source == Source::New;
        self.worker.close(!keep);
    }

    /// Closes the song for the app to start again at once (an update, #661) and bring it back
    /// as it is: unsaved changes stay in the journal, the only place they are kept, and the
    /// session keeps the song. This is what a crash leaves, written with the changes flushed
    /// first. A song without changes closes as [`Workspace::close`] does.
    pub fn close_keeping_changes(mut self) {
        if !self.engine.is_dirty() {
            return self.close();
        }
        self.write_index();
        self.flush();
        self.engine.set_journal(None);
        self.worker.close(false);
    }

    /// Closes the song for good (its tab was closed, or another song took its tab): the
    /// journal goes, and so does its entry in the session.
    pub fn discard(mut self) {
        if let Some(session) = &self.session {
            session.remove(&self.id);
        }
        self.engine.set_journal(None);
        self.worker.close(true);
    }
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

/// Brings back `songs` of the session (see [`Workspace::restore`]); `active` was in front.
fn restore_entries(
    session: &SessionDir,
    songs: &[SessionSong],
    active: Option<&str>,
) -> (Vec<Restored>, Vec<String>) {
    let mut restored = Vec::new();
    let mut missing = Vec::new();
    for song in songs {
        match restore_song(session, song) {
            Some(r) => restored.push(r),
            None => {
                // Nothing to restore: the journal (if any) is of no use.
                session.remove(&song.id);
                let _ = std::fs::remove_dir_all(session.path().join("songs").join(&song.id));
                let name = song
                    .file
                    .as_deref()
                    .or(song.imported.as_deref())
                    .map(file_name)
                    .unwrap_or_else(|| song.title.clone());
                missing.push(name);
            }
        }
    }
    let at = active
        .and_then(|active| {
            restored
                .iter()
                .position(|r: &Restored| r.workspace.id == active)
        })
        .unwrap_or(0);
    if let Some(r) = restored.get_mut(at) {
        r.active = true;
        let order: Vec<String> = restored.iter().map(|r| r.workspace.id.clone()).collect();
        session.arrange(&order, &order[at]);
    }
    (restored, missing)
}

/// Rebuilds one song of the session: the journal if it holds unsaved changes, else the file.
fn restore_song(session: &SessionDir, song: &SessionSong) -> Option<Restored> {
    let journal_path = session.journal_path(&song.id);
    let recovered = journal::recover(&journal_path).ok();
    let native = song.file.as_ref().map(PathBuf::from);
    let imported = song.imported.as_ref().map(PathBuf::from);
    if let Some(recovered) = recovered.filter(|r| !r.clean)
        && let Some(mut engine) = Engine::from_recovered(&recovered.base, &recovered.updates)
    {
        engine.restore_blobs(recovered.blobs.clone());
        engine.mark_changed_quiet();
        let source = match (&native, &imported) {
            (Some(path), _) => Source::Native(path.clone()),
            (None, Some(path)) => Source::Imported(path.clone()),
            (None, None) if song.blank => Source::New,
            (None, None) => Source::Demo,
        };
        // The old journal is replaced by one that starts from the recovered state.
        let mut workspace = Workspace::start(
            engine,
            source,
            Some(session),
            Some(song.id.clone()),
            false,
            recovered.blobs,
        );
        workspace.take_over(song);
        return Some(Restored {
            workspace,
            from_journal: true,
            active: false,
        });
    }
    // A new song without changes: its journal holds it (there is no file).
    if song.blank {
        let recovered = journal::recover(&journal_path).ok()?;
        let engine = Engine::from_recovered(&recovered.base, &recovered.updates)?;
        let mut workspace = Workspace::start(
            engine,
            Source::New,
            Some(session),
            Some(song.id.clone()),
            true,
            recovered.blobs,
        );
        workspace.take_over(song);
        return Some(Restored {
            workspace,
            from_journal: false,
            active: false,
        });
    }
    // Nothing unsaved: the file the song came from.
    let path = match (&native, &imported) {
        (Some(path), _) if path.is_file() => path.clone(),
        (_, Some(path)) if path.is_file() => path.clone(),
        _ if song.demo => {
            let mut workspace = Workspace::start(
                // By its title: a session of the tests, or of a version before #849.
                if song.title == engine::demo::TITLE {
                    Engine::demo()
                } else {
                    Engine::showcase()
                },
                Source::Demo,
                Some(session),
                Some(song.id.clone()),
                true,
                Vec::new(),
            );
            workspace.take_over(song);
            return Some(Restored {
                workspace,
                from_journal: false,
                active: false,
            });
        }
        _ => return None,
    };
    let bytes = std::fs::read(&path).ok()?;
    let (engine, opened) = Engine::from_bytes(&bytes).ok()?;
    let source = match opened {
        Opened::Native => Source::Native(path),
        Opened::Imported(_) => Source::Imported(path),
    };
    let mut workspace = Workspace::start(
        engine,
        source,
        Some(session),
        Some(song.id.clone()),
        true,
        Vec::new(),
    );
    workspace.take_over(song);
    Some(Restored {
        workspace,
        from_journal: false,
        active: false,
    })
}

#[cfg(test)]
mod session_tests;
#[cfg(test)]
mod tests;

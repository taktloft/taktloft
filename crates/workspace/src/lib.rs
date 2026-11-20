// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The open song of a window (ADR 0007): where it came from, saving it, the autosave
//! journal and the session folder that lets the app bring the song back after a crash or a
//! restart. Both hosts (the desktop app and `tools/devserver`) use it.
//!
//! ```text
//! <session folder>/session.json         {"version":1,"active":"<id>","songs":[{id, file,
//!                                        imported, demo, title, view}]}
//! <session folder>/songs/<id>/journal.tkj   the song's autosave journal (io_native::journal)
//! ```
//!
//! A song comes from a Taktloft file ([`Source::Native`]), a Guitar Pro file that was
//! imported ([`Source::Imported`]; it stays an import until it is saved under a Taktloft
//! name, and saving never writes to the Guitar Pro file) or the demo ([`Source::Demo`]).
//!
//! The index has room for several songs; the apps open one per window for now.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use document::Document;
use engine::{Engine, JournalEvent, Opened};
use io_native::journal;
use serde::{Deserialize, Serialize};

mod player_glue;
mod worker;

pub use worker::SaveInfo;
use worker::{Msg, SaveJob, Start, Worker};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Engine(#[from] engine::Error),
    #[error(transparent)]
    Native(#[from] io_native::Error),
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
    /// Imported from this Guitar Pro file.
    Imported(PathBuf),
    /// The demo song.
    Demo,
}

/// One song in `session.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionSong {
    pub id: String,
    /// The Taktloft file, if it has one.
    #[serde(default)]
    pub file: Option<String>,
    /// The Guitar Pro file it was imported from, if it is an import.
    #[serde(default)]
    pub imported: Option<String>,
    #[serde(default)]
    pub demo: bool,
    #[serde(default)]
    pub title: String,
    /// What the UI keeps of the view (mode, zoom, scroll position, cursor, shown tracks):
    /// opaque to us.
    #[serde(default)]
    pub view: Option<serde_json::Value>,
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

/// The session folder.
#[derive(Clone, Debug)]
pub struct SessionDir(PathBuf);

impl SessionDir {
    pub fn new(dir: impl Into<PathBuf>) -> SessionDir {
        SessionDir(dir.into())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    fn index_path(&self) -> PathBuf {
        self.0.join("session.json")
    }

    fn journal_path(&self, id: &str) -> PathBuf {
        self.0.join("songs").join(id).join("journal.tkj")
    }

    /// The index; empty if there is none or it can't be read.
    pub fn read(&self) -> SessionIndex {
        std::fs::read(self.index_path())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .filter(|index: &SessionIndex| index.version <= 1)
            .unwrap_or_default()
    }

    /// Writes the index through a temporary file. Losing it is not worth an error to the
    /// user: it returns the error for the caller to log.
    pub fn write(&self, index: &SessionIndex) -> Result<(), Error> {
        std::fs::create_dir_all(&self.0)?;
        io_native::write_atomic(&self.index_path(), &serde_json::to_vec_pretty(index)?)?;
        Ok(())
    }
}

/// A song that was restored, or why it wasn't.
pub struct Restored {
    pub workspace: Workspace,
    /// Whether the unsaved changes came back from the journal.
    pub from_journal: bool,
}

/// The song of a window.
pub struct Workspace {
    pub engine: Engine,
    id: String,
    source: Source,
    session: Option<SessionDir>,
    worker: Worker,
    view: Option<serde_json::Value>,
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
            io_native::is_native(&head)
        }
        Err(_) => false,
    }
}

/// The path a save goes to: with the Taktloft extension (a name without it gets it; a Guitar
/// Pro name gets it instead of its own), so a save can never overwrite a Guitar Pro file.
pub fn native_path(path: &Path) -> PathBuf {
    let has = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(io_native::EXTENSION));
    if has {
        path.to_path_buf()
    } else {
        path.with_extension(io_native::EXTENSION)
    }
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
        };
        workspace.write_index();
        workspace
    }

    /// Opens a song from its bytes (a Taktloft file or a Guitar Pro file). `path` is where
    /// the bytes came from.
    pub fn open(
        bytes: &[u8],
        path: &Path,
        session: Option<&SessionDir>,
    ) -> Result<Workspace, Error> {
        let (engine, opened) = Engine::from_bytes(bytes)?;
        let source = match opened {
            Opened::Native => Source::Native(path.to_path_buf()),
            Opened::GuitarPro => Source::Imported(path.to_path_buf()),
        };
        Ok(Workspace::start(
            engine,
            source,
            session,
            None,
            true,
            Vec::new(),
        ))
    }

    /// The demo song.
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
    /// file the song came from. Returns the workspaces, the one that was active first, and
    /// the names of songs that could not be restored.
    pub fn restore(session: &SessionDir) -> (Vec<Restored>, Vec<String>) {
        let index = session.read();
        let mut restored = Vec::new();
        let mut missing = Vec::new();
        for song in &index.songs {
            match restore_song(session, song) {
                Some(r) => restored.push(r),
                None => {
                    // Nothing to restore: the journal (if any) is of no use.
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
        if let Some(active) = &index.active
            && let Some(at) = restored.iter().position(|r| &r.workspace.id == active)
        {
            let first = restored.remove(at);
            restored.insert(0, first);
        }
        (restored, missing)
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
            Source::Demo => self.engine.document().score().meta.title.clone(),
        }
    }

    /// The Taktloft file the song is saved in, if it has one.
    pub fn file(&self) -> Option<&Path> {
        match &self.source {
            Source::Native(path) => Some(path),
            _ => None,
        }
    }

    /// The song as JSON for the UI: `{"id","name","file","imported","dirty"}`.
    pub fn info_json(&self) -> String {
        serde_json::json!({
            "id": self.id,
            "name": self.name(),
            "file": self.file().map(|p| p.to_string_lossy().into_owned()),
            "imported": match &self.source {
                Source::Imported(p) => Some(p.to_string_lossy().into_owned()),
                _ => None,
            },
            "dirty": self.engine.is_dirty(),
        })
        .to_string()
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
            title: self.engine.document().score().meta.title.clone(),
            view: self.view.clone(),
        }
    }

    fn write_index(&self) {
        let Some(session) = &self.session else {
            return;
        };
        let index = SessionIndex {
            version: 1,
            active: Some(self.id.clone()),
            songs: vec![self.song_entry()],
        };
        if let Err(error) = session.write(&index) {
            eprintln!("the session couldn't be written: {error}");
        }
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
            level: document::FORMAT_LEVEL,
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

    /// Closes the song (the user has decided about unsaved changes): the journal is deleted,
    /// and the session keeps the song, so that the next start opens its file again.
    /// Dropping a workspace instead leaves the journal, as after a crash.
    pub fn close(self) {
        self.write_index();
        self.discard();
    }

    /// Like [`Workspace::close`], for a song that another one replaces: the journal goes, and
    /// the session index is left to the new song.
    pub fn discard(mut self) {
        self.engine.set_journal(None);
        self.worker.close(true);
    }
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

/// Rebuilds one song of the session: the journal if it holds unsaved changes, else the file.
fn restore_song(session: &SessionDir, song: &SessionSong) -> Option<Restored> {
    let journal_path = session.journal_path(&song.id);
    let recovered = journal::recover(&journal_path).ok();
    let native = song.file.as_ref().map(PathBuf::from);
    let imported = song.imported.as_ref().map(PathBuf::from);
    if let Some(recovered) = recovered.filter(|r| !r.clean)
        && let Ok(mut document) = Document::open(&recovered.base)
    {
        let applied = recovered
            .updates
            .iter()
            .all(|updates| document.apply_updates(updates).is_ok());
        if applied {
            let mut engine = Engine::from_document(document);
            engine.restore_blobs(recovered.blobs.clone());
            engine.mark_changed_quiet();
            let source = match (&native, &imported) {
                (Some(path), _) => Source::Native(path.clone()),
                (None, Some(path)) => Source::Imported(path.clone()),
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
            workspace.view = song.view.clone();
            workspace.write_index();
            return Some(Restored {
                workspace,
                from_journal: true,
            });
        }
    }
    // Nothing unsaved: the file the song came from.
    let path = match (&native, &imported) {
        (Some(path), _) if path.is_file() => path.clone(),
        (_, Some(path)) if path.is_file() => path.clone(),
        _ if song.demo => {
            let mut workspace = Workspace::start(
                Engine::demo(),
                Source::Demo,
                Some(session),
                Some(song.id.clone()),
                true,
                Vec::new(),
            );
            workspace.view = song.view.clone();
            workspace.write_index();
            return Some(Restored {
                workspace,
                from_journal: false,
            });
        }
        _ => return None,
    };
    let bytes = std::fs::read(&path).ok()?;
    let (engine, opened) = Engine::from_bytes(&bytes).ok()?;
    let source = match opened {
        Opened::Native => Source::Native(path),
        Opened::GuitarPro => Source::Imported(path),
    };
    let mut workspace = Workspace::start(
        engine,
        source,
        Some(session),
        Some(song.id.clone()),
        true,
        Vec::new(),
    );
    workspace.view = song.view.clone();
    workspace.write_index();
    Some(Restored {
        workspace,
        from_journal: false,
    })
}

#[cfg(test)]
mod tests;

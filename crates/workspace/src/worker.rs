// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The autosave thread of one open song (ADR 0007).
//!
//! The engine feeds it what the document writes ([`engine::JournalEvent`]) through a channel;
//! sending never blocks. The thread keeps a *shadow store*, a second copy of the document
//! without a read model, and appends every update to the journal. Saving is a message too:
//! the thread writes a snapshot of its shadow store into the file, so neither the engine's
//! lock nor the keystroke that is being handled ever waits for an export or for the disk.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use engine::native::journal::Journal;
use engine::native::{self, NativeOut, Store};
use model::BlobHash;

/// How often the journal is flushed to the disk at most.
const SYNC_EVERY: Duration = Duration::from_secs(1);
/// The journal is written again as one snapshot when it grows past this many bytes...
const COMPACT_BYTES: u64 = 8 << 20;
/// ... or this many records.
const COMPACT_RECORDS: u32 = 2000;

/// What a save writes.
pub struct SaveJob {
    pub path: PathBuf,
    pub title: String,
    pub level: u32,
    /// The blobs the document names.
    pub blobs: Vec<(BlobHash, Vec<u8>)>,
    pub extra_manifest: serde_json::Map<String, serde_json::Value>,
    pub extra_entries: Vec<(String, Vec<u8>)>,
    pub reply: Sender<Result<SaveInfo, String>>,
}

/// How a save went.
#[derive(Clone, Debug)]
pub struct SaveInfo {
    pub path: PathBuf,
    pub bytes: u64,
    /// How long the thread took (snapshot, packing, writing), in milliseconds.
    pub millis: f64,
}

pub enum Msg {
    Updates(Vec<u8>),
    Blob(BlobHash, Arc<Vec<u8>>),
    Save(Box<SaveJob>),
    /// Answers when everything before it has been handled (for tests and for the close).
    Flush(Sender<()>),
    /// Ends the thread; with `delete`, the journal goes too (a clean close).
    Close {
        delete: bool,
    },
}

/// What the thread starts from.
pub struct Start {
    /// The engine's document: the thread takes its first snapshot from it.
    pub handle: Store,
    /// The journal's file; none: no journal (saving still works).
    pub journal: Option<PathBuf>,
    /// The journal starts as clean (a SAVED record after the base) with this path, or dirty.
    pub clean_as: Option<String>,
    /// Blobs not in a file yet (a recovered journal's).
    pub blobs: Vec<(BlobHash, Vec<u8>)>,
}

pub struct Worker {
    pub tx: Sender<Msg>,
    handle: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn spawn(start: Start) -> Worker {
        let (tx, rx) = channel();
        let handle = std::thread::Builder::new()
            .name("autosave".into())
            .spawn(move || run(start, rx))
            .ok();
        Worker { tx, handle }
    }

    /// Waits until everything sent so far has been handled.
    pub fn flush(&self) {
        let (reply, wait) = channel();
        if self.tx.send(Msg::Flush(reply)).is_ok() {
            let _ = wait.recv();
        }
    }

    /// Ends the thread and waits for it.
    pub fn close(&mut self, delete: bool) {
        let _ = self.tx.send(Msg::Close { delete });
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // Not a clean close: the journal stays, as after a crash.
        if self.handle.is_some() {
            let _ = self.tx.send(Msg::Close { delete: false });
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }
}

fn run(start: Start, rx: Receiver<Msg>) {
    // The first snapshot: the document as it is when the thread gets to it. Updates that
    // arrive meanwhile wait in the channel; importing them again is harmless.
    let base = match start.handle.snapshot() {
        Ok(base) => base,
        Err(error) => {
            eprintln!("autosave: the first snapshot failed: {error}");
            return drain(rx);
        }
    };
    let mut shadow = match Store::from_snapshot(&base) {
        Ok(shadow) => shadow,
        Err(error) => {
            eprintln!("autosave: {error}");
            return drain(rx);
        }
    };
    drop(start.handle);
    let mut journal = start.journal.and_then(|path| {
        let mut journal = Journal::create(&path, &base, start.clean_as.as_deref())
            .map_err(|e| eprintln!("autosave: no journal at {}: {e}", path.display()))
            .ok()?;
        for (hash, data) in &start.blobs {
            let _ = journal.append_blob(hash, data);
        }
        let _ = journal.sync();
        Some(journal)
    });
    let mut unsaved_blobs: Vec<(BlobHash, Vec<u8>)> = start.blobs;
    let mut unsynced = false;
    let mut last_sync = Instant::now();
    let mut path_of_journal = journal.as_ref().map(|j| j.path().to_path_buf());

    loop {
        let message = if unsynced {
            match rx.recv_timeout(SYNC_EVERY.saturating_sub(last_sync.elapsed())) {
                Ok(message) => Some(message),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => Some(Msg::Close { delete: false }),
            }
        } else {
            Some(rx.recv().unwrap_or(Msg::Close { delete: false }))
        };
        match message {
            None => {}
            Some(Msg::Updates(updates)) => {
                if let Err(error) = shadow.import(&updates) {
                    eprintln!("autosave: {error}");
                }
                if let Some(journal) = &mut journal {
                    if journal.append_updates(&updates).is_ok() {
                        unsynced = true;
                    }
                    if (journal.size() > COMPACT_BYTES || journal.records() > COMPACT_RECORDS)
                        && let Ok(base) = shadow.snapshot()
                    {
                        let _ = journal.compact(&base, &unsaved_blobs, None);
                    }
                }
            }
            Some(Msg::Blob(hash, data)) => {
                if let Some(journal) = &mut journal
                    && journal.append_blob(&hash, &data).is_ok()
                {
                    unsynced = true;
                }
                unsaved_blobs.push((hash, data.as_ref().clone()));
            }
            Some(Msg::Save(job)) => {
                let started = Instant::now();
                let result = save(&shadow, &job).map(|bytes| SaveInfo {
                    path: job.path.clone(),
                    bytes,
                    millis: started.elapsed().as_secs_f64() * 1000.0,
                });
                if result.is_ok() {
                    unsaved_blobs.clear();
                    if let Some(journal) = &mut journal {
                        let _ = journal.append_saved(&job.path.to_string_lossy());
                        unsynced = false;
                        last_sync = Instant::now();
                    }
                }
                let _ = job.reply.send(result);
            }
            Some(Msg::Flush(reply)) => {
                let _ = reply.send(());
            }
            Some(Msg::Close { delete }) => {
                if let Some(journal) = &mut journal {
                    let _ = journal.sync();
                }
                drop(journal);
                if delete && let Some(path) = path_of_journal.take() {
                    let _ = std::fs::remove_file(&path);
                    if let Some(dir) = path.parent() {
                        // The song's folder, if nothing else is in it.
                        let _ = std::fs::remove_dir(dir);
                    }
                }
                return;
            }
        }
        if unsynced && last_sync.elapsed() >= SYNC_EVERY {
            if let Some(journal) = &mut journal {
                let _ = journal.sync();
            }
            unsynced = false;
            last_sync = Instant::now();
        }
    }
}

/// A thread whose start failed still answers saves and flushes (with an error), so nobody
/// waits for it forever.
fn drain(rx: Receiver<Msg>) {
    while let Ok(message) = rx.recv() {
        match message {
            Msg::Save(job) => {
                let _ = job
                    .reply
                    .send(Err("the autosave could not start".to_string()));
            }
            Msg::Flush(reply) => {
                let _ = reply.send(());
            }
            Msg::Close { .. } => return,
            _ => {}
        }
    }
}

fn save(shadow: &Store, job: &SaveJob) -> Result<u64, String> {
    let snapshot = shadow.snapshot().map_err(|e| e.to_string())?;
    let bytes = native::write(&NativeOut {
        title: &job.title,
        level: job.level,
        snapshot: &snapshot,
        blobs: &job.blobs,
        extra_manifest: job.extra_manifest.clone(),
        extra_entries: &job.extra_entries,
    })
    .map_err(|e| e.to_string())?;
    native::write_atomic(&job.path, &bytes).map_err(|e| e.to_string())?;
    Ok(bytes.len() as u64)
}

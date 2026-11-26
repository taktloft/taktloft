// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The autosave journal (ADR 0007): a file the app appends to while a song is open, so that
//! a crash loses at most the last moment of work.
//!
//! ```text
//! "TKJ1"  u32 version (1)
//! record: u32 length, u32 crc32, u8 kind, payload          (length counts the payload only;
//!                                                           the CRC covers kind and payload)
//!    kind 1 BASE     the whole document (a Loro snapshot); written first, and on compaction
//!    kind 2 UPDATES  Loro updates since the previous record
//!    kind 3 SAVED    u64 unix milliseconds, UTF-8 path (empty: nothing to save, a fresh open)
//!    kind 4 BLOB     [32] sha256, bytes                (plugin states not yet in a saved file)
//! ```
//!
//! Recovery ([`recover`]) reads records until the first one that is cut off or fails its CRC
//! (a torn last write) and ignores the rest. The state is the last BASE with the UPDATES
//! after it. The song is *clean* when the last record is a SAVED one: everything in the
//! journal is in the saved file, and there is nothing to restore.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use model::BlobHash;

use crate::Error;

const MAGIC: &[u8; 4] = b"TKJ1";
const VERSION: u32 = 1;
const HEADER: usize = 8;
const BASE: u8 = 1;
const UPDATES: u8 = 2;
const SAVED: u8 = 3;
const BLOB: u8 = 4;
/// A record this large is a damaged length, not a record.
const MAX_RECORD: usize = 1 << 30;

/// The last SAVED record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedMark {
    pub unix_ms: u64,
    pub path: String,
}

/// What a journal holds.
#[derive(Clone, Debug)]
pub struct Recovered {
    /// The last BASE record.
    pub base: Vec<u8>,
    /// The UPDATES records after it, in order.
    pub updates: Vec<Vec<u8>>,
    pub blobs: Vec<(BlobHash, Vec<u8>)>,
    /// The last SAVED record, if any.
    pub saved: Option<SavedMark>,
    /// Whether the last record is a SAVED one: nothing here is newer than the saved file.
    pub clean: bool,
    /// How many bytes are good records; what follows is a torn write.
    pub valid_len: u64,
    /// How many records there are.
    pub records: u32,
}

/// An open journal, appended to.
pub struct Journal {
    path: PathBuf,
    file: Option<File>,
    records: u32,
    size: u64,
}

fn record(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(9 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    let mut crc = crc32fast::Hasher::new();
    crc.update(&[kind]);
    crc.update(payload);
    out.extend_from_slice(&crc.finalize().to_le_bytes());
    out.push(kind);
    out.extend_from_slice(payload);
    out
}

fn header() -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&VERSION.to_le_bytes());
    out
}

fn saved_payload(path: &str) -> Vec<u8> {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut payload = ms.to_le_bytes().to_vec();
    payload.extend_from_slice(path.as_bytes());
    payload
}

fn blob_payload(hash: &BlobHash, bytes: &[u8]) -> Vec<u8> {
    let mut payload = hash.to_vec();
    payload.extend_from_slice(bytes);
    payload
}

impl Journal {
    /// Starts a journal in `path` (replacing a file there) with `base` as its first record.
    /// With `saved`, a SAVED record follows: the song is clean (just opened from that file).
    pub fn create(path: &Path, base: &[u8], saved: Option<&str>) -> Result<Journal, Error> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut bytes = header();
        bytes.extend(record(BASE, base));
        let mut records = 1;
        if let Some(saved) = saved {
            bytes.extend(record(SAVED, &saved_payload(saved)));
            records += 1;
        }
        // Written next to the old file and renamed over it, so that a crash while a recovered
        // song's journal starts again leaves the old journal.
        let mut temporary = path.as_os_str().to_owned();
        temporary.push(".new");
        let temporary = PathBuf::from(temporary);
        let mut file = File::create(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_data()?;
        drop(file);
        std::fs::rename(&temporary, path)?;
        let file = std::fs::OpenOptions::new().append(true).open(path)?;
        Ok(Journal {
            path: path.to_path_buf(),
            file: Some(file),
            records,
            size: bytes.len() as u64,
        })
    }

    /// Continues the journal in `path` after recovery: what follows the last good record is
    /// cut off.
    pub fn resume(path: &Path, recovered: &Recovered) -> Result<Journal, Error> {
        // Cut with a write handle: on Windows an append-only one may not change the length.
        std::fs::OpenOptions::new()
            .write(true)
            .open(path)?
            .set_len(recovered.valid_len)?;
        let file = std::fs::OpenOptions::new().append(true).open(path)?;
        Ok(Journal {
            path: path.to_path_buf(),
            file: Some(file),
            records: recovered.records,
            size: recovered.valid_len,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// How many records there are.
    pub fn records(&self) -> u32 {
        self.records
    }

    /// The size in bytes.
    pub fn size(&self) -> u64 {
        self.size
    }

    fn append(&mut self, kind: u8, payload: &[u8]) -> Result<(), Error> {
        let bytes = record(kind, payload);
        let file = self
            .file
            .as_mut()
            .ok_or_else(|| Error::Io(std::io::Error::other("the journal is closed")))?;
        // One write per record, so a crash tears at most the last one.
        file.write_all(&bytes)?;
        self.records += 1;
        self.size += bytes.len() as u64;
        Ok(())
    }

    pub fn append_updates(&mut self, updates: &[u8]) -> Result<(), Error> {
        self.append(UPDATES, updates)
    }

    pub fn append_saved(&mut self, path: &str) -> Result<(), Error> {
        self.append(SAVED, &saved_payload(path))?;
        self.sync()
    }

    pub fn append_blob(&mut self, hash: &BlobHash, bytes: &[u8]) -> Result<(), Error> {
        self.append(BLOB, &blob_payload(hash, bytes))
    }

    /// Flushes what was appended to the disk.
    pub fn sync(&mut self) -> Result<(), Error> {
        if let Some(file) = &self.file {
            file.sync_data()?;
        }
        Ok(())
    }

    /// Replaces the journal by a fresh one: `base` (the whole document as it is now), the
    /// blobs not in a saved file yet, and a SAVED record if the song is clean. The new file is
    /// written next to the old one and renamed over it.
    pub fn compact(
        &mut self,
        base: &[u8],
        blobs: &[(BlobHash, Vec<u8>)],
        clean_as: Option<&str>,
    ) -> Result<(), Error> {
        let mut temporary = self.path.as_os_str().to_owned();
        temporary.push(".new");
        let temporary = PathBuf::from(temporary);
        let mut bytes = header();
        bytes.extend(record(BASE, base));
        let mut records = 1;
        for (hash, data) in blobs {
            bytes.extend(record(BLOB, &blob_payload(hash, data)));
            records += 1;
        }
        if let Some(path) = clean_as {
            bytes.extend(record(SAVED, &saved_payload(path)));
            records += 1;
        }
        let mut file = File::create(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        // Windows can't rename over a file that is open.
        self.file = None;
        std::fs::rename(&temporary, &self.path)?;
        self.file = Some(std::fs::OpenOptions::new().append(true).open(&self.path)?);
        self.records = records;
        self.size = bytes.len() as u64;
        Ok(())
    }
}

/// Reads a journal up to its first bad record.
pub fn recover(path: &Path) -> Result<Recovered, Error> {
    let mut bytes = Vec::new();
    File::open(path)?.read_to_end(&mut bytes)?;
    recover_bytes(&bytes)
}

/// [`recover`] for a journal already in memory.
pub fn recover_bytes(bytes: &[u8]) -> Result<Recovered, Error> {
    if bytes.len() < HEADER || bytes[..4] != *MAGIC {
        return Err(Error::Corrupt("this is not a journal".into()));
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version > VERSION {
        return Err(Error::NewerContainer(version));
    }
    let mut at = HEADER;
    let mut recovered = Recovered {
        base: Vec::new(),
        updates: Vec::new(),
        blobs: Vec::new(),
        saved: None,
        clean: false,
        valid_len: HEADER as u64,
        records: 0,
    };
    let mut have_base = false;
    while let Some(head) = bytes.get(at..at + 9) {
        let length = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let crc = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
        let kind = head[8];
        if length > MAX_RECORD {
            break;
        }
        let Some(payload) = bytes.get(at + 9..at + 9 + length) else {
            break;
        };
        let mut hasher = crc32fast::Hasher::new();
        hasher.update(&[kind]);
        hasher.update(payload);
        if hasher.finalize() != crc {
            break;
        }
        match kind {
            BASE => {
                recovered.base = payload.to_vec();
                recovered.updates.clear();
                have_base = true;
                recovered.clean = false;
            }
            UPDATES => {
                recovered.updates.push(payload.to_vec());
                recovered.clean = false;
            }
            SAVED => {
                if payload.len() < 8 {
                    break;
                }
                recovered.saved = Some(SavedMark {
                    unix_ms: u64::from_le_bytes(payload[..8].try_into().unwrap_or([0; 8])),
                    path: String::from_utf8_lossy(&payload[8..]).into_owned(),
                });
                recovered.clean = true;
            }
            BLOB => {
                if payload.len() < 32 {
                    break;
                }
                let hash: BlobHash = payload[..32].try_into().unwrap_or([0; 32]);
                recovered.blobs.push((hash, payload[32..].to_vec()));
            }
            // A kind a later version added: skipped, like an unknown manifest key.
            _ => {}
        }
        at += 9 + length;
        recovered.valid_len = at as u64;
        recovered.records += 1;
    }
    if !have_base {
        return Err(Error::Corrupt("the journal has no base".into()));
    }
    Ok(recovered)
}

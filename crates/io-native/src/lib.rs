// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Taktloft's own file format (ADR 0007): a ZIP container that holds the document's CRDT
//! snapshot, a manifest and content-addressed blobs (plugin states now, audio later).
//!
//! ```text
//! mimetype                  "application/x-taktloft", stored, first entry (sniffing)
//! manifest.json             format, container version, document format level, app and Loro
//!                           versions, title, entries (below) and the blobs
//! document/snapshot.loro    Document::snapshot(), with history
//! document/updates/NNNN.loro  optional; applied in order after the snapshot
//! blobs/<sha256 hex>        blobs, named by their hash
//! ```
//!
//! A reader refuses a container version or a document format level above its own
//! ([`Error::NewerContainer`], [`Error::NewerFormat`]). Unknown manifest keys and unknown
//! entries are ignored and handed back ([`NativeFile::extra_manifest`],
//! [`NativeFile::extra_entries`]), so a writer can copy them through and a file made by a
//! later version keeps what this version doesn't know.
//!
//! The extension is one constant, [`EXTENSION`]; everything else (the UI, the dialogs, the
//! installer's file association, the handbook) reads it from here or is tested against it.
//!
//! The [`journal`] is the format of the autosave file.

// A parser indexes into bytes that come from a file: a bad index is a panic on a broken file,
// so it is a lint here (#633; existing uses in lint-baseline.toml).
#![warn(clippy::indexing_slicing)]

use std::io::{Cursor, Read, Write};
use std::path::Path;

use model::BlobHash;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub mod journal;

/// The file extension, without the dot (owner, 2026-11-20). This is the only place it is
/// written.
pub const EXTENSION: &str = "tlft";
/// The media type, and the content of the first entry of the container.
pub const MIME: &str = "application/x-taktloft";
/// The newest container version this version reads and the one it writes.
pub const CONTAINER_VERSION: u32 = 1;
/// The value of the manifest's `format` key.
pub const FORMAT_NAME: &str = "taktloft";

const MIMETYPE: &str = "mimetype";
const MANIFEST: &str = "manifest.json";
const SNAPSHOT: &str = "document/snapshot.loro";
const BLOBS_DIR: &str = "blobs/";
/// What one entry may unpack to: a guard against a damaged or hostile file.
const MAX_ENTRY: u64 = 1 << 30;

/// What the file-format reference lists for the native format (`tools/docgen`).
pub struct FormatInfo {
    pub name: &'static str,
    pub extensions: &'static [&'static str],
    pub mime: &'static str,
    pub opens: bool,
    pub saves: bool,
    pub notes: &'static str,
}

/// The native format, for the reference.
pub const FORMAT: FormatInfo = FormatInfo {
    name: "Taktloft song",
    extensions: &[EXTENSION],
    mime: MIME,
    opens: true,
    saves: true,
    notes: "The whole song with its history, the mixer, the plugin inserts and the sound choices. A ZIP file.",
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Not a Taktloft file (no `mimetype` entry, or another one).
    #[error("this is not a Taktloft song")]
    NotNative,
    /// Made with a newer version of the app: container version.
    #[error("the file was made with a newer version of Taktloft (container version {0})")]
    NewerContainer(u32),
    /// Made with a newer version of the app: document format level.
    #[error("the file was made with a newer version of Taktloft (format level {0})")]
    NewerFormat(u32),
    /// Damaged or cut off.
    #[error("the file is damaged: {0}")]
    Corrupt(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl From<zip::result::ZipError> for Error {
    fn from(error: zip::result::ZipError) -> Error {
        match error {
            zip::result::ZipError::Io(io) => Error::Io(io),
            other => Error::Corrupt(other.to_string()),
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Error {
        Error::Corrupt(format!("the manifest: {error}"))
    }
}

/// One blob listed in the manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobEntry {
    /// `sha256:<hex>`.
    pub hash: String,
    pub path: String,
    pub size: u64,
    /// What it is: `plugin-state` (later `audio`).
    pub kind: String,
}

/// `manifest.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub container: u32,
    /// The document's format level ([`document::FORMAT_LEVEL`] of the writer).
    pub level: u32,
    #[serde(default)]
    pub app: String,
    #[serde(default)]
    pub loro: String,
    /// When it was saved, RFC 3339 (UTC).
    #[serde(default)]
    pub saved: String,
    #[serde(default)]
    pub title: String,
    pub snapshot: String,
    #[serde(default)]
    pub updates: Vec<String>,
    #[serde(default)]
    pub blobs: Vec<BlobEntry>,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// A file as read.
#[derive(Clone, Debug)]
pub struct NativeFile {
    pub manifest: Manifest,
    /// The snapshot, to open with `Document::open`.
    pub snapshot: Vec<u8>,
    /// Updates to apply after it, in order.
    pub updates: Vec<Vec<u8>>,
    /// Blobs, checked against their hashes.
    pub blobs: Vec<(BlobHash, Vec<u8>)>,
    /// Manifest keys this version doesn't know.
    pub extra_manifest: serde_json::Map<String, serde_json::Value>,
    /// Entries this version doesn't know, with their contents.
    pub extra_entries: Vec<(String, Vec<u8>)>,
}

/// What to write.
#[derive(Clone, Debug, Default)]
pub struct NativeOut<'a> {
    pub title: &'a str,
    /// The document's format level.
    pub level: u32,
    pub snapshot: &'a [u8],
    pub blobs: &'a [(BlobHash, Vec<u8>)],
    /// Unknown manifest keys read earlier, copied through.
    pub extra_manifest: serde_json::Map<String, serde_json::Value>,
    /// Unknown entries read earlier, copied through.
    pub extra_entries: &'a [(String, Vec<u8>)],
}

/// The SHA-256 of `bytes`.
pub fn hash_blob(bytes: &[u8]) -> BlobHash {
    Sha256::digest(bytes).into()
}

/// The hash as the hex text of file names and `sha256:<hex>`.
pub fn hex(hash: &BlobHash) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// The hash from its hex text.
pub fn parse_hex(text: &str) -> Option<BlobHash> {
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut hash = [0u8; 32];
    for (i, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(hash)
}

/// Whether `bytes` start like a Taktloft file: a ZIP whose first entry is a stored `mimetype`
/// that holds [`MIME`]. Guitar Pro 7 and 8 files are ZIPs too; this is what tells them apart,
/// without unpacking anything.
pub fn is_native(bytes: &[u8]) -> bool {
    // Local file header: signature, version, flags, method (offset 8), ..., compressed size
    // (18), name length (26), extra length (28), name (30).
    if bytes.len() < 30 || bytes[..4] != *b"PK\x03\x04" {
        return false;
    }
    let method = u16::from_le_bytes([bytes[8], bytes[9]]);
    let size = u32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]) as usize;
    let name = usize::from(u16::from_le_bytes([bytes[26], bytes[27]]));
    let extra = usize::from(u16::from_le_bytes([bytes[28], bytes[29]]));
    if method != 0 || bytes.get(30..30 + name) != Some(MIMETYPE.as_bytes()) {
        return false;
    }
    let start = 30 + name + extra;
    bytes.get(start..start + size) == Some(MIME.as_bytes())
}

fn read_entry<R: Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    name: &str,
) -> Result<Vec<u8>, Error> {
    let file = zip
        .by_name(name)
        .map_err(|e| Error::Corrupt(format!("{name}: {e}")))?;
    let mut bytes = Vec::new();
    file.take(MAX_ENTRY)
        .read_to_end(&mut bytes)
        .map_err(|e| Error::Corrupt(format!("{name}: {e}")))?;
    Ok(bytes)
}

/// Reads a Taktloft file.
pub fn read(bytes: &[u8]) -> Result<NativeFile, Error> {
    if !is_native(bytes) {
        return Err(Error::NotNative);
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let manifest: Manifest = serde_json::from_slice(&read_entry(&mut zip, MANIFEST)?)?;
    if manifest.format != FORMAT_NAME {
        return Err(Error::NotNative);
    }
    if manifest.container > CONTAINER_VERSION {
        return Err(Error::NewerContainer(manifest.container));
    }
    if manifest.level > document::FORMAT_LEVEL {
        return Err(Error::NewerFormat(manifest.level));
    }
    let snapshot = read_entry(&mut zip, &manifest.snapshot)?;
    let mut updates = Vec::new();
    for path in &manifest.updates {
        updates.push(read_entry(&mut zip, path)?);
    }
    let mut blobs = Vec::new();
    for entry in &manifest.blobs {
        let hash = entry
            .hash
            .strip_prefix("sha256:")
            .and_then(parse_hex)
            .ok_or_else(|| Error::Corrupt(format!("the blob hash {:?}", entry.hash)))?;
        let data = read_entry(&mut zip, &entry.path)?;
        if hash_blob(&data) != hash {
            return Err(Error::Corrupt(format!(
                "the blob {} doesn't match its hash",
                entry.path
            )));
        }
        blobs.push((hash, data));
    }
    let known = |name: &str| {
        name == MIMETYPE
            || name == MANIFEST
            || name == manifest.snapshot
            || manifest.updates.iter().any(|u| u == name)
            || manifest.blobs.iter().any(|b| b.path == name)
    };
    let names: Vec<String> = zip
        .file_names()
        .filter_map(|n| n.ok())
        .map(|n| n.into_owned())
        .collect();
    let mut extra_entries = Vec::new();
    for name in names {
        if !known(&name) && !name.ends_with('/') {
            let data = read_entry(&mut zip, &name)?;
            extra_entries.push((name, data));
        }
    }
    Ok(NativeFile {
        extra_manifest: manifest.extra.clone(),
        manifest,
        snapshot,
        updates,
        blobs,
        extra_entries,
    })
}

/// Writes a Taktloft file to memory: a fresh snapshot and no updates.
pub fn write(out: &NativeOut) -> Result<Vec<u8>, Error> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let deflated = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    let mut blob_entries = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (hash, data) in out.blobs {
        if seen.insert(*hash) {
            blob_entries.push(BlobEntry {
                hash: format!("sha256:{}", hex(hash)),
                path: format!("{BLOBS_DIR}{}", hex(hash)),
                size: data.len() as u64,
                kind: "plugin-state".to_string(),
            });
        }
    }
    let manifest = Manifest {
        format: FORMAT_NAME.to_string(),
        container: CONTAINER_VERSION,
        level: out.level,
        app: env!("CARGO_PKG_VERSION").to_string(),
        loro: "1".to_string(),
        saved: rfc3339_now(),
        title: out.title.to_string(),
        snapshot: SNAPSHOT.to_string(),
        updates: Vec::new(),
        blobs: blob_entries.clone(),
        extra: out.extra_manifest.clone(),
    };

    zip.start_file(MIMETYPE, stored)?;
    zip.write_all(MIME.as_bytes())?;
    zip.start_file(MANIFEST, deflated)?;
    zip.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
    zip.start_file(SNAPSHOT, deflated)?;
    zip.write_all(out.snapshot)?;
    let mut written = std::collections::BTreeSet::new();
    for (hash, data) in out.blobs {
        if written.insert(*hash) {
            zip.start_file(format!("{BLOBS_DIR}{}", hex(hash)), deflated)?;
            zip.write_all(data)?;
        }
    }
    for (name, data) in out.extra_entries {
        zip.start_file(name, deflated)?;
        zip.write_all(data)?;
    }
    Ok(zip.finish()?.into_inner())
}

/// Writes `bytes` to `path` through a temporary file in the same folder, flushed to disk and
/// then renamed over the target: a crash leaves the old file or the new one, never half of
/// one. (`std::fs::rename` replaces an existing file on Windows too.)
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".tmp-{}", std::process::id()));
    let temporary = std::path::PathBuf::from(temporary);
    let result = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    Ok(result?)
}

/// The current UTC time as RFC 3339, to the second (no date crate: civil-from-days).
pub fn rfc3339_now() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    rfc3339(seconds)
}

fn rfc3339(seconds: u64) -> String {
    let days = (seconds / 86400) as i64;
    let rest = seconds % 86400;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests;

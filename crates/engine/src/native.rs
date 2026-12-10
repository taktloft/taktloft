// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the composition root (`workspace`) needs of the song's storage: the Taktloft file, the
//! autosave journal and the shadow store the autosave thread keeps. `workspace` uses
//! `document` and `io-native` only through here (ADR 0009, #414); how a song is stored stays
//! the engine's business.

use document::Document;

use crate::Engine;

/// The shadow store the autosave thread keeps next to the engine's document, and the format
/// level a file is written with.
pub use document::{FORMAT_LEVEL, Store};
/// The Taktloft file (write, sniff, atomic write), the autosave journal and their error.
pub use io_native::{
    EXTENSION, Error, NativeOut, hash_blob, is_native, journal, write, write_atomic,
};

impl Engine {
    /// An engine for the state a journal recovered: its base snapshot with the updates after
    /// it. `None` if the journal's snapshot or one of its updates doesn't apply.
    pub fn from_recovered(base: &[u8], updates: &[Vec<u8>]) -> Option<Engine> {
        let mut document = Document::open(base).ok()?;
        for updates in updates {
            document.apply_updates(updates).ok()?;
        }
        Some(Engine::from_document(document))
    }

    /// The bytes of a Taktloft file of this song as a writer of a newer version would make
    /// it. Only for tests of [`Error::is_newer_format`](crate::Error::is_newer_format).
    #[doc(hidden)]
    pub fn newer_format_file_for_tests(&self) -> Vec<u8> {
        let mut document = Document::open(&self.document().snapshot().unwrap()).unwrap();
        document
            .write_format_level_for_tests(FORMAT_LEVEL + 1)
            .unwrap();
        write(&NativeOut {
            title: "x",
            level: FORMAT_LEVEL,
            snapshot: &document.snapshot().unwrap(),
            ..Default::default()
        })
        .unwrap()
    }
}

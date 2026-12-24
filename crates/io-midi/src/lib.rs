// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Standard MIDI Files (`.mid`, #154).
//!
//! **Writing** ([`export`]) puts the performance into the file, as the playback compiler makes it:
//! repeats and jumps are played out, techniques are notes, pitch bends and controllers. One
//! track per staff, after one with the tempo map, time and key signatures and section names.
//! What MIDI has no place for (strings and frets, chord names, marks and signs) is not in it.
//!
//! **Reading** ([`import`]) goes the other way and has to guess: note values and voices from
//! times ([`rhythm`]), strings and frets from pitches (the crate `fingering`). A file whose notes
//! lie exactly on a grid of note values comes back exactly; otherwise the report says so.

#![cfg_attr(not(test), warn(clippy::indexing_slicing))]

mod bends;
mod channels;
mod export;
mod import;
mod rhythm;
mod smf;
mod song;
mod tracks;

pub use export::export;
pub use import::import;

use model::{ImportReport, Score};

/// The file name extensions, without the dot; files are written with the first.
pub const EXTENSIONS: [&str; 2] = ["mid", "midi"];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not a MIDI file")]
    NotMidi,
    /// Files of independent patterns (format 2) are no songs.
    #[error("MIDI files of format {0} can't be read, only 0 and 1")]
    Format(u16),
    #[error("can't read this MIDI file: {0}")]
    Damaged(String),
}

type Result<T> = std::result::Result<T, Error>;

fn damaged(message: impl Into<String>) -> Error {
    Error::Damaged(message.into())
}

#[derive(Debug)]
pub struct Import {
    pub score: Score,
    /// What was left out or guessed.
    pub report: ImportReport,
}

/// Whether these are the bytes of a MIDI file.
pub fn is_midi(file: &[u8]) -> bool {
    smf::is_smf(file)
}

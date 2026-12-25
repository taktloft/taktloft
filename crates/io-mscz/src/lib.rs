// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads files of MuseScore 3 and 4 (`.mscz`, and the `.mscx` in it; #160).
//!
//! The file is said again as MusicXML and that is imported ([`io_musicxml`]): both formats
//! describe written music, and the hard parts (voices and rests, staves with a tab, strings and
//! frets for notes that have none, drum kits) are the same. What MusicXML has no words for is
//! worked out here first: bends that lead to a second note, lines above the staff that change
//! how notes are played, harmonics as two notes. `knowledge/musescore-file-format.md` has the
//! facts about the format.

#![cfg_attr(not(test), warn(clippy::indexing_slicing))]

mod bends;
mod chord;
mod file;
mod octaves;
mod part;
mod place;
mod staff;
mod text;
mod write;

use model::{ImportReport, Score};

pub use file::is_musescore;

/// The file name extensions of what this reads, without the dot.
pub const EXTENSIONS: [&str; 2] = ["mscz", "mscx"];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not a MuseScore file")]
    NotMuseScore,
    #[error("it is from MuseScore {0}; open and save it in MuseScore 3 or 4 first")]
    TooOld(String),
    #[error("can't read this MuseScore file: {0}")]
    Damaged(String),
}

impl From<io_musicxml::Error> for Error {
    fn from(error: io_musicxml::Error) -> Error {
        match error {
            io_musicxml::Error::Damaged(message) => Error::Damaged(message),
            other => Error::Damaged(other.to_string()),
        }
    }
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

/// Imports a MuseScore file from its bytes.
pub fn import(file: &[u8]) -> Result<Import> {
    let text = file::text(file)?;
    let (xml, mut report) = write::to_musicxml(&text)?;
    let import = io_musicxml::import_text(&xml)?;
    for (issue, count) in import.report.iter() {
        report.add_many(issue, count);
    }
    Ok(Import {
        score: import.score,
        report,
    })
}

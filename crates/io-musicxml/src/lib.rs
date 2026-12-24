// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! MusicXML (`.musicxml`, `.xml`, compressed `.mxl`; #155): the format every notation program
//! reads and writes, and what Taktloft puts on the clipboard for them.

#![cfg_attr(not(test), warn(clippy::indexing_slicing))]

mod directions;
mod drums;
mod export;
mod file;
mod harmony;
mod import;
mod links;
mod marks;
mod measures;
mod notes;
mod part;
mod song;
mod staves;
mod strings;
mod write;
mod xml;

use model::{ImportReport, Score};

pub use export::{Staves, export, issues};
pub use file::{compress, is_musicxml};
pub use import::{import, import_text};

/// The file name extensions of what this reads, without the dot. `.xml` is only read here: the
/// other formats that use it are not songs.
pub const EXTENSIONS: [&str; 3] = ["musicxml", "mxl", "xml"];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not a MusicXML file")]
    NotMusicXml,
    #[error("can't read this MusicXML file: {0}")]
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

/// The text that starts a palm mute, besides the mark on every note that has it.
pub(crate) const PALM_MUTE: &str = "P.M.";

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! TuxGuitar files (`.tg`, #165): the current format 2 (a ZIP archive with an XML score) and the
//! binary formats of TuxGuitar 1.0 to 1.6.
//!
//! Two readers, `xml` and `binary`, fill the same plain description of the file (`song`), which
//! `convert` turns into the [`model`] types. The layout of the formats and the meaning of their
//! values follow TuxGuitar's own readers (LGPL-2.1-or-later, © Julian Casadesus and the TuxGuitar
//! contributors, github.com/helge17/tuxguitar); what we know, with sources, is in
//! `knowledge/tuxguitar-format.md`.

mod beats;
mod binary;
mod convert;
mod song;
mod xml;

use model::{ImportReport, Score};

/// The file name extension, without the dot.
pub const EXTENSION: &str = "tg";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not a TuxGuitar file")]
    NotTuxGuitar,
    /// A version of the format this can't read.
    #[error("version {0} of the TuxGuitar format is not known")]
    Version(String),
    #[error("can't read this TuxGuitar file: {0}")]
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

/// Whether these are the bytes of a TuxGuitar file, of any version.
pub fn is_tuxguitar(file: &[u8]) -> bool {
    binary::version(file).is_some() || xml::version(file).is_some()
}

/// Imports a TuxGuitar file from its bytes.
pub fn import(file: &[u8]) -> Result<Import> {
    let song = if let Some(version) = binary::version(file) {
        binary::read(file, &version)?
    } else if let Some(version) = xml::version(file) {
        xml::read(file, &version)?
    } else {
        return Err(Error::NotTuxGuitar);
    };
    Ok(convert::convert(song))
}

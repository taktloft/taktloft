// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads Guitar Pro 3 to 8 files (`.gp3`, `.gp4`, `.gp5`, `.gpx`, `.gp`) into the [`model`]
//! types.
//!
//! A `.gp` file is a ZIP archive. The music is in `Content/score.gpif`, an XML format
//! ("GPIF") that Guitar Pro doesn't document. What we know about it, with sources, is in
//! `knowledge/gp-file-format.md`.
//!
//! Guitar Pro stores identical beats and notes once and refers to them by ID from every place
//! they occur. The importer expands those references: every occurrence becomes its own object
//! with its own [`model::Id`] (plan §6, finding 2).
//!
//! **Status: spike S0.** Covers the structure of the score and the common note techniques.
//! Everything it skips is counted in [`FileInfo::not_imported`], so running `gpstat` over a
//! set of files shows what the importer still lacks.

// A parser indexes into bytes that come from a file: a bad index is a panic on a broken file,
// so it is a lint here (#633; existing uses in lint-baseline.json).
#![warn(clippy::indexing_slicing)]

use std::collections::BTreeMap;

use model::Score;

mod automation;
mod container;
mod gp5;
mod gpif;
mod gpx;
mod parts;
mod sound;

pub use container::SCORE_PATH;
pub use gpif::import_gpif;

/// A file format Guitar Pro writes, and how far Taktloft reads it. The handbook's file format
/// reference is generated from [`FORMATS`] (`tools/docgen`), so update this list together
/// with the importer.
#[derive(Clone, Copy, Debug)]
pub struct Format {
    /// File name extensions, without the dot.
    pub extensions: &'static [&'static str],
    /// The Guitar Pro versions whose own format this is.
    pub versions: &'static [u8],
    pub support: Support,
    /// What Taktloft doesn't read yet from files it opens.
    pub gaps: &'static [Gap],
}

/// Something a format can hold that Taktloft doesn't read yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    /// Drum parts are left empty.
    DrumParts,
}

/// How far Taktloft reads a format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    /// Taktloft opens these files.
    Opens,
    /// Being worked on for the current milestone.
    Planned,
    /// Not before a later milestone.
    Later,
}

/// Every Guitar Pro format, newest first.
pub const FORMATS: &[Format] = &[
    Format {
        extensions: &["gp"],
        versions: &[7, 8],
        support: Support::Opens,
        gaps: &[],
    },
    Format {
        extensions: &["gpx"],
        versions: &[6],
        support: Support::Opens,
        gaps: &[Gap::DrumParts],
    },
    Format {
        extensions: &["gp5"],
        versions: &[5],
        support: Support::Opens,
        gaps: &[],
    },
    Format {
        extensions: &["gp4"],
        versions: &[4],
        support: Support::Opens,
        gaps: &[],
    },
    Format {
        extensions: &["gp3"],
        versions: &[3],
        support: Support::Opens,
        gaps: &[],
    },
];

/// Imports a Guitar Pro file (`.gp`, `.gpx`, `.gp5`, `.gp4` or `.gp3`) from its bytes.
pub fn import(file: &[u8]) -> Result<Import, Error> {
    if gp5::version(file).is_some() {
        return gp5::import(file);
    }
    let (xml, parts) = if gpx::is_gpx(file) {
        gpx::read_score(file)?
    } else {
        (
            container::read_score_xml(file)?,
            container::read_part_configuration(file),
        )
    };
    let mut import = import_gpif(&xml)?;
    // Which notation each track shows is kept next to the score, not in it (issue #141).
    if let Some(parts) = parts {
        parts::apply(&parts, &mut import.score, &mut import.info);
    }
    // Guitar Pro 6 doesn't write its version into the score.
    if gpx::is_gpx(file) && import.info.gp_version.is_empty() {
        import.info.gp_version = "6".to_string();
    }
    Ok(import)
}

/// Unpacks the score XML (GPIF) from the bytes of a `.gp` or `.gpx` file. Older files have
/// none: [`import`] reads them directly.
pub fn read_score_xml(file: &[u8]) -> Result<String, Error> {
    if gpx::is_gpx(file) {
        gpx::read_score_xml(file)
    } else {
        container::read_score_xml(file)
    }
}

#[derive(Debug)]
pub struct Import {
    pub score: Score,
    pub info: FileInfo,
}

/// Facts about the file itself, and what the importer could not take over.
#[derive(Clone, Debug, Default)]
pub struct FileInfo {
    /// Guitar Pro version that wrote the file, e.g. "8.0.0".
    pub gp_version: String,
    /// GPIF format revision, e.g. "13001".
    pub gpif_revision: String,
    /// Objects as stored in the file, before expanding shared content.
    pub stored: StoredCounts,
    /// Elements and properties the importer skipped, e.g. "Beat/Whammy" → 1. Counts stored
    /// objects, not expanded ones.
    pub not_imported: BTreeMap<String, usize>,
    /// Inconsistencies found while importing, with how often they occurred in the expanded
    /// score.
    pub warnings: BTreeMap<String, usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StoredCounts {
    pub master_bars: usize,
    pub bars: usize,
    pub voices: usize,
    pub beats: usize,
    pub notes: usize,
    pub rhythms: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not a Guitar Pro 7/8 file: {0}")]
    NotGp7(String),
    #[error("can't read this Guitar Pro 6 file: {0}")]
    Gpx(String),
    #[error("can't read this Guitar Pro 3–5 file: {0}")]
    Gp3To5(String),
    #[error("the score XML is not well-formed: {0}")]
    Xml(#[from] roxmltree::Error),
    #[error("unexpected content in the score: {0}")]
    Format(String),
}

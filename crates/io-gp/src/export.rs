// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! From a score to a `.gp` file, as Guitar Pro 7 and 8 have it.
//!
//! [`fit`] first makes the song one that the format can hold and notes what that changes; then
//! the writer writes all of it. So a file that is read again gives exactly the song [`fit`]
//! made, which the tests check with every Guitar Pro file they have and with generated songs.
//!
//! The format isn't documented. What is written where follows files that Guitar Pro wrote and
//! alphaTab's `GpifWriter.ts` (`knowledge/gp-file-format.md`).

mod beats;
#[cfg(test)]
mod details;
mod drums;
mod fit;
#[cfg(test)]
mod fitted;
mod instruments;
mod links;
mod mix;
mod music;
#[cfg(test)]
mod placed;
mod regions;
mod song;
mod strings;
#[cfg(test)]
mod tests;
mod track;
mod xml;

use std::collections::BTreeSet;
use std::io::{Cursor, Write};

use model::{ExportIssue, Score};
use zip::write::SimpleFileOptions;

use crate::container::{PARTS_PATH, SCORE_PATH};
use fit::fit;

/// Writes the tracks at these indices (`None`: all) as a `.gp` file. `progress` hears how far it
/// is (0 to 1); when it answers `false`, writing stops and the answer is `None`.
pub fn export(
    score: Score,
    tracks: Option<&[usize]>,
    progress: &mut dyn FnMut(f64) -> bool,
) -> Result<Option<Vec<u8>>, zip::result::ZipError> {
    if !progress(0.0) {
        return Ok(None);
    }
    let fitted = fit(score, tracks);
    if !progress(0.2) {
        return Ok(None);
    }
    let xml = song::write(&fitted, &mut |share| progress(0.2 + 0.7 * share));
    let Some(xml) = xml else {
        return Ok(None);
    };
    let file = pack(&fitted.score, &xml)?;
    Ok(progress(1.0).then_some(file))
}

/// What of the song a `.gp` file can't hold as it is.
pub fn issues(score: &Score, tracks: Option<&[usize]>) -> BTreeSet<ExportIssue> {
    fit(score.clone(), tracks).issues
}

/// The archive: the score, and next to it what the program shows of it.
fn pack(score: &Score, xml: &str) -> Result<Vec<u8>, zip::result::ZipError> {
    // The same song always gives the same file: no time in it.
    let options = SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, content: &[u8]| {
        archive.start_file(name, options)?;
        archive.write_all(content)?;
        Ok::<_, zip::result::ZipError>(())
    };
    add("VERSION", b"7.0")?;
    // No settings: the program's own.
    add("Content/BinaryStylesheet", &0u32.to_be_bytes())?;
    add(PARTS_PATH, &part_configuration(score))?;
    add("Content/LayoutConfiguration", &layout_configuration(score))?;
    add(SCORE_PATH, xml.as_bytes())?;
    Ok(archive.finish()?.into_inner())
}

/// Which notation each track shows, in the view of all tracks and in the one of its own
/// (`parts.rs` reads it).
fn part_configuration(score: &Score) -> Vec<u8> {
    let flags = score.tracks.iter().map(|track| {
        let notation = track.notation;
        u8::from(notation.standard) + 2 * u8::from(notation.tab) + 4 * u8::from(notation.slash)
    });
    let flags: Vec<u8> = flags.collect();
    let views = std::iter::once(flags.as_slice()).chain(flags.chunks(1));
    let mut out = (flags.len() as u32 + 1).to_be_bytes().to_vec();
    for view in views {
        // Rests of several bars are not drawn as one.
        out.push(0);
        out.extend((view.len() as u32).to_be_bytes());
        out.extend(view);
    }
    // The view that is open: of a single track its own, which Guitar Pro does too.
    out.extend(u32::from(flags.len() == 1).to_be_bytes());
    out
}

/// Zoom (4 is 100 %), pages below each other, whether the voices are drawn apart, and the
/// tracks that are shown: all of them.
fn layout_configuration(score: &Score) -> Vec<u8> {
    let mut out = 4u32.to_be_bytes().to_vec();
    let bars = score.bars();
    let voices = bars.flat_map(|bar| &bar.voices).any(|voice| voice.slot > 0);
    out.extend([0, if voices { 0xff } else { 0 }]);
    out.resize(out.len() + 2 * score.tracks.len(), 0xff);
    out
}

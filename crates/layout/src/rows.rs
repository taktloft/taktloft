// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rows of a staff: the notes, and what is written above and below them, each kind in a
//! row of its own (plan §11 step 4, #167).
//!
//! A column draws everything where the song-wide layout has it ([`crate::Lanes`],
//! [`crate::SystemLanes`]) and says which row each item belongs to. A system is then stacked
//! row by row ([`crate::placement`]): each row moves as a whole, as close to the staff as its
//! items get without touching what is nearer. So "P.M." or the lyrics stay on one line
//! through a system, and nothing drawn in a row of its own can run into anything else.
//!
//! **A new kind of text or sign above or below a staff** needs no lane arithmetic for that:
//!
//! 1. add a [`Row`], in [`ABOVE`] or [`BELOW`] where it belongs in the order outwards from the
//!    staff, with its distances in [`Row::gap`] and [`Row::staff_gap`];
//! 2. give it a place in the song-wide layout (a field in `Lanes` or `SystemLanes`, set in
//!    `new.rs` when the song uses it): that is what the horizontal view shows;
//! 3. draw it there in the column, after `self.row(staff, Row::…)`.

use std::ops::Range;

use crate::display::DisplayList;

/// One row of a drawn staff. The numbers are the drawing order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(crate) enum Row {
    /// The staff itself: notes, stems, beams, rests, ties, slurs, tuplets, articulations,
    /// clefs, signatures, a tab staff's rhythm, and bends, which rise from their notes.
    Notes,
    /// The small clef after a bar line ([`model::Choice::ClefChanges`]): it belongs to the
    /// staff as the notes do, but isn't drawn where the bar begins a system.
    ClefChange,
    Whammy,
    Vibrato,
    /// Vibrato with the whammy bar.
    BarVibrato,
    Harmonic,
    PalmMute,
    LetRing,
    Rasgueado,
    /// Trills, slap, pop, tap, golpe, pick strokes, fades.
    Marks,
    /// 8va and 15ma with their brackets.
    OctaveAbove,
    Fermata,
    /// Free text on the beats.
    Text,
    BarNumber,
    /// Chords shown as a name only.
    ChordName,
    /// Chords with a fretboard diagram, their names above it.
    ChordDiagram,
    Volta,
    /// Segno, Coda, D.S., Fine, …
    Direction,
    Tempo,
    Section,
    /// 8vb and 15mb with their brackets.
    OctaveBelow,
    /// Dynamics and hairpins.
    Dynamics,
    /// All lines of the lyrics.
    Lyrics,
    /// The sustain pedal of a track, under its lowest staff.
    Pedal,
    /// Bar lines that go on to the next staff: from this staff's top line to that one's.
    JoinedBarLine,
    /// The brace of the grand staff that begins with this staff.
    Brace,
}

/// The rows above a staff, from the staff outwards.
pub(crate) const ABOVE: [Row; 18] = [
    Row::Whammy,
    Row::Vibrato,
    Row::BarVibrato,
    Row::Harmonic,
    Row::PalmMute,
    Row::LetRing,
    Row::Rasgueado,
    Row::Marks,
    Row::OctaveAbove,
    Row::Fermata,
    Row::Text,
    Row::BarNumber,
    Row::ChordName,
    Row::ChordDiagram,
    Row::Volta,
    Row::Direction,
    Row::Tempo,
    Row::Section,
];

/// The rows below a staff, from the staff outwards.
pub(crate) const BELOW: [Row; 4] = [Row::OctaveBelow, Row::Dynamics, Row::Lyrics, Row::Pedal];

/// How many rows a staff has.
pub(crate) const ROWS: usize = Row::Brace as usize + 1;

impl Row {
    /// The space between an item of the row and what is nearer to the staff.
    pub(crate) fn gap(self) -> f32 {
        match self {
            Row::BarNumber => 0.35,
            Row::Dynamics | Row::Lyrics | Row::Pedal => 0.6,
            Row::Tempo | Row::Section => 0.8,
            _ => 0.5,
        }
    }

    /// The space between an item of the row and the staff's nearest line, at least.
    pub(crate) fn staff_gap(self) -> f32 {
        match self {
            Row::BarNumber => 0.5,
            Row::Text => 1.2,
            Row::Dynamics => 1.2,
            Row::Lyrics | Row::Pedal => 1.6,
            Row::Direction | Row::Tempo | Row::Section => 1.5,
            _ => 1.0,
        }
    }
}

/// The number of a staff's row among all rows of a system.
pub(crate) fn index(staff: usize, row: Row) -> usize {
    staff * ROWS + row as usize
}

/// Where the items of one row begin in a column's lists; they end where the next run begins.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Run {
    /// [`index`] of the row.
    pub row: u32,
    pub glyphs: u32,
    pub quads: u32,
}

/// The glyphs and quads of run `k`.
pub(crate) fn items(runs: &[Run], k: usize, list: &DisplayList) -> (Range<usize>, Range<usize>) {
    let end = runs
        .get(k + 1)
        .map_or((list.glyphs.len(), list.quads.len()), |next| {
            (next.glyphs as usize, next.quads as usize)
        });
    (
        runs[k].glyphs as usize..end.0,
        runs[k].quads as usize..end.1,
    )
}

/// Sorts a list drawn in `runs` by row (stable: a row keeps its drawing order). Returns the
/// runs of the sorted list, one for each row that has items.
pub(crate) fn sort(runs: &[Run], list: &mut DisplayList) -> Vec<Run> {
    let mut order: Vec<usize> = (0..runs.len()).collect();
    order.sort_by_key(|&k| runs[k].row);
    let mut glyphs = Vec::with_capacity(list.glyphs.len());
    let mut quads = Vec::with_capacity(list.quads.len());
    let mut sorted: Vec<Run> = Vec::new();
    for k in order {
        let (g, q) = items(runs, k, list);
        if g.is_empty() && q.is_empty() {
            continue;
        }
        if sorted.last().is_none_or(|run| run.row != runs[k].row) {
            sorted.push(Run {
                row: runs[k].row,
                glyphs: glyphs.len() as u32,
                quads: quads.len() as u32,
            });
        }
        glyphs.extend_from_slice(&list.glyphs[g]);
        quads.extend_from_slice(&list.quads[q]);
    }
    (list.glyphs, list.quads) = (glyphs, quads);
    sorted
}

/// Where each staff's items begin in a sorted list, one more entry than there are staves.
pub(crate) fn staff_bands(runs: &[Run], list: &DisplayList, staves: usize) -> (Vec<u32>, Vec<u32>) {
    let end = (list.glyphs.len() as u32, list.quads.len() as u32);
    (0..=staves)
        .map(|staff| {
            let first = runs.partition_point(|run| (run.row as usize) < staff * ROWS);
            runs.get(first).map_or(end, |run| (run.glyphs, run.quads))
        })
        .unzip()
}

/// A column that is a drawing alone, with nothing to click in it.
impl From<DisplayList> for crate::Column {
    fn from(display: DisplayList) -> crate::Column {
        crate::Column {
            display,
            ..crate::Column::default()
        }
    }
}

impl crate::Column {
    /// Takes out what row `row` draws.
    pub(crate) fn remove_row(&mut self, row: usize) {
        let Some(k) = self.runs.iter().position(|run| run.row as usize == row) else {
            return;
        };
        let (glyphs, quads) = items(&self.runs, k, &self.display);
        self.runs.remove(k);
        for run in &mut self.runs[k..] {
            run.glyphs -= glyphs.len() as u32;
            run.quads -= quads.len() as u32;
        }
        self.display.glyphs.drain(glyphs);
        self.display.quads.drain(quads);
        let staves = self.glyph_bands.len().saturating_sub(1);
        (self.glyph_bands, self.quad_bands) = staff_bands(&self.runs, &self.display, staves);
    }
}

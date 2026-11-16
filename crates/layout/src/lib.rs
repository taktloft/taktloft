// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Layout: from a score to display lists (plan §11; spike S2, ADR 0004).
//!
//! This is the **horizontal view**: the whole song is one long system, the staves of every
//! shown track ([`Options::tracks`]) stacked, cut into **columns**, one per master bar. A column holds everything drawn between
//! two master bar lines on all staves, with x relative to its left edge; the UI places the
//! columns side by side. So an edit that makes a bar wider re-lays out that one column, and
//! the columns after it only move.
//!
//! Spacing is **time-aligned** (plan §11, step 2): inside a column, x positions belong to
//! points in time shared by all staves, not to bars. A staff with its own bar lines (a meter
//! region, plan §9) still lines up with the others by time; without regions this behaves
//! like ordinary bar-by-bar spacing.
//!
//! ```text
//!  Score ──▶ Layout::new        staves stacked (vertical layout, once per structure)
//!        ──▶ Layout::lay_out    columns, lazily and in parallel: spacing + engraving
//!        ──▶ Layout::relayout_bar   after an edit: the column(s) of that bar again
//! ```
//!
//! Units are staff spaces, y downwards from the top of the system. Coordinates and colours
//! are explained in [`display`].
//!
//! **Status: spike S2.** Draws tab (with rhythm), standard notation and drum notation with
//! noteheads, stems, beams, flags, rests, dots, accidentals, ledger lines, clefs, key and time
//! signatures, bar numbers and sections. Not yet: ties and slurs, articulations and effects,
//! grace notes, tuplet brackets, repeats and endings, collision avoidance between voices, page
//! view (ADR 0004).

use std::collections::HashMap;
use std::ops::Range;

use model::{Id, InstrumentKind, Score, TimelineBar};
use timing::Rational;

mod column;
pub mod display;
pub mod glyphs;
mod notation;

use display::{BarTarget, BeatTarget, DisplayList, NoteTarget};

/// Distance between the lines of a tab staff, in staff spaces.
pub const TAB_LINE_SPACING: f32 = 1.5;

/// How a staff is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StaffKind {
    /// Five lines, standard notation.
    Standard,
    /// One line per string, fret numbers, rhythm below.
    Tab,
    /// Five lines, drum notation.
    Percussion,
}

/// One drawn staff. A staff of the score can be drawn twice: as standard notation and as tab.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct StaffLayout {
    pub kind: StaffKind,
    /// Index into [`Layout::model_staves`].
    pub model: u16,
    /// y of the top line.
    pub top: f32,
    pub lines: u8,
    pub line_spacing: f32,
}

impl StaffLayout {
    /// y of the bottom line.
    pub fn bottom(&self) -> f32 {
        self.top + f32::from(self.lines.saturating_sub(1)) * self.line_spacing
    }

    pub fn middle(&self) -> f32 {
        (self.top + self.bottom()) / 2.0
    }
}

/// A staff of the score and the staves it is drawn as.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelStaff {
    pub track: usize,
    pub staff: usize,
    pub id: Id,
    pub kind: InstrumentKind,
    /// Indices into [`Layout::staves`]. Drum staves are `standard` with kind
    /// [`StaffKind::Percussion`].
    pub standard: Option<usize>,
    pub tab: Option<usize>,
    pub has_regions: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Options {
    /// Show fretted instruments in standard notation above the tab (Guitar Pro's default).
    pub standard_with_tab: bool,
    /// The tracks shown (indices into the score's tracks), or `None` for all. Hidden tracks
    /// get no staves. Indices that don't exist are ignored; if none of them exists, all
    /// tracks are shown.
    pub tracks: Option<Vec<usize>>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            standard_with_tab: true,
            tracks: None,
        }
    }
}

impl Options {
    /// Whether track `index` of a score with `count` tracks is shown.
    pub fn shows_track(&self, index: usize, count: usize) -> bool {
        match &self.tracks {
            Some(tracks) if tracks.iter().any(|&t| t < count) => tracks.contains(&index),
            _ => true,
        }
    }
}

/// Everything drawn in one column, and what can be clicked in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Column {
    /// From this column's left bar line to the next one's.
    pub width: f32,
    /// Items sorted by drawn staff (stable, so each staff keeps its drawing order):
    /// `glyph_bands[k] .. glyph_bands[k + 1]` are the glyphs of staff `k`, likewise for quads.
    /// The UI draws only the staves in view (plan §11: only visible parts are drawn).
    pub display: DisplayList,
    pub glyph_bands: Vec<u32>,
    pub quad_bands: Vec<u32>,
    pub bars: Vec<BarTarget>,
    pub beats: Vec<BeatTarget>,
    pub notes: Vec<NoteTarget>,
}

/// The horizontal layout of a score. Holds the columns laid out so far; it doesn't keep the
/// score, so every call that needs it takes the current one.
#[derive(Clone, Debug)]
pub struct Layout {
    options: Options,
    model_staves: Vec<ModelStaff>,
    staves: Vec<StaffLayout>,
    /// Where each staff's band starts: halfway between it and the staff above. Everything
    /// drawn below that line, down to the next band, belongs to the staff.
    band_tops: Vec<f32>,
    height: f32,
    /// Where each master bar starts; one more entry than there are master bars.
    starts: Vec<Rational>,
    master_index: HashMap<Id, usize>,
    /// Local bar → the master bars its region covers.
    local_bars: HashMap<Id, Range<usize>>,
    columns: Vec<Option<Column>>,
}

/// Columns laid out in parallel when at least this many are asked for at once.
const PARALLEL_MIN: usize = 16;

/// Space above the first staff, for section names and bar numbers.
const TOP_MARGIN: f32 = 5.0;
/// Above a five-line staff: stems up, beams, ledger lines. Drum staves need more: hi-hats
/// and cymbals sit above the staff with their stems up. Fixed for now; collision avoidance
/// between staves (skylines, plan §11 step 4) comes with page view.
const ABOVE_STANDARD: f32 = 2.5;
const ABOVE_PERCUSSION: f32 = 5.0;
/// Below a five-line staff: stems, ledger lines.
const BELOW_STANDARD: f32 = 7.5;
/// Below a tab staff: the rhythm.
const BELOW_TAB: f32 = 6.0;
const BETWEEN_TRACKS: f32 = 1.5;

impl Layout {
    /// Stacks the staves of `score`; lays out no columns yet.
    pub fn new(score: &Score, options: Options) -> Layout {
        let mut model_staves = Vec::new();
        let mut staves = Vec::new();
        let mut y = TOP_MARGIN;
        for (track_index, track) in score.tracks.iter().enumerate() {
            if !options.shows_track(track_index, score.tracks.len()) {
                continue;
            }
            let kind = track.instrument.kind;
            for (staff_index, staff) in track.staves.iter().enumerate() {
                let model = model_staves.len() as u16;
                let mut entry = ModelStaff {
                    track: track_index,
                    staff: staff_index,
                    id: staff.id,
                    kind,
                    standard: None,
                    tab: None,
                    has_regions: !staff.regions.is_empty(),
                };
                let fretted = kind == InstrumentKind::Fretted && !staff.tuning.is_empty();
                if !fretted || options.standard_with_tab {
                    y += if kind == InstrumentKind::Drums {
                        ABOVE_PERCUSSION
                    } else {
                        ABOVE_STANDARD
                    };
                    entry.standard = Some(staves.len());
                    staves.push(StaffLayout {
                        kind: if kind == InstrumentKind::Drums {
                            StaffKind::Percussion
                        } else {
                            StaffKind::Standard
                        },
                        model,
                        top: y,
                        lines: 5,
                        line_spacing: 1.0,
                    });
                    y += 4.0 + BELOW_STANDARD;
                }
                if fretted {
                    let lines = staff.tuning.len().min(12) as u8;
                    entry.tab = Some(staves.len());
                    let tab = StaffLayout {
                        kind: StaffKind::Tab,
                        model,
                        top: y,
                        lines,
                        line_spacing: TAB_LINE_SPACING,
                    };
                    y = tab.bottom() + BELOW_TAB;
                    staves.push(tab);
                }
                model_staves.push(entry);
            }
            y += BETWEEN_TRACKS;
        }

        let band_tops = staves
            .iter()
            .enumerate()
            .map(|(k, staff)| match k {
                0 => f32::MIN,
                _ => (staves[k - 1].bottom() + staff.top) / 2.0,
            })
            .collect();
        let starts = score.master_bar_starts();
        let master_index = score
            .master_bars
            .iter()
            .enumerate()
            .map(|(index, bar)| (bar.id, index))
            .collect();
        let mut local_bars = HashMap::new();
        for staff in score.tracks.iter().flat_map(|track| &track.staves) {
            for region in &staff.regions {
                let (Some(first), Some(last)) = (
                    score.master_bar_index(region.first_bar),
                    score.master_bar_index(region.last_bar),
                ) else {
                    continue;
                };
                for bar in &region.bars {
                    local_bars.insert(bar.id, first..last.max(first) + 1);
                }
            }
        }
        Layout {
            options,
            model_staves,
            staves,
            band_tops,
            height: y,
            starts,
            master_index,
            local_bars,
            columns: vec![None; score.master_bars.len()],
        }
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    pub fn staves(&self) -> &[StaffLayout] {
        &self.staves
    }

    pub fn model_staves(&self) -> &[ModelStaff] {
        &self.model_staves
    }

    /// Height of the system: from its top to below the last staff.
    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn column_count(&self) -> usize {
        self.columns.len()
    }

    pub fn column(&self, index: usize) -> Option<&Column> {
        self.columns.get(index).and_then(Option::as_ref)
    }

    /// The column's width if it is laid out, otherwise a guess from its length in time, so
    /// that the UI can size its scroll range before everything is laid out.
    pub fn width_or_estimate(&self, index: usize) -> f32 {
        match &self.columns[index] {
            Some(column) => column.width,
            None => 4.0 + 24.0 * (self.starts[index + 1] - self.starts[index]).to_f64() as f32,
        }
    }

    /// Lays out the columns in `range` that aren't laid out yet. Returns their indices.
    pub fn lay_out(&mut self, score: &Score, range: Range<usize>) -> Vec<usize> {
        let range = range.start.min(self.columns.len())..range.end.min(self.columns.len());
        let missing: Vec<usize> = range.filter(|&i| self.columns[i].is_none()).collect();
        if missing.is_empty() {
            return missing;
        }
        let laid_out = {
            let context = column::Context::new(score, self);
            if missing.len() < PARALLEL_MIN {
                missing
                    .iter()
                    .map(|&i| column::lay_out(&context, i))
                    .collect::<Vec<_>>()
            } else {
                let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
                let chunk = missing.len().div_ceil(threads);
                std::thread::scope(|scope| {
                    let handles: Vec<_> = missing
                        .chunks(chunk)
                        .map(|indices| {
                            let context = &context;
                            scope.spawn(move || {
                                indices
                                    .iter()
                                    .map(|&i| column::lay_out(context, i))
                                    .collect::<Vec<_>>()
                            })
                        })
                        .collect();
                    handles
                        .into_iter()
                        .flat_map(|handle| handle.join().expect("layout thread panicked"))
                        .collect()
                })
            }
        };
        for (&index, column) in missing.iter().zip(laid_out) {
            self.columns[index] = Some(column);
        }
        missing
    }

    /// Lays out again what shows one bar of one staff, after its content changed. `bar` is a
    /// master bar or a local bar. Returns the columns that changed.
    pub fn relayout_bar(&mut self, score: &Score, bar: Id) -> Vec<usize> {
        let range = match (self.master_index.get(&bar), self.local_bars.get(&bar)) {
            (Some(&index), _) => index..index + 1,
            (None, Some(range)) => range.clone(),
            (None, None) => return Vec::new(),
        };
        for index in range.clone() {
            self.columns[index] = None;
        }
        self.lay_out(score, range)
    }

    /// x of each column's left edge, and the end of the last one. Columns not laid out yet
    /// count with their estimated width.
    pub fn offsets(&self) -> Vec<f32> {
        let mut offsets = Vec::with_capacity(self.columns.len() + 1);
        let mut x = 0.0;
        offsets.push(x);
        for index in 0..self.columns.len() {
            x += self.width_or_estimate(index);
            offsets.push(x);
        }
        offsets
    }

    pub(crate) fn starts(&self) -> &[Rational] {
        &self.starts
    }

    /// The drawn staff whose band contains `y`.
    pub(crate) fn band_of(&self, y: f32) -> usize {
        self.band_tops
            .partition_point(|&top| top <= y)
            .saturating_sub(1)
    }
}

/// The bars of a staff with meter regions, computed once per layout pass; staves without
/// regions use the master bars directly.
pub(crate) fn timeline<'a>(score: &'a Score, staff: &ModelStaff) -> Option<Vec<TimelineBar<'a>>> {
    staff
        .has_regions
        .then(|| score.staff_timeline(&score.tracks[staff.track].staves[staff.staff]))
}

#[cfg(test)]
mod tests;

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Layout: from a score to display lists (plan §11; spike S2, ADR 0004).
//!
//! The **horizontal view**: the whole song is one long system, the staves of every
//! shown track ([`Options::tracks`]) stacked, cut into **columns**, one per master bar. A column holds everything drawn between
//! two master bar lines on all staves, with x relative to its left edge; the UI places the
//! columns side by side. So an edit that makes a bar wider re-lays out that one column, and
//! the columns after it only move.
//!
//! The **page view** ([`Layout::set_page`]) cuts the same columns into systems that fill a
//! given width (total-fit line breaking on the columns' natural widths, `breaking.rs`) and justifies each
//! system by stretching the elastic part of its columns' spacing ([`SystemBreak::scale`]):
//! the natural columns are kept, a stretched column is laid out again on demand
//! ([`Layout::ensure_shown`]). A system after the first starts with its clefs and key
//! signature ([`Layout::ensure_start`]). An edit re-breaks from its column on and stops where
//! the breaks line up with the old ones again ([`Layout::rebreak`]).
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
//! Draws tab (with rhythm), standard notation and drum notation with noteheads, stems,
//! beams, flags, rests, dots, accidentals, ledger lines, clefs, key and time signatures, bar
//! numbers and sections (ADR 0004).

use std::collections::HashMap;
use std::ops::Range;

use model::{
    Bar, Choice, Id, InstrumentKind, OctaveSign, Score, Stylesheet, Switch, TextStyle, TimelineBar,
};
use timing::Rational;

mod access;
mod breaking;
mod column;
mod columns;
mod curves;
pub mod display;
pub mod drawing;
pub mod glyphs;
mod lanes;
mod line;
mod new;
pub mod notation;
mod page;
mod page_text;
mod pages;
mod placement;
mod rows;
pub mod svg;

pub use breaking::BreakRule;
pub use lanes::{Lanes, SystemLanes};
pub use line::Fitted;
pub use pages::Sheet;
pub use placement::Placement;

use breaking::Breaker;
use display::{BarTarget, BeatTarget, DisplayList, NoteTarget, TextTarget};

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
    /// The rhythm alone: a slash for each beat of the first voice (#176). It has the room of a
    /// five-line staff, of which only the middle line is drawn ([`StaffLayout::drawn_lines`]).
    Slash,
}

/// One drawn staff. A staff of the score can be drawn as slashes, as standard notation and as tab,
/// one below the other.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct StaffLayout {
    pub kind: StaffKind,
    /// Index into [`Layout::model_staves`].
    pub model: u16,
    /// y of the top line.
    pub top: f32,
    pub lines: u8,
    pub line_spacing: f32,
    /// Bar lines go on down to the next staff's top line: the staves of a grand staff share
    /// them (issue #142).
    pub joined: bool,
}

impl StaffLayout {
    /// y of the bottom line.
    pub fn bottom(&self) -> f32 {
        self.top + f32::from(self.lines.saturating_sub(1)) * self.line_spacing
    }

    pub fn middle(&self) -> f32 {
        (self.top + self.bottom()) / 2.0
    }

    /// Which of its lines, counted from the top, are drawn.
    pub fn drawn_lines(&self) -> std::ops::Range<u8> {
        match self.kind {
            StaffKind::Slash => self.lines / 2..self.lines / 2 + 1,
            _ => 0..self.lines,
        }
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
    /// The staff of slashes above them (#176).
    pub slash: Option<usize>,
    pub has_regions: bool,
    /// Its standard notation is written an octave above the sound (guitars and basses,
    /// `model::Instrument::written_octave_up`).
    pub octave_up: bool,
    /// It shows a sustain pedal and fingers (`model::Instrument::has_pedal`).
    pub has_pedal: bool,
}

impl ModelStaff {
    /// The staves it is drawn as, from the top.
    pub(crate) fn drawn(&self) -> impl Iterator<Item = usize> + use<> {
        self.slash.into_iter().chain(self.standard).chain(self.tab)
    }

    /// The topmost one: chords, texts and fermatas are above it.
    pub(crate) fn top_staff(&self) -> Option<usize> {
        self.drawn().next()
    }

    /// The one that shows the notes on lines, if any: `standard`, or the slashes when they stand
    /// alone.
    pub fn on_lines(&self) -> Option<usize> {
        self.standard.or(self.slash.filter(|_| self.tab.is_none()))
    }

    /// The one with the dynamics and lyrics below it.
    pub(crate) fn sung_staff(&self) -> Option<usize> {
        self.on_lines().or(self.tab)
    }

    /// The one with the playing techniques above it.
    pub(crate) fn technique_staff(&self) -> Option<usize> {
        self.tab.or(self.on_lines())
    }
}

/// What the score marks as probably wrong (#203), in the colour [`display::color::ERROR`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Checks {
    /// Bars with more or fewer beats than their time signature has (their bar line). Not the
    /// song's first bar when it is short (a pickup), a bar of rests or a short bar in free time.
    pub bars: bool,
    /// Notes the track's instrument can't play ([`model::can_play`]).
    pub notes: bool,
}

impl Default for Checks {
    fn default() -> Checks {
        Checks {
            bars: true,
            notes: true,
        }
    }
}

impl Checks {
    /// No marks: for paper and pictures.
    pub const NONE: Checks = Checks {
        bars: false,
        notes: false,
    };
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Options {
    /// The tracks shown (indices into the score's tracks), or `None` for all. Hidden tracks
    /// get no staves. Indices that don't exist are ignored; if none of them exists, all
    /// tracks are shown.
    pub tracks: Option<Vec<usize>>,
    /// The least height of each track, in staff spaces, from where its first lane or staff
    /// begins to where the next track's begins: a shorter track gets empty room below it. The
    /// UI asks for it so the controls beside a track's name fit (#571); 0 for none.
    pub track_room: u16,
    pub checks: Checks,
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
    /// x of its first event: what lies before it (signatures, padding) doesn't stretch in
    /// the page view; everything after it does.
    pub fixed: f32,
    /// Items sorted by drawn staff and, in a staff, by row ([`rows::Row`]; stable, so a row
    /// keeps its drawing order):
    /// `glyph_bands[k] .. glyph_bands[k + 1]` are the glyphs of staff `k`, likewise for quads.
    /// The UI draws only the staves in view (plan §11: only visible parts are drawn).
    pub display: DisplayList,
    pub glyph_bands: Vec<u32>,
    pub quad_bands: Vec<u32>,
    /// Where the items of each row begin: a system moves them as a whole ([`placement`]).
    pub(crate) runs: Vec<rows::Run>,
    pub bars: Vec<BarTarget>,
    pub beats: Vec<BeatTarget>,
    pub notes: Vec<NoteTarget>,
    pub texts: Vec<TextTarget>,
    /// The dynamics its marks were drawn from, to tell after an edit which later column shows
    /// another one ([`Layout::relayout_bar`]).
    pub(crate) dynamics: Vec<VoiceDynamics>,
    /// The tracks with a sustain pedal, and whether it is down where the column begins, for the
    /// same reason.
    pub(crate) pedals: Vec<(usize, bool)>,
    /// The room of the small clef after its left bar line ([`rows::Row::ClefChange`]), which it
    /// doesn't have where it begins a system.
    pub(crate) clef_room: f32,
}

/// The dynamics of one voice with notes in a column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VoiceDynamics {
    /// Index into [`Layout::model_staves`].
    pub model: usize,
    pub voice: u8,
    /// In force before its first note here: the mark there is drawn if it differs.
    pub before: model::Dynamic,
    /// In force after its last note here.
    pub after: model::Dynamic,
}

/// The horizontal layout of a score. Holds the columns laid out so far; it doesn't keep the
/// score, so every call that needs it takes the current one.
#[derive(Clone, Debug)]
pub struct Layout {
    options: Options,
    /// The song's notation switches (its stylesheet), as they were when the layout was
    /// made: a change of the stylesheet makes a new layout.
    style: Stylesheet,
    model_staves: Vec<ModelStaff>,
    staves: Vec<StaffLayout>,
    /// Per drawn staff: its technique lanes.
    lanes: Vec<Lanes>,
    system: SystemLanes,
    /// The shown staves (index into `model_staves`) that have chords, with the kinds of chord
    /// each shows (see [`chord_shape`]); each writes them above its own top staff. Empty for
    /// scores without chords.
    chords: Vec<(usize, u8)>,
    /// The grand staves: the first and the last drawn staff a brace joins (issue #142).
    braces: Vec<(usize, usize)>,
    height: f32,
    /// Where each master bar starts; one more entry than there are master bars.
    starts: Vec<Rational>,
    /// The master bars with a tempo change, as they were when their columns were laid out
    /// (see [`Layout::relayout_tempo`]).
    tempo_bars: Vec<usize>,
    master_index: HashMap<Id, usize>,
    /// Local bar → the master bars its region covers.
    local_bars: HashMap<Id, Range<usize>>,
    columns: Vec<Option<Column>>,
    /// Where a system must or must not start, by column; empty: anywhere
    /// ([`Layout::set_break_rules`]).
    break_rules: Vec<BreakRule>,
    /// The horizontal view: where the staves and rows of its one long system are
    /// ([`Layout::fit_line`]).
    line: line::Line,
    /// How far the names of the tracks move in the first system and the others (on paper).
    indents: [f32; 2],
    /// The page view: where the systems break. `None` in the horizontal view.
    page: Option<Page>,
    /// Page view: the columns of the systems as they are drawn (stretched), laid out on
    /// demand: the scale they were laid out with, and the column.
    shown: Vec<Option<(f32, Column)>>,
    /// Page view: what each system that begins with this master bar shows before its first
    /// column.
    starts_cache: Vec<Option<Column>>,
}

/// One system of the page view: master bars `first..end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemBreak {
    pub first: usize,
    pub end: usize,
    /// Width of the clefs and key signature before the first column (0 for the first system:
    /// its first column has them itself).
    pub start_width: f32,
    /// Room for the names of the tracks, left of the staves and part of `start_width` (on
    /// paper only).
    pub indent: f32,
    /// Factor for the elastic part of the columns' spacing (1 = natural).
    pub scale: f32,
    /// The system's width, start and stretched columns together.
    pub width: f32,
}

#[derive(Clone, Debug)]
struct Page {
    /// The best breaks for the width the systems are cut for.
    breaker: Breaker,
    systems: Vec<SystemBreak>,
    /// Per natural column: its outline, once a system has asked for it.
    outlines: Vec<Option<Vec<placement::Piece>>>,
    /// Per system: where its staves and rows are.
    placements: Vec<Placement>,
    /// Per column: x of its left edge in its system; one more for the end of the last.
    offsets: Vec<f32>,
    /// The sheets the systems are on, in the view on paper ([`Layout::set_paper`]).
    paper: Option<pages::Sheets>,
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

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
//! given width (greedy line breaking on the columns' natural widths) and justifies each
//! system by stretching the elastic part of its columns' spacing ([`SystemBreak::scale`]):
//! the natural columns are kept, a stretched column is laid out again on demand
//! ([`Layout::ensure_shown`]). A system after the first starts with its clefs and key
//! signature ([`Layout::ensure_start`]). An edit re-breaks from its system on and stops where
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

use model::{Bar, Id, InstrumentKind, Score, Switch, TimelineBar};
use timing::Rational;

mod column;
mod curves;
pub mod display;
pub mod glyphs;
pub mod notation;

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

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Options {
    /// The tracks shown (indices into the score's tracks), or `None` for all. Hidden tracks
    /// get no staves. Indices that don't exist are ignored; if none of them exists, all
    /// tracks are shown.
    pub tracks: Option<Vec<usize>>,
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
    /// The song's notation switches (its stylesheet), as they were when the layout was
    /// made: a change of the stylesheet makes a new layout.
    style: model::Stylesheet,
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
    /// Where each staff's band starts: at the top of the space it needs above it (room for
    /// stems, its lanes). Everything drawn below that line, down to the next band, belongs
    /// to the staff.
    band_tops: Vec<f32>,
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
    /// Factor for the elastic part of the columns' spacing (1 = natural).
    pub scale: f32,
    /// The system's width, start and stretched columns together.
    pub width: f32,
}

#[derive(Clone, Debug)]
struct Page {
    /// The width the systems are cut for, in staff spaces.
    avail: f32,
    systems: Vec<SystemBreak>,
    /// Per column: x of its left edge in its system; one more for the end of the last.
    offsets: Vec<f32>,
}

/// How far the elastic space of a system may stretch: the last system stays closer to its
/// natural width than the others, which have to fill the line.
const MAX_SCALE: f32 = 2.0;
const MAX_SCALE_LAST: f32 = 1.3;

/// Columns laid out in parallel when at least this many are asked for at once.
const PARALLEL_MIN: usize = 16;

/// Space above the first staff at least: bar numbers and section names.
const TOP_MARGIN: f32 = 5.0;
/// Above a five-line staff: stems up, beams, ledger lines. Drum staves need more: hi-hats
/// and cymbals sit above the staff with their stems up. These are minimums: a staff whose
/// notes reach further gets more (`notation::pitch_reach`), the same in every system.
const ABOVE_STANDARD: f32 = 2.5;
const ABOVE_PERCUSSION: f32 = 5.0;
/// Above a tab staff, below its technique lanes.
const ABOVE_TAB: f32 = 0.8;
/// Below a five-line staff: stems, ledger lines.
const BELOW_STANDARD: f32 = 7.5;
/// Below a tab staff: the rhythm.
const BELOW_TAB: f32 = 6.0;
/// Below a tab staff without rhythm (the stylesheet hides it under standard notation).
const BELOW_TAB_PLAIN: f32 = 2.5;
const BETWEEN_TRACKS: f32 = 1.5;
/// Room kept beyond the furthest notehead of a staff: its ledger lines' ends and marks.
const REACH_MARGIN: f32 = 1.5;

/// Heights of the lanes above a staff and above the system, in staff spaces.
const BEND_LANE: f32 = 2.9;
const VIBRATO_LANE: f32 = 1.2;
/// The whammy bar's curve: room above its resting line and below it.
const WHAMMY_LANE: f32 = 3.0;
const WHAMMY_REST: f32 = 1.0;
const TEXT_LANE: f32 = 1.4;
const VOLTA_LANE: f32 = 2.0;
const DIRECTION_LANE: f32 = 2.6;
/// Distance between the rows of a lane of directions.
pub(crate) const DIRECTION_ROW: f32 = 1.4;
const SECTION_LANE: f32 = 2.2;
/// Tempo marks (♩ = 120) above the system.
const TEMPO_LANE: f32 = 2.8;
/// The chord names above a staff, and the room of a fretboard diagram (with the x and o row
/// over its strings); a diagram's name sits in a second name row above it. Fingering, when a
/// chord has it, takes a row below the grid.
const CHORD_NAME_LANE: f32 = 2.2;
pub(crate) const CHORD_DIAGRAM_LANE: f32 = 6.2;
pub(crate) const CHORD_FINGER_LANE: f32 = 1.5;
/// The kinds of chord a staff shows ([`chord_shape`]): a name only, a diagram, and fingering
/// under the diagram.
pub(crate) const CHORD_NAME: u8 = 1;
pub(crate) const CHORD_DIAGRAM: u8 = 2;
pub(crate) const CHORD_FINGERING: u8 = 4;
/// From a lane's top edge to the baseline of its text.
const TEXT_BASELINE: f32 = 1.05;
/// Lyrics: the height of one line below a staff, and from the top of the room to the
/// baseline of the first.
pub(crate) const LYRIC_LINE: f32 = 1.9;
const LYRIC_BASELINE: f32 = 1.5;
/// Dynamics below a five-line staff: what they keep clear of below the bottom line (stems
/// down and the notes' own reach, if more), from there to the marks' baseline, and the room
/// kept below the baseline.
const DYNAMICS_CLEAR: f32 = 2.5;
const DYNAMICS_BASELINE: f32 = 1.2;
const DYNAMICS_DESCENT: f32 = 0.8;
/// Dynamics below a tab staff without standard notation: from the end of its room (the
/// rhythm) to the baseline, and the height they add.
const DYNAMICS_TAB_BASELINE: f32 = 1.0;
const DYNAMICS_TAB_LANE: f32 = 2.0;

/// How many bars on either side of an edited bar are laid out again for a hairpin that goes
/// on over them.
const HAIRPIN_REACH: usize = 64;

/// The grand staves among the drawn staves: a track with several staves, all of them
/// five-line staves of standard notation (a piano). Their bar lines are joined
/// ([`StaffLayout::joined`]); returns the first and the last drawn staff of each, for its
/// brace.
fn grand_staves(model_staves: &[ModelStaff], staves: &mut [StaffLayout]) -> Vec<(usize, usize)> {
    let mut braces = Vec::new();
    let mut start = 0;
    while start < model_staves.len() {
        let track = model_staves[start].track;
        let end = start
            + model_staves[start..]
                .iter()
                .take_while(|m| m.track == track)
                .count();
        let group = &model_staves[start..end];
        let drawn: Option<Vec<usize>> = group
            .iter()
            .map(|m| match (m.standard, m.tab) {
                (Some(k), None) if staves[k].kind == StaffKind::Standard => Some(k),
                _ => None,
            })
            .collect();
        if let Some(drawn) = drawn.filter(|d| d.len() >= 2) {
            for &k in &drawn[..drawn.len() - 1] {
                staves[k].joined = true;
            }
            braces.push((drawn[0], drawn[drawn.len() - 1]));
        }
        start = end;
    }
    braces
}

/// Whether a beat of master bar `index` has a hairpin, in any staff.
fn bar_has_hairpin(score: &Score, index: usize) -> bool {
    score
        .tracks
        .iter()
        .flat_map(|t| &t.staves)
        .filter_map(|staff| staff.bars.get(index))
        .flat_map(|bar| bar.beats())
        .any(|beat| beat.marks.hairpin.is_some())
}

/// Lanes above the staff that shows a staff's techniques (its tab, or its five-line staff
/// when it has no tab), one per kind of technique the staff uses anywhere in the song, so
/// that "P.M.", "let ring", vibrato and bends never overlap (Guitar Pro's effect bands).
/// Each is a y: the baseline of the lane's text, the centre of the vibrato line, or the
/// height that bend arrows reach.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lanes {
    pub let_ring: Option<f32>,
    pub palm_mute: Option<f32>,
    pub harmonic: Option<f32>,
    pub vibrato: Option<f32>,
    pub bend: Option<f32>,
    /// Trills, slap, pop, tap, pick strokes and fades (baseline of the text).
    pub marks: Option<f32>,
    /// The whammy bar: y of the line the curve starts from.
    pub whammy: Option<f32>,
    /// Dynamics (ppp … fff) and hairpins, below the staff that also has the lyrics, right
    /// under its notes: the baseline of the marks. `None` when the staff has none to show, or
    /// the stylesheet hides them ([`Switch::HideDynamics`]).
    pub dynamics: Option<f32>,
    /// Lyrics, below the staff (its standard notation when shown, else its tab): the baseline
    /// of the first line, and how many lines the staff has, one below the other.
    pub lyrics: Option<f32>,
    pub lyric_lines: u8,
    /// Chords of a staff other than the first (those of the first are in [`SystemLanes`]),
    /// above the staff: like `SystemLanes::chord_name` and `chord_diagram`.
    pub chord_name: Option<f32>,
    pub chord_diagram: Option<f32>,
}

impl Lanes {
    fn shift(&mut self, dy: f32) {
        for value in [
            &mut self.let_ring,
            &mut self.palm_mute,
            &mut self.harmonic,
            &mut self.vibrato,
            &mut self.bend,
            &mut self.marks,
            &mut self.whammy,
            &mut self.dynamics,
            &mut self.lyrics,
            &mut self.chord_name,
            &mut self.chord_diagram,
        ]
        .into_iter()
        .flatten()
        {
            *value += dy;
        }
    }

    /// The lanes above the staff, without the dynamics and lyrics below it.
    pub(crate) fn techniques(self) -> Lanes {
        Lanes {
            dynamics: None,
            lyrics: None,
            lyric_lines: 0,
            chord_name: None,
            chord_diagram: None,
            ..self
        }
    }
}

/// The master bars with a tempo change, in order, each once.
fn tempo_bars(score: &Score) -> Vec<usize> {
    let mut bars: Vec<usize> = score.tempo_changes.iter().map(|c| c.bar).collect();
    bars.dedup();
    bars
}

/// What is drawn above the first staff: the baselines of bar numbers, directions (Segno,
/// Coda, D.S., …) and section names, and the line of the volta brackets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SystemLanes {
    pub bar_number: f32,
    pub volta: Option<f32>,
    pub direction: Option<f32>,
    /// How many rows of directions the lane has: 2 when a bar has signs and texts that could
    /// meet. `direction` is the baseline of the lower row.
    pub direction_rows: u8,
    pub section: Option<f32>,
    /// Tempo marks: their baseline. `None` when the song has no tempo change, or the
    /// stylesheet hides them ([`Switch::HideTempo`]).
    pub tempo: Option<f32>,
    /// Chords of the first staff shown as a name only: the baseline of the name.
    pub chord_name: Option<f32>,
    /// Chords shown with a fretboard diagram: y of the top of the diagram's room; its name is
    /// in the row above.
    pub chord_diagram: Option<f32>,
}

/// Which lanes above the first staff a score needs: they depend on the master bars and the
/// sections only, so this is cheap enough to ask after every edit.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SystemShape {
    volta: bool,
    /// 0 without directions; 2 when a bar has a sign (Segno, Coda) at its start and text
    /// (Fine, D.S., ×N) at its end, which could meet.
    direction_rows: u8,
    section: bool,
    tempo: bool,
    /// The shown staves with chords and the kinds they show: see [`chord_shape`].
    chords: Vec<(usize, u8)>,
}

impl SystemShape {
    fn of(score: &Score, options: &Options) -> SystemShape {
        let bars = &score.master_bars;
        let directions = bars.iter().any(|b| {
            !b.targets.is_empty() || !b.jumps.is_empty() || b.repeat_end.is_some_and(|n| n > 2)
        });
        let two_rows = bars.iter().any(|b| {
            b.targets
                .iter()
                .any(|&t| !notation::target_signs(t).0.is_empty())
                && (!b.jumps.is_empty()
                    || b.repeat_end.is_some_and(|n| n > 2)
                    || b.targets
                        .iter()
                        .any(|&t| !notation::target_signs(t).1.is_empty()))
        });
        SystemShape {
            volta: bars.iter().any(|b| b.alternate_endings != 0),
            direction_rows: match (directions, two_rows) {
                (false, _) => 0,
                (true, false) => 1,
                (true, true) => 2,
            },
            section: !score.sections.is_empty(),
            tempo: !score.tempo_changes.is_empty() && !score.stylesheet.switch(Switch::HideTempo),
            chords: chord_shape(score, options),
        }
    }

    /// The kinds of chord the shown staff `model` shows (0 for none).
    fn chord_kinds(&self, model: usize) -> u8 {
        chord_kinds(&self.chords, model)
    }

    fn of_lanes(lanes: &SystemLanes, chords: &[(usize, u8)]) -> SystemShape {
        SystemShape {
            volta: lanes.volta.is_some(),
            direction_rows: lanes.direction_rows,
            section: lanes.section.is_some(),
            tempo: lanes.tempo.is_some(),
            chords: chords.to_vec(),
        }
    }
}

fn chord_kinds(chords: &[(usize, u8)], model: usize) -> u8 {
    chords
        .iter()
        .find(|(m, _)| *m == model)
        .map_or(0, |&(_, kinds)| kinds)
}

/// Where the chords of a staff go, stacked upwards from `edge`: the baseline of the names
/// (if any are written without a diagram), the top of the diagrams' room (their names are in
/// the row above), and the new top edge.
fn stack_chords(kinds: u8, mut edge: f32) -> (Option<f32>, Option<f32>, f32) {
    let (mut name, mut diagram) = (None, None);
    if kinds & CHORD_NAME != 0 {
        edge -= CHORD_NAME_LANE;
        name = Some(edge + CHORD_NAME_LANE - 0.5);
    }
    if kinds & CHORD_DIAGRAM != 0 {
        let fingering = if kinds & CHORD_FINGERING != 0 {
            CHORD_FINGER_LANE
        } else {
            0.0
        };
        edge -= CHORD_DIAGRAM_LANE + fingering + CHORD_NAME_LANE;
        diagram = Some(edge + CHORD_NAME_LANE);
    }
    (name, diagram, edge)
}

/// The shown staves whose beats use chords, as their indices among the shown staves, with
/// which kinds of chord those beats show ([`CHORD_NAME`]: a name only, [`CHORD_DIAGRAM`]: a
/// diagram, [`CHORD_FINGERING`]: a diagram with fingering). Each staff writes its chords above
/// its own top staff. Cheap for scores without chords: a staff without a chord list isn't
/// looked into, and none is allocated for.
fn chord_shape(score: &Score, options: &Options) -> Vec<(usize, u8)> {
    let mut found = Vec::new();
    let mut model = 0;
    for (track_index, track) in score.tracks.iter().enumerate() {
        if !options.shows_track(track_index, score.tracks.len()) {
            continue;
        }
        for staff in &track.staves {
            if !staff.chords.is_empty() {
                let diagrams = !score.stylesheet.switch(Switch::HideChordDiagrams);
                let shows = |chord: &model::Chord| {
                    diagrams && chord.show_diagram && chord.diagram.has_shape()
                };
                let any_diagram = staff.chords.iter().any(shows);
                let any_fingering = staff
                    .chords
                    .iter()
                    .any(|c| shows(c) && c.diagram.has_fingering());
                // What a staff with these chords can show at most.
                let most = match (any_diagram, any_fingering) {
                    (false, _) => CHORD_NAME,
                    (true, false) => CHORD_NAME | CHORD_DIAGRAM,
                    (true, true) => CHORD_NAME | CHORD_DIAGRAM | CHORD_FINGERING,
                };
                let mut kinds = 0u8;
                for beat in all_bars(staff).flat_map(Bar::beats) {
                    let Some(chord) = beat
                        .chord
                        .and_then(|id| staff.chords.iter().find(|c| c.id == id))
                    else {
                        continue;
                    };
                    kinds |= if !shows(chord) {
                        CHORD_NAME
                    } else if chord.diagram.has_fingering() {
                        CHORD_DIAGRAM | CHORD_FINGERING
                    } else {
                        CHORD_DIAGRAM
                    };
                    // Without any diagram in the list the first use settles it.
                    if kinds == most || !any_diagram {
                        break;
                    }
                }
                if kinds != 0 {
                    found.push((model, kinds));
                }
            }
            model += 1;
        }
    }
    found
}

/// The bars of a staff as they are drawn: its own, and those of its polymeter regions.
fn all_bars(staff: &model::Staff) -> impl Iterator<Item = &Bar> {
    staff.bars.iter().chain(
        staff
            .regions
            .iter()
            .flat_map(|r| r.bars.iter().map(|b| &b.bar)),
    )
}

/// Which techniques occur on a staff, to give it lanes.
#[derive(Default)]
struct Uses {
    let_ring: bool,
    palm_mute: bool,
    harmonic: bool,
    vibrato: bool,
    bend: bool,
    marks: bool,
    whammy: bool,
    /// How many lyric lines the beats use (the highest line with a syllable, plus one).
    lyric_lines: u8,
    /// A dynamic is drawn somewhere: a beat with notes is not *mf* (the dynamic a staff
    /// starts with), so it or the beat after it shows one; or a beat has a hairpin.
    dynamics: bool,
}

impl Uses {
    fn of(staff: &model::Staff) -> Uses {
        Uses::of_bars(all_bars(staff))
    }

    fn of_bars<'a>(bars: impl Iterator<Item = &'a Bar>) -> Uses {
        let mut uses = Uses::default();
        for beat in bars.flat_map(Bar::beats) {
            uses.marks |= beat.marks.fade.is_some()
                || beat.marks.slap.is_some()
                || beat
                    .stroke
                    .is_some_and(|s| s.kind == model::StrokeKind::Pick);
            uses.whammy |= beat.marks.whammy.is_some();
            uses.lyric_lines = uses.lyric_lines.max(beat.lyrics.len() as u8);
            uses.dynamics |= (!beat.notes.is_empty() && beat.dynamic != model::Dynamic::MF)
                || beat.marks.hairpin.is_some();
            for note in &beat.notes {
                uses.note(note);
            }
        }
        uses
    }

    /// Whether a technique used here has no lane in `lanes`.
    fn lacks_lane_in(&self, lanes: &Lanes) -> bool {
        (self.let_ring && lanes.let_ring.is_none())
            || (self.palm_mute && lanes.palm_mute.is_none())
            || (self.harmonic && lanes.harmonic.is_none())
            || (self.vibrato && lanes.vibrato.is_none())
            || (self.bend && lanes.bend.is_none())
            || (self.marks && lanes.marks.is_none())
            || (self.whammy && lanes.whammy.is_none())
    }

    /// Whether the lyrics used here need more lines than `lanes` has, or a dynamic is
    /// drawn and there is no room for it.
    fn lacks_room_below(&self, lanes: &Lanes) -> bool {
        self.lyric_lines > lanes.lyric_lines || (self.dynamics && lanes.dynamics.is_none())
    }

    fn note(&mut self, note: &model::Note) {
        let effects = &note.effects;
        self.marks |= effects.trill.is_some() || effects.tapped;
        self.let_ring |= effects.let_ring;
        self.palm_mute |= effects.palm_mute;
        self.harmonic |= effects.harmonic.is_some();
        self.vibrato |= effects.vibrato;
        self.bend |= effects
            .bend
            .is_some_and(|b| notation::bend_shape(&b).is_some());
    }

    /// Stacks the lanes upwards from `edge`; returns them and the new top edge.
    fn stack(&self, mut edge: f32) -> (Lanes, f32) {
        let mut lanes = Lanes::default();
        if self.bend {
            lanes.bend = Some(edge - BEND_LANE + 1.2);
            edge -= BEND_LANE;
        }
        if self.whammy {
            lanes.whammy = Some(edge - WHAMMY_LANE + WHAMMY_REST);
            edge -= WHAMMY_LANE;
        }
        if self.vibrato {
            lanes.vibrato = Some(edge - VIBRATO_LANE / 2.0);
            edge -= VIBRATO_LANE;
        }
        let mut text = |used: bool| {
            used.then(|| {
                edge -= TEXT_LANE;
                edge + TEXT_BASELINE
            })
        };
        lanes.harmonic = text(self.harmonic);
        lanes.palm_mute = text(self.palm_mute);
        lanes.let_ring = text(self.let_ring);
        lanes.marks = text(self.marks);
        (lanes, edge)
    }

    fn height(&self) -> f32 {
        -self.stack(0.0).1
    }
}

impl Layout {
    /// Stacks the staves of `score`; lays out no columns yet.
    pub fn new(score: &Score, options: Options) -> Layout {
        let mut model_staves = Vec::new();
        let mut staves = Vec::new();
        let mut lanes = Vec::new();
        // Per drawn staff: the top of what it needs above it.
        let mut reach_up = Vec::new();
        let mut y = 0.0;
        // How far the notes of the first staff reach above it.
        let mut first_reach = 0.0f32;
        let shape = SystemShape::of(score, &options);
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
                // The track's choice of notation (issue #141); only fretted staves have tab.
                let (show_standard, show_tab) = track.notation.shown(fretted);
                let mut uses = Uses::of(staff);
                uses.dynamics &= !score.stylesheet.switch(Switch::HideDynamics);
                // The chords of the first staff go above the system's lanes; those of the
                // others get room above their own top staff, inside its band.
                let mut chord_band = None;
                let mut chord_lanes = Lanes::default();
                let chord_kinds = shape.chord_kinds(model.into());
                if chord_kinds != 0 && model != 0 {
                    let (_, _, top) = stack_chords(chord_kinds, 0.0);
                    let (name, diagram, _) = stack_chords(chord_kinds, y - top);
                    chord_lanes.chord_name = name;
                    chord_lanes.chord_diagram = diagram;
                    chord_band = Some(y);
                    y -= top;
                }
                if show_standard {
                    // The skyline: how far the song's notes reach beyond the lines.
                    let (reach_above, reach_below) = if kind == InstrumentKind::Drums {
                        (0.0, 0.0)
                    } else {
                        notation::pitch_reach(
                            all_bars(staff),
                            &staff.tuning,
                            staff.capo_fret,
                            fretted,
                        )
                    };
                    let above = if kind == InstrumentKind::Drums {
                        ABOVE_PERCUSSION
                    } else {
                        ABOVE_STANDARD.max(reach_above + REACH_MARGIN)
                    };
                    let mut below = BELOW_STANDARD.max(reach_below + REACH_MARGIN);
                    // Dynamics right under the notes, inside the room below the staff when
                    // it is enough.
                    let dynamics = uses.dynamics.then(|| {
                        let baseline =
                            (reach_below + REACH_MARGIN).max(DYNAMICS_CLEAR) + DYNAMICS_BASELINE;
                        below = below.max(baseline + DYNAMICS_DESCENT);
                        baseline
                    });
                    if staves.is_empty() {
                        first_reach = reach_above;
                    }
                    // Without tab, the techniques go above the five-line staff.
                    let (staff_lanes, height) = if show_tab {
                        (Lanes::default(), 0.0)
                    } else {
                        let (lanes, edge) = uses.stack(0.0);
                        (lanes, -edge)
                    };
                    let top = y + above + height;
                    let mut staff_lanes = staff_lanes;
                    staff_lanes.shift(top - above);
                    staff_lanes.chord_name = chord_lanes.chord_name.take();
                    staff_lanes.chord_diagram = chord_lanes.chord_diagram.take();
                    // Lyrics go below the standard notation when it is shown (below the
                    // tab it would be too far from the notes), else below the tab.
                    staff_lanes.dynamics = dynamics.map(|baseline| top + 4.0 + baseline);
                    let lyrics_room = f32::from(uses.lyric_lines) * LYRIC_LINE;
                    if uses.lyric_lines > 0 {
                        staff_lanes.lyrics = Some(top + 4.0 + below + LYRIC_BASELINE);
                        staff_lanes.lyric_lines = uses.lyric_lines;
                    }
                    entry.standard = Some(staves.len());
                    staves.push(StaffLayout {
                        kind: if kind == InstrumentKind::Drums {
                            StaffKind::Percussion
                        } else {
                            StaffKind::Standard
                        },
                        model,
                        top,
                        lines: 5,
                        line_spacing: 1.0,
                        joined: false,
                    });
                    lanes.push(staff_lanes);
                    reach_up.push(chord_band.take().unwrap_or(y));
                    y = top + 4.0 + below + lyrics_room;
                }
                if show_tab {
                    let lines = staff.tuning.len().min(12) as u8;
                    let top = y + ABOVE_TAB + uses.height();
                    let (staff_lanes, _) = uses.stack(top - ABOVE_TAB);
                    entry.tab = Some(staves.len());
                    let tab = StaffLayout {
                        kind: StaffKind::Tab,
                        model,
                        top,
                        lines,
                        line_spacing: TAB_LINE_SPACING,
                        joined: false,
                    };
                    reach_up.push(chord_band.take().unwrap_or(y));
                    let rhythm =
                        entry.standard.is_none() || !score.stylesheet.switch(Switch::HideTabRhythm);
                    y = tab.bottom() + if rhythm { BELOW_TAB } else { BELOW_TAB_PLAIN };
                    let mut staff_lanes = staff_lanes;
                    staff_lanes.chord_name = chord_lanes.chord_name.take();
                    staff_lanes.chord_diagram = chord_lanes.chord_diagram.take();
                    if entry.standard.is_none() && uses.dynamics {
                        staff_lanes.dynamics = Some(y + DYNAMICS_TAB_BASELINE);
                        y += DYNAMICS_TAB_LANE;
                    }
                    if !show_standard && uses.lyric_lines > 0 {
                        staff_lanes.lyrics = Some(y + LYRIC_BASELINE);
                        staff_lanes.lyric_lines = uses.lyric_lines;
                        y += f32::from(uses.lyric_lines) * LYRIC_LINE;
                    }
                    staves.push(tab);
                    lanes.push(staff_lanes);
                }
                model_staves.push(entry);
            }
            y += BETWEEN_TRACKS;
        }
        let braces = grand_staves(&model_staves, &mut staves);

        // Lanes above the first staff, stacked upwards from what it needs itself; then
        // everything moves down to make room for them.
        let mut system = SystemLanes::default();
        let first_top = staves.first().map_or(0.0, |s| s.top);
        let first_lanes = lanes.first().copied().unwrap_or_default();
        // The bar number sits just above the staff, or above its lanes.
        let mut edge = if first_lanes.techniques() == Lanes::default() {
            first_top - first_reach.max(0.0) - 0.5
        } else {
            reach_up.first().copied().unwrap_or(0.0)
        };
        system.bar_number = edge - 1.1;
        edge -= 2.0;
        let (chord_name, chord_diagram, chords_edge) = stack_chords(shape.chord_kinds(0), edge);
        system.chord_name = chord_name;
        system.chord_diagram = chord_diagram;
        edge = chords_edge;
        if shape.volta {
            edge -= VOLTA_LANE;
            system.volta = Some(edge + 0.5);
        }
        if shape.direction_rows > 0 {
            system.direction_rows = shape.direction_rows;
            let height = DIRECTION_LANE + f32::from(system.direction_rows - 1) * DIRECTION_ROW;
            edge -= height;
            system.direction = Some(edge + height - 0.5);
        }
        if shape.tempo {
            edge -= TEMPO_LANE;
            system.tempo = Some(edge + TEMPO_LANE - 0.5);
        }
        if shape.section {
            edge -= SECTION_LANE;
            system.section = Some(edge + SECTION_LANE - 0.5);
        }
        let shift = (0.6 - edge).max(TOP_MARGIN);
        for staff in &mut staves {
            staff.top += shift;
        }
        for lane in &mut lanes {
            lane.shift(shift);
        }
        system.bar_number += shift;
        for value in [
            &mut system.volta,
            &mut system.direction,
            &mut system.section,
            &mut system.tempo,
            &mut system.chord_name,
            &mut system.chord_diagram,
        ]
        .into_iter()
        .flatten()
        {
            *value += shift;
        }

        // A staff's band starts where the space it needs above it starts.
        let band_tops = reach_up
            .iter()
            .enumerate()
            .map(|(k, &reach)| match k {
                0 => f32::MIN,
                _ => reach + shift,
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
            style: score.stylesheet.clone(),
            model_staves,
            staves,
            lanes,
            system,
            chords: shape.chords,
            braces,
            band_tops,
            height: y + shift,
            starts,
            tempo_bars: tempo_bars(score),
            master_index,
            local_bars,
            columns: vec![None; score.master_bars.len()],
            page: None,
            shown: vec![None; score.master_bars.len()],
            starts_cache: vec![None; score.master_bars.len()],
        }
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    pub fn staves(&self) -> &[StaffLayout] {
        &self.staves
    }

    /// The grand staves: the first and the last drawn staff (indices into
    /// [`Layout::staves`]) that a brace joins at the start of each system (issue #142).
    pub fn braces(&self) -> &[(usize, usize)] {
        &self.braces
    }

    /// The technique lanes of each drawn staff.
    pub fn lanes(&self) -> &[Lanes] {
        &self.lanes
    }

    pub fn system_lanes(&self) -> SystemLanes {
        self.system
    }

    /// Whether `score` needs other lanes above the first staff than this layout has: the
    /// first ending, navigation mark, jump, section or chord added, or the last one removed. The
    /// layout must then be built again ([`Layout::new`]); relaying out bars doesn't move the
    /// staves.
    pub fn system_lanes_outdated(&self, score: &Score) -> bool {
        SystemShape::of(score, &self.options) != SystemShape::of_lanes(&self.system, &self.chords)
    }

    /// Whether bar `bar` (a master or local bar ID) of staff `staff` now uses a technique its
    /// staff has no lane for (the staff's first palm mute, say). The layout must then be built
    /// again ([`Layout::new`]); relaying out the bar doesn't move the staves (also when a lyric
    /// line is used that the staff has no room for). A lane that is no
    /// longer used only leaves room until then.
    pub fn bar_needs_new_lanes(&self, score: &Score, staff: Id, bar: Id) -> bool {
        let Some(entry) = self.model_staves.iter().find(|s| s.id == staff) else {
            return false;
        };
        let Some(model) = score
            .tracks
            .get(entry.track)
            .and_then(|t| t.staves.get(entry.staff))
        else {
            return false;
        };
        let content = match self.master_index.get(&bar) {
            Some(&index) => model.bars.get(index),
            None => model
                .regions
                .iter()
                .flat_map(|r| &r.bars)
                .find(|l| l.id == bar)
                .map(|l| &l.bar),
        };
        let Some(content) = content else {
            return false;
        };
        // The techniques have their lanes on the tab when there is one (the standard staff
        // above it has none), else on the staff itself.
        let Some(lanes) = entry.tab.or(entry.standard).and_then(|i| self.lanes.get(i)) else {
            return false;
        };
        let mut uses = Uses::of_bars(std::iter::once(content));
        uses.dynamics &= !self.style.switch(Switch::HideDynamics);
        // The dynamics and lyrics are below the standard notation when it is shown, else below the tab.
        let lyric_lanes = entry.standard.or(entry.tab).and_then(|i| self.lanes.get(i));
        uses.lacks_lane_in(lanes) || lyric_lanes.is_some_and(|lanes| uses.lacks_room_below(lanes))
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
                    .map(|&i| column::lay_out(&context, i, 1.0))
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
                                    .map(|&i| column::lay_out(context, i, 1.0))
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
    ///
    /// The columns on either side are laid out again too: ties, slurs and technique lines
    /// that cross a bar line are drawn half in each column, and so are the parts of a hairpin
    /// over several bars. They count as changed only if they look different.
    pub fn relayout_bar(&mut self, score: &Score, bar: Id) -> Vec<usize> {
        let range = match (self.master_index.get(&bar), self.local_bars.get(&bar)) {
            (Some(&index), _) => index..index + 1,
            (None, Some(range)) => range.clone(),
            (None, None) => return Vec::new(),
        };
        // A hairpin over several bars is drawn part by part, each as open as the time it has
        // covered: the bars it reaches into on either side have hairpins themselves.
        let mut first = range.start.saturating_sub(1);
        while first > 0 && range.start - first < HAIRPIN_REACH && bar_has_hairpin(score, first) {
            first -= 1;
        }
        let mut last = range.end;
        while last + 1 < self.columns.len()
            && last - range.end < HAIRPIN_REACH
            && bar_has_hairpin(score, last)
        {
            last += 1;
        }
        let neighbours: Vec<usize> = (first..range.start)
            .chain(range.end..last + 1)
            .filter(|&i| self.columns.get(i).is_some_and(Option::is_some))
            .collect();
        let before: Vec<Option<Column>> =
            neighbours.iter().map(|&i| self.columns[i].take()).collect();
        for index in range.clone() {
            self.columns[index] = None;
        }
        // What is drawn from these in the page view is stale too.
        for index in first..(last + 1).min(self.columns.len()) {
            self.shown[index] = None;
            self.starts_cache[index] = None;
        }
        let mut changed = self.lay_out(score, range);
        for (&index, old) in neighbours.iter().zip(before) {
            self.lay_out(score, index..index + 1);
            if self.columns[index] != old {
                changed.push(index);
            }
        }
        changed.sort_unstable();
        changed
    }

    /// Lays out again the columns whose tempo marks may have changed after the song's tempo
    /// changes did: those of the bars with a tempo change before or after (a ramp's mark
    /// also depends on the next change). Returns the columns that changed, like
    /// [`Layout::relayout_bar`].
    pub fn relayout_tempo(&mut self, score: &Score) -> Vec<usize> {
        let new = tempo_bars(score);
        let mut bars = std::mem::replace(&mut self.tempo_bars, new.clone());
        if self.style.switch(Switch::HideTempo) {
            return Vec::new();
        }
        bars.extend(new);
        bars.sort_unstable();
        bars.dedup();
        let mut changed = Vec::new();
        for index in bars {
            if let Some(bar) = score.master_bars.get(index) {
                changed.extend(self.relayout_bar(score, bar.id));
            }
        }
        changed.sort_unstable();
        changed.dedup();
        changed
    }

    /// x of each column's left edge, and the end of the last one. Columns not laid out yet
    /// count with their estimated width.
    pub fn offsets(&self) -> Vec<f32> {
        if let Some(page) = &self.page {
            return page.offsets.clone();
        }
        let mut offsets = Vec::with_capacity(self.columns.len() + 1);
        let mut x = 0.0;
        offsets.push(x);
        for index in 0..self.columns.len() {
            x += self.width_or_estimate(index);
            offsets.push(x);
        }
        offsets
    }

    /// Whether the layout is cut into systems.
    pub fn is_page(&self) -> bool {
        self.page.is_some()
    }

    /// The systems of the page view; empty in the horizontal view.
    pub fn systems(&self) -> &[SystemBreak] {
        self.page.as_ref().map_or(&[], |p| &p.systems)
    }

    /// Back to the horizontal view.
    pub fn clear_page(&mut self) {
        self.page = None;
        self.shown.iter_mut().for_each(|c| *c = None);
    }

    /// Cuts the song into systems of `width` staff spaces (the page view). Lays out every
    /// column first: breaking needs their natural widths.
    pub fn set_page(&mut self, score: &Score, width: f32) {
        let count = self.columns.len();
        self.lay_out(score, 0..count);
        self.shown.iter_mut().for_each(|c| *c = None);
        let systems = self.break_from(score, 0, width);
        self.page = Some(Page {
            avail: width,
            systems,
            offsets: Vec::new(),
        });
        self.update_offsets();
    }

    /// The systems from the one that holds column `changed.start` on, after the natural
    /// columns in `changed` were laid out again. Stops when a system boundary after the
    /// changed columns agrees with the old ones again: the systems after it are as they were.
    /// Returns the indices of the systems that differ now (the table may have grown or
    /// shrunk; the later systems moved up or down in it).
    pub fn rebreak(&mut self, score: &Score, changed: Range<usize>) -> Range<usize> {
        let count = self.columns.len();
        self.lay_out(score, 0..count);
        let Some(page) = self.page.take() else {
            return 0..0;
        };
        let old = page.systems;
        let k = old
            .partition_point(|s| s.end <= changed.start)
            .min(old.len().saturating_sub(1));
        let mut fresh = Vec::new();
        let mut at = old.get(k).map_or(0, |s| s.first);
        let mut replaced = old.len();
        while at < count {
            let system = self.system_from(score, at, page.avail);
            at = system.end;
            fresh.push(system);
            if at >= changed.end
                && at < count
                && let Ok(next) = old.binary_search_by_key(&at, |s| s.first)
                && next > k
            {
                replaced = next;
                break;
            }
        }
        let mut systems = old;
        systems.splice(k..replaced, fresh.iter().copied());
        self.page = Some(Page {
            avail: page.avail,
            systems,
            offsets: Vec::new(),
        });
        self.update_offsets();
        k..k + fresh.len()
    }

    /// Greedy line breaking from master bar `first` to the end.
    fn break_from(&self, score: &Score, first: usize, avail: f32) -> Vec<SystemBreak> {
        let mut systems = Vec::new();
        let mut at = first;
        while at < self.columns.len() {
            let system = self.system_from(score, at, avail);
            at = system.end;
            systems.push(system);
        }
        systems
    }

    /// The system that starts with column `first`: as many columns as fit, at least one,
    /// justified to `avail`.
    fn system_from(&self, score: &Score, first: usize, avail: f32) -> SystemBreak {
        let count = self.columns.len();
        let start_width = if first == 0 {
            0.0
        } else {
            column::start_width_of(score, first)
        };
        let natural = |i: usize| {
            self.columns[i]
                .as_ref()
                .map_or((0.0, 0.0), |c| (c.width, c.fixed))
        };
        let (mut fixed, mut elastic) = (start_width, 0.0);
        let mut end = first;
        while end < count {
            let (width, fix) = natural(end);
            if end > first && fixed + elastic + width > avail {
                break;
            }
            fixed += fix;
            elastic += width - fix;
            end += 1;
        }
        let cap = if end == count {
            MAX_SCALE_LAST
        } else {
            MAX_SCALE
        };
        let scale = if elastic > 0.0 {
            ((avail - fixed) / elastic).clamp(1.0, cap)
        } else {
            1.0
        };
        SystemBreak {
            first,
            end,
            start_width,
            scale,
            width: fixed + elastic * scale,
        }
    }

    fn update_offsets(&mut self) {
        let Some(page) = &mut self.page else {
            return;
        };
        let mut offsets = Vec::with_capacity(self.columns.len() + 1);
        for system in &page.systems {
            let mut x = system.start_width;
            for column in &self.columns[system.first..system.end] {
                offsets.push(x);
                let (width, fixed) = column.as_ref().map_or((0.0, 0.0), |c| (c.width, c.fixed));
                x += fixed + (width - fixed) * system.scale;
            }
        }
        offsets.push(page.systems.last().map_or(0.0, |s| s.width));
        page.offsets = offsets;
    }

    /// x of column `index`'s left edge in its system (page view), else from the start.
    pub fn column_offset(&self, index: usize) -> f32 {
        match &self.page {
            Some(page) => page.offsets[index],
            None => (0..index).map(|i| self.width_or_estimate(i)).sum(),
        }
    }

    /// The system that holds master bar `bar`.
    pub fn system_of(&self, bar: usize) -> Option<(usize, SystemBreak)> {
        let systems = &self.page.as_ref()?.systems;
        let k = systems.partition_point(|s| s.end <= bar);
        systems.get(k).map(|&s| (k, s))
    }

    /// Lays out the stretched columns `indices` (and for each system's first column what
    /// precedes it) that the page view draws and aren't laid out with the current scale.
    pub fn ensure_shown(&mut self, score: &Score, indices: &[usize]) {
        let Some(page) = &self.page else {
            return;
        };
        let wanted: Vec<(usize, f32)> = indices
            .iter()
            .filter_map(|&i| {
                let k = page.systems.partition_point(|s| s.end <= i);
                let scale = page.systems.get(k)?.scale;
                let stale = self.shown[i].as_ref().is_none_or(|(s, _)| *s != scale);
                stale.then_some((i, scale))
            })
            .collect();
        if wanted.is_empty() {
            return;
        }
        let laid_out: Vec<Column> = {
            let context = column::Context::new(score, self);
            wanted
                .iter()
                .map(|&(i, scale)| column::lay_out(&context, i, scale))
                .collect()
        };
        for (&(i, scale), column) in wanted.iter().zip(laid_out) {
            self.shown[i] = Some((scale, column));
        }
    }

    /// Lays out what the system starting with column `first` shows before it, if it isn't
    /// yet.
    pub fn ensure_start(&mut self, score: &Score, first: usize) {
        if first == 0 || first >= self.columns.len() || self.starts_cache[first].is_some() {
            return;
        }
        let column = column::lay_out_start(&column::Context::new(score, self), first);
        self.starts_cache[first] = Some(column);
    }

    /// What the system starting with column `first` shows before its first column.
    pub fn start_column(&self, first: usize) -> Option<&Column> {
        self.starts_cache.get(first).and_then(Option::as_ref)
    }

    /// The column as the view draws it: in the page view the stretched one (after
    /// [`Layout::ensure_shown`]), else the natural one.
    pub fn shown_column(&self, index: usize) -> Option<&Column> {
        if self.page.is_some() {
            self.shown.get(index)?.as_ref().map(|(_, c)| c)
        } else {
            self.column(index)
        }
    }

    pub(crate) fn starts(&self) -> &[Rational] {
        &self.starts
    }

    /// Whether the tab staff of model staff `model` draws its rhythm: always, unless the
    /// stylesheet hides it and the staff shows standard notation above the tab.
    pub(crate) fn tab_rhythm(&self, model: usize) -> bool {
        !self.style.switch(Switch::HideTabRhythm)
            || self
                .model_staves
                .get(model)
                .is_none_or(|s| s.standard.is_none())
    }

    /// Whether chords may show their fretboard diagram (the stylesheet can hide them).
    pub(crate) fn chord_diagrams(&self) -> bool {
        !self.style.switch(Switch::HideChordDiagrams)
    }

    /// Whether bar numbers are drawn (a stylesheet switch).
    pub(crate) fn bar_numbers(&self) -> bool {
        self.style.switch(Switch::BarNumbers)
    }

    /// Whether model staff `model` shows standard notation (above its tab, if it has one).
    /// Tied notes are shown in its tab only at the start of a bar then (the standard
    /// notation shows the ties), otherwise always.
    pub(crate) fn has_standard(&self, model: usize) -> bool {
        self.model_staves
            .get(model)
            .is_some_and(|s| s.standard.is_some())
    }

    /// Where the bar lines of drawn staff `k` end: at its bottom line, or at the next staff's
    /// top line when they are joined (a grand staff).
    pub(crate) fn bar_line_bottom(&self, k: usize) -> f32 {
        let staff = &self.staves[k];
        match self.staves.get(k + 1) {
            Some(next) if staff.joined => next.top,
            _ => staff.bottom(),
        }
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

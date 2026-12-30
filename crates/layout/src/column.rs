// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! One column: everything between two master bar lines, on all staves.
//!
//! Laying out a column happens in three phases:
//!
//! 1. **Collect** the bars of every staff that overlap the column's time span (a master bar,
//!    or local bars of a meter region, which may start before it or end after it), their
//!    beats, and the column's **events**: the points in time at which something is drawn on
//!    any staff.
//! 2. **Shapes**: for every beat on every drawn staff, its noteheads, accidentals, dots,
//!    rests and fret numbers, relative to the beat's x, and how far they reach left and
//!    right. Beams are grouped and stem directions chosen here.
//! 3. **Spacing and placing**: x for every event, so that each event gets the space its
//!    duration asks for and nothing collides on any staff; then the shapes move to their x,
//!    and stems, beams, bar lines, clefs and signatures are drawn.

use std::ops::Range;

use model::{
    Bar, Beat, Choice, Id, KeySignature, NotePitch, OctaveSign, RegionProblem, Score, Stylesheet,
    Switch, TextStyle, TimelineBar,
};
use timing::{Rational, TimeSignature};

use crate::display::{BarTarget, BeatTarget, DisplayList, NoteTarget, color};
use crate::glyphs::{GlyphId, Smufl, text_glyph, text_width, time_signature_digit, with_typeface};
use crate::notation::{
    Spelled, articulation_glyphs, beam_count, beam_window, clef_info, drum_notehead, flag_glyph,
    harmonic_notehead, has_stem, key_alter, key_signature_positions, notehead_glyph, rest_glyph,
    slash_notehead, spell, written_at,
};
use crate::rows::{self, Row, Run};
use crate::{Column, Layout, StaffKind, StaffLayout, curves, timeline};

mod bar_lines;
pub(crate) mod chords;
mod clefs;
mod collect;
pub(crate) mod dynamics;
pub(crate) mod feel;
mod fermata;
mod fingers;
mod form;
mod grace_links;
mod graces;
mod hairpins;
mod header;
mod lyrics;
pub(crate) mod marks;
mod octaves;
mod pedal;
mod place;
mod shapes;
mod similes;
mod slash;
mod slurs;
mod spacing;
mod spanners;
mod standard;
mod start;
mod strokes;
mod tab;
mod targets;
mod techniques;
mod tempo;
mod text;

pub(crate) use start::{lay_out_start, start_width_of};

// Sizes in staff spaces. Engraving defaults from Bravura's metadata (knowledge note
// `music-fonts.md`).
pub(super) const MUSIC: f32 = crate::notation::MUSIC_SIZE;
const STEM: f32 = 0.12;
const STEM_LENGTH: f32 = 3.5;
const LEDGER: f32 = 0.16;
const LEDGER_EXTENSION: f32 = 0.4;
const BEAM: f32 = 0.5;
const BEAM_STEP: f32 = 0.75;
pub(super) const THIN_BAR: f32 = 0.16;
pub(super) const THICK_BAR: f32 = 0.5;
/// Stem attachment: how far above (stem up) or below (stem down) a notehead's origin the
/// stem starts (Bravura's `stemUpSE` / `stemDownNW` anchors for black noteheads).
const STEM_ANCHOR: f32 = 0.168;

const TAB_TEXT: f32 = 1.45;
const TAB_BEAM: f32 = 0.4;
const TAB_BEAM_STEP: f32 = 0.65;
const TAB_STEM_START: f32 = 1.0;
const TAB_STEM_START_HALF: f32 = 2.2;
const TAB_STEM_END: f32 = 3.6;
const TAB_FLAG: f32 = 3.0;
const TAB_REST: f32 = crate::notation::TAB_REST_SIZE;
/// Grace notes: the music size of their noteheads, and their fret numbers in tab.
const GRACE: f32 = 2.6;
const TAB_GRACE: f32 = 1.0;
/// Slides into and out of a note.
const SLIDE_LENGTH: f32 = 1.0;
const SLIDE_LINE: f32 = 0.12;

const BAR_NUMBER_SIZE: f32 = 1.1;
const SECTION_SIZE: f32 = 1.5;

/// Smallest space between two things drawn on one staff.
const GAP: f32 = 0.5;
/// From the bar line (or the signatures after it) to the first note.
const PAD_LEFT: f32 = 1.2;
/// How far left of its x the first beat of an empty local bar would reach: about a note head
/// or a fret number, as the bar line's own `lefts` entry in `space`.
const EMPTY_BAR_HALF_WIDTH: f32 = 0.6;
/// From the last note to the bar line.
const PAD_RIGHT: f32 = 1.0;
/// Space a quarter note asks for; other durations get `(d / quarter) ^ SPACING_EXPONENT`
/// times as much.
const SPACE_PER_QUARTER: f32 = 4.5;
const SPACING_EXPONENT: f32 = 0.6;

/// Everything shared by all columns of one layout pass.
pub(crate) struct Context<'a> {
    score: &'a Score,
    layout: &'a Layout,
    /// Per model staff, its bars if it has meter regions.
    timelines: Vec<Option<Vec<TimelineBar<'a>>>>,
    /// Meter regions that don't fit (their local bars don't add up to their master bars, or
    /// they cross a section): drawn like an overfull bar (plan §9, rule 4).
    flagged_regions: std::collections::HashSet<Id>,
}

impl<'a> Context<'a> {
    pub(crate) fn new(score: &'a Score, layout: &'a Layout) -> Context<'a> {
        let timelines = layout
            .model_staves
            .iter()
            .map(|staff| timeline(score, staff))
            .collect();
        let flagged_regions = score
            .tracks
            .iter()
            .flat_map(|track| &track.staves)
            .flat_map(|staff| score.region_problems(staff))
            .filter(|(_, problem)| {
                matches!(
                    problem,
                    RegionProblem::LengthMismatch { .. } | RegionProblem::CrossesSection
                )
            })
            .map(|(id, _)| id)
            .collect();
        Context {
            score,
            layout,
            timelines,
            flagged_regions,
        }
    }
}

/// A bar of one model staff that overlaps the column.
struct ColumnBar<'a> {
    model: usize,
    id: Id,
    local: bool,
    start: Rational,
    end: Rational,
    /// Where in its meter the bar starts: past 0 for a pickup bar.
    gap: Rational,
    time_signature: TimeSignature,
    /// For local bars: whether its time signature has to be shown (the first bar of a region,
    /// or a change).
    show_time_signature: bool,
    bar: &'a Bar,
    multi_voice: bool,
    /// Its bar line says that its beats don't fill it exactly ([`crate::Checks::bars`]).
    wrong_length: bool,
}

/// Bit `k` set: voice `k` of the bar has as many beats as the bar can hold. A pickup bar can
/// get longer up to its meter.
fn bar_full(bar: &ColumnBar) -> u8 {
    let length = bar.time_signature.bar_length();
    let mut full = 0;
    for voice in &bar.bar.voices {
        let fill: Rational = voice.beats.iter().map(|beat| beat.bar_fill()).sum();
        if fill >= length && voice.slot < 4 {
            full |= 1 << voice.slot;
        }
    }
    full
}

/// A beat drawn in this column.
struct Slot<'a> {
    model: usize,
    bar: usize,
    voice: u8,
    /// Position of its voice among the bar's voices that have beats (0 = first).
    voice_index: u8,
    beat: &'a Beat,
    onset: Rational,
    /// Index into the column's events.
    event: usize,
    /// Which beam window of its bar the beat starts in.
    window: i64,
    /// Grace beats played before it, in order.
    graces: Vec<&'a Beat>,
    /// The grace beats at the end of the bar before, if it is the first beat of its voice, and
    /// those between it and `next`, in this bar and the next one.
    earlier_graces: Vec<&'a Beat>,
    later_graces: Vec<&'a Beat>,
    /// The beats before and after it in its voice, also across a master bar line (not
    /// across the bars of a meter region): ties, slurs and technique lines connect to them.
    previous: Option<&'a Beat>,
    next: Option<&'a Beat>,
    /// It starts its bar.
    first_in_bar: bool,
}

/// What happens at an event.
const EVENT_BAR_LINE: u8 = 0;
const EVENT_BEATS: u8 = 1;
const EVENT_END: u8 = 2;

/// A notehead on a five-line staff.
#[derive(Clone, Copy)]
pub(super) struct Head {
    position: i32,
    glyph: Smufl,
    accidental: Option<Smufl>,
    /// Index of the note in its beat.
    note: u16,
    /// [`color::INK`], or [`color::ERROR`] if the instrument can't play it.
    role: u8,
    /// Left edge relative to the beat's x, and width.
    x: f32,
    width: f32,
}

/// A fret number drawn on a tab staff (or left out: a tied note), for ties, slurs and
/// slides between notes.
#[derive(Clone, Copy)]
struct Fret {
    /// Index of the note in its beat.
    note: u16,
    /// Half the width of the number, 0 when it isn't drawn.
    half: f32,
    y: f32,
}

#[derive(Clone, Copy)]
struct Stem {
    up: bool,
    /// x relative to the beat.
    x: f32,
    /// y where the stem meets the notes.
    start: f32,
    /// y of the note furthest towards the stem's tip (where the beam has to stay clear of).
    outer: f32,
    /// y of the tip when the beat has no beam.
    tip: f32,
    beams: u8,
    tab: bool,
}

/// Where the slashes of tremolo picking go on a note without a stem (whole notes and
/// longer): centred on the beat, on the side a stem would be.
#[derive(Clone, Copy)]
struct Bare {
    up: bool,
    /// y of the notes' edge on that side (a tab staff: where its rhythm stems would start).
    edge: f32,
    tab: bool,
}

/// What one beat looks like on one drawn staff, before it is moved to its x.
struct Shape {
    staff: usize,
    slot: usize,
    glyphs: Range<usize>,
    quads: Range<usize>,
    left: f32,
    right: f32,
    stem: Option<Stem>,
    bare: Option<Bare>,
    heads: Range<usize>,
    frets: Range<usize>,
    /// Is the stem drawn by the beam group (phase 3)?
    grouped: bool,
    /// Its beam group, an index into the groups.
    group: Option<usize>,
    /// Stem direction (for notes without a stem: the one they would have). Ties and
    /// articulations go to the other side.
    up: bool,
    /// How far up and down it reaches (stems and beams included, once beams are drawn).
    top: f32,
    bottom: f32,
}

/// Beats that share a beam, as indices into the shapes.
struct Group {
    shapes: Vec<usize>,
}

/// Lays out column `index`. `stretch` widens the elastic part of the spacing (everything
/// after the first event: the space between events and the padding at the end) by that
/// factor, for justified systems in the page view; glyphs and fixed widths stay as they are.
/// 1.0 is the natural layout of the horizontal view.
///
/// `begins_system`: a whole clef stands before it, so it has no small one after its bar line.
pub(crate) fn lay_out(cx: &Context, index: usize, stretch: f32, begins_system: bool) -> Column {
    let serif = cx.layout.style().choice(Choice::Font) == "serif";
    with_typeface(serif, || lay_out_column(cx, index, stretch, begins_system))
}

fn lay_out_column(cx: &Context, index: usize, stretch: f32, begins_system: bool) -> Column {
    let starts = cx.layout.starts();
    let mut builder = Builder {
        cx,
        index,
        t0: starts[index],
        t1: starts[index + 1],
        t_end: starts[index + 1],
        bars: Vec::new(),
        slots: Vec::new(),
        events: Vec::new(),
        heads: Vec::new(),
        frets: Vec::new(),
        shapes: Vec::new(),
        tails: Vec::new(),
        grace_shapes: Vec::new(),
        groups: Vec::new(),
        display: DisplayList::default(),
        runs: Vec::new(),
        begins_system,
    };
    builder.collect_bars();
    builder.collect_slots();
    builder.collect_events();
    for staff in 0..cx.layout.staves.len() {
        builder.shapes_for_staff(staff);
    }
    builder.draw_graces();
    let header = builder.header();
    let mut x = builder.space(&header);
    let fixed = x[0];
    if stretch != 1.0 {
        for position in &mut x {
            *position = fixed + (*position - fixed) * stretch;
        }
    }
    builder.place(&x, &header, fixed)
}

const START_CLEF_X: f32 = 0.8;
/// From a brace's ends to the system's opening bar line.
const BRACE_GAP: f32 = 0.35;
const CLEF_WIDTH: f32 = 3.6;

fn key_signature_width(key: KeySignature) -> f32 {
    f32::from(key.accidentals.unsigned_abs().max(1)) * 1.1 + 0.6
}

pub(super) struct Builder<'a, 'c> {
    cx: &'c Context<'a>,
    index: usize,
    t0: Rational,
    t1: Rational,
    /// Where the column ends: the next master bar line, or after the last beat of an
    /// overfull bar.
    t_end: Rational,
    bars: Vec<ColumnBar<'a>>,
    slots: Vec<Slot<'a>>,
    events: Vec<(Rational, u8)>,
    heads: Vec<Head>,
    frets: Vec<Fret>,
    shapes: Vec<Shape>,
    /// Grace beats after the last beat of a voice, and all grace beats as drawn.
    tails: Vec<graces::Tail<'a>>,
    grace_shapes: Vec<graces::GraceShape<'a>>,
    groups: Vec<Group>,
    display: DisplayList,
    /// Which row of which staff the items belong to, in drawing order ([`Builder::row`]).
    runs: Vec<Run>,
    begins_system: bool,
}

/// What is drawn after the bar line on each staff: clef, key signature, time signature.
struct Header {
    clef_x: f32,
    key_x: f32,
    time_x: f32,
    /// Where the start repeat sign is, if the column begins with one.
    repeat_x: Option<f32>,
    width: f32,
    show_clef: bool,
    key: Option<KeySignature>,
    time: Option<TimeSignature>,
    /// Free time begins here: "FREE" where the time signature would be.
    free: bool,
}

/// A note's slide into it and out of it, each as "rising" (from below, upwards) or not.
/// `text` shortened with ".." at the end until it is at most `max` wide at `size`.
pub(crate) fn fit_text(text: &str, size: f32, max: f32) -> String {
    if text_width(text) * size <= max {
        return text.to_string();
    }
    let mut kept: Vec<char> = text.chars().collect();
    while !kept.is_empty() {
        kept.pop();
        let candidate: String = kept.iter().collect::<String>() + "..";
        if text_width(&candidate) * size <= max {
            return candidate;
        }
    }
    String::new()
}

fn slide_in_out(flags: u8) -> (Option<bool>, Option<bool>) {
    use crate::notation::{SLIDE_IN_FROM_ABOVE, SLIDE_IN_FROM_BELOW, SLIDE_OUT_DOWN, SLIDE_OUT_UP};
    let from = if flags & SLIDE_IN_FROM_BELOW != 0 {
        Some(true)
    } else if flags & SLIDE_IN_FROM_ABOVE != 0 {
        Some(false)
    } else {
        None
    };
    let to = if flags & SLIDE_OUT_UP != 0 {
        Some(true)
    } else if flags & SLIDE_OUT_DOWN != 0 {
        Some(false)
    } else {
        None
    };
    (from, to)
}

/// The space a stretch of time asks for.
fn ideal_space(duration: Rational) -> f32 {
    if duration <= Rational::ZERO {
        return 0.0;
    }
    let quarters = duration.to_f64() as f32 * 4.0;
    SPACE_PER_QUARTER * quarters.powf(SPACING_EXPONENT)
}

fn max_or(current: f32, value: f32) -> f32 {
    if current.is_nan() {
        value
    } else {
        current.max(value)
    }
}

/// ⌊a / b⌋ for positive `b`.
fn floor_div(a: Rational, b: Rational) -> i64 {
    let quotient = a * Rational::new(b.den(), b.num());
    quotient.num().div_euclid(quotient.den())
}

fn digits_of(number: u32) -> Vec<GlyphId> {
    number
        .to_string()
        .chars()
        .filter_map(|c| c.to_digit(10))
        .map(time_signature_digit)
        .collect()
}

/// The sign that stands for a time signature, if the stylesheet asks for it: C for 4/4 and ¢
/// for 2/2.
fn common_time(style: &Stylesheet, ts: TimeSignature) -> Option<GlyphId> {
    let glyph = match (ts.numerator, ts.denominator) {
        (4, 4) => Smufl::TimeSigCommon,
        (2, 2) => Smufl::TimeSigCutCommon,
        _ => return None,
    };
    style.switch(Switch::CommonTime).then(|| glyph.into())
}

fn time_signature_width(style: &Stylesheet, ts: TimeSignature, size: f32) -> f32 {
    if let Some(glyph) = common_time(style, ts) {
        return glyph.width() * size;
    }
    let width = |n: u32| -> f32 { digits_of(n).iter().map(|d| d.width() * size).sum() };
    width(u32::from(ts.numerator)).max(width(u32::from(ts.denominator)))
}

/// How far a local bar's bar line event reaches to the right: the bar line, and the time
/// signature the bar shows after it.
fn local_bar_reach(style: &Stylesheet, bar: &ColumnBar) -> f32 {
    let time_width = if bar.show_time_signature {
        time_signature_width(style, bar.time_signature, MUSIC) + 0.6
    } else {
        0.0
    };
    THIN_BAR + time_width + 0.6
}

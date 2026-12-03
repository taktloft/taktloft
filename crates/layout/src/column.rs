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
    Bar, Beat, Id, InstrumentKind, KeySignature, NotePitch, RegionProblem, Score, TimelineBar,
};
use timing::{Rational, TimeSignature};

use crate::display::{BarTarget, BeatTarget, DisplayList, NoteTarget, color};
use crate::glyphs::{GlyphId, Smufl, text_glyph, text_width, time_signature_digit};
use crate::notation::{
    Spelled, articulation_glyphs, beam_count, beam_window, clef_info, drum_notehead, flag_glyph,
    harmonic_notehead, has_stem, key_alter, key_signature_positions, notehead_glyph, rest_glyph,
    spell,
};
use crate::{Column, Layout, StaffKind, StaffLayout, curves, timeline};

mod chords;
mod dynamics;
mod form;
mod hairpins;
mod lyrics;
pub(crate) mod marks;
mod spanners;
mod strokes;
mod techniques;
mod tempo;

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
    time_signature: TimeSignature,
    /// For local bars: whether its time signature has to be shown (the first bar of a region,
    /// or a change).
    show_time_signature: bool,
    bar: &'a Bar,
    multi_voice: bool,
    overfull: bool,
}

/// Bit `k` set: voice `k` of the bar has beats that add up to the bar's length.
fn bar_full(bar: &ColumnBar) -> u8 {
    let length = bar.end - bar.start;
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

/// What one beat looks like on one drawn staff, before it is moved to its x.
struct Shape {
    staff: usize,
    slot: usize,
    glyphs: Range<usize>,
    quads: Range<usize>,
    left: f32,
    right: f32,
    stem: Option<Stem>,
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
pub(crate) fn lay_out(cx: &Context, index: usize, stretch: f32) -> Column {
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
        groups: Vec::new(),
        display: DisplayList::default(),
    };
    builder.collect_bars();
    builder.collect_slots();
    builder.collect_events();
    for staff in 0..cx.layout.staves.len() {
        builder.shapes_for_staff(staff);
    }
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

/// What a system shows before its first column when that is not the first of the song: the
/// system's opening bar line, the clefs, and the key signature in force (the one of the
/// previous bar; a change at this very bar is drawn by the column itself). Also the volta
/// bracket if an ending continues from the previous system. No hit-test data.
pub(crate) fn lay_out_start(cx: &Context, index: usize) -> Column {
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
        groups: Vec::new(),
        display: DisplayList::default(),
    };
    builder.collect_bars();
    let key = start_key(cx.score, index);
    let header = Header {
        clef_x: START_CLEF_X,
        key_x: START_CLEF_X + CLEF_WIDTH,
        time_x: 0.0,
        repeat_x: None,
        width: start_width(key),
        show_clef: true,
        key,
        time: None,
    };
    let layout = cx.layout;
    for (k, staff) in layout.staves.iter().copied().enumerate() {
        builder.draw_clef_and_key(staff, &header);
        builder.display.line(
            THIN_BAR / 2.0,
            staff.top,
            THIN_BAR / 2.0,
            layout.bar_line_bottom(k),
            THIN_BAR,
            color::BAR_LINE,
        );
    }
    builder.draw_braces();
    // An ending that began in an earlier system goes on above the clef and key.
    let master = &cx.score.master_bars;
    if let Some(y) = layout.system_lanes().volta
        && master[index].alternate_endings != 0
        && index
            .checked_sub(1)
            .is_some_and(|p| master[p].alternate_endings == master[index].alternate_endings)
    {
        builder
            .display
            .line(0.0, y, header.width, y, form::VOLTA_LINE, color::INK);
    }
    let (glyph_bands, quad_bands) = builder.sort_into_bands();
    Column {
        width: header.width,
        fixed: header.width,
        display: builder.display,
        glyph_bands,
        quad_bands,
        ..Column::default()
    }
}

const START_CLEF_X: f32 = 0.8;
/// From a brace's ends to the system's opening bar line.
const BRACE_GAP: f32 = 0.35;
const CLEF_WIDTH: f32 = 3.6;

/// The key signature drawn at the start of a system that begins with master bar `index`.
fn start_key(score: &Score, index: usize) -> Option<KeySignature> {
    let key = score.master_bars[index.checked_sub(1)?].key_signature;
    (key.accidentals != 0).then_some(key)
}

fn key_signature_width(key: KeySignature) -> f32 {
    f32::from(key.accidentals.unsigned_abs().max(1)) * 1.1 + 0.6
}

fn start_width(key: Option<KeySignature>) -> f32 {
    START_CLEF_X + CLEF_WIDTH + key.map_or(0.0, key_signature_width) + 0.4
}

/// How wide the start of a system with master bar `index` first is ([`lay_out_start`]).
pub(crate) fn start_width_of(score: &Score, index: usize) -> f32 {
    start_width(start_key(score, index))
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
    groups: Vec<Group>,
    display: DisplayList,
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
}

impl<'a> Builder<'a, '_> {
    fn collect_bars(&mut self) {
        let score = self.cx.score;
        let master = &score.master_bars[self.index];
        for (model, staff) in self.cx.layout.model_staves.iter().enumerate() {
            match &self.cx.timelines[model] {
                None => {
                    let bar = &score.tracks[staff.track].staves[staff.staff].bars[self.index];
                    self.push_bar(
                        model,
                        master.id,
                        false,
                        self.t0,
                        master.time_signature,
                        false,
                        bar,
                    );
                }
                Some(timeline) => {
                    for (k, entry) in timeline.iter().enumerate() {
                        let end = entry.start + entry.time_signature.bar_length();
                        let overlaps = entry.start < self.t1 && end > self.t0;
                        if !(overlaps || entry.start == self.t0) {
                            continue;
                        }
                        let show = entry.region.is_some()
                            && (k == 0
                                || timeline[k - 1].region != entry.region
                                || timeline[k - 1].time_signature != entry.time_signature);
                        self.push_bar(
                            model,
                            entry.id,
                            entry.region.is_some(),
                            entry.start,
                            entry.time_signature,
                            show,
                            entry.bar,
                        );
                        if entry
                            .region
                            .is_some_and(|region| self.cx.flagged_regions.contains(&region))
                            && let Some(pushed) = self.bars.last_mut()
                        {
                            pushed.overfull = true;
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_bar(
        &mut self,
        model: usize,
        id: Id,
        local: bool,
        start: Rational,
        time_signature: TimeSignature,
        show_time_signature: bool,
        bar: &'a Bar,
    ) {
        let length = time_signature.bar_length();
        let voices = bar.voices.iter().filter(|v| !v.beats.is_empty()).count();
        let overfull = bar
            .voices
            .iter()
            .any(|voice| voice.beats.iter().map(Beat::bar_fill).sum::<Rational>() > length);
        self.bars.push(ColumnBar {
            model,
            id,
            local,
            start,
            end: start + length,
            time_signature,
            show_time_signature,
            bar,
            multi_voice: voices > 1,
            overfull,
        });
    }

    fn collect_slots(&mut self) {
        let score = self.cx.score;
        for (bar_index, bar) in self.bars.iter().enumerate() {
            let window = beam_window(bar.time_signature);
            // The bars before and after a master bar, for beats that connect across its
            // bar lines.
            let staff = &self.cx.layout.model_staves[bar.model];
            let staff_bars = &score.tracks[staff.track].staves[staff.staff].bars;
            let other_bar = |offset: isize| -> Option<&'a Bar> {
                if bar.local {
                    return None;
                }
                self.index
                    .checked_add_signed(offset)
                    .and_then(|i| staff_bars.get(i))
            };
            let mut voice_index = 0;
            for voice in &bar.bar.voices {
                if voice.beats.is_empty() {
                    continue;
                }
                let in_voice = |other: Option<&'a Bar>| {
                    other
                        .and_then(|b| b.voices.iter().find(|v| v.slot == voice.slot))
                        .map(|v| v.beats.iter().filter(|b| b.grace.is_none()))
                };
                let before = in_voice(other_bar(-1)).and_then(|mut beats| beats.next_back());
                let after = in_voice(other_bar(1)).and_then(|mut beats| beats.next());
                let main: Vec<usize> = (0..voice.beats.len())
                    .filter(|&k| voice.beats[k].grace.is_none())
                    .collect();
                let mut t = bar.start;
                let mut graces: Vec<&'a Beat> = Vec::new();
                for (k, beat) in voice.beats.iter().enumerate() {
                    if beat.grace.is_some() {
                        graces.push(beat);
                        continue;
                    }
                    let position = main.iter().position(|&m| m == k).unwrap_or(0);
                    let previous = match position {
                        0 => before,
                        p => Some(&voice.beats[main[p - 1]]),
                    };
                    let next = main
                        .get(position + 1)
                        .map_or(after, |&m| Some(&voice.beats[m]));
                    let excess = t >= bar.end;
                    let inside = if excess {
                        bar.end > self.t0 && bar.end <= self.t1
                    } else {
                        t >= self.t0 && t < self.t1
                    };
                    let fill = beat.bar_fill();
                    if inside {
                        self.slots.push(Slot {
                            model: bar.model,
                            bar: bar_index,
                            voice: voice.slot,
                            voice_index,
                            beat,
                            onset: t,
                            event: 0,
                            window: floor_div(t - bar.start, window),
                            graces: std::mem::take(&mut graces),
                            previous,
                            next,
                            first_in_bar: t == bar.start,
                        });
                        if excess {
                            self.t_end = self.t_end.max(t + fill);
                        }
                    }
                    graces.clear();
                    t += fill;
                }
                voice_index += 1;
            }
        }
    }

    fn collect_events(&mut self) {
        self.events.push((self.t0, EVENT_BEATS));
        for slot in &self.slots {
            self.events.push((slot.onset, EVENT_BEATS));
        }
        for bar in &self.bars {
            if bar.local && bar.start > self.t0 && bar.start < self.t1 {
                self.events.push((bar.start, EVENT_BAR_LINE));
            }
        }
        self.events.push((self.t_end, EVENT_END));
        self.events.sort();
        self.events.dedup();
        for slot in &mut self.slots {
            slot.event = self
                .events
                .binary_search(&(slot.onset, EVENT_BEATS))
                .expect("every onset is an event");
        }
    }

    /// Phase 2 for one drawn staff.
    fn shapes_for_staff(&mut self, staff_index: usize) {
        let staff = self.cx.layout.staves[staff_index];
        let model = usize::from(staff.model);
        let mut order: Vec<usize> = (0..self.slots.len())
            .filter(|&i| self.slots[i].model == model)
            .collect();
        order.sort_by_key(|&i| {
            let slot = &self.slots[i];
            (slot.bar, slot.onset, slot.voice_index)
        });

        // Noteheads first: stem directions depend on them.
        let mut heads: Vec<Range<usize>> = vec![0..0; order.len()];
        if staff.kind != StaffKind::Tab {
            let mut accidentals: Vec<(i32, i8)> = Vec::new();
            let mut current_bar = usize::MAX;
            for (k, &slot_index) in order.iter().enumerate() {
                if self.slots[slot_index].bar != current_bar {
                    current_bar = self.slots[slot_index].bar;
                    accidentals.clear();
                }
                heads[k] = self.heads_for(slot_index, staff.kind, &mut accidentals);
            }
        }

        // Beam groups: consecutive beamable beats of one voice in one window. Tab draws the
        // rhythm of the first voice only.
        let mut group_of: Vec<Option<usize>> = vec![None; order.len()];
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut run: Vec<usize> = Vec::new();
        let mut voices: Vec<(usize, u8)> = order
            .iter()
            .map(|&i| (self.slots[i].bar, self.slots[i].voice))
            .collect();
        voices.sort();
        voices.dedup();
        for (bar, voice) in voices {
            let mut previous_window = None;
            for (k, &slot_index) in order.iter().enumerate() {
                let slot = &self.slots[slot_index];
                if slot.bar != bar || slot.voice != voice {
                    continue;
                }
                let beamable = !slot.beat.is_rest()
                    && beam_count(slot.beat.duration.value) > 0
                    && (staff.kind != StaffKind::Tab || slot.voice_index == 0);
                if !beamable || previous_window != Some(slot.window) {
                    if run.len() > 1 {
                        groups.push(std::mem::take(&mut run));
                    }
                    run.clear();
                }
                if beamable {
                    run.push(k);
                    previous_window = Some(slot.window);
                } else {
                    previous_window = None;
                }
            }
            if run.len() > 1 {
                groups.push(std::mem::take(&mut run));
            }
            run.clear();
        }
        for (g, members) in groups.iter().enumerate() {
            for &k in members {
                group_of[k] = Some(g);
            }
        }

        // Stem directions: per group, or per beat.
        let up_for = |members: &[usize], builder: &Self| -> bool {
            let slot = &builder.slots[order[members[0]]];
            match staff.kind {
                StaffKind::Tab => false,
                _ if builder.bars[slot.bar].multi_voice => slot.voice_index == 0,
                StaffKind::Percussion => true,
                StaffKind::Standard => {
                    let positions = members
                        .iter()
                        .flat_map(|&k| builder.heads[heads[k].clone()].iter())
                        .map(|head| head.position);
                    let (low, high) = positions.fold((i32::MIN, i32::MAX), |(low, high), p| {
                        (low.max(p), high.min(p))
                    });
                    low == i32::MIN || low + high > 8
                }
            }
        };
        let group_up: Vec<bool> = groups.iter().map(|m| up_for(m, self)).collect();

        let mut shape_of: Vec<usize> = Vec::with_capacity(order.len());
        for (k, &slot_index) in order.iter().enumerate() {
            let up = match group_of[k] {
                Some(g) => group_up[g],
                None => up_for(&[k], self),
            };
            let shape = match staff.kind {
                StaffKind::Tab => {
                    self.tab_shape(staff_index, &staff, slot_index, group_of[k].is_some())
                }
                _ => self.standard_shape(
                    staff_index,
                    &staff,
                    slot_index,
                    heads[k].clone(),
                    up,
                    group_of[k].is_some(),
                ),
            };
            let mut shape = shape;
            shape.grouped = group_of[k].is_some();
            shape.group = group_of[k].map(|g| self.groups.len() + g);
            shape.up = up;
            shape_of.push(self.shapes.len());
            self.shapes.push(shape);
        }
        for members in groups {
            self.groups.push(Group {
                shapes: members.iter().map(|&k| shape_of[k]).collect(),
            });
        }
    }

    /// The noteheads of one beat on a five-line staff, top first. Updates the accidentals in
    /// force in the bar (`accidentals`: diatonic number → alteration).
    fn heads_for(
        &mut self,
        slot_index: usize,
        kind: StaffKind,
        accidentals: &mut Vec<(i32, i8)>,
    ) -> Range<usize> {
        let slot = &self.slots[slot_index];
        let score = self.cx.score;
        let model = &self.cx.layout.model_staves[slot.model];
        let track = &score.tracks[model.track];
        let key = score.master_bars[self.index].key_signature;
        let value = slot.beat.duration.value;
        let start = self.heads.len();
        for (n, note) in slot.beat.notes.iter().enumerate() {
            if let NotePitch::Drum { piece } = note.pitch {
                let (position, midi) = track
                    .instrument
                    .drum_pieces
                    .get(usize::from(piece))
                    .map_or((4, 38), |p| (i32::from(p.staff_line), p.midi_note));
                self.heads.push(Head {
                    position,
                    glyph: drum_notehead(midi, value),
                    accidental: None,
                    note: n as u16,
                    x: 0.0,
                    width: 0.0,
                });
                continue;
            }
            if kind == StaffKind::Percussion {
                continue;
            }
            let Some((position, spelled)) = self.written(slot.model, slot.bar, note.pitch) else {
                continue;
            };
            let in_force = accidentals
                .iter()
                .find(|(d, _)| *d == spelled.diatonic)
                .map_or_else(
                    || key_alter(key, spelled.diatonic.rem_euclid(7)),
                    |(_, a)| *a,
                );
            let accidental = (spelled.alter != in_force).then(|| {
                accidentals.retain(|(d, _)| *d != spelled.diatonic);
                accidentals.push((spelled.diatonic, spelled.alter));
                match spelled.alter {
                    2 => Smufl::AccidentalDoubleSharp,
                    1 => Smufl::AccidentalSharp,
                    -1 => Smufl::AccidentalFlat,
                    -2 => Smufl::AccidentalDoubleFlat,
                    _ => Smufl::AccidentalNatural,
                }
            });
            let natural_harmonic = note
                .effects
                .harmonic
                .as_ref()
                .is_some_and(|h| h.kind == "Natural");
            let glyph = if natural_harmonic && !note.effects.dead {
                harmonic_notehead(value)
            } else {
                notehead_glyph(value, note.effects.dead)
            };
            self.heads.push(Head {
                position,
                glyph,
                accidental,
                note: n as u16,
                x: 0.0,
                width: 0.0,
            });
        }
        self.heads[start..].sort_by_key(|head| head.position);
        start..self.heads.len()
    }

    /// Where a pitched note sits on a five-line staff, and how it is spelled; `None` for drum
    /// notes.
    fn written(&self, model: usize, bar: usize, pitch: NotePitch) -> Option<(i32, Spelled)> {
        let score = self.cx.score;
        let model = &self.cx.layout.model_staves[model];
        let staff = &score.tracks[model.track].staves[model.staff];
        let key = score.master_bars[self.index].key_signature;
        let fretted = model.kind == InstrumentKind::Fretted;
        let clef = clef_info(self.bars[bar].bar.clef, fretted);
        let midi = match pitch {
            NotePitch::Fretted { string, fret } => {
                let open = staff.tuning.get(usize::from(string)).copied().unwrap_or(40);
                // Guitars and basses are written an octave higher than they sound.
                i32::from(open) + i32::from(staff.capo_fret) + i32::from(fret) + 12
            }
            NotePitch::Pitched { midi } => i32::from(midi),
            NotePitch::Drum { .. } => return None,
        };
        let spelled = spell(midi.clamp(0, 127) as u8, key);
        Some((clef.top_line - spelled.diatonic, spelled))
    }

    /// A beat on a five-line staff (standard or drum notation).
    fn standard_shape(
        &mut self,
        staff_index: usize,
        staff: &StaffLayout,
        slot_index: usize,
        heads: Range<usize>,
        up: bool,
        grouped: bool,
    ) -> Shape {
        let slot = &self.slots[slot_index];
        let beat = slot.beat;
        let value = beat.duration.value;
        let glyphs_start = self.display.glyphs.len();
        let quads_start = self.display.quads.len();
        let top = staff.top;
        let y_of = |position: i32| top + position as f32 * 0.5;
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        let mut stem = None;
        let (mut reach_top, mut reach_bottom);
        // Where a brush or arpeggio arrow goes: from the highest note to the lowest.
        let mut arrow_span = None;

        if heads.is_empty() {
            // A rest. Voices of a two-voice bar move their rests up and down.
            let glyph = rest_glyph(value);
            let width = GlyphId::from(glyph).width() * MUSIC;
            let shift = match (self.bars[slot.bar].multi_voice, slot.voice_index) {
                (false, _) => 0.0,
                (true, 0) => -1.0,
                (true, _) => 2.0,
            };
            let y = match glyph {
                Smufl::RestWhole | Smufl::RestDoubleWhole | Smufl::RestLonga => top + 1.0,
                _ => top + 2.0,
            } + shift;
            self.display
                .glyph(glyph, -width / 2.0, y, MUSIC, color::INK);
            left = -width / 2.0;
            right = width / 2.0;
            reach_top = y - 1.5;
            reach_bottom = y + 1.5;
            for dot in 0..beat.duration.dots {
                let x = right + 0.3 + f32::from(dot) * 0.5;
                self.display.glyph(
                    Smufl::AugmentationDot,
                    x,
                    top + 1.5 + shift,
                    MUSIC,
                    color::INK,
                );
                right = x + 0.4;
            }
        } else {
            let all: Vec<Head> = self.heads[heads.clone()].to_vec();
            let width = GlyphId::from(all[0].glyph).width() * MUSIC;
            // Seconds put a notehead on the other side of the stem.
            let mut offsets = vec![-width / 2.0; all.len()];
            let order: Vec<usize> = if up {
                (0..all.len()).rev().collect()
            } else {
                (0..all.len()).collect()
            };
            let mut previous: Option<(i32, bool)> = None;
            for &h in &order {
                let position = all[h].position;
                let other_side = matches!(previous, Some((p, false)) if (p - position).abs() == 1);
                if other_side {
                    offsets[h] = if up {
                        width / 2.0 - STEM
                    } else {
                        -width / 2.0 - width + STEM
                    };
                }
                previous = Some((position, other_side));
            }
            for (k, &offset) in offsets.iter().enumerate() {
                let head = &mut self.heads[heads.start + k];
                head.x = offset;
                head.width = GlyphId::from(head.glyph).width() * MUSIC;
            }
            let head_left = offsets.iter().copied().fold(f32::MAX, f32::min);
            let head_right = offsets.iter().copied().fold(f32::MIN, f32::max) + width;

            // Ledger lines above and below the staff.
            let highest = all[0].position;
            let lowest = all[all.len() - 1].position;
            reach_top = y_of(highest) - 0.5;
            reach_bottom = y_of(lowest) + 0.5;
            arrow_span = Some((reach_top, reach_bottom));
            let ledger = |position: i32, display: &mut DisplayList| {
                let y = y_of(position);
                display.line(
                    head_left - LEDGER_EXTENSION,
                    y,
                    head_right + LEDGER_EXTENSION,
                    y,
                    LEDGER,
                    color::INK,
                );
            };
            let mut position = -2;
            while position >= highest {
                ledger(position, &mut self.display);
                position -= 2;
            }
            let mut position = 10;
            while position <= lowest {
                ledger(position, &mut self.display);
                position += 2;
            }
            if highest <= -2 || lowest >= 10 {
                left = left.min(head_left - LEDGER_EXTENSION);
                right = right.max(head_right + LEDGER_EXTENSION);
            }

            // Accidentals in columns left of the noteheads, top to bottom.
            let mut columns: Vec<Vec<i32>> = Vec::new();
            for head in &all {
                let Some(accidental) = head.accidental else {
                    continue;
                };
                let column = columns
                    .iter()
                    .position(|c| c.iter().all(|&p| (p - head.position).abs() >= 6))
                    .unwrap_or(columns.len());
                if column == columns.len() {
                    columns.push(Vec::new());
                }
                columns[column].push(head.position);
                let accidental_width = GlyphId::from(accidental).width() * MUSIC;
                let x = head_left - 0.2 - column as f32 * 1.1 - accidental_width;
                self.display
                    .glyph(accidental, x, y_of(head.position), MUSIC, color::INK);
                left = left.min(x);
            }

            for (head, &offset) in all.iter().zip(&offsets) {
                self.display
                    .glyph(head.glyph, offset, y_of(head.position), MUSIC, color::INK);
            }
            left = left.min(head_left);
            right = right.max(head_right);

            // Ghost notes in parentheses; slides into and out of the note.
            for (head, &offset) in all.iter().zip(&offsets) {
                let Some(note) = beat.notes.get(usize::from(head.note)) else {
                    continue;
                };
                let y = y_of(head.position);
                if note.effects.ghost {
                    let open = GlyphId::from(Smufl::NoteheadParenthesisLeft);
                    let close = GlyphId::from(Smufl::NoteheadParenthesisRight);
                    let x_open = offset - 0.12 - open.width() * MUSIC;
                    let x_close = offset + width + 0.12;
                    self.display.glyph(open, x_open, y, MUSIC, color::INK);
                    self.display.glyph(close, x_close, y, MUSIC, color::INK);
                    left = left.min(x_open - open.metrics().bbox[0] * MUSIC);
                    right = right.max(x_close + close.width() * MUSIC);
                }
                let (from, to) = slide_in_out(note.effects.slide_flags);
                if let Some(rising) = from {
                    let x = left.min(offset) - 0.25;
                    let dy = if rising { 0.6 } else { -0.6 };
                    self.display
                        .line(x - SLIDE_LENGTH, y + dy, x, y, SLIDE_LINE, color::INK);
                    left = left.min(x - SLIDE_LENGTH);
                }
                if let Some(rising) = to {
                    let x = offset + width + 0.25;
                    let dy = if rising { -0.6 } else { 0.6 };
                    self.display
                        .line(x, y, x + SLIDE_LENGTH, y + dy, SLIDE_LINE, color::INK);
                    right = right.max(x + SLIDE_LENGTH);
                }
            }

            // Dots, in a space next to each notehead.
            if beat.duration.dots > 0 {
                let mut positions: Vec<i32> = all
                    .iter()
                    .map(|h| h.position - i32::from(h.position % 2 == 0))
                    .collect();
                positions.dedup();
                for position in positions {
                    for dot in 0..beat.duration.dots {
                        let x = head_right + 0.3 + f32::from(dot) * 0.5;
                        self.display.glyph(
                            Smufl::AugmentationDot,
                            x,
                            y_of(position),
                            MUSIC,
                            color::INK,
                        );
                        right = right.max(x + 0.4);
                    }
                }
            }

            if has_stem(value) {
                let beams = beam_count(value);
                let (start, outer, x) = if up {
                    (
                        y_of(lowest) - STEM_ANCHOR,
                        y_of(highest),
                        width / 2.0 - STEM / 2.0,
                    )
                } else {
                    (
                        y_of(highest) + STEM_ANCHOR,
                        y_of(lowest),
                        -width / 2.0 + STEM / 2.0,
                    )
                };
                let length = STEM_LENGTH + f32::from(beams.saturating_sub(2)) * 0.5;
                let middle = top + 2.0;
                let tip = if up {
                    (outer - length).min(middle)
                } else {
                    (outer + length).max(middle)
                };
                if up {
                    reach_top = reach_top.min(tip);
                } else {
                    reach_bottom = reach_bottom.max(tip);
                }
                if !grouped {
                    self.display.line(x, start, x, tip, STEM, color::INK);
                    if beams > 0 {
                        let flag = flag_glyph(beams, up);
                        let flag_x = x - STEM / 2.0;
                        self.display.glyph(flag, flag_x, tip, MUSIC, color::INK);
                        right = right.max(flag_x + GlyphId::from(flag).width() * MUSIC);
                    }
                }
                stem = Some(Stem {
                    up,
                    x,
                    start,
                    outer,
                    tip,
                    beams,
                    tab: false,
                });
            }

            // Articulations on the side away from the stem, staccato nearest the notes.
            let flags = beat.notes.iter().fold(0, |f, n| f | n.effects.accent_flags);
            let above = !up;
            let mut y = if above {
                y_of(highest) - 0.7
            } else {
                y_of(lowest) + 0.7
            };
            for glyph in articulation_glyphs(flags, above) {
                let id = GlyphId::from(glyph);
                let bbox = id.metrics().bbox;
                let height = (bbox[3] - bbox[1]) * MUSIC;
                // The mark's centre, in a space when it falls inside the staff.
                let mut centre = if above {
                    y - height / 2.0
                } else {
                    y + height / 2.0
                };
                if centre > top - 0.2 && centre < top + 4.2 {
                    let space = (centre - top - 0.5).round().clamp(0.0, 3.0);
                    let snapped = top + 0.5 + space;
                    centre = if above {
                        snapped.min(centre)
                    } else {
                        snapped.max(centre)
                    };
                    if (above && centre > y) || (!above && centre < y) {
                        centre += if above { -1.0 } else { 1.0 };
                    }
                }
                let baseline = centre + (bbox[1] + bbox[3]) / 2.0 * MUSIC;
                let x = -(bbox[0] + bbox[2]) / 2.0 * MUSIC;
                self.display.glyph(glyph, x, baseline, MUSIC, color::INK);
                y = if above {
                    centre - height / 2.0 - 0.3
                } else {
                    centre + height / 2.0 + 0.3
                };
                reach_top = reach_top.min(centre - height / 2.0);
                reach_bottom = reach_bottom.max(centre + height / 2.0);
            }
        }
        let graces = !slot.graces.is_empty();
        if let Some((from, to)) = arrow_span {
            left = self.stroke_arrow(beat, left, from, to, color::INK);
        }
        if graces && staff.kind == StaffKind::Standard {
            left = self.standard_graces(slot_index, staff, left);
        }
        Shape {
            staff: staff_index,
            slot: slot_index,
            glyphs: glyphs_start..self.display.glyphs.len(),
            quads: quads_start..self.display.quads.len(),
            left,
            right,
            stem,
            heads,
            frets: 0..0,
            grouped,
            group: None,
            up,
            top: reach_top,
            bottom: reach_bottom,
        }
    }

    /// Grace notes before a beat on a five-line staff: small notes with a slashed flag,
    /// stems up, right to left from `left`. Returns the new left edge.
    fn standard_graces(&mut self, slot_index: usize, staff: &StaffLayout, left: f32) -> f32 {
        let slot = &self.slots[slot_index];
        let (model, bar) = (slot.model, slot.bar);
        let graces = slot.graces.clone();
        let key = self.cx.score.master_bars[self.index].key_signature;
        let y_of = |position: i32| staff.top + position as f32 * 0.5;
        let head = GlyphId::from(Smufl::NoteheadBlack);
        let head_width = head.width() * GRACE;
        let flag = GlyphId::from(Smufl::Flag8thUp);
        let mut x = left - 0.4;
        for beat in graces.iter().rev() {
            let mut written: Vec<(i32, Spelled)> = beat
                .notes
                .iter()
                .filter_map(|n| self.written(model, bar, n.pitch))
                .collect();
            if written.is_empty() {
                continue;
            }
            written.sort_by_key(|w| w.0);
            let head_x = x - flag.width() * GRACE - head_width + STEM;
            let highest = written[0].0;
            let lowest = written[written.len() - 1].0;
            for &(position, spelled) in &written {
                self.display
                    .glyph(head, head_x, y_of(position), GRACE, color::INK);
                if spelled.alter != key_alter(key, spelled.diatonic.rem_euclid(7)) {
                    let glyph = match spelled.alter {
                        2 => Smufl::AccidentalDoubleSharp,
                        1 => Smufl::AccidentalSharp,
                        -1 => Smufl::AccidentalFlat,
                        -2 => Smufl::AccidentalDoubleFlat,
                        _ => Smufl::AccidentalNatural,
                    };
                    let width = GlyphId::from(glyph).width() * GRACE;
                    self.display.glyph(
                        glyph,
                        head_x - 0.15 - width,
                        y_of(position),
                        GRACE,
                        color::INK,
                    );
                    x = x.min(head_x - 0.15 - width + flag.width() * GRACE + head_width);
                }
            }
            let mut ledger = |position: i32| {
                let y = y_of(position);
                self.display.line(
                    head_x - 0.25,
                    y,
                    head_x + head_width + 0.25,
                    y,
                    LEDGER * 0.8,
                    color::INK,
                );
            };
            let mut position = -2;
            while position >= highest {
                ledger(position);
                position -= 2;
            }
            let mut position = 10;
            while position <= lowest {
                ledger(position);
                position += 2;
            }
            let stem_x = head_x + head_width - STEM * 0.4;
            let start = y_of(lowest) - STEM_ANCHOR * GRACE / MUSIC;
            let tip = y_of(highest) - 2.5;
            self.display
                .line(stem_x, start, stem_x, tip, STEM * 0.8, color::INK);
            self.display
                .glyph(flag, stem_x - STEM * 0.4, tip, GRACE, color::INK);
            // The slash through stem and flag.
            self.display.line(
                stem_x - 0.45,
                tip + 1.45,
                stem_x + 0.75,
                tip + 0.55,
                0.1,
                color::INK,
            );
            x = head_x - 0.45 - 0.3;
        }
        x.min(left)
    }

    /// A beat on a tab staff: fret numbers on the strings, the rhythm below.
    fn tab_shape(
        &mut self,
        staff_index: usize,
        staff: &StaffLayout,
        slot_index: usize,
        grouped: bool,
    ) -> Shape {
        let slot = &self.slots[slot_index];
        let beat = slot.beat;
        let value = beat.duration.value;
        let glyphs_start = self.display.glyphs.len();
        let quads_start = self.display.quads.len();
        let frets_start = self.frets.len();
        let lines = i32::from(staff.lines);
        let digit_height = text_glyph('0').metrics().bbox[3] * TAB_TEXT;
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        let mut stem = None;
        // Tied notes: shown in parentheses at the start of a bar, otherwise left out (Guitar
        // Pro's convention; the tie is in the standard notation above). Without standard
        // notation they are always shown.
        let show_tied = slot.first_in_bar || !self.cx.layout.has_standard(usize::from(staff.model));
        let line_of = |string: u8| lines - 1 - i32::from(string).min(lines - 1);
        // The stylesheet can hide the rhythm (stems, beams, flags, dots, rests) of a tab staff
        // under standard notation.
        let rhythm = self.cx.layout.tab_rhythm(usize::from(staff.model));

        if beat.is_rest() && !rhythm {
            // Nothing: the rest is in the standard notation above.
        } else if beat.is_rest() {
            let glyph = rest_glyph(value);
            let width = GlyphId::from(glyph).width() * TAB_REST;
            let y = staff.middle()
                + match glyph {
                    Smufl::RestWhole => -0.4,
                    Smufl::RestHalf => 0.2,
                    _ => 0.0,
                };
            self.display
                .glyph(glyph, -width / 2.0, y, TAB_REST, color::TAB_RHYTHM);
            left = -width / 2.0;
            right = width / 2.0;
        } else {
            for (n, note) in beat.notes.iter().enumerate() {
                let NotePitch::Fretted { string, fret } = note.pitch else {
                    continue;
                };
                let y = staff.top + line_of(string) as f32 * staff.line_spacing;
                if note.tied && !show_tied {
                    // A bend that goes on over a tie still needs its room.
                    right = right.max(techniques::bend_width(note));
                    self.frets.push(Fret {
                        note: n as u16,
                        half: 0.0,
                        y,
                    });
                    continue;
                }
                let natural = note
                    .effects
                    .harmonic
                    .as_ref()
                    .is_some_and(|h| h.kind == "Natural");
                let number = if note.effects.dead {
                    "x".to_string()
                } else if natural {
                    format!("<{fret}>")
                } else {
                    fret.to_string()
                };
                let (label, role) = if note.effects.ghost || note.tied {
                    (format!("({number})"), color::SECONDARY)
                } else {
                    (number, color::TAB_NUMBER)
                };
                let width = text_width(&label) * TAB_TEXT;
                self.display.rect(
                    -width / 2.0 - 0.1,
                    y - 0.62,
                    width / 2.0 + 0.1,
                    y + 0.62,
                    color::BACKGROUND,
                );
                self.display
                    .text(&label, -width / 2.0, y + digit_height / 2.0, TAB_TEXT, role);
                left = left.min(-width / 2.0 - 0.1);
                right = right.max(width / 2.0 + 0.1 + techniques::bend_width(note));
                self.frets.push(Fret {
                    note: n as u16,
                    half: width / 2.0,
                    y,
                });
                let (from, to) = slide_in_out(note.effects.slide_flags);
                let half = width / 2.0;
                if let Some(rising) = from {
                    let dy = if rising { 0.3 } else { -0.3 };
                    self.display.line(
                        -half - 0.2 - SLIDE_LENGTH,
                        y + dy,
                        -half - 0.2,
                        y - dy,
                        SLIDE_LINE,
                        color::TAB_NUMBER,
                    );
                    left = left.min(-half - 0.2 - SLIDE_LENGTH);
                }
                if let Some(rising) = to {
                    let dy = if rising { -0.3 } else { 0.3 };
                    self.display.line(
                        half + 0.2,
                        y - dy,
                        half + 0.2 + SLIDE_LENGTH,
                        y + dy,
                        SLIDE_LINE,
                        color::TAB_NUMBER,
                    );
                    right = right.max(half + 0.2 + SLIDE_LENGTH);
                }
            }
            if rhythm && slot.voice_index == 0 && has_stem(value) {
                let bottom = staff.bottom();
                let start = bottom
                    + if value == model::NoteValue::Half {
                        TAB_STEM_START_HALF
                    } else {
                        TAB_STEM_START
                    };
                let tip = bottom + TAB_STEM_END;
                let beams = beam_count(value);
                if !grouped {
                    self.display
                        .line(0.0, start, 0.0, tip, STEM, color::TAB_RHYTHM);
                    if beams > 0 {
                        let flag = flag_glyph(beams, false);
                        self.display
                            .glyph(flag, -STEM / 2.0, tip, TAB_FLAG, color::TAB_RHYTHM);
                        right = right.max(GlyphId::from(flag).width() * TAB_FLAG);
                    }
                }
                stem = Some(Stem {
                    up: false,
                    x: 0.0,
                    start,
                    outer: start,
                    tip,
                    beams,
                    tab: true,
                });
            }
            if rhythm && slot.voice_index == 0 {
                for dot in 0..beat.duration.dots {
                    let x = 0.35 + f32::from(dot) * 0.45;
                    let y = staff.bottom() + TAB_STEM_END - 0.5;
                    self.display
                        .glyph(Smufl::AugmentationDot, x, y, MUSIC, color::TAB_RHYTHM);
                    right = right.max(x + 0.4);
                }
            }
        }

        // A brush or arpeggio arrow, from the highest string to the lowest.
        let strings = self.frets[frets_start..]
            .iter()
            .fold(None, |span: Option<(f32, f32)>, f| {
                Some(span.map_or((f.y, f.y), |(a, b)| (a.min(f.y), b.max(f.y))))
            });
        if let Some((from, to)) = strings {
            left = self.stroke_arrow(beat, left, from - 0.6, to + 0.6, color::TAB_NUMBER);
        }
        let slot = &self.slots[slot_index];

        // Grace notes: small fret numbers before the beat.
        let mut x = left - 0.3;
        for grace in slot.graces.iter().rev() {
            let mut width_max = 0.0f32;
            let labels: Vec<(f32, String)> = grace
                .notes
                .iter()
                .filter_map(|note| match note.pitch {
                    NotePitch::Fretted { string, fret } => {
                        let y = staff.top + line_of(string) as f32 * staff.line_spacing;
                        let label = if note.effects.dead {
                            "x".to_string()
                        } else {
                            fret.to_string()
                        };
                        width_max = width_max.max(text_width(&label) * TAB_GRACE);
                        Some((y, label))
                    }
                    _ => None,
                })
                .collect();
            if labels.is_empty() {
                continue;
            }
            let centre = x - width_max / 2.0 - 0.1;
            let digit = text_glyph('0').metrics().bbox[3] * TAB_GRACE;
            for (y, label) in labels {
                let width = text_width(&label) * TAB_GRACE;
                self.display.rect(
                    centre - width / 2.0 - 0.08,
                    y - 0.45,
                    centre + width / 2.0 + 0.08,
                    y + 0.45,
                    color::BACKGROUND,
                );
                self.display.text(
                    &label,
                    centre - width / 2.0,
                    y + digit / 2.0,
                    TAB_GRACE,
                    color::TAB_NUMBER,
                );
            }
            x = centre - width_max / 2.0 - 0.35;
        }
        left = left.min(x + 0.3);

        Shape {
            staff: staff_index,
            slot: slot_index,
            glyphs: glyphs_start..self.display.glyphs.len(),
            quads: quads_start..self.display.quads.len(),
            left,
            right,
            stem,
            heads: 0..0,
            frets: frets_start..self.frets.len(),
            grouped,
            group: None,
            up: false,
            top: staff.top,
            bottom: stem.map_or(staff.bottom(), |s| s.tip),
        }
    }

    /// What the column shows after its left bar line, and how wide that is.
    fn header(&self) -> Header {
        let score = self.cx.score;
        let master = &score.master_bars[self.index];
        let previous = self.index.checked_sub(1).map(|i| &score.master_bars[i]);
        let show_clef = self.index == 0;
        let key = match previous {
            None if master.key_signature.accidentals != 0 => Some(master.key_signature),
            Some(p) if p.key_signature != master.key_signature => Some(master.key_signature),
            _ => None,
        };
        let time = match previous {
            Some(p) if p.time_signature == master.time_signature => None,
            _ => Some(master.time_signature),
        };
        let clef_width = if show_clef { CLEF_WIDTH } else { 0.0 };
        let key_width = key.map_or(0.0, key_signature_width);
        // Room for the master time signature, and for the time signature of a meter region's
        // local bar that starts with this column.
        let local_width = self
            .bars
            .iter()
            .filter(|b| b.local && b.start == self.t0 && b.show_time_signature)
            .map(|b| time_signature_width(b.time_signature, MUSIC) + 1.0)
            .fold(0.0, f32::max);
        let time_width = time
            .map_or(0.0, |t| time_signature_width(t, MUSIC) + 1.0)
            .max(local_width);
        // A start repeat sign comes after clef, key and time signature at the start of the
        // song, and right at the bar line elsewhere.
        let repeat_width = self.repeat_start_width();
        let (clef_x, repeat_x) = if self.index == 0 {
            (0.8, 0.8 + clef_width + key_width + time_width)
        } else {
            (repeat_width + 0.3, 0.0)
        };
        let key_x = clef_x + clef_width;
        let time_x = key_x + key_width;
        let width = if self.index == 0 {
            repeat_x + repeat_width
        } else if key_width + time_width > 0.0 {
            time_x + time_width
        } else {
            repeat_width
        };
        Header {
            clef_x,
            key_x,
            time_x,
            repeat_x: (repeat_width > 0.0).then_some(repeat_x),
            width,
            show_clef,
            key,
            time,
        }
    }

    /// Phase 3, part 1: x of every event.
    fn space(&self, header: &Header) -> Vec<f32> {
        let staves = self.cx.layout.staves.len();
        let events = self.events.len();
        // Per drawn staff and event: how far its shapes reach left and right; NaN = nothing.
        let mut lefts = vec![f32::NAN; staves * events];
        let mut rights = vec![f32::NAN; staves * events];
        for shape in &self.shapes {
            let cell = shape.staff * events + self.slots[shape.slot].event;
            lefts[cell] = max_or(lefts[cell], -shape.left);
            rights[cell] = max_or(rights[cell], shape.right);
        }
        // A chord written above a beat keeps its neighbours at a distance.
        for (drawn, event, half) in self.chord_reaches() {
            let cell = drawn * events + event;
            lefts[cell] = max_or(lefts[cell], half);
            rights[cell] = max_or(rights[cell], half);
        }
        // The syllables under the beats of a staff keep their neighbours at a distance.
        // So do the dynamics under them.
        for (drawn, event, half) in self.dynamic_reaches() {
            let cell = drawn * events + event;
            lefts[cell] = max_or(lefts[cell], half);
            rights[cell] = max_or(rights[cell], half);
        }
        for (drawn, event, half) in self.lyric_reaches() {
            let cell = drawn * events + event;
            lefts[cell] = max_or(lefts[cell], half);
            rights[cell] = max_or(rights[cell], half);
        }
        for bar in &self.bars {
            if !(bar.local && bar.start > self.t0 && bar.start < self.t1) {
                continue;
            }
            let event = self
                .events
                .binary_search(&(bar.start, EVENT_BAR_LINE))
                .expect("local bar lines are events");
            let time_width = if bar.show_time_signature {
                time_signature_width(bar.time_signature, MUSIC) + 0.6
            } else {
                0.0
            };
            for staff in self.drawn_staves(bar.model) {
                let cell = staff * events + event;
                lefts[cell] = max_or(lefts[cell], 0.6);
                rights[cell] = max_or(rights[cell], THIN_BAR + time_width + 0.6);
            }
        }

        let pad_end = PAD_RIGHT
            + if self.cx.score.master_bars[self.index].repeat_end.is_some() {
                form::REPEAT_END_EXTRA
            } else {
                0.0
            };
        let mut x = Vec::with_capacity(events);
        let mut last_right = vec![header.width; staves];
        for (e, &(time, kind)) in self.events.iter().enumerate() {
            let mut position = match e {
                0 => header.width + PAD_LEFT,
                _ => x[e - 1] + ideal_space(time - self.events[e - 1].0),
            };
            for (staff, &right) in last_right.iter().enumerate() {
                let left = lefts[staff * events + e];
                if !left.is_nan() {
                    position = position.max(right + GAP + left);
                }
                if kind == EVENT_END {
                    position = position.max(right + pad_end);
                }
            }
            if kind == EVENT_END {
                position = position.max(header.width + self.marks_width());
                position = position.max(self.tempo_end(&x));
            }
            x.push(position);
            for (staff, right) in last_right.iter_mut().enumerate() {
                let reach = rights[staff * events + e];
                if !reach.is_nan() {
                    *right = position + reach;
                }
            }
        }
        x
    }

    /// The drawn staves of a model staff.
    fn drawn_staves(&self, model: usize) -> impl Iterator<Item = usize> + use<> {
        let staff = &self.cx.layout.model_staves[model];
        staff.standard.into_iter().chain(staff.tab)
    }

    /// Phase 3, part 2: everything to its place, and the rest drawn.
    fn place(mut self, x: &[f32], header: &Header, fixed: f32) -> Column {
        let width = *x.last().expect("a column has an end event");
        for shape in &self.shapes {
            let dx = x[self.slots[shape.slot].event];
            self.display
                .shift(shape.glyphs.clone(), shape.quads.clone(), dx);
        }
        for g in 0..self.groups.len() {
            self.draw_group(g, x);
        }
        self.draw_tremolo_picking(x);
        let runs = self.voice_runs();
        self.draw_links(x, width, &runs);
        self.draw_tuplets(x, &runs);
        self.draw_techniques(x, width);
        self.draw_chords(x);
        self.draw_dynamics(x);
        self.draw_hairpins(x);
        self.draw_lyrics(x, width);
        self.draw_bar_lines(x, width, header);
        if let Some(repeat_x) = header.repeat_x {
            self.draw_repeat_start(repeat_x);
        }
        self.draw_header(header, width);
        self.draw_system_marks(width, header.width);
        self.draw_tempo(x);
        let (bars, beats, notes) = self.targets(x);
        let (glyph_bands, quad_bands) = self.sort_into_bands();
        Column {
            width,
            fixed,
            display: self.display,
            glyph_bands,
            quad_bands,
            bars,
            beats,
            notes,
        }
    }

    /// Sorts the items by the staff band they are in (a stable counting sort: each item's
    /// band is computed once); returns where each band starts.
    fn sort_into_bands(&mut self) -> (Vec<u32>, Vec<u32>) {
        let layout = self.cx.layout;
        let bands = layout.staves.len();
        let glyph_keys: Vec<usize> = self
            .display
            .glyphs
            .iter()
            .map(|item| layout.band_of(item.y))
            .collect();
        let quad_keys: Vec<usize> = self
            .display
            .quads
            .iter()
            .map(|item| layout.band_of(item.y1.min(item.y2)))
            .collect();
        let glyph_starts = band_starts(&glyph_keys, bands);
        let quad_starts = band_starts(&quad_keys, bands);
        self.display.glyphs = sort_by_band(&self.display.glyphs, &glyph_keys, &glyph_starts);
        self.display.quads = sort_by_band(&self.display.quads, &quad_keys, &quad_starts);
        (glyph_starts, quad_starts)
    }

    /// Stems, beams and the tuplet number of a beam group.
    fn draw_group(&mut self, g: usize, x: &[f32]) {
        let members: Vec<(f32, Stem, &Beat)> = self.groups[g]
            .shapes
            .iter()
            .filter_map(|&s| {
                let shape = &self.shapes[s];
                let slot = &self.slots[shape.slot];
                shape
                    .stem
                    .map(|stem| (x[slot.event] + stem.x, stem, slot.beat))
            })
            .collect();
        if members.len() < 2 {
            return;
        }
        let first = members[0];
        let last = members[members.len() - 1];
        let up = first.1.up;
        let tab = first.1.tab;
        let max_beams = members.iter().map(|m| m.1.beams).max().unwrap_or(1);
        let role = if tab { color::TAB_RHYTHM } else { color::INK };

        // The beam line: y = y0 + slope × (x − first x).
        let (y0, slope) = if tab {
            (first.1.tip, 0.0)
        } else {
            let extra = f32::from(max_beams.saturating_sub(1)) * BEAM_STEP;
            let length = STEM_LENGTH + extra;
            let direction = if up { -1.0 } else { 1.0 };
            let ideal_first = first.1.outer + direction * length;
            let ideal_last = last.1.outer + direction * length;
            let span = (last.0 - first.0).max(0.01);
            let slope = ((ideal_last - ideal_first) / span)
                .clamp(-0.25, 0.25)
                .clamp(-1.0 / span, 1.0 / span);
            let clearance = 2.5 + extra;
            let mut y0 = ideal_first;
            for (stem_x, stem, _) in &members {
                let limit = stem.outer + direction * clearance - slope * (stem_x - first.0);
                y0 = if up { y0.min(limit) } else { y0.max(limit) };
            }
            (y0, slope)
        };
        let beam_y = |stem_x: f32| y0 + slope * (stem_x - first.0);

        for (stem_x, stem, _) in &members {
            self.display
                .line(*stem_x, stem.start, *stem_x, beam_y(*stem_x), STEM, role);
        }
        let (thickness, step) = if tab {
            (TAB_BEAM, TAB_BEAM_STEP)
        } else {
            (BEAM, BEAM_STEP)
        };
        // Beams go from the tip towards the notes.
        let towards_notes = if up { 1.0 } else { -1.0 };
        let level_offset = |level: u8| towards_notes * (thickness / 2.0 + f32::from(level) * step);
        for level in 0..max_beams {
            let mut k = 0;
            while k < members.len() {
                if members[k].1.beams <= level {
                    k += 1;
                    continue;
                }
                let run_start = k;
                while k < members.len() && members[k].1.beams > level {
                    k += 1;
                }
                let run_end = k - 1;
                let (x1, x2) = if run_end > run_start || level == 0 {
                    (
                        members[run_start].0 - STEM / 2.0,
                        members[run_end].0 + STEM / 2.0,
                    )
                } else if run_start == members.len() - 1 {
                    (
                        members[run_start].0 - 1.0,
                        members[run_start].0 + STEM / 2.0,
                    )
                } else {
                    (
                        members[run_start].0 - STEM / 2.0,
                        members[run_start].0 + 1.0,
                    )
                };
                let offset = level_offset(level);
                self.display.beam(
                    x1,
                    beam_y(x1) + offset,
                    x2,
                    beam_y(x2) + offset,
                    thickness,
                    role,
                );
            }
        }

        // The beams are part of what the beats reach up or down to.
        let reach = thickness / 2.0 + f32::from(max_beams.saturating_sub(1)) * step + 0.1;
        for k in 0..self.groups[g].shapes.len() {
            let s = self.groups[g].shapes[k];
            let Some(stem) = self.shapes[s].stem else {
                continue;
            };
            let y = beam_y(x[self.slots[self.shapes[s].slot].event] + stem.x);
            let shape = &mut self.shapes[s];
            if let (Some(stem), false) = (&mut shape.stem, tab) {
                // Where the stem really ends, for what is drawn on it afterwards.
                stem.tip = y;
            }
            if up {
                shape.top = shape.top.min(y - reach);
            } else {
                shape.bottom = shape.bottom.max(y + reach);
            }
        }
    }

    fn draw_bar_lines(&mut self, x: &[f32], width: f32, header: &Header) {
        let layout = self.cx.layout;
        let score = self.cx.score;
        let master = &score.master_bars[self.index];
        let last_column = self.index + 1 == score.master_bars.len();
        // A local bar running across the master bar line: no line there on this staff.
        let crosses: Vec<bool> = layout
            .staves
            .iter()
            .map(|staff| {
                let model = usize::from(staff.model);
                self.bars
                    .iter()
                    .any(|b| b.model == model && b.local && b.start < self.t1 && b.end > self.t1)
            })
            .collect();
        for (k, staff) in layout.staves.iter().enumerate() {
            let model = usize::from(staff.model);
            let overfull = self.bars.iter().any(|b| b.model == model && b.overfull);
            let role = if overfull {
                color::ERROR
            } else {
                color::BAR_LINE
            };
            let top = staff.top;
            // A grand staff's bar lines go on to the next staff (issue #142), unless only
            // one of them has a line here.
            let bottom = if crosses.get(k + 1) == Some(&crosses[k]) {
                layout.bar_line_bottom(k)
            } else {
                staff.bottom()
            };
            if self.index == 0 && !(master.repeat_start && header.repeat_x == Some(0.0)) {
                self.display
                    .line(THIN_BAR / 2.0, top, THIN_BAR / 2.0, bottom, THIN_BAR, role);
            }
            if !crosses[k] {
                if master.repeat_end.is_some() {
                    self.draw_repeat_end(staff, bottom, width, role);
                } else if self.next_starts_repeat() {
                    // The next column's start repeat sign is the bar line.
                } else if last_column {
                    let thick = width - THICK_BAR / 2.0;
                    let thin = width - THICK_BAR - 0.4 - THIN_BAR / 2.0;
                    self.display.line(thin, top, thin, bottom, THIN_BAR, role);
                    self.display
                        .line(thick, top, thick, bottom, THICK_BAR, role);
                } else if master.double_bar {
                    let second = width - THIN_BAR / 2.0;
                    let first = second - 0.4 - THIN_BAR;
                    self.display.line(first, top, first, bottom, THIN_BAR, role);
                    self.display
                        .line(second, top, second, bottom, THIN_BAR, role);
                } else {
                    let line = width - THIN_BAR / 2.0;
                    self.display.line(line, top, line, bottom, THIN_BAR, role);
                }
            }
        }
        if self.index == 0 {
            self.draw_braces();
        }

        // Bar lines of meter regions inside the column, with their time signatures.
        let local: Vec<(usize, Rational, TimeSignature, bool)> = self
            .bars
            .iter()
            .filter(|b| b.local && b.start > self.t0 && b.start < self.t1)
            .map(|b| (b.model, b.start, b.time_signature, b.show_time_signature))
            .collect();
        for (model, start, time_signature, show) in local {
            let event = self
                .events
                .binary_search(&(start, EVENT_BAR_LINE))
                .expect("local bar lines are events");
            for staff_index in self.drawn_staves(model).collect::<Vec<_>>() {
                let staff = layout.staves[staff_index];
                let line = x[event];
                self.display.line(
                    line,
                    staff.top,
                    line,
                    staff.bottom(),
                    THIN_BAR,
                    color::REGION_BAR_LINE,
                );
                if show {
                    let digits_width = time_signature_width(time_signature, MUSIC);
                    self.draw_time_signature(
                        &staff,
                        time_signature,
                        line + 0.6 + digits_width / 2.0,
                    );
                }
            }
        }
    }

    /// The braces of the grand staves, left of the system's opening bar line (in the margin:
    /// x < 0), at the start of every system.
    fn draw_braces(&mut self) {
        for &(first, last) in self.cx.layout.braces() {
            let staves = &self.cx.layout.staves;
            curves::brace(
                &mut self.display,
                -BRACE_GAP,
                staves[first].top,
                staves[last].bottom(),
                color::INK,
            );
        }
    }

    /// The clef and the key signature of one staff, as `header` places them.
    fn draw_clef_and_key(&mut self, staff: StaffLayout, header: &Header) {
        let layout = self.cx.layout;
        let model = usize::from(staff.model);
        let clef = self
            .bars
            .iter()
            .find(|b| b.model == model)
            .map_or(model::Clef::Treble, |b| b.bar.clef);
        let fretted = layout.model_staves[model].kind == InstrumentKind::Fretted;
        if header.show_clef {
            match staff.kind {
                StaffKind::Tab => {
                    let height = staff.bottom() - staff.top;
                    let size = (MUSIC * height * 0.8 / 6.05).max(2.5);
                    self.display.glyph(
                        Smufl::SixStringTabClef,
                        header.clef_x,
                        staff.middle(),
                        size,
                        color::INK,
                    );
                }
                StaffKind::Percussion => self.display.glyph(
                    Smufl::UnpitchedPercussionClef1,
                    header.clef_x + 0.4,
                    staff.middle(),
                    MUSIC,
                    color::INK,
                ),
                StaffKind::Standard => {
                    let info = clef_info(clef, fretted);
                    self.display.glyph(
                        info.glyph,
                        header.clef_x,
                        staff.top + info.position as f32 * 0.5,
                        MUSIC,
                        color::INK,
                    );
                }
            }
        }
        if let Some(key) = header.key
            && staff.kind == StaffKind::Standard
        {
            let offset = clef_info(clef, fretted).key_offset;
            let (glyph, positions) = key_signature_positions(key);
            for (k, position) in positions.iter().enumerate() {
                self.display.glyph(
                    glyph,
                    header.key_x + k as f32 * 1.1,
                    staff.top + (position + offset) as f32 * 0.5,
                    MUSIC,
                    color::INK,
                );
            }
        }
    }

    fn draw_header(&mut self, header: &Header, width: f32) {
        let layout = self.cx.layout;
        let score = self.cx.score;
        for staff in layout.staves.iter().copied() {
            let model = usize::from(staff.model);
            self.draw_clef_and_key(staff, header);
            // A staff in a meter region shows its own time signatures.
            let local_here = self
                .bars
                .iter()
                .find(|b| b.model == model && b.local && b.start == self.t0);
            match local_here {
                Some(bar) if bar.show_time_signature => {
                    let ts = bar.time_signature;
                    let center = header.time_x + time_signature_width(ts, MUSIC) / 2.0;
                    self.draw_time_signature(&staff, ts, center);
                }
                Some(_) => {}
                None => {
                    let in_region = self.bars.iter().any(|b| b.model == model && b.local);
                    if let Some(ts) = header.time
                        && !in_region
                    {
                        let center = header.time_x + time_signature_width(ts, MUSIC) / 2.0;
                        self.draw_time_signature(&staff, ts, center);
                    }
                }
            }
        }

        // Bar number and section name above the first staff.
        let lanes = layout.system_lanes();
        if !layout.staves.is_empty() {
            if layout.bar_numbers() {
                let number = (self.index + 1).to_string();
                self.display.text(
                    &number,
                    0.3,
                    lanes.bar_number,
                    BAR_NUMBER_SIZE,
                    color::BAR_NUMBER,
                );
            }
            if let Some(section) = score.sections.iter().find(|s| s.first_bar == self.index) {
                let label = match (section.letter.is_empty(), section.name.is_empty()) {
                    (false, false) => format!("{} {}", section.letter, section.name),
                    (false, true) => section.letter.clone(),
                    _ => section.name.clone(),
                };
                let y = lanes.section.unwrap_or(lanes.bar_number - 2.0);
                // A name that would run into the next section's is cut short.
                let next_has_section = score.sections.iter().any(|s| s.first_bar == self.index + 1);
                let label = if next_has_section {
                    fit_text(&label, SECTION_SIZE, width - 0.9)
                } else {
                    label
                };
                self.display
                    .text(&label, 0.3, y, SECTION_SIZE, color::SECTION);
            }
        }
    }

    /// Draws a time signature centred on `center`.
    fn draw_time_signature(&mut self, staff: &StaffLayout, ts: TimeSignature, center: f32) {
        let size = match staff.kind {
            StaffKind::Tab => (MUSIC * (staff.bottom() - staff.top) / 6.0).clamp(2.5, 6.0),
            _ => MUSIC,
        };
        let half = size / 4.0;
        for (number, y) in [
            (u32::from(ts.numerator), staff.middle() - half),
            (u32::from(ts.denominator), staff.middle() + half),
        ] {
            let digits = digits_of(number);
            let total: f32 = digits.iter().map(|d| d.width() * size).sum();
            let mut pen = center - total / 2.0;
            for digit in digits {
                self.display.glyph(digit, pen, y, size, color::INK);
                pen += digit.width() * size;
            }
        }
    }

    /// Hit-testing and cursor data: bars, beats and notes of the column.
    fn targets(&self, x: &[f32]) -> (Vec<BarTarget>, Vec<BeatTarget>, Vec<NoteTarget>) {
        let layout = self.cx.layout;
        let bars = self
            .bars
            .iter()
            .map(|bar| BarTarget {
                staff: bar.model as u16,
                bar: bar.id,
                local: bar.local,
                full: bar_full(bar),
            })
            .collect();
        let mut beats = Vec::with_capacity(self.slots.len());
        let mut notes = Vec::new();
        // Shapes of each slot (one or two drawn staves).
        let mut shapes_of: Vec<Vec<usize>> = vec![Vec::new(); self.slots.len()];
        for (s, shape) in self.shapes.iter().enumerate() {
            shapes_of[shape.slot].push(s);
        }
        for (slot_index, slot) in self.slots.iter().enumerate() {
            let center = x[slot.event];
            let mut x0 = center;
            let mut x1 = center;
            let mut standard_heads = 0..0;
            let mut standard_top = 0.0;
            let mut tab_staff = None;
            for &s in &shapes_of[slot_index] {
                let shape = &self.shapes[s];
                x0 = x0.min(center + shape.left);
                x1 = x1.max(center + shape.right);
                let staff = layout.staves[shape.staff];
                match staff.kind {
                    StaffKind::Tab => tab_staff = Some(staff),
                    _ => {
                        standard_heads = shape.heads.clone();
                        standard_top = staff.top;
                    }
                }
            }
            let first_note = notes.len() as u32;
            for (n, note) in slot.beat.notes.iter().enumerate() {
                let y_standard = self.heads[standard_heads.clone()]
                    .iter()
                    .find(|h| usize::from(h.note) == n)
                    .map_or(f32::NAN, |h| standard_top + h.position as f32 * 0.5);
                let (string, fret, y_tab) = match (note.pitch, tab_staff) {
                    (NotePitch::Fretted { string, fret }, Some(staff)) => {
                        let lines = i32::from(staff.lines);
                        let line = lines - 1 - i32::from(string).min(lines - 1);
                        (string, fret, staff.top + line as f32 * staff.line_spacing)
                    }
                    (NotePitch::Fretted { string, fret }, None) => (string, fret, f32::NAN),
                    _ => (255, 255, f32::NAN),
                };
                notes.push(NoteTarget {
                    note: note.id,
                    string,
                    fret,
                    y_standard,
                    y_tab,
                });
            }
            beats.push(BeatTarget {
                beat: slot.beat.id,
                staff: slot.model as u16,
                voice: slot.voice,
                rest: slot.beat.is_rest(),
                bar: slot.bar as u16,
                x: center,
                x0,
                x1,
                first_note,
                note_count: slot.beat.notes.len() as u16,
            });
        }
        (bars, beats, notes)
    }
}

/// Where each band starts once items are sorted by band (`keys`: each item's band).
fn band_starts(keys: &[usize], bands: usize) -> Vec<u32> {
    let mut starts = vec![0u32; bands + 1];
    for &band in keys {
        starts[band + 1] += 1;
    }
    for k in 0..bands {
        starts[k + 1] += starts[k];
    }
    starts
}

/// The items in band order, keeping their order within a band.
fn sort_by_band<T: Copy>(items: &[T], keys: &[usize], starts: &[u32]) -> Vec<T> {
    let mut next: Vec<usize> = starts.iter().map(|&s| s as usize).collect();
    let mut sorted = items.to_vec();
    for (item, &band) in items.iter().zip(keys) {
        sorted[next[band]] = *item;
        next[band] += 1;
    }
    sorted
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

fn time_signature_width(ts: TimeSignature, size: f32) -> f32 {
    let width = |n: u32| -> f32 { digits_of(n).iter().map(|d| d.width() * size).sum() };
    width(u32::from(ts.numerator)).max(width(u32::from(ts.denominator)))
}

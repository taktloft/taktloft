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

use model::{Bar, Beat, Id, InstrumentKind, KeySignature, NotePitch, Score, TimelineBar};
use timing::{Rational, TimeSignature};

use crate::display::{BarTarget, BeatTarget, DisplayList, NoteTarget, color};
use crate::glyphs::{GlyphId, Smufl, text_glyph, text_width, time_signature_digit, tuplet_digit};
use crate::notation::{
    beam_count, beam_window, clef_info, drum_notehead, flag_glyph, has_stem, key_alter,
    key_signature_positions, notehead_glyph, rest_glyph, spell,
};
use crate::{Column, Layout, StaffKind, StaffLayout, timeline};

// Sizes in staff spaces. Engraving defaults from Bravura's metadata (knowledge note
// `music-fonts.md`).
const MUSIC: f32 = 4.0;
const STEM: f32 = 0.12;
const STEM_LENGTH: f32 = 3.5;
const LEDGER: f32 = 0.16;
const LEDGER_EXTENSION: f32 = 0.4;
const BEAM: f32 = 0.5;
const BEAM_STEP: f32 = 0.75;
const THIN_BAR: f32 = 0.16;
const THICK_BAR: f32 = 0.5;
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
const TAB_REST: f32 = 3.6;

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
}

impl<'a> Context<'a> {
    pub(crate) fn new(score: &'a Score, layout: &'a Layout) -> Context<'a> {
        let timelines = layout
            .model_staves
            .iter()
            .map(|staff| timeline(score, staff))
            .collect();
        Context {
            score,
            layout,
            timelines,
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
}

/// What happens at an event.
const EVENT_BAR_LINE: u8 = 0;
const EVENT_BEATS: u8 = 1;
const EVENT_END: u8 = 2;

/// A notehead on a five-line staff.
#[derive(Clone, Copy)]
struct Head {
    position: i32,
    glyph: Smufl,
    accidental: Option<Smufl>,
    /// Index of the note in its beat.
    note: u16,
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
    /// Is the stem drawn by the beam group (phase 3)?
    grouped: bool,
}

/// Beats that share a beam, as indices into the shapes.
struct Group {
    shapes: Vec<usize>,
}

/// Lays out column `index`.
pub(crate) fn lay_out(cx: &Context, index: usize) -> Column {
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
    let x = builder.space(&header);
    builder.place(&x, &header)
}

struct Builder<'a, 'c> {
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
    shapes: Vec<Shape>,
    groups: Vec<Group>,
    display: DisplayList,
}

/// What is drawn after the bar line on each staff: clef, key signature, time signature.
struct Header {
    clef_x: f32,
    key_x: f32,
    time_x: f32,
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
        for (bar_index, bar) in self.bars.iter().enumerate() {
            let window = beam_window(bar.time_signature);
            let mut voice_index = 0;
            for voice in &bar.bar.voices {
                if voice.beats.is_empty() {
                    continue;
                }
                let mut t = bar.start;
                for beat in &voice.beats {
                    if beat.grace.is_some() {
                        continue;
                    }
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
                        });
                        if excess {
                            self.t_end = self.t_end.max(t + fill);
                        }
                    }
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
        let staff = &track.staves[model.staff];
        let bar = &self.bars[slot.bar];
        let key = score.master_bars[self.index].key_signature;
        let fretted = model.kind == InstrumentKind::Fretted;
        let clef = clef_info(bar.bar.clef, fretted);
        let value = slot.beat.duration.value;
        let start = self.heads.len();
        for (n, note) in slot.beat.notes.iter().enumerate() {
            let midi = match note.pitch {
                NotePitch::Fretted { string, fret } => {
                    let open = staff.tuning.get(usize::from(string)).copied().unwrap_or(40);
                    // Guitars and basses are written an octave higher than they sound.
                    i32::from(open) + i32::from(staff.capo_fret) + i32::from(fret) + 12
                }
                NotePitch::Pitched { midi } => i32::from(midi),
                NotePitch::Drum { piece } => {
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
                    });
                    continue;
                }
            };
            if kind == StaffKind::Percussion {
                continue;
            }
            let spelled = spell(midi.clamp(0, 127) as u8, key);
            let position = clef.top_line - spelled.diatonic;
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
            self.heads.push(Head {
                position,
                glyph: notehead_glyph(value, note.effects.dead),
                accidental,
                note: n as u16,
            });
        }
        self.heads[start..].sort_by_key(|head| head.position);
        start..self.heads.len()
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
            let head_left = offsets.iter().copied().fold(f32::MAX, f32::min);
            let head_right = offsets.iter().copied().fold(f32::MIN, f32::max) + width;

            // Ledger lines above and below the staff.
            let highest = all[0].position;
            let lowest = all[all.len() - 1].position;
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
            grouped,
        }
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
        let lines = i32::from(staff.lines);
        let digit_height = text_glyph('0').metrics().bbox[3] * TAB_TEXT;
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        let mut stem = None;

        if beat.is_rest() {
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
            for note in &beat.notes {
                let NotePitch::Fretted { string, fret } = note.pitch else {
                    continue;
                };
                let line = lines - 1 - i32::from(string).min(lines - 1);
                let y = staff.top + line as f32 * staff.line_spacing;
                let number = if note.effects.dead {
                    "x".to_string()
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
                right = right.max(width / 2.0 + 0.1);
            }
            if slot.voice_index == 0 && has_stem(value) {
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
            if slot.voice_index == 0 {
                for dot in 0..beat.duration.dots {
                    let x = 0.35 + f32::from(dot) * 0.45;
                    let y = staff.bottom() + TAB_STEM_END - 0.5;
                    self.display
                        .glyph(Smufl::AugmentationDot, x, y, MUSIC, color::TAB_RHYTHM);
                    right = right.max(x + 0.4);
                }
            }
        }
        Shape {
            staff: staff_index,
            slot: slot_index,
            glyphs: glyphs_start..self.display.glyphs.len(),
            quads: quads_start..self.display.quads.len(),
            left,
            right,
            stem,
            heads: 0..0,
            grouped,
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
        let clef_width = if show_clef { 3.6 } else { 0.0 };
        let key_width = key.map_or(0.0, |k| {
            f32::from(k.accidentals.unsigned_abs().max(1)) * 1.1 + 0.6
        });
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
        let clef_x = 0.8;
        let key_x = clef_x + clef_width;
        let time_x = key_x + key_width;
        Header {
            clef_x,
            key_x,
            time_x,
            width: time_x + time_width,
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
                    position = position.max(right + PAD_RIGHT);
                }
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
    fn place(mut self, x: &[f32], header: &Header) -> Column {
        let width = *x.last().expect("a column has an end event");
        for shape in &self.shapes {
            let dx = x[self.slots[shape.slot].event];
            self.display
                .shift(shape.glyphs.clone(), shape.quads.clone(), dx);
        }
        for g in 0..self.groups.len() {
            self.draw_group(g, x);
        }
        self.draw_bar_lines(x, width);
        self.draw_header(header);
        let (bars, beats, notes) = self.targets(x);
        let (glyph_bands, quad_bands) = self.sort_into_bands();
        Column {
            width,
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

        // A tuplet number when the whole group is one tuplet.
        if let Some(tuplet) = first.2.duration.tuplet
            && members.iter().all(|m| m.2.duration.tuplet == Some(tuplet))
        {
            let size = 3.0;
            let digits: Vec<GlyphId> = tuplet
                .actual
                .to_string()
                .chars()
                .filter_map(|c| c.to_digit(10))
                .map(tuplet_digit)
                .collect();
            let total: f32 = digits.iter().map(|d| d.width() * size + 0.05).sum();
            let middle = (first.0 + last.0) / 2.0;
            let beam_edge = if up {
                beam_y(middle) - 0.6
            } else {
                beam_y(middle) + 0.6 + 1.5 * size / 4.0
            };
            let y = if tab {
                first.1.tip + 0.5 + 1.5 * size / 4.0
            } else {
                beam_edge
            };
            let mut pen = middle - total / 2.0;
            for digit in digits {
                self.display.glyph(digit, pen, y, size, role);
                pen += digit.width() * size + 0.05;
            }
        }
    }

    fn draw_bar_lines(&mut self, x: &[f32], width: f32) {
        let layout = self.cx.layout;
        let score = self.cx.score;
        let master = &score.master_bars[self.index];
        let last_column = self.index + 1 == score.master_bars.len();
        for staff in &layout.staves {
            let model = usize::from(staff.model);
            // A local bar running across the master bar line: no line there on this staff.
            let crosses = self
                .bars
                .iter()
                .any(|b| b.model == model && b.local && b.start < self.t1 && b.end > self.t1);
            let overfull = self.bars.iter().any(|b| b.model == model && b.overfull);
            let role = if overfull {
                color::ERROR
            } else {
                color::BAR_LINE
            };
            let (top, bottom) = (staff.top, staff.bottom());
            if self.index == 0 {
                self.display
                    .line(THIN_BAR / 2.0, top, THIN_BAR / 2.0, bottom, THIN_BAR, role);
            }
            if !crosses {
                if last_column {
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

    fn draw_header(&mut self, header: &Header) {
        let layout = self.cx.layout;
        let score = self.cx.score;
        for staff in layout.staves.iter().copied() {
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
        if let Some(first) = layout.staves.first() {
            let number = (self.index + 1).to_string();
            self.display.text(
                &number,
                0.3,
                first.top - 1.6,
                BAR_NUMBER_SIZE,
                color::BAR_NUMBER,
            );
            if let Some(section) = score.sections.iter().find(|s| s.first_bar == self.index) {
                let label = match (section.letter.is_empty(), section.name.is_empty()) {
                    (false, false) => format!("{} {}", section.letter, section.name),
                    (false, true) => section.letter.clone(),
                    _ => section.name.clone(),
                };
                self.display
                    .text(&label, 0.3, first.top - 3.6, SECTION_SIZE, color::SECTION);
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

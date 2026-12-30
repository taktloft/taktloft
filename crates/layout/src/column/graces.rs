// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Grace notes (#797): small notes right before the beat they belong to, or before the bar line
//! after the last beat of a voice. They have no time of their own, so they are drawn left of an
//! event's x, at the same place on every staff of their track.

use super::*;

/// Between two grace notes, and between them and their beat.
const SPACE: f32 = 0.35;
/// A grace beat without notes: about as wide as a note.
const EMPTY: f32 = 0.5;
const STEM_UP: f32 = 2.5;
const DOT_STEP: f32 = 0.4;

/// Grace beats after the last beat of a voice in its bar.
pub(super) struct Tail<'a> {
    pub model: usize,
    pub bar: usize,
    pub voice: u8,
    pub graces: Vec<&'a Beat>,
    /// Where they come before: the bar line, or the time the voice has got to.
    pub at: (Rational, u8),
    pub event: usize,
    /// How far left of the event they reach.
    pub left: f32,
}

/// A grace beat on one drawn staff.
pub(super) struct GraceShape<'a> {
    pub staff: usize,
    pub beat: &'a Beat,
    pub model: usize,
    pub bar: usize,
    pub voice: u8,
    pub event: usize,
    /// The middle of its notes, relative to the event's x.
    pub x: f32,
    /// How far it reaches from there.
    pub left: f32,
    pub right: f32,
    pub notes: Vec<GraceNote>,
    pub glyphs: Range<usize>,
    pub quads: Range<usize>,
}

/// A note of a grace beat, as it is drawn.
#[derive(Clone, Copy)]
pub(super) struct GraceNote {
    /// Index of the note in its beat.
    pub note: u16,
    /// Half the width of the number or notehead.
    pub half: f32,
    pub y: f32,
}

/// How far a grace beat reaches from its middle, and its notes.
struct Drawn {
    left: f32,
    right: f32,
    notes: Vec<GraceNote>,
}

impl Drawn {
    fn nothing() -> Drawn {
        Drawn {
            left: 0.0,
            right: 0.0,
            notes: Vec::new(),
        }
    }
}

impl<'a> Builder<'a, '_> {
    /// Phase 2, last part: the grace beats, left of the shapes of their beats.
    pub(super) fn draw_graces(&mut self) {
        let mut shapes_of: Vec<Vec<usize>> = Vec::new();
        if self.slots.iter().any(|slot| !slot.graces.is_empty()) {
            shapes_of.resize(self.slots.len(), Vec::new());
            for (s, shape) in self.shapes.iter().enumerate() {
                shapes_of[shape.slot].push(s);
            }
        }
        for (slot_index, shapes) in shapes_of.iter().enumerate() {
            let slot = &self.slots[slot_index];
            if slot.graces.is_empty() {
                continue;
            }
            let graces = slot.graces.clone();
            let place = (slot.model, slot.bar, slot.voice, slot.event);
            let from = shapes.iter().map(|&s| self.shapes[s].left);
            let left = self.grace_row(place, &graces, from.fold(0.0, f32::min));
            for &s in shapes {
                let shape = &mut self.shapes[s];
                shape.left = shape.left.min(left);
            }
        }
        for t in 0..self.tails.len() {
            let tail = &self.tails[t];
            let graces = tail.graces.clone();
            let place = (tail.model, tail.bar, tail.voice, tail.event);
            let from = -self.room_before(tail);
            self.tails[t].left = self.grace_row(place, &graces, from);
        }
    }

    /// The room between the last grace beat of a tail and its event: for what stands in front of
    /// a bar line, or for the other voices' notes.
    fn room_before(&self, tail: &Tail) -> f32 {
        match tail.at.1 {
            EVENT_END => {
                let staves = self.drawn_staves(tail.model);
                let clef = staves.map(|k| self.next_clef_room(k)).fold(0.0, f32::max);
                let repeat = self.cx.score.master_bars[self.index].repeat_end.is_some();
                PAD_RIGHT / 2.0 + clef + if repeat { form::REPEAT_END_EXTRA } else { 0.0 }
            }
            EVENT_BAR_LINE => PAD_RIGHT / 2.0,
            _ => {
                let here = |shape: &&Shape| {
                    let slot = &self.slots[shape.slot];
                    slot.event == tail.event && slot.model == tail.model
                };
                let lefts = self.shapes.iter().filter(here).map(|s| -s.left);
                lefts.fold(0.0, f32::max)
            }
        }
    }

    /// Draws `graces` right to left from `left`; returns how far left they reach.
    fn grace_row(
        &mut self,
        (model, bar, voice, event): (usize, usize, u8, usize),
        graces: &[&'a Beat],
        left: f32,
    ) -> f32 {
        // Slashes show the rhythm only, which a grace beat has no part in.
        let mut staves: Vec<usize> = self.drawn_staves(model).collect();
        let slashes = |k: usize| self.cx.layout.staves[k].kind == StaffKind::Slash;
        if !staves.iter().all(|&k| slashes(k)) {
            staves.retain(|&k| !slashes(k));
        }
        let mut x = left - SPACE;
        for &beat in graces.iter().rev() {
            let first = self.grace_shapes.len();
            let (mut to_left, mut to_right) = (EMPTY, EMPTY);
            for &staff in &staves {
                self.row(staff, Row::Notes);
                self.display.voice = voice + 1;
                let glyphs = self.display.glyphs.len();
                let quads = self.display.quads.len();
                let layout = self.cx.layout.staves[staff];
                let drawn = match layout.kind {
                    StaffKind::Tab => self.tab_grace(&layout, beat),
                    StaffKind::Slash => Drawn::nothing(),
                    _ => self.standard_grace(&layout, bar, beat),
                };
                to_left = to_left.max(drawn.left);
                to_right = to_right.max(drawn.right);
                self.grace_shapes.push(GraceShape {
                    staff,
                    beat,
                    model,
                    bar,
                    voice,
                    event,
                    x: 0.0,
                    left: drawn.left,
                    right: drawn.right,
                    notes: drawn.notes,
                    glyphs: glyphs..self.display.glyphs.len(),
                    quads: quads..self.display.quads.len(),
                });
            }
            self.display.voice = 0;
            let middle = x - to_right;
            for shape in &mut self.grace_shapes[first..] {
                shape.x = middle;
                self.display
                    .shift(shape.glyphs.clone(), shape.quads.clone(), middle);
            }
            x = middle - to_left - SPACE;
        }
        x + SPACE
    }

    /// Phase 3: the grace beats move to their event's x.
    pub(super) fn place_graces(&mut self, x: &[f32]) {
        for shape in &self.grace_shapes {
            self.display
                .shift(shape.glyphs.clone(), shape.quads.clone(), x[shape.event]);
        }
    }

    /// Small fret numbers.
    fn tab_grace(&mut self, staff: &StaffLayout, beat: &Beat) -> Drawn {
        let model = usize::from(staff.model);
        let lines = i32::from(staff.lines);
        let digit = text_glyph('0').metrics().bbox[3] * TAB_GRACE;
        let (mut half_most, mut bend) = (0.0f32, 0.0f32);
        let mut notes = Vec::with_capacity(beat.notes.len());
        for (n, note) in beat.notes.iter().enumerate() {
            let NotePitch::Fretted { string, fret } = note.pitch else {
                continue;
            };
            let line = lines - 1 - i32::from(string).min(lines - 1);
            let y = staff.top + line as f32 * staff.line_spacing;
            let (label, role) = tab_label(note, fret);
            let role = self.note_role(model, note.pitch, role);
            let half = text_width(&label) * TAB_GRACE / 2.0;
            self.display.rect(
                -half - 0.08,
                y - 0.45,
                half + 0.08,
                y + 0.45,
                color::BACKGROUND,
            );
            self.display
                .text(&label, -half, y + digit / 2.0, TAB_GRACE, role);
            half_most = half_most.max(half + 0.1);
            bend = bend.max(techniques::bend_width(note));
            notes.push(GraceNote {
                note: n as u16,
                half,
                y,
            });
        }
        if beat.is_rest() && self.cx.layout.tab_rests(model) {
            half_most = self.small_rest(beat, staff.middle(), color::TAB_RHYTHM);
        }
        Drawn {
            left: half_most,
            right: half_most + bend,
            notes,
        }
    }

    /// A rest in the size of grace notes; returns half its width.
    fn small_rest(&mut self, beat: &Beat, y: f32, role: u8) -> f32 {
        let glyph = GlyphId::from(rest_glyph(beat.duration.value));
        let half = glyph.width() * GRACE / 2.0;
        self.display.glyph(glyph, -half, y, GRACE, role);
        half
    }

    /// A small note on a five-line staff, its stem up. One that is played before the beat has a
    /// slash through its stem.
    fn standard_grace(&mut self, staff: &StaffLayout, bar: usize, beat: &Beat) -> Drawn {
        let y_of = |position: i32| staff.top + position as f32 * 0.5;
        if beat.is_rest() {
            let half = self.small_rest(beat, staff.top + 2.0, color::INK);
            return Drawn {
                left: half,
                right: half,
                notes: Vec::new(),
            };
        }
        let heads = self.grace_heads(usize::from(staff.model), bar, beat);
        let (Some(highest), Some(lowest)) = (
            heads.iter().map(|h| h.position).min(),
            heads.iter().map(|h| h.position).max(),
        ) else {
            return Drawn::nothing();
        };
        let half = GlyphId::from(heads[0].glyph).width() * GRACE / 2.0;
        // Room for the slash and for ledger lines.
        let (mut left, mut right) = (half + 0.45, half);
        for head in &heads {
            let y = y_of(head.position);
            self.display.glyph(head.glyph, -half, y, GRACE, head.role);
            if let Some(accidental) = head.accidental {
                let x = half + 0.15 + GlyphId::from(accidental).width() * GRACE;
                self.display.glyph(accidental, -x, y, GRACE, color::INK);
                left = left.max(x);
            }
            if beat.notes[usize::from(head.note)].effects.ghost {
                let open = GlyphId::from(Smufl::NoteheadParenthesisLeft);
                let close = GlyphId::from(Smufl::NoteheadParenthesisRight);
                let reach = half + 0.08 + open.width() * GRACE;
                self.display.glyph(open, -reach, y, GRACE, color::INK);
                self.display.glyph(close, half + 0.08, y, GRACE, color::INK);
                left = left.max(reach);
                right = right.max(half + 0.08 + close.width() * GRACE);
            }
            for dot in 0..beat.duration.dots {
                let x = right + 0.15 + f32::from(dot) * DOT_STEP;
                let y = y_of(head.position - i32::from(head.position % 2 == 0));
                self.display
                    .glyph(Smufl::AugmentationDot, x, y, GRACE, color::INK);
            }
        }
        if beat.duration.dots > 0 {
            right += 0.15 + f32::from(beat.duration.dots) * DOT_STEP;
        }
        let above = (1..).map(|k| -2 * k).take_while(|&p| p >= highest);
        let below = (5..).map(|k| 2 * k).take_while(|&p| p <= lowest);
        for position in above.chain(below) {
            let (y, reach) = (y_of(position), half + 0.25);
            self.display
                .line(-reach, y, reach, y, LEDGER * 0.8, color::INK);
        }
        if has_stem(beat.duration.value) {
            right = right.max(self.grace_stem(beat, half, y_of(lowest), y_of(highest)));
        }
        let flags = beat.notes.iter().fold(0, |f, n| f | n.effects.accent_flags);
        let mut y = y_of(lowest) + 0.6;
        for glyph in articulation_glyphs(flags, false) {
            let glyph = GlyphId::from(glyph);
            let bbox = glyph.metrics().bbox;
            let x = -(bbox[0] + bbox[2]) / 2.0 * GRACE;
            self.display
                .glyph(glyph, x, y + bbox[3] * GRACE, GRACE, color::INK);
            y += (bbox[3] - bbox[1]) * GRACE + 0.2;
        }
        let entry = &self.cx.layout.model_staves[usize::from(staff.model)];
        let fingers = fingers::glyphs(beat, &heads);
        if entry.has_pedal && !fingers.is_empty() {
            let above = entry.staff == 0;
            let edge = if above {
                (y_of(highest) - STEM_UP).min(staff.top)
            } else {
                y.max(staff.bottom())
            };
            let small = GRACE / MUSIC;
            fingers::stack(&mut self.display, &fingers, 0.0, edge, above, small);
        }
        let notes = heads
            .iter()
            .map(|head| GraceNote {
                note: head.note,
                half,
                y: y_of(head.position),
            })
            .collect();
        Drawn { left, right, notes }
    }

    /// Stem, flags and slash of a grace note; returns how far right they reach.
    fn grace_stem(&mut self, beat: &Beat, half: f32, lowest: f32, highest: f32) -> f32 {
        let x = half - STEM * 0.4;
        let start = lowest - STEM_ANCHOR * GRACE / MUSIC;
        let tip = highest - STEM_UP;
        self.display.line(x, start, x, tip, STEM * 0.8, color::INK);
        let mut right = half;
        let beams = beam_count(beat.duration.value);
        if beams > 0 {
            let flag = GlyphId::from(flag_glyph(beams, true));
            self.display
                .glyph(flag, x - STEM * 0.4, tip, GRACE, color::INK);
            right = half - STEM + flag.width() * GRACE;
        }
        if beat.grace == Some(model::Grace::BeforeBeat) {
            self.display
                .line(x - 0.45, tip + 1.45, x + 0.75, tip + 0.55, 0.1, color::INK);
        }
        right
    }

    /// The noteheads of a grace beat. An accidental is drawn wherever the key signature doesn't
    /// have it, whatever the notes before say.
    fn grace_heads(&self, model: usize, bar: usize, beat: &Beat) -> Vec<Head> {
        let score = self.cx.score;
        let key = score.master_bars[self.index].key_signature;
        let value = beat.duration.value;
        let track = &score.tracks[self.cx.layout.model_staves[model].track];
        let notes = beat.notes.iter().enumerate();
        notes
            .filter_map(|(n, note)| {
                let (position, glyph, accidental) = if let NotePitch::Drum { piece } = note.pitch {
                    let (position, midi) = drum_place(track, piece);
                    (position, drum_notehead(midi, value), None)
                } else {
                    let octave = beat.marks.octave;
                    let (position, spelled) = self.written(model, bar, note.pitch, octave)?;
                    let differs = spelled.alter != key_alter(key, spelled.diatonic.rem_euclid(7));
                    let accidental = differs.then(|| accidental_glyph(spelled.alter));
                    let glyph = notehead_glyph(value, note.effects.dead);
                    (position, glyph, accidental)
                };
                Some(Head {
                    position,
                    glyph,
                    accidental,
                    note: n as u16,
                    role: self.note_role(model, note.pitch, color::INK),
                    x: 0.0,
                    width: 0.0,
                })
            })
            .collect()
    }

    /// The grace beat `beat` on drawn staff `staff`, if it is in this column.
    pub(super) fn grace_on(&self, staff: usize, beat: &Beat) -> Option<usize> {
        self.grace_shapes
            .iter()
            .position(|g| g.staff == staff && std::ptr::eq(g.beat, beat))
    }
}

/// What stands for a note on a tab staff, and in which colour.
pub(super) fn tab_label(note: &model::Note, fret: u8) -> (String, u8) {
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
    if note.effects.ghost || note.tied {
        (format!("({number})"), color::SECONDARY)
    } else {
        (number, color::TAB_NUMBER)
    }
}

/// Where a drum piece is on the staff (its line) and its MIDI note.
pub(super) fn drum_place(track: &model::Track, piece: u16) -> (i32, u8) {
    let pieces = &track.instrument.drum_pieces;
    let piece = pieces.get(usize::from(piece));
    piece.map_or((4, 38), |p| (i32::from(p.staff_line), p.midi_note))
}

pub(super) fn accidental_glyph(alter: i8) -> Smufl {
    match alter {
        2 => Smufl::AccidentalDoubleSharp,
        1 => Smufl::AccidentalSharp,
        -1 => Smufl::AccidentalFlat,
        -2 => Smufl::AccidentalDoubleFlat,
        _ => Smufl::AccidentalNatural,
    }
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fingers of a keyboard's notes, 1 to 5 (#238): over the notes of the right hand, under
//! those of the left, in the order of the notes of a chord. Where a staff has two voices, they
//! go to the outside of each.

use model::Beat;

use super::{Builder, Head, MUSIC};
use crate::display::{DisplayList, color};
use crate::glyphs::{GlyphId, Smufl};

const SIZE: f32 = MUSIC * 0.85;
/// Between the notes and the fingers, and between two fingers.
const GAP: f32 = 0.3;

const FINGERS: [Smufl; 5] = [
    Smufl::Fingering1,
    Smufl::Fingering2,
    Smufl::Fingering3,
    Smufl::Fingering4,
    Smufl::Fingering5,
];

/// The glyphs of a beat's fingers, from the highest note to the lowest, as its heads are.
pub(super) fn glyphs(beat: &Beat, heads: &[Head]) -> Vec<GlyphId> {
    let notes = heads
        .iter()
        .filter_map(|h| beat.notes.get(usize::from(h.note)));
    notes
        .filter_map(|note| {
            let finger = usize::from(note.effects.finger?);
            FINGERS.get(finger.checked_sub(1)?).copied()
        })
        .map(GlyphId::from)
        .collect()
}

/// Draws fingers centred at `x` outwards from `edge`; returns how far they reach.
pub(super) fn stack(
    display: &mut DisplayList,
    glyphs: &[GlyphId],
    x: f32,
    mut edge: f32,
    above: bool,
    scale: f32,
) -> f32 {
    let size = SIZE * scale;
    let mut put = |glyph: GlyphId| {
        let [left, bottom, right, top] = glyph.metrics().bbox.map(|side| side * size);
        let baseline = if above {
            edge - GAP * scale + bottom
        } else {
            edge + GAP * scale + top
        };
        display.glyph(glyph, x - (left + right) / 2.0, baseline, size, color::INK);
        edge = if above {
            baseline - top
        } else {
            baseline - bottom
        };
    };
    if above {
        glyphs.iter().rev().copied().for_each(&mut put);
    } else {
        glyphs.iter().copied().for_each(&mut put);
    }
    edge
}

impl Builder<'_, '_> {
    /// Whether the fingers of a voice go over its notes.
    pub(super) fn fingers_above(&self, model: usize, bar: usize, voice_index: u8) -> bool {
        if self.bars[bar].multi_voice {
            voice_index == 0
        } else {
            self.cx.layout.model_staves[model].staff == 0
        }
    }

    /// The fingers of every beat on five lines, once its stem and beams are drawn. They are part
    /// of what the beat reaches up or down to from then on.
    pub(super) fn draw_fingers(&mut self, x: &[f32]) {
        for s in 0..self.shapes.len() {
            let shape = &self.shapes[s];
            let slot = &self.slots[shape.slot];
            if !self.cx.layout.model_staves[slot.model].has_pedal {
                continue;
            }
            let glyphs = glyphs(slot.beat, &self.heads[shape.heads.clone()]);
            if glyphs.is_empty() {
                continue;
            }
            let above = self.fingers_above(slot.model, slot.bar, slot.voice_index);
            let staff = &self.cx.layout.staves[shape.staff];
            let (k, at) = (shape.staff, x[slot.event]);
            let edge = if above {
                shape.top.min(staff.top)
            } else {
                shape.bottom.max(staff.bottom())
            };
            self.row(k, crate::rows::Row::Notes);
            self.voice_of(s);
            let reach = stack(&mut self.display, &glyphs, at, edge, above, 1.0);
            self.display.voice = 0;
            let shape = &mut self.shapes[s];
            if above {
                shape.top = reach;
            } else {
                shape.bottom = reach;
            }
        }
    }
}

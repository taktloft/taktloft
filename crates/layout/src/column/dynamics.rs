// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dynamics (ppp … fff) below a staff, as Guitar Pro draws them: a mark under a beat whose
//! dynamic differs from the one before it in its voice (a staff starts at *mf*, which isn't
//! drawn). Rests carry no dynamic. They go below the staff that also has the lyrics (the
//! standard notation, else the tab; drum staves too), at `Lanes::dynamics`, which the layout
//! sets only when the staff has one to show and the stylesheet doesn't hide them. Hairpins
//! share the lane (`hairpins.rs`).

use model::{Bar, Beat, Dynamic, Voice};

use super::marks::spread;
use super::{Builder, MUSIC, Slot};
use crate::VoiceDynamics;
use crate::display::color;
use crate::glyphs::{GlyphId, Smufl};
use crate::rows::Row;

const DYNAMIC_SIZE: f32 = MUSIC;

/// The SMuFL glyph of a dynamic.
fn glyph(dynamic: Dynamic) -> GlyphId {
    GlyphId::from(match dynamic {
        Dynamic::PPP => Smufl::DynamicPPP,
        Dynamic::PP => Smufl::DynamicPP,
        Dynamic::P => Smufl::DynamicPiano,
        Dynamic::MP => Smufl::DynamicMP,
        Dynamic::MF => Smufl::DynamicMF,
        Dynamic::F => Smufl::DynamicForte,
        Dynamic::FF => Smufl::DynamicFF,
        Dynamic::FFF => Smufl::DynamicFFF,
    })
}

pub(super) fn width(dynamic: Dynamic) -> f32 {
    glyph(dynamic).width() * DYNAMIC_SIZE
}

/// The dynamic of the last beat with notes in `beats`.
pub(crate) fn last_dynamic<'b>(
    beats: impl DoubleEndedIterator<Item = &'b Beat>,
) -> Option<Dynamic> {
    beats
        .rev()
        .find(|b| b.grace.is_none() && !b.notes.is_empty())
        .map(|b| b.dynamic)
}

/// The voice in `slot` of a bar.
pub(crate) fn in_voice(bar: &Bar, slot: u8) -> Option<&Voice> {
    bar.voices.iter().find(|v| v.slot == slot)
}

impl Builder<'_, '_> {
    /// The drawn staff whose dynamics lane shows model staff `model`'s dynamics.
    pub(super) fn dynamics_staff(&self, model: usize) -> Option<usize> {
        let staff = &self.cx.layout.model_staves[model];
        let drawn = staff.standard.or(staff.tab)?;
        self.cx.layout.lanes[drawn].dynamics.map(|_| drawn)
    }

    /// The dynamic in force before `slot`'s beat in its voice: that of the last beat with
    /// notes before it, in its bar or the bars before (not across the bars of a meter
    /// region), else *mf*.
    fn dynamic_before(&self, slot: &Slot) -> Dynamic {
        let bar = &self.bars[slot.bar];
        let voice_slot = slot.voice;
        if let Some(voice) = in_voice(bar.bar, voice_slot) {
            let index = voice
                .beats
                .iter()
                .position(|b| std::ptr::eq(b, slot.beat))
                .unwrap_or(0);
            if let Some(found) = last_dynamic(voice.beats[..index].iter()) {
                return found;
            }
        }
        if bar.local {
            return Dynamic::MF;
        }
        let staff = &self.cx.layout.model_staves[slot.model];
        let bars = &self.cx.score.tracks[staff.track].staves[staff.staff].bars;
        bars[..self.index.min(bars.len())]
            .iter()
            .rev()
            .find_map(|b| in_voice(b, voice_slot).and_then(|v| last_dynamic(v.beats.iter())))
            .unwrap_or_default()
    }

    /// The dynamics each voice with notes comes in with and leaves with, for the staves that
    /// show them (not in the bars of a meter region, whose dynamics count only inside them).
    pub(super) fn voice_dynamics(&self) -> Vec<VoiceDynamics> {
        let mut out: Vec<VoiceDynamics> = Vec::new();
        for slot in self.slots.iter().filter(|s| !s.beat.notes.is_empty()) {
            // A voice's beats follow each other, so the last entry is usually the one.
            let known = out
                .iter_mut()
                .rev()
                .find(|d| (d.model, d.voice) == (slot.model, slot.voice));
            if let Some(known) = known {
                known.after = slot.beat.dynamic;
            } else if !self.bars[slot.bar].local && self.dynamics_staff(slot.model).is_some() {
                out.push(VoiceDynamics {
                    model: slot.model,
                    voice: slot.voice,
                    before: self.dynamic_before(slot),
                    after: slot.beat.dynamic,
                });
            }
        }
        out
    }

    /// The dynamics drawn in this column: (drawn staff, event, dynamic), at most one per
    /// staff and event (the first voice's), in time order per staff.
    pub(super) fn dynamic_marks(&self) -> Vec<(usize, usize, Dynamic)> {
        let mut marks = Vec::new();
        for model in 0..self.cx.layout.model_staves.len() {
            let Some(drawn) = self.dynamics_staff(model) else {
                continue;
            };
            let mut found: Vec<(usize, u8, Dynamic)> = self
                .slots
                .iter()
                .filter(|s| s.model == model && !s.beat.notes.is_empty())
                .filter(|s| s.beat.dynamic != self.dynamic_before(s))
                .map(|s| (s.event, s.voice_index, s.beat.dynamic))
                .collect();
            found.sort_by_key(|&(event, voice, _)| (event, voice));
            found.dedup_by_key(|&mut (event, ..)| event);
            marks.extend(found.into_iter().map(|(event, _, d)| (drawn, event, d)));
        }
        marks
    }

    /// How far each event keeps clear to its left and right for the dynamic under it:
    /// (drawn staff, event, half the width).
    pub(super) fn dynamic_reaches(&self) -> Vec<(usize, usize, f32)> {
        self.dynamic_marks()
            .into_iter()
            .map(|(drawn, event, d)| (drawn, event, width(d) / 2.0 + 0.2))
            .collect()
    }

    pub(super) fn draw_dynamics(&mut self, x: &[f32]) {
        let marks = self.dynamic_marks();
        let mut start = 0;
        while start < marks.len() {
            let drawn = marks[start].0;
            let end = start + marks[start..].iter().take_while(|m| m.0 == drawn).count();
            let Some(baseline) = self.cx.layout.lanes[drawn].dynamics else {
                start = end;
                continue;
            };
            self.row(drawn, Row::Dynamics);
            let run = &marks[start..end];
            let centres: Vec<f32> = run.iter().map(|m| x[m.1]).collect();
            let widths: Vec<f32> = run.iter().map(|m| width(m.2)).collect();
            for (&(_, _, dynamic), left) in run.iter().zip(spread(&centres, &widths)) {
                let glyph = glyph(dynamic);
                let bbox = glyph.metrics().bbox;
                self.display.glyph(
                    glyph,
                    left - bbox[0] * DYNAMIC_SIZE,
                    baseline,
                    DYNAMIC_SIZE,
                    color::INK,
                );
            }
            start = end;
        }
    }
}

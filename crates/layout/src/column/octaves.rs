// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Octave signs (#178): *8va* and a dashed bracket over the beats that are written an octave
//! lower than they sound, *8vb* under those that are written higher; *15ma* and *15mb* for two
//! octaves. Only on the five-line staff: a tab staff shows the frets that are played.
//!
//! A bracket that goes on over a bar line runs to the column's edge and on from the next one's;
//! a system that begins inside one repeats the sign.

use model::OctaveSign;

use super::{Builder, MUSIC, Slot};
use crate::StaffKind;
use crate::curves::dashed;
use crate::display::color;
use crate::glyphs::{GlyphId, Smufl};
use crate::rows::Row;

const SIZE: f32 = MUSIC * 0.8;
const LINE: f32 = 0.12;
const HOOK: f32 = 0.8;

fn glyph(sign: OctaveSign) -> GlyphId {
    GlyphId::from(match sign {
        OctaveSign::Up8 => Smufl::OttavaAlta,
        OctaveSign::Down8 => Smufl::OttavaBassaVb,
        OctaveSign::Up15 => Smufl::QuindicesimaAlta,
        OctaveSign::Down15 => Smufl::QuindicesimaBassaMb,
    })
}

/// The sign over a beat, or over its grace notes alone.
fn sign_of(slot: &Slot) -> Option<OctaveSign> {
    let graces = slot.graces.iter().find_map(|beat| beat.marks.octave);
    slot.beat.marks.octave.or(graces)
}

/// Whether a sign goes on from the bar before this beat.
fn goes_on(slot: &Slot, sign: OctaveSign) -> bool {
    slot.first_in_bar && slot.previous.and_then(|beat| beat.marks.octave) == Some(sign)
}

impl Builder<'_, '_> {
    /// The baseline of a sign on drawn staff `k`, if it shows signs.
    fn octave_lane(&self, k: usize, sign: OctaveSign) -> Option<f32> {
        if self.cx.layout.staves[k].kind != StaffKind::Standard {
            return None;
        }
        let lanes = &self.cx.layout.lanes[k];
        if sign.above() {
            lanes.octave_above
        } else {
            lanes.octave_below
        }
    }

    /// Writes the sign at `x`, and returns where it ends.
    fn octave_sign(&mut self, sign: OctaveSign, x: f32, baseline: f32) -> f32 {
        let glyph = glyph(sign);
        let left = x - glyph.metrics().bbox[0] * SIZE;
        self.display.glyph(glyph, left, baseline, SIZE, color::INK);
        x + glyph.width() * SIZE
    }

    fn octave_row(&mut self, k: usize, sign: OctaveSign) {
        let row = if sign.above() {
            Row::OctaveAbove
        } else {
            Row::OctaveBelow
        };
        self.row(k, row);
    }

    /// The runs of beats under one sign on a model staff, as slots; two voices with the same
    /// one share it.
    fn octave_runs(&self, model: usize) -> Vec<(OctaveSign, usize, usize)> {
        let mut runs: Vec<(OctaveSign, usize, usize)> = Vec::new();
        for voice in 0..4 {
            let of_voice =
                |s: &usize| self.slots[*s].model == model && self.slots[*s].voice == voice;
            let mut open: Option<(OctaveSign, usize, usize)> = None;
            for s in (0..self.slots.len()).filter(of_voice) {
                let sign = sign_of(&self.slots[s]);
                match (&mut open, sign) {
                    (Some((now, _, last)), Some(sign)) if *now == sign => *last = s,
                    _ => {
                        runs.extend(open.take());
                        open = sign.map(|sign| (sign, s, s));
                    }
                }
            }
            runs.extend(open);
        }
        let place = |&(sign, a, b): &(OctaveSign, usize, usize)| {
            (sign, self.slots[a].event, self.slots[b].event)
        };
        let mut seen = Vec::new();
        runs.retain(|run| {
            let here = place(run);
            let new = !seen.contains(&here);
            seen.push(here);
            new
        });
        runs
    }

    pub(super) fn draw_octave_signs(&mut self, x: &[f32], width: f32) {
        for model in 0..self.cx.layout.model_staves.len() {
            let Some(k) = self.cx.layout.model_staves[model].standard else {
                continue;
            };
            for (sign, a, b) in self.octave_runs(model) {
                let Some(baseline) = self.octave_lane(k, sign) else {
                    continue;
                };
                let (first, last) = (&self.slots[a], &self.slots[b]);
                let from_edge = goes_on(first, sign);
                let to_edge = last.next.and_then(|beat| beat.marks.octave) == Some(sign);
                // The accidentals and grace notes in front of the first note are under it too.
                let reach = |slot: usize| {
                    let shape = self.shapes.iter().find(|s| s.staff == k && s.slot == slot);
                    shape.map_or((-0.6, 0.6), |s| (s.left, s.right))
                };
                let start = x[first.event] + reach(a).0;
                let end = x[last.event] + reach(b).1 + 0.3;
                self.octave_row(k, sign);
                let from = if from_edge {
                    0.0
                } else {
                    self.octave_sign(sign, start, baseline) + 0.3
                };
                let to = if to_edge { width } else { end };
                // Along the top of the sign, or along the foot of one below the staff.
                let (line, hook) = if sign.above() {
                    let top = glyph(sign).metrics().bbox[3] * SIZE;
                    (baseline - top + LINE / 2.0, HOOK)
                } else {
                    (baseline - LINE / 2.0, -HOOK)
                };
                if to < from + 0.5 {
                    continue;
                }
                dashed(&mut self.display, from, to, line, LINE, color::INK);
                if !to_edge {
                    let at = to - LINE / 2.0;
                    self.display
                        .line(at, line, at, line + hook, LINE, color::INK);
                }
            }
        }
    }

    /// The signs that go on from the system before, at the end of what this one starts with.
    /// Needs the column's slots.
    pub(super) fn draw_continued_octave_signs(&mut self, width: f32) {
        for model in 0..self.cx.layout.model_staves.len() {
            let Some(k) = self.cx.layout.model_staves[model].standard else {
                continue;
            };
            let slots = self.slots.iter().filter(|s| s.model == model);
            let here = slots.filter(|s| s.onset == self.t0);
            let mut signs: Vec<OctaveSign> = Vec::new();
            for sign in here.filter_map(|s| sign_of(s).filter(|&sign| goes_on(s, sign))) {
                if !signs.contains(&sign) {
                    signs.push(sign);
                }
            }
            for sign in signs {
                if let Some(baseline) = self.octave_lane(k, sign) {
                    self.octave_row(k, sign);
                    let left = width - 0.3 - glyph(sign).width() * SIZE;
                    self.octave_sign(sign, left, baseline);
                }
            }
        }
    }
}

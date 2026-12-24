// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hairpins (crescendo, decrescendo) in the dynamics lane, next to the dynamics, as Guitar Pro
//! draws them: consecutive beats of a voice with the same hairpin form one, from the first of
//! them to where the beat after them starts, which carries the target dynamic. A crescendo
//! opens, a decrescendo closes. A hairpin that goes on over a bar line is drawn to the column's
//! edge and continues in the next column; how far it is open there follows the time it has
//! covered, so the parts meet (and a part at the start of a system starts as open as the part
//! before it ended).

use model::{Beat, Hairpin, Switch};
use timing::Rational;

use super::dynamics::in_voice;
use super::{Builder, Slot};
use crate::display::color;
use crate::rows::Row;

/// Height of a hairpin where it is fully open, and its lines.
const OPEN: f32 = 0.9;
const LINE: f32 = 0.11;
/// The middle of a hairpin above the dynamics' baseline (about half a dynamic's height).
const MIDDLE: f32 = 0.45;
/// Room kept to a dynamic under the hairpin's first beat or the beat after it.
const GAP: f32 = 0.3;
/// How many bars before and after a column are searched for the rest of a hairpin.
const REACH_BARS: usize = 64;

/// Beats (not grace beats) of `beats` while they have `hairpin`: their total length.
fn run_length<'b>(beats: impl Iterator<Item = &'b Beat>, hairpin: Hairpin) -> (Rational, bool) {
    let mut total = Rational::ZERO;
    for beat in beats.filter(|b| b.grace.is_none()) {
        if beat.marks.hairpin != Some(hairpin) {
            return (total, true);
        }
        total += beat.bar_fill();
    }
    (total, false)
}

impl Builder<'_, '_> {
    /// The length of the part of a hairpin that lies before (`forward` false) or after the
    /// column, in its voice's beats of the bars around it (not inside a meter region).
    fn hairpin_outside(&self, slot: &Slot, hairpin: Hairpin, forward: bool) -> Rational {
        if self.bars[slot.bar].local {
            return Rational::ZERO;
        }
        let staff = &self.cx.layout.model_staves[slot.model];
        let bars = &self.cx.score.tracks[staff.track].staves[staff.staff].bars;
        let mut total = Rational::ZERO;
        let around: Box<dyn Iterator<Item = _>> = if forward {
            Box::new(bars.iter().skip(self.index + 1).take(REACH_BARS))
        } else {
            Box::new(
                bars[..self.index.min(bars.len())]
                    .iter()
                    .rev()
                    .take(REACH_BARS),
            )
        };
        for bar in around {
            let Some(voice) = in_voice(bar, slot.voice) else {
                break;
            };
            let (length, ended) = if forward {
                run_length(voice.beats.iter(), hairpin)
            } else {
                run_length(voice.beats.iter().rev(), hairpin)
            };
            total += length;
            if ended || length == Rational::ZERO {
                break;
            }
        }
        total
    }

    /// The hairpins of this column, in the dynamics lane of each staff that has one: those
    /// of the first voice of a staff that has any (one voice's hairpins, so two voices with
    /// the same one don't draw it twice).
    pub(super) fn draw_hairpins(&mut self, x: &[f32]) {
        if !self.style().switch(Switch::Hairpins) {
            return;
        }
        let width = *x.last().expect("a column has an end event");
        let marks = self.dynamic_marks();
        for model in 0..self.cx.layout.model_staves.len() {
            let Some(drawn) = self.dynamics_staff(model) else {
                continue;
            };
            let Some(baseline) = self.cx.layout.lanes[drawn].dynamics else {
                continue;
            };
            self.row(drawn, Row::Dynamics);
            let slots: Vec<&Slot> = self.slots.iter().filter(|s| s.model == model).collect();
            let Some(voice) = slots
                .iter()
                .filter(|s| s.beat.marks.hairpin.is_some())
                .min_by_key(|s| s.voice_index)
                .map(|s| s.voice)
            else {
                continue;
            };
            let slots: Vec<&Slot> = slots.into_iter().filter(|s| s.voice == voice).collect();
            // Half the width of the dynamic drawn at an event, if any.
            let dynamic_at = |event: usize| {
                marks
                    .iter()
                    .find(|m| m.0 == drawn && m.1 == event)
                    .map(|m| super::dynamics::width(m.2) / 2.0)
            };
            let mut k = 0;
            while k < slots.len() {
                let Some(hairpin) = slots[k].beat.marks.hairpin else {
                    k += 1;
                    continue;
                };
                let a = k;
                while k + 1 < slots.len()
                    && slots[k + 1].bar == slots[a].bar
                    && slots[k + 1].beat.marks.hairpin == Some(hairpin)
                {
                    k += 1;
                }
                let b = k;
                k += 1;
                let (first, last) = (slots[a], slots[b]);
                let next = slots.get(b + 1).filter(|s| s.bar == last.bar);
                let from_edge = first.first_in_bar
                    && first.previous.and_then(|p| p.marks.hairpin) == Some(hairpin);
                let to_edge =
                    next.is_none() && last.next.and_then(|n| n.marks.hairpin) == Some(hairpin);
                let before = if from_edge {
                    self.hairpin_outside(first, hairpin, false)
                } else {
                    Rational::ZERO
                };
                let after = if to_edge {
                    self.hairpin_outside(last, hairpin, true)
                } else {
                    Rational::ZERO
                };
                let inside = last.onset + last.beat.bar_fill() - first.onset;
                let total = (before + inside + after).to_f64();
                if total <= 0.0 {
                    continue;
                }
                let start = if from_edge {
                    0.0
                } else {
                    x[first.event] + dynamic_at(first.event).map_or(-GAP, |half| half + GAP)
                };
                let end = if to_edge {
                    width
                } else {
                    match next {
                        Some(next) => {
                            x[next.event] - dynamic_at(next.event).map_or(GAP, |half| half + GAP)
                        }
                        None => width - 0.6,
                    }
                };
                if end < start + 0.5 {
                    continue;
                }
                let s0 = (before.to_f64() / total) as f32;
                let s1 = ((before + inside).to_f64() / total) as f32;
                let open = |s: f32| match hairpin {
                    Hairpin::Crescendo => s * OPEN / 2.0,
                    Hairpin::Decrescendo => (1.0 - s) * OPEN / 2.0,
                };
                let y = baseline - MIDDLE;
                let (h0, h1) = (open(s0), open(s1));
                self.display
                    .line(start, y - h0, end, y - h1, LINE, color::INK);
                self.display
                    .line(start, y + h0, end, y + h1, LINE, color::INK);
            }
        }
    }
}

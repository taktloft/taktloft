// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hairpins as played: the beats under a crescendo or decrescendo get louder or softer, step
//! by step, from the dynamic the hairpin starts at to its target, the dynamic of the first
//! beat with notes after it. Consecutive beats of a voice with the same hairpin form one, also
//! over bar lines (grace beats don't count).
//!
//! Each beat's velocity is where the ramp is at its start, in time: the last beat under the
//! hairpin is not quite there yet, the beat after it is. A held note goes on along the ramp
//! while it sounds ([`Ramp::end`], #390), so its loudness meets the next attack's. A hairpin without a target that goes
//! its way (a crescendo to a softer or the same dynamic, a decrescendo to a louder one, or
//! nothing after it) goes one step from where it starts.

use std::collections::HashMap;

use model::{Beat, Dynamic, Hairpin, Id, Score, Staff};
use timing::Rational;

use crate::compile::velocity;

const DYNAMICS: [Dynamic; 8] = [
    Dynamic::PPP,
    Dynamic::PP,
    Dynamic::P,
    Dynamic::MP,
    Dynamic::MF,
    Dynamic::F,
    Dynamic::FF,
    Dynamic::FFF,
];

/// One step louder (`up`) or softer, at most to fff or ppp.
fn step(dynamic: Dynamic, up: bool) -> Dynamic {
    let at = dynamic as usize;
    DYNAMICS[if up {
        (at + 1).min(DYNAMICS.len() - 1)
    } else {
        at.saturating_sub(1)
    }]
}

/// A beat's part of a hairpin: the velocities at its start and where the next beat starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    pub start: f32,
    pub end: f32,
}

/// The ramp of each beat of `staff` under a hairpin, by beat ID. Beats without a hairpin
/// aren't in it.
pub fn ramps(score: &Score, staff: &Staff) -> HashMap<Id, Ramp> {
    let mut out = HashMap::new();
    if !staff
        .bars
        .iter()
        .flat_map(|b| b.beats())
        .any(|b| b.marks.hairpin.is_some())
    {
        return out;
    }
    let timeline = score.staff_timeline(staff);
    let slots = staff
        .bars
        .iter()
        .flat_map(|b| &b.voices)
        .map(|v| v.slot)
        .max()
        .unwrap_or(0);
    for slot in 0..=slots {
        // The voice's beats in order with their onsets; `None` where a bar doesn't have it,
        // which ends a hairpin.
        let mut beats: Vec<Option<(&Beat, Rational)>> = Vec::new();
        for bar in &timeline {
            let Some(voice) = bar.bar.voices.iter().find(|v| v.slot == slot) else {
                beats.push(None);
                continue;
            };
            let mut t = bar.start;
            for beat in voice.beats.iter().filter(|b| b.grace.is_none()) {
                beats.push(Some((beat, t)));
                t += beat.bar_fill();
            }
        }
        let hairpin_of = |k: usize| beats[k].and_then(|(b, _)| b.marks.hairpin);
        let mut k = 0;
        while k < beats.len() {
            let Some(hairpin) = hairpin_of(k) else {
                k += 1;
                continue;
            };
            let first = k;
            while k + 1 < beats.len() && hairpin_of(k + 1) == Some(hairpin) {
                k += 1;
            }
            let last = k;
            k += 1;
            let run: Vec<(&Beat, Rational)> =
                beats[first..=last].iter().flatten().copied().collect();
            let start = run
                .iter()
                .map(|&(b, _)| b)
                .find(|b| !b.notes.is_empty())
                .unwrap_or(run[0].0)
                .dynamic;
            let after = beats[last + 1..]
                .iter()
                .map_while(|b| b.map(|(b, _)| b))
                .find(|b| !b.notes.is_empty())
                .map(|b| b.dynamic);
            let up = hairpin == Hairpin::Crescendo;
            let target = match after {
                Some(d) if (d as u8 > start as u8) == up && d != start => d,
                _ => step(start, up),
            };
            let (from, to) = (velocity(start), velocity(target));
            let t0 = run[0].1;
            let (end_beat, end_onset) = run[run.len() - 1];
            let length = end_onset + end_beat.bar_fill() - t0;
            let at = |time: Rational| {
                let f = if length != Rational::ZERO {
                    ((time - t0).to_f64() / length.to_f64()) as f32
                } else {
                    0.0
                };
                from + (to - from) * f
            };
            for (beat, onset) in run {
                let ramp = Ramp {
                    start: at(onset),
                    end: at(onset + beat.bar_fill()),
                };
                out.insert(beat.id, ramp);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_stop_at_the_ends() {
        assert_eq!(step(Dynamic::MF, true), Dynamic::F);
        assert_eq!(step(Dynamic::MF, false), Dynamic::MP);
        assert_eq!(step(Dynamic::FFF, true), Dynamic::FFF);
        assert_eq!(step(Dynamic::PPP, false), Dynamic::PPP);
    }
}

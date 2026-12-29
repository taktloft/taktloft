// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! One string at a time (#827): the one pitch whose multiples explain the tones that are heard,
//! and the string that is nearest to it. Other strings aren't looked for: what rings along can't
//! take the reading from the string that is played.

use crate::fit::Voice;
use crate::hear::{Listener, Peak, SILENCE, SURE, cents};

/// How far from its pitch a string may be, in cents.
const FAR: f64 = 400.0;
/// Tones quieter than this part of the loudest one don't have a say.
const FAINT: f64 = 0.1;
/// From one pitch that is tried to the next, in cents.
const STEP: f64 = 4.0;
/// The tones must agree this well on a pitch (1: exactly). Every fraction of the right pitch
/// explains them as well, so it is the highest pitch that comes this close to the best.
const AGREE: f64 = 0.5;
const CLOSE: f64 = 0.8;
/// So many of a string's first tones should be there.
const FIRST: usize = 6;

/// How well the multiples of `hz` explain the tones: 1 if each is on one, −1 if each lies
/// between two. Less if tones are missing: half or a third of the right pitch explains them as
/// well, but most of its own multiples aren't there. The energies count, so that the quiet tones
/// of strings that ring along have little say.
fn agreement(peaks: &[Peak], hz: f64) -> f64 {
    let (mut sum, mut all, mut top) = (0.0, 0.0, 0.0_f64);
    let mut there = [false; FIRST];
    for peak in peaks {
        let order = peak.hz / hz;
        let on = (std::f64::consts::TAU * order).cos();
        let energy = peak.level * peak.level;
        sum += energy * on;
        all += energy;
        top = top.max(order);
        if let Some(there) = there.get_mut((order.round() as usize).wrapping_sub(1)) {
            *there |= on > 0.7;
        }
    }
    if all <= 0.0 {
        return 0.0;
    }
    let expected = (top.round() as usize).clamp(1, FIRST);
    let found = there.iter().take(expected).filter(|t| **t).count();
    sum / all * (1.0 + found as f64 / expected as f64) / 2.0
}

/// The pitch of the note whose overtones `peaks` are, between `lowest` and `highest`.
fn fundamental(peaks: &[Peak], lowest: f64, highest: f64) -> Option<f64> {
    let count = (cents(highest, lowest) / STEP).ceil() as usize;
    let at = |i: usize| lowest * (i as f64 * STEP / 1200.0).exp2();
    let scores: Vec<f64> = (0..=count).map(|i| agreement(peaks, at(i))).collect();
    let best = scores.iter().copied().fold(0.0, f64::max);
    if best < AGREE {
        return None;
    }
    let enough = |i: &usize| scores.get(*i).is_some_and(|&s| s >= CLOSE * best);
    let mut top = (0..=count).rev().find(enough)?;
    // From the first that is good enough up to the peak it belongs to.
    while top > 0 && scores[top - 1] > scores[top] {
        top -= 1;
    }
    Some(at(top))
}

impl Listener<'_> {
    /// The one string that is played, if there is one, and the hum.
    pub(crate) fn one(&self) -> Vec<Voice> {
        let mut voices = self.hum();
        let rest = self.heard.rest(&voices);
        let peaks = self.peaks(&rest, (FAINT * self.loudest).max(0.5 * SILENCE));
        let lowest = self.targets.iter().copied().fold(f64::INFINITY, f64::min);
        let highest = self.targets.iter().copied().fold(0.0, f64::max);
        let far = (FAR / 1200.0).exp2();
        let Some(hz) = fundamental(&peaks, lowest / far, highest * far) else {
            return voices;
        };
        let away = |s: &usize| cents(hz, self.targets[*s]).abs();
        let nearest = (0..self.targets.len()).min_by(|a, b| away(a).total_cmp(&away(b)));
        let Some(string) = nearest.filter(|s| away(s) < FAR) else {
            return voices;
        };
        voices.push(Voice::new(Some(string), hz));
        if !self.heard.fit(&mut voices) {
            return Vec::new();
        }
        self.straighten(&mut voices);
        voices.retain(|v| v.string.is_none() || v.spread < SURE);
        voices
    }
}

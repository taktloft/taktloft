// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which strings of a known tuning sound in a spectrum, and at which pitch. Strings are added
//! one after the other, the lowest first; each time all of them are fitted together, and the
//! next is looked for in what they leave ([`crate::fit`]). A string that can't be told for
//! sure is left out.

use crate::fit::{Heard, Voice, partial_hz};
use crate::spectrum::Spectrum;

/// How far from its pitch a string is looked for among others, in cents.
const NEAR: f64 = 80.0;
/// A string alone is recognised further away, up to this, but never beyond the middle to its
/// neighbour.
const FAR: f64 = 400.0;
/// Quieter than this (of full scale) is silence.
pub(crate) const SILENCE: f64 = 2e-4;
/// A string quieter than this part of the loudest one only rings along with it.
const FAINT: f64 = 0.02;
/// The least sure pitch that is shown: one standard deviation, in cents.
pub(crate) const SURE: f64 = 2.0;

/// How badly a string's partials may fit in one row ([`Voice::strain`]).
const STRAIN: f64 = 1.5;

/// On another's partial: at least this much, or it is only that partial.
const SOMETHING: f64 = 0.01;
/// A string must explain at least this much, in loud tones nobody else accounts for.
const LITTLE: f64 = 0.05;

pub(crate) fn cents(hz: f64, from: f64) -> f64 {
    1200.0 * (hz / from).log2()
}

/// A tone that sticks out of the spectrum.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Peak {
    pub(crate) hz: f64,
    pub(crate) level: f64,
}

pub(crate) struct Listener<'a> {
    pub(crate) heard: Heard<'a>,
    /// The strings' pitches in Hz.
    pub(crate) targets: &'a [f64],
    pub(crate) loudest: f64,
}

/// The strings of `targets` (in Hz, any order) that sound, and the hum. `known`: those that
/// sounded a moment ago, if that is worth starting from; it saves most of the work. With `one`
/// it looks for a single string only ([`crate::one`]).
pub(crate) fn hear(spectrum: &Spectrum, targets: &[f64], known: &[Voice], one: bool) -> Vec<Voice> {
    let heard = Heard::new(spectrum);
    let audible = spectrum.bin(20.0)..=spectrum.bin(crate::TOP);
    let loudest = heard.magnitudes[audible]
        .iter()
        .copied()
        .fold(0.0, f64::max);
    if loudest < SILENCE {
        return Vec::new();
    }
    let listener = Listener {
        heard,
        targets,
        loudest,
    };
    if one {
        return listener.one();
    }
    if let Some(voices) = listener.still(known) {
        return voices;
    }
    let hum = listener.hum();
    match listener.alone(&hum) {
        Some(voice) => vec![voice],
        None => listener.together(hum),
    }
}

/// The pitch of each string of `targets` in Hz.
pub(crate) fn pitches(voices: &[Voice], targets: &[f64]) -> Vec<Option<f64>> {
    let mut found = vec![None; targets.len()];
    for voice in voices {
        if let Some(string) = voice.string {
            found[string] = Some(voice.hz);
        }
    }
    // Strings tuned to the same note can't be told apart.
    for (i, &target) in targets.iter().enumerate() {
        if found[i].is_none() {
            let twin = (0..targets.len()).find(|&j| found[j].is_some() && targets[j] == target);
            found[i] = twin.and_then(|j| found[j]);
        }
    }
    found
}

impl Listener<'_> {
    /// The tones in `rest` (what is left of the spectrum), loudest first.
    pub(crate) fn peaks(&self, rest: &[f64], least: f64) -> Vec<Peak> {
        let spectrum = self.heard.spectrum;
        let mut peaks = Vec::new();
        for m in spectrum.bin(18.0).max(1)..spectrum.bin(crate::TOP) {
            let (left, here, right) = (rest[m - 1], rest[m], rest[m + 1]);
            if here < left || here <= right || here < least.max(6.0 * self.heard.floor[m]) {
                continue;
            }
            let hz = m as f64 * spectrum.step;
            // What a slightly wrong fit leaves beside a tone is not another tone.
            if here < 0.15 * self.heard.around(&self.heard.magnitudes, hz, 1.5) {
                continue;
            }
            let (a, b, c) = (left.ln(), here.ln(), right.ln());
            let shift = 0.5 * (a - c) / (a - 2.0 * b + c);
            peaks.push(Peak {
                hz: hz + shift.clamp(-0.5, 0.5) * spectrum.step,
                level: here,
            });
        }
        peaks.sort_by(|a, b| b.level.total_cmp(&a.level));
        peaks
    }

    /// The mains' hum, if it is there: a voice that doesn't fade, at 50 or 60 Hz.
    pub(crate) fn hum(&self) -> Vec<Voice> {
        let peaks = self.peaks(&self.heard.magnitudes, 0.0);
        let near = |hz: f64| peaks.iter().find(|p| (p.hz - hz).abs() < 0.35);
        for mains in [50.0, 60.0] {
            // Strings an octave apart have its even multiples, not these.
            let (Some(first), Some(third)) = (near(mains), near(3.0 * mains)) else {
                continue;
            };
            if (first.hz - third.hz / 3.0).abs() < 0.15 {
                let mut hum = vec![Voice::new(None, first.hz)];
                // A string there is stiff, so its higher partials don't fit.
                if self.heard.refine(&mut hum) && hum.iter().all(|v| v.strain() < STRAIN) {
                    return hum;
                }
            }
        }
        Vec::new()
    }

    /// How strong the first tones a string at `hz` would have are among `peaks`; `None` if too
    /// few are there for it to be this string.
    fn series(&self, peaks: &[Peak], hz: f64) -> Option<f64> {
        let seconds = self.heard.spectrum.seconds;
        let mut there = [false; 7];
        let mut energy = 0.0;
        for (order, there) in there.iter_mut().enumerate().skip(1) {
            // Between a string without stiffness and one with much.
            let from = partial_hz(hz, 0.0, order) - 0.4 / seconds;
            let to = partial_hz(hz, 3e-4, order) + 0.4 / seconds;
            let mut levels = peaks.iter().filter(|p| p.hz > from && p.hz < to);
            if let Some(peak) = levels.next() {
                *there = true;
                energy += peak.level * peak.level;
            }
        }
        // The first partial alone may be too low for a small microphone; the second, third and
        // fifth together belong to no other note.
        let sure = there[1] || (there[2] && there[3] && there[5]);
        sure.then_some(energy.sqrt())
    }

    /// Where string `string` may be in `rest`: its pitch, the strongest first.
    fn candidates(&self, peaks: &[Peak], string: usize) -> Vec<f64> {
        let target = self.targets[string];
        let mut found: Vec<(f64, f64)> = peaks
            .iter()
            .flat_map(|peak| (1..=3).map(|n| peak.hz / partial_hz(1.0, 8e-5, n)))
            .filter(|&hz| cents(hz, target).abs() < NEAR)
            .filter_map(|hz| Some((hz, self.series(peaks, hz)?)))
            .collect();
        found.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut apart: Vec<f64> = Vec::new();
        for (hz, _) in found {
            if apart.iter().all(|&other| cents(hz, other).abs() > 5.0) {
                apart.push(hz);
            }
        }
        apart.truncate(3);
        apart
    }

    /// Whether one of `peaks` could be `string`.
    fn near(&self, peaks: &[Peak], string: usize) -> bool {
        peaks.iter().any(|peak| {
            (1..=3).any(|n| cents(peak.hz / f64::from(n), self.targets[string]).abs() < NEAR)
        })
    }

    fn lowest_first(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.targets.len()).collect();
        order.sort_by(|&a, &b| self.targets[a].total_cmp(&self.targets[b]));
        order
    }

    /// The strings that sound together.
    fn together(&self, hum: Vec<Voice>) -> Vec<Voice> {
        let mut voices = hum;
        // From the lowest up: a string's first partial can only be mistaken for one of a lower
        // string's.
        for string in self.lowest_first() {
            if !self.taken(&voices, string) {
                voices = self.with(voices, string);
            }
        }
        // Once more, now that the others are known: one may have been put on what is another's.
        for string in self.lowest_first() {
            if let Some(at) = voices.iter().position(|v| v.string == Some(string)) {
                let rest = self.heard.rest(&voices);
                let peaks = self.peaks(&rest, 0.5 * FAINT * self.loudest);
                if !self.near(&peaks, string) {
                    continue;
                }
                let before = self.heard.misfit(&rest);
                let mut others = voices.clone();
                others.remove(at);
                let again = self.with(others, string);
                if self.heard.misfit(&self.heard.rest(&again)) < before {
                    voices = again;
                } else if let Some(swapped) = self.swapped(&voices, string, before) {
                    voices = swapped;
                }
            }
        }
        if !self.heard.refine(&mut voices) || !self.plausible(&voices) {
            return Vec::new();
        }
        self.straighten(&mut voices);
        self.prune(&mut voices);
        self.sure(voices)
    }

    /// `known`, if they still sound, and those that joined them.
    fn still(&self, known: &[Voice]) -> Option<Vec<Voice>> {
        let mut voices = known.to_vec();
        if voices.iter().all(|v| v.string.is_none()) || !self.heard.follow(&mut voices) {
            return None;
        }
        if !self.plausible(&voices) {
            return None;
        }
        let mut voices = self.sure(voices);
        if voices.len() < known.len() {
            return None;
        }
        for string in self.lowest_first() {
            if !self.taken(&voices, string) {
                voices = self.with(voices, string);
            }
        }
        if voices.len() > known.len() {
            if !self.heard.refine(&mut voices) || !self.plausible(&voices) {
                return None;
            }
            self.straighten(&mut voices);
            self.prune(&mut voices);
            voices = self.sure(voices);
        }
        Some(voices)
    }

    /// Drops strings that stand on a lower one's partial and explain nothing it doesn't: it was
    /// only that partial.
    fn prune(&self, voices: &mut Vec<Voice>) {
        for string in self.lowest_first().into_iter().rev() {
            let Some(at) = voices.iter().position(|v| v.string == Some(string)) else {
                continue;
            };
            if !voices.iter().any(|low| self.meets(low, string).is_some()) {
                continue;
            }
            let mut without = voices.clone();
            without.remove(at);
            if !self.heard.follow(&mut without) || !self.plausible(&without) {
                continue;
            }
            // Above the lowest string's last fitted partial its higher ones speak for nobody.
            let top = without.iter().filter(|v| v.string.is_some());
            let top = top.map(Voice::top).fold(f64::INFINITY, f64::min);
            let misfit = |voices: &[Voice]| {
                let rest = self.heard.rest(voices);
                self.heard.misfit(&rest[..self.heard.spectrum.bin(top)])
            };
            if misfit(&without) < misfit(voices) + SOMETHING * self.heard.one_tone()
                && self.too_loud(&without, string).is_none()
            {
                *voices = without;
            }
        }
    }

    /// Those of `voices` that can be told for sure.
    fn sure(&self, mut voices: Vec<Voice>) -> Vec<Voice> {
        let rest = self.heard.rest(&voices);
        voices.retain(|v| {
            v.spread < SURE
                && self.explained(&rest, v)
                && self.rooted(&rest, v)
                && v.strain() < STRAIN
        });
        voices
    }

    /// Tries other stiffnesses for strings whose partials don't fit in one row: a wrong start
    /// puts the higher ones on the neighbours of their peaks.
    pub(crate) fn straighten(&self, voices: &mut Vec<Voice>) {
        let cost = |voices: &[Voice]| {
            let strain: f64 = voices
                .iter()
                .map(|v| v.strain() * v.partials.len() as f64)
                .sum();
            self.heard.misfit(&self.heard.rest(voices)) + strain
        };
        for i in 0..voices.len() {
            if voices[i].string.is_none() || voices[i].strain() < 0.3 * STRAIN {
                continue;
            }
            let mut least = cost(voices);
            for stiffness in [2e-5, 1e-4, 2e-4, 4e-4] {
                let mut again = voices.clone();
                again[i].stiffness = stiffness;
                if self.heard.refine(&mut again) && self.plausible(&again) && cost(&again) < least {
                    least = cost(&again);
                    *voices = again;
                }
            }
        }
    }

    /// `string` and another whose octave (or other partial) it is, each taken for the other: the
    /// other way round, if that leaves less than `most`.
    fn swapped(&self, voices: &[Voice], string: usize, most: f64) -> Option<Vec<Voice>> {
        let high = voices.iter().position(|v| v.string == Some(string))?;
        (0..voices.len()).find_map(|low| {
            let (order, hz) = self.meets(&voices[low], string)?;
            let mut more = voices.to_vec();
            let lower = voices[high].hz / partial_hz(1.0, voices[low].stiffness, order);
            more[low] = Voice::new(voices[low].string, lower);
            more[high] = Voice::new(Some(string), hz);
            (self.heard.fit(&mut more)
                && self.plausible(&more)
                && self.heard.misfit(&self.heard.rest(&more)) < most)
                .then_some(more)
        })
    }

    /// `voices` and `string`, if it sounds.
    fn with(&self, voices: Vec<Voice>, string: usize) -> Vec<Voice> {
        let rest = self.heard.rest(&voices);
        let peaks = self.peaks(&rest, 0.5 * FAINT * self.loudest);
        let misfit = self.heard.misfit(&rest);
        let little = LITTLE * self.heard.one_tone();
        let mut starts = self.candidates(&peaks, string);
        starts.extend(self.behind(&voices, string));
        self.best(&voices, string, &starts, misfit - little)
            .or_else(|| {
                let hz = self.too_loud(&voices, string)?;
                self.best(&voices, string, &[hz], misfit + little)
            })
            .unwrap_or(voices)
    }

    /// `voices` and `string`, fitted from the best of `starts` (in Hz), if they leave less
    /// than `most` of the spectrum.
    fn best(
        &self,
        voices: &[Voice],
        string: usize,
        starts: &[f64],
        most: f64,
    ) -> Option<Vec<Voice>> {
        let mut best = None;
        let mut least = most;
        for &hz in starts {
            let mut more = voices.to_vec();
            more.push(Voice::new(Some(string), hz));
            if self.heard.fit(&mut more) && self.plausible(&more) {
                let rest = self.heard.rest(&more);
                let misfit = self.heard.misfit(&rest);
                if misfit < least && more.iter().all(|v| self.rooted(&rest, v)) {
                    least = misfit;
                    best = Some(more);
                }
            }
        }
        best
    }

    /// Where `string` may be so close to a lower one's partial that they show as one: beside
    /// it on either side.
    fn behind(&self, voices: &[Voice], string: usize) -> Vec<f64> {
        let beside = 0.4 / self.heard.spectrum.seconds;
        voices
            .iter()
            .filter_map(|low| self.meets(low, string))
            .flat_map(|(_, hz)| [hz - beside, hz + beside])
            .collect()
    }

    /// Which partial of `low` is near `string`, and where it is.
    fn meets(&self, low: &Voice, string: usize) -> Option<(usize, f64)> {
        low.string?;
        let target = self.targets[string];
        let order = (target / low.hz).round() as usize;
        let hz = partial_hz(low.hz, low.stiffness, order.max(1));
        (order > 1 && cents(hz, target).abs() < NEAR).then_some((order, hz))
    }

    /// Whether `string` or one tuned to the same note is found already.
    fn taken(&self, voices: &[Voice], string: usize) -> bool {
        let same = |s: usize| self.targets[s] == self.targets[string];
        voices.iter().filter_map(|v| v.string).any(same)
    }

    /// Whether every string is still where it was looked for and loud enough.
    fn plausible(&self, voices: &[Voice]) -> bool {
        voices.iter().all(|voice| {
            voice.string.is_none_or(|s| {
                cents(voice.hz, self.targets[s]).abs() < NEAR + 5.0
                    && voice.level() > FAINT * self.loudest
            })
        })
    }

    /// Whether the voice's first partial is where it says. Only a lower string could disturb it
    /// there, and those are known: something left there means that this is another's octave.
    fn rooted(&self, rest: &[f64], voice: &Voice) -> bool {
        voice.partial(1).is_none_or(|first| {
            let whole = self.heard.around(&self.heard.magnitudes, first.hz, 1.0);
            self.heard.around(rest, first.hz, 1.0) < 0.25 * whole
        })
    }

    /// Whether the string accounts for what is heard at its first partials.
    fn explained(&self, rest: &[f64], voice: &Voice) -> bool {
        let (mut left, mut all) = (0.0, 0.0);
        for partial in voice.partials.iter().filter(|p| p.order <= 4) {
            left += self.heard.around(rest, partial.hz, 1.0).powi(2);
            all += partial.level.norm_sqr();
        }
        left < 0.02 * all
    }

    /// The pitch of `string` if it hides behind a lower one, whose partial it meets exactly (an
    /// octave or a fifth above it, in tune): there the lower one is louder than its partials
    /// around say.
    fn too_loud(&self, voices: &[Voice], string: usize) -> Option<f64> {
        voices.iter().find_map(|low| {
            let (ratio, hz) = self.meets(low, string)?;
            self.louder(voices, low, ratio).then_some(hz)
        })
    }

    /// Whether every `ratio`th partial of `low` is louder than those between.
    fn louder(&self, voices: &[Voice], low: &Voice, ratio: usize) -> bool {
        // The partials beside it that are `low`'s alone say how loud it should be there.
        let alone = |order: usize| {
            let partial = low.partial(order)?;
            let near = 2.0 / self.heard.spectrum.seconds;
            let shared = voices
                .iter()
                .filter(|v| v.string != low.string)
                .flat_map(|v| &v.partials)
                .any(|p| (p.hz - partial.hz).abs() < near);
            (!shared && !order.is_multiple_of(ratio)).then(|| partial.level.norm())
        };
        let mut excess = 0.0;
        let mut seen = 0.0;
        for multiple in 1..=2 {
            let order = ratio * multiple;
            let Some(level) = low.partial(order).map(|p| p.level.norm()) else {
                break;
            };
            let below = (1..order).rev().find_map(alone);
            let above = (order + 1..order + 4).find_map(alone);
            let Some(usual) = below.into_iter().chain(above).reduce(f64::max) else {
                break;
            };
            excess += (level / usual).log2();
            seen += 1.0;
        }
        seen > 0.0 && excess / seen > 1.5
    }

    /// The one string that sounds, if there is only one tone series; it may be far off.
    fn alone(&self, hum: &[Voice]) -> Option<Voice> {
        let rest = self.heard.rest(hum);
        let peaks = self.peaks(&rest, 0.05 * self.loudest);
        let strongest = peaks.first()?;
        let order = self.lowest_first();
        for divisor in 1..=6 {
            let hz = strongest.hz / partial_hz(1.0, 8e-5, divisor);
            let Some(string) = self.nearest(&order, hz) else {
                continue;
            };
            if self.series(&peaks, hz).is_none() {
                continue;
            }
            let mut voices = hum.to_vec();
            voices.push(Voice::new(Some(string), hz));
            if !self.heard.fit(&mut voices) {
                continue;
            }
            let voice = voices.pop()?;
            // Near its pitch other strings may hide in it: `together` knows more about that.
            if cents(voice.hz, self.targets[string]).abs() < NEAR * 0.75 {
                return None;
            }
            let known = |p: &Peak| {
                (1..=16).any(|n| {
                    let at = partial_hz(voice.hz, voice.stiffness, n);
                    (at - p.hz).abs() < 1.0 / self.heard.spectrum.seconds
                })
            };
            if voice.spread < SURE && peaks.iter().all(known) {
                return Some(voice);
            }
        }
        None
    }

    /// The string whose pitch is nearest to `hz`, unless it could be its neighbour too.
    fn nearest(&self, order: &[usize], hz: f64) -> Option<usize> {
        let away = |s: usize| cents(hz, self.targets[s]).abs();
        let &string = order
            .iter()
            .min_by(|&&a, &&b| away(a).total_cmp(&away(b)))?;
        let gap = order
            .iter()
            .map(|&s| cents(self.targets[s], self.targets[string]))
            .filter(|c| c.abs() > 1.0 && (*c > 0.0) == (hz > self.targets[string]))
            .map(f64::abs)
            .fold(f64::INFINITY, f64::min);
        (away(string) < FAR.min(0.45 * gap)).then_some(string)
    }
}

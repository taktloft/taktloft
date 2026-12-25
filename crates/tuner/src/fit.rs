// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fits several strings to a spectrum at once (nonlinear least squares, Gauss-Newton). A
//! string is one frequency and one stiffness that place all its partials
//! (`f(n) = n·f·√(1+B·n²)`), and every partial has its own level, phase and decay. Where
//! partials of two strings lie closer together than the spectrum can tell apart, the clean
//! partials of the one say where its share is, and what is left belongs to the other.

use std::f64::consts::{LN_2, PI};

use realfft::num_complex::Complex64;

use crate::solve::{Factor, Normal};
use crate::spectrum::{Spectrum, noise_floor, tone};

/// How many partials of a string count.
const ORDERS: usize = 12;
/// Partials of two strings nearer than this (in 1/window) are one tone to the fit. It belongs
/// to the string with the lower order, but says little about its pitch.
const ONE_TONE: f64 = 0.3;
/// How far a partial may be from its place, in cents: a body or a pickup pulls at the strings.
const SLACK: f64 = 0.4;
/// How far a partial is followed into its neighbours' bins, in 1/window.
const REACH: f64 = 4.0;
/// The model isn't exact (a string's two directions of swing, the attack's higher pitch): what
/// it misses near a tone is this part of the tone, whatever the noise is.
const MISFIT: f64 = 0.03;

#[derive(Clone, Debug)]
pub(crate) struct Partial {
    pub(crate) order: usize,
    pub(crate) hz: f64,
    pub(crate) level: Complex64,
    pub(crate) decay: f64,
    /// How far it is from where its string puts it, in Hz, and how far it may be.
    shift: f64,
    slack: f64,
}

/// A string (or the mains' hum) in the fit.
#[derive(Clone, Debug)]
pub(crate) struct Voice {
    /// Which of the tuning's strings; `None` is hum.
    pub(crate) string: Option<usize>,
    /// The first partial, in Hz.
    pub(crate) hz: f64,
    /// B in `f(n) = n·f·√(1+B·n²)`.
    pub(crate) stiffness: f64,
    pub(crate) partials: Vec<Partial>,
    /// How sure the pitch is, in cents (one standard deviation).
    pub(crate) spread: f64,
    /// The partials up to this one have been fitted: its pitch is good enough for them.
    fitted: usize,
}

/// Where partial `order` is when the first is at `hz`.
pub(crate) fn partial_hz(hz: f64, stiffness: f64, order: usize) -> f64 {
    let n = order as f64;
    hz * n * ((1.0 + stiffness * n * n) / (1.0 + stiffness)).sqrt()
}

/// What is known before looking: a guitar string's usual stiffness, and how fast tones fade.
const STIFFNESS: f64 = 8e-5;
const STIFFNESS_SPREAD: f64 = 2.5e-4;
const STIFFNESS_MOST: f64 = 2e-3;
/// (Per second; higher partials faster, and less is known of them.)
fn usual_decay(order: usize) -> (f64, f64) {
    let n = order as f64;
    (0.8 + 0.3 * n, 1.0 + 0.6 * n)
}
/// The unknowns of a partial: its level (two), decay and shift.
const PER_TONE: usize = 4;
/// The units of a string's: a cent and this much stiffness.
const CENT: f64 = LN_2 / 1200.0;
const STIFFNESS_UNIT: f64 = 1e-4;

/// The absolute value; `norm` guards against overflow and is slow.
fn size(value: &Complex64) -> f64 {
    value.norm_sqr().sqrt()
}

impl Voice {
    pub(crate) fn new(string: Option<usize>, hz: f64) -> Voice {
        Voice {
            string,
            hz,
            stiffness: if string.is_some() { STIFFNESS } else { 0.0 },
            partials: Vec::new(),
            spread: f64::INFINITY,
            fitted: 0,
        }
    }

    /// How badly its partials fit in one row, the loud ones most, in what is usual (1): far
    /// more means that some are another's.
    pub(crate) fn strain(&self) -> f64 {
        let (mut sum, mut all) = (0.0, 0.0);
        for partial in &self.partials {
            let level = partial.level.norm();
            sum += level * (partial.shift / partial.slack).powi(2);
            all += level;
        }
        if all > 0.0 { sum / all } else { 0.0 }
    }

    /// Between the last partial that is fitted and the next.
    pub(crate) fn top(&self) -> f64 {
        partial_hz(self.hz, self.stiffness, ORDERS) + 0.5 * self.hz
    }

    /// The strongest partial's level.
    pub(crate) fn level(&self) -> f64 {
        let levels = self.partials.iter().map(|p| p.level.norm());
        levels.fold(0.0, f64::max)
    }

    pub(crate) fn partial(&self, order: usize) -> Option<&Partial> {
        self.partials.iter().find(|p| p.order == order)
    }

    /// The usual decay of partial `order` and the usual stiffness (in its unit), each with how
    /// sure that is (1/spread²). Hum has neither.
    fn usual(&self, order: usize) -> [(f64, f64); 2] {
        if self.string.is_some() {
            let spread = STIFFNESS_SPREAD / STIFFNESS_UNIT;
            let (decay, sure) = usual_decay(order);
            [
                (decay, sure.powi(-2)),
                (STIFFNESS / STIFFNESS_UNIT, spread.powi(-2)),
            ]
        } else {
            [(0.0, 100.0), (0.0, 1e6)]
        }
    }
}

/// The spectrum with what the fit needs to know about each bin.
pub(crate) struct Heard<'a> {
    pub(crate) spectrum: &'a Spectrum,
    pub(crate) magnitudes: Vec<f64>,
    pub(crate) floor: Vec<f64>,
    /// How much each bin counts: less where the noise or the model's own error is large.
    weights: Vec<f64>,
}

impl<'a> Heard<'a> {
    pub(crate) fn new(spectrum: &'a Spectrum) -> Heard<'a> {
        let magnitudes: Vec<f64> = spectrum.bins.iter().map(size).collect();
        let floor = noise_floor(&magnitudes, spectrum.step);
        let mut heard = Heard {
            spectrum,
            magnitudes,
            floor,
            weights: Vec::new(),
        };
        heard.weights = (0..=spectrum.bin(crate::TOP + 20.0 / spectrum.seconds))
            .map(|bin| {
                let loud = heard.around(&heard.magnitudes, bin as f64 * spectrum.step, 1.0);
                (heard.floor[bin].powi(2) + (MISFIT * loud).powi(2))
                    .max(1e-30)
                    .recip()
            })
            .collect();
        heard
    }

    /// How much `rest` is, each bin by how much it counts.
    pub(crate) fn misfit(&self, rest: &[f64]) -> f64 {
        rest.iter().zip(&self.weights).map(|(r, w)| r * r * w).sum()
    }

    /// The misfit of a loud tone nobody accounts for, about.
    pub(crate) fn one_tone(&self) -> f64 {
        1.0 / self.spectrum.seconds / self.spectrum.step / MISFIT.powi(2)
    }

    /// The largest of `values` (one per bin) within `reach` (in 1/window) of `hz`.
    pub(crate) fn around(&self, values: &[f64], hz: f64, reach: f64) -> f64 {
        let reach = reach / self.spectrum.seconds;
        let bins = self.spectrum.bin(hz - reach)..=self.spectrum.bin(hz + reach);
        values[bins].iter().copied().fold(0.0, f64::max)
    }

    pub(crate) fn floor_at(&self, hz: f64) -> f64 {
        self.floor[self.spectrum.bin(hz)]
    }

    /// Chooses each voice's partials up to `orders`: those that can be heard, each tone once.
    fn choose(&self, voices: &mut [Voice], orders: usize) {
        for voice in voices.iter_mut() {
            let old = std::mem::take(&mut voice.partials);
            for order in 1..=orders.max(voice.fitted) {
                let hz = partial_hz(voice.hz, voice.stiffness, order);
                if hz > crate::TOP {
                    break;
                }
                if self.around(&self.magnitudes, hz, 0.7) < 4.0 * self.floor_at(hz) {
                    continue;
                }
                let known = old.iter().find(|p| p.order == order);
                voice.partials.push(Partial {
                    order,
                    hz,
                    level: known.map_or(Complex64::ZERO, |p| p.level),
                    decay: known.map_or(usual_decay(order).0, |p| p.decay),
                    shift: 0.0,
                    slack: SLACK * CENT * hz,
                });
            }
        }
        let near = ONE_TONE / self.spectrum.seconds;
        let tones: Vec<(usize, usize, f64)> = voices
            .iter()
            .enumerate()
            .flat_map(|(v, voice)| voice.partials.iter().map(move |p| (v, p.order, p.hz)))
            .collect();
        for (v, voice) in voices.iter_mut().enumerate() {
            voice.partials.retain_mut(|p| {
                for &(other, order, hz) in &tones {
                    let away = (hz - p.hz).abs();
                    if other == v || away >= near {
                        continue;
                    }
                    if (order, other) < (p.order, v) {
                        return false;
                    }
                    p.slack = p.slack.max((0.7 * away).max(1.0 * near));
                }
                true
            });
        }
    }

    /// Fits all voices together, by their first partials: enough to find the strings. Returns
    /// false if there is no answer.
    pub(crate) fn fit(&self, voices: &mut [Voice]) -> bool {
        self.fit_up_to(&[3, 6], voices)
    }

    /// Fits all voices together again, by all partials. From the first ones on: the higher ones
    /// may have caught tones of a string that wasn't known yet.
    pub(crate) fn refine(&self, voices: &mut [Voice]) -> bool {
        for voice in voices.iter_mut() {
            voice.fitted = 0;
            voice.partials.clear();
        }
        self.fit_up_to(&[3, 6, ORDERS], voices)
    }

    /// Fits voices known from a moment ago to this spectrum.
    pub(crate) fn follow(&self, voices: &mut [Voice]) -> bool {
        for voice in voices.iter_mut() {
            voice.fitted = 0;
        }
        self.fit_up_to(&[ORDERS], voices)
    }

    fn fit_up_to(&self, rounds: &[usize], voices: &mut [Voice]) -> bool {
        // The first partials bring the frequency near enough for the higher ones, which a small
        // error would put beside their peaks.
        for &orders in rounds {
            if voices.iter().all(|v| v.fitted >= orders) {
                continue;
            }
            self.choose(voices, orders);
            for step in 0..6 {
                let before: Vec<f64> = voices.iter().map(|v| v.hz).collect();
                let Some(factor) = self.step(voices, step == 0) else {
                    return false;
                };
                let moved = voices
                    .iter()
                    .zip(before)
                    .any(|(v, hz)| (v.hz / hz - 1.0).abs() > 0.03 * CENT);
                if step > 1 && !moved || step == 5 {
                    let own = PER_TONE * voices.iter().map(|v| v.partials.len()).sum::<usize>();
                    for (v, voice) in voices.iter_mut().enumerate() {
                        voice.spread = factor.variance(own + 2 * v).sqrt();
                        voice.fitted = voice.fitted.max(orders);
                    }
                    break;
                }
            }
        }
        true
    }

    /// One step of the fit: of the levels alone at first, then of everything.
    fn step(&self, voices: &mut [Voice], levels_only: bool) -> Option<Factor> {
        // By frequency, so that partials that touch are neighbours in the matrix.
        let mut tones: Vec<(usize, usize)> = voices
            .iter()
            .enumerate()
            .flat_map(|(v, voice)| (0..voice.partials.len()).map(move |p| (v, p)))
            .collect();
        let hz = |&(v, p): &(usize, usize)| voices[v].partials[p].hz;
        tones.sort_by(|a, b| hz(a).total_cmp(&hz(b)));

        // The unknowns: level (two), decay and shift per partial, then pitch and stiffness per voice.
        let own = PER_TONE * tones.len();
        let size = own + 2 * voices.len();
        // Tones touch where a bin is in reach of both.
        let reach = 2.0 * REACH / self.spectrum.seconds + self.spectrum.step;
        let mut near = 0;
        let mut first = Vec::with_capacity(size);
        for tone in &tones {
            while hz(&tones[near]) < hz(tone) - reach {
                near += 1;
            }
            first.extend([PER_TONE * near; PER_TONE]);
        }
        first.resize(size, 0);
        let mut normal = Normal::new(first.into_iter());
        let mut right = vec![0.0; size];
        for (t, &(v, p)) in tones.iter().enumerate() {
            let at = PER_TONE * t;
            let partial = &voices[v].partials[p];
            // Two tones that nearly coincide could both be huge and cancel out: a level isn't
            // much more than what is heard there.
            let loud = self.around(&self.magnitudes, partial.hz, 0.7).max(1e-12);
            let hint = (1.5 * loud).powi(-2);
            normal.add(at, at, hint);
            normal.add(at + 1, at + 1, hint);
            right[at] -= partial.level.re * hint;
            right[at + 1] -= partial.level.im * hint;
            let [(decay, sure), _] = voices[v].usual(partial.order);
            normal.add(at + 2, at + 2, sure);
            right[at + 2] += (decay - partial.decay) * sure;
            // One that is far off is likely another's, and says less.
            let sure = (partial.slack.powi(2) + partial.shift.powi(2)).recip();
            normal.add(at + 3, at + 3, sure);
            right[at + 3] -= partial.shift * sure;
        }
        for (v, voice) in voices.iter().enumerate() {
            let at = own + 2 * v;
            let [_, (stiffness, sure)] = voice.usual(1);
            normal.add(at, at, 1e-6);
            normal.add(at + 1, at + 1, sure);
            right[at + 1] += (stiffness - voice.stiffness / STIFFNESS_UNIT) * sure;
        }

        let mut row = Vec::new();
        for bin in self.bins(tones.iter().map(hz)) {
            row.clear();
            let rest = self.row(voices, &tones, bin, levels_only, &mut row);
            let weight = self.weights.get(bin).copied().unwrap_or(0.0);
            for (i, &(at, value)) in row.iter().enumerate() {
                right[at] += weight * (value.conj() * rest).re;
                normal.add(at, at, weight * value.norm_sqr());
                for &(other, second) in &row[..i] {
                    // Two partials of one voice in a bin: its unknown is there twice.
                    let twice = if other == at { 2.0 } else { 1.0 };
                    normal.add(at, other, twice * weight * (value.conj() * second).re);
                }
            }
        }
        let factor = normal.factor()?;
        let change = factor.solve(right);
        for (t, &(v, p)) in tones.iter().enumerate() {
            let at = PER_TONE * t;
            let partial = &mut voices[v].partials[p];
            partial.level += Complex64::new(change[at], change[at + 1]);
            if !levels_only {
                partial.decay = (partial.decay + change[at + 2]).clamp(-1.0, 25.0);
                partial.shift += change[at + 3];
            }
        }
        if levels_only {
            // Nothing but what is usual spoke for the rest.
            return Some(factor);
        }
        for (v, voice) in voices.iter_mut().enumerate() {
            let at = own + 2 * v;
            voice.hz *= (change[at].clamp(-10.0, 10.0) * CENT).exp();
            let stiffness = voice.stiffness + change[at + 1].clamp(-3.0, 3.0) * STIFFNESS_UNIT;
            voice.stiffness = stiffness.clamp(0.0, STIFFNESS_MOST);
            for partial in &mut voice.partials {
                partial.hz = partial_hz(voice.hz, voice.stiffness, partial.order) + partial.shift;
            }
        }
        Some(factor)
    }

    /// The bins around the tones, about two for each that the window can tell apart.
    fn bins(&self, tones: impl Iterator<Item = f64>) -> Vec<usize> {
        let seconds = self.spectrum.seconds;
        let stride = ((0.5 / seconds / self.spectrum.step) as usize).max(1);
        let wide = 2.0 / seconds;
        let mut bins: Vec<usize> = tones
            .flat_map(|hz| {
                let (from, to) = (self.spectrum.bin(hz - wide), self.spectrum.bin(hz + wide));
                (from.div_ceil(stride)..=to / stride).map(move |b| b * stride)
            })
            .collect();
        bins.sort_unstable();
        bins.dedup();
        bins
    }

    /// How the unknowns move `bin` (added to `row`), and what the voices leave of it.
    fn row(
        &self,
        voices: &[Voice],
        tones: &[(usize, usize)],
        bin: usize,
        levels_only: bool,
        row: &mut Vec<(usize, Complex64)>,
    ) -> Complex64 {
        let seconds = self.spectrum.seconds;
        let hz = bin as f64 * self.spectrum.step;
        let reach = REACH / seconds;
        let own = PER_TONE * tones.len();
        let from = tones.partition_point(|&(v, p)| voices[v].partials[p].hz < hz - reach);
        let mut rest = self.spectrum.bins[bin];
        for (t, &(v, p)) in tones.iter().enumerate().skip(from) {
            let at = PER_TONE * t;
            let voice = &voices[v];
            let partial = &voice.partials[p];
            if partial.hz > hz + reach {
                break;
            }
            let (value, slope) = tone(partial.hz - hz, partial.decay, seconds);
            rest -= partial.level * value;
            row.push((at, value));
            row.push((at + 1, value * Complex64::I));
            if levels_only {
                continue;
            }
            let slope = partial.level * slope;
            row.push((at + 2, -slope));
            let by_hz = slope * Complex64::new(0.0, 2.0 * PI);
            row.push((at + 3, by_hz));
            let n2 = (partial.order * partial.order) as f64;
            let b = voice.stiffness;
            let by_stiffness = 0.5 * (n2 / (1.0 + b * n2) - 1.0 / (1.0 + b));
            row.push((own + 2 * v, by_hz * partial.hz * CENT));
            row.push((
                own + 2 * v + 1,
                by_hz * partial.hz * by_stiffness * STIFFNESS_UNIT,
            ));
        }
        rest
    }

    /// What the voices leave of the spectrum: per bin, its magnitude.
    pub(crate) fn rest(&self, voices: &[Voice]) -> Vec<f64> {
        let mut rest = self.spectrum.bins.clone();
        let reach = 8.0 / self.spectrum.seconds;
        for partial in voices.iter().flat_map(|v| &v.partials) {
            let from = self.spectrum.bin(partial.hz - reach);
            let to = self.spectrum.bin(partial.hz + reach);
            for (bin, value) in rest.iter_mut().enumerate().take(to + 1).skip(from) {
                let offset = partial.hz - bin as f64 * self.spectrum.step;
                *value -= partial.level * tone(offset, partial.decay, self.spectrum.seconds).0;
            }
        }
        rest.iter().map(size).collect()
    }
}

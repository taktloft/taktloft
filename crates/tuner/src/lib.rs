// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tuner's ear (#202): hears how far each string of a known tuning is off, all strings at
//! once when they are strummed, or one alone.
//!
//! ```text
//!  samples ──decimate──▶ the last second ──spectrum──▶ hear ──▶ track ──▶ cents per string
//!                        (since the attack)        (fit)    (two that agree)
//! ```
//!
//! The strings of a chord share most of their partials (a guitar's high E lies on the fourth
//! of the low one), so nothing is read off single peaks: all strings are fitted to the
//! spectrum together, each with its pitch and stiffness (`fit.rs`). A string that can't be
//! told for sure has no reading.
//!
//! No audio device here: [`Detector::push`] takes samples from wherever they come. It
//! allocates and takes milliseconds: never call it on an audio thread.

mod decimate;
mod fit;
mod hear;
mod one;
mod solve;
mod spectrum;

use decimate::Decimator;
use fit::Voice;
use spectrum::Transform;

/// The highest partial that is looked at, in Hz.
const TOP: f64 = 2200.0;
/// The longest stretch of sound looked at, in seconds: long enough to tell partials 1 Hz apart.
const WINDOW: f64 = 1.2;
/// The shortest one after an attack, in seconds and in periods of the lowest string.
const SHORTEST: f64 = 0.4;
const PERIODS: f64 = 11.0;
/// Seconds after an attack that aren't looked at: the pick, and a strum's later strings.
const ATTACK: f64 = 0.06;
/// Seconds from one look to the next.
const HOP: f64 = 0.1;
/// Seconds of the pieces the loudness is measured over, and by how much (energy) an attack is
/// louder than what was before.
const PIECE: f64 = 0.02;
const LOUDER: f64 = 4.0;
/// Every so many looks everything is looked for afresh, more often while a string is missing.
const AFRESH: usize = 10;
const AFRESH_MISSING: usize = 3;
/// Two looks must agree this well (cents) before anything is shown.
const AGREE: f64 = 3.0;
/// Seconds a reading stays after its string can't be heard any more.
const KEEP: f64 = 4.0;

/// The pitch of MIDI note `midi` in Hz, for a concert pitch (A4) of `a4` Hz.
pub fn pitch(midi: u8, a4: f64) -> f64 {
    a4 * ((f64::from(midi) - 69.0) / 12.0).exp2()
}

/// What is known about one string.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// How far it is above its pitch.
    pub cents: f64,
    /// Whether it sounds now; if not, this is what was last heard.
    pub sounding: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Track {
    /// The latest look's result, not yet confirmed.
    last: Option<f64>,
    shown: Option<Reading>,
    /// Seconds since the string was last heard.
    silent: f64,
}

/// Listens to one tuning.
pub struct Detector {
    decimator: Decimator,
    transform: Transform,
    /// Hz of each string.
    targets: Vec<f64>,
    tracks: Vec<Track>,
    /// The latest [`WINDOW`] at the lower rate.
    sound: Vec<f32>,
    /// How many of its latest samples are after the last attack.
    fresh: usize,
    rate: f64,
    /// Samples not yet measured or looked at.
    unmeasured: usize,
    unseen: usize,
    /// The energies of the latest pieces.
    pieces: [f64; 8],
    /// What the last look found, and how many looks have started from the one before.
    known: Vec<Voice>,
    followed: usize,
    /// Looks for one string at a time.
    one: bool,
}

impl Detector {
    /// `rate`: of the samples to come. `targets`: the strings' pitches in Hz, in any order.
    pub fn new(rate: f64, targets: &[f64]) -> Detector {
        let decimator = Decimator::new(rate);
        let rate = rate / decimator.factor() as f64;
        Detector {
            decimator,
            transform: Transform::new(rate),
            targets: targets.to_vec(),
            tracks: vec![Track::default(); targets.len()],
            sound: Vec::new(),
            fresh: 0,
            rate,
            unmeasured: 0,
            unseen: 0,
            pieces: [0.0; 8],
            known: Vec::new(),
            followed: 0,
            one: false,
        }
    }

    /// Listens for one string at a time instead of all at once (#827).
    pub fn one_string(self, one: bool) -> Detector {
        Detector { one, ..self }
    }

    /// Takes the next samples (one channel) and looks at them when it is time.
    pub fn push(&mut self, samples: &[f32]) {
        let before = self.sound.len();
        self.decimator.push(samples, &mut self.sound);
        let new = self.sound.len() - before;
        self.fresh += new;
        self.unmeasured += new;
        self.unseen += new;
        self.find_attack();
        let most = self.samples(WINDOW);
        // Room for what isn't measured yet.
        let keep = most + self.unmeasured;
        self.sound.drain(..self.sound.len().saturating_sub(keep));
        self.fresh = self.fresh.min(most);
        if self.unseen >= self.samples(HOP) {
            let passed = self.unseen as f64 / self.rate;
            self.unseen = 0;
            self.look(passed);
        }
    }

    /// Per string, what is known about it.
    pub fn readings(&self) -> Vec<Option<Reading>> {
        self.tracks.iter().map(|t| t.shown).collect()
    }

    fn samples(&self, seconds: f64) -> usize {
        (seconds * self.rate) as usize
    }

    /// Starts afresh where the sound gets suddenly louder: what was before is another sound.
    fn find_attack(&mut self) {
        let piece = self.samples(PIECE).max(1);
        while self.unmeasured >= piece {
            let from = self.sound.len() - self.unmeasured;
            let energy = self.sound[from..from + piece]
                .iter()
                .map(|&x| f64::from(x) * f64::from(x))
                .sum::<f64>()
                / piece as f64;
            self.unmeasured -= piece;
            self.pieces.rotate_left(1);
            self.pieces[7] = energy;
            // Two pieces each: a low string's single swings are as long as one.
            let now = self.pieces[6] + self.pieces[7];
            let before = (self.pieces[1] + self.pieces[2]).max(self.pieces[3] + self.pieces[4]);
            if now > LOUDER * before + 1e-9 {
                self.fresh = self.unmeasured;
                self.known.clear();
            }
        }
    }

    fn look(&mut self, passed: f64) {
        let lowest = self.targets.iter().copied().fold(f64::INFINITY, f64::min);
        let shortest = SHORTEST.max(PERIODS / lowest);
        let fresh = self
            .fresh
            .saturating_sub(self.samples(ATTACK))
            .min(self.sound.len());
        let heard = if fresh < self.samples(shortest) {
            vec![None; self.targets.len()]
        } else {
            let missing = self.known.len() < self.targets.len();
            self.followed += 1;
            // Twice afresh at first: the second look is to confirm the first.
            if self
                .followed
                .is_multiple_of(if missing { AFRESH_MISSING } else { AFRESH })
                || self
                    .tracks
                    .iter()
                    .all(|t| !t.shown.is_some_and(|s| s.sounding))
            {
                self.followed = 0;
                self.known.clear();
            }
            let spectrum = self.transform.of(&self.sound[self.sound.len() - fresh..]);
            self.known = hear::hear(&spectrum, &self.targets, &self.known, self.one);
            hear::pitches(&self.known, &self.targets)
        };
        for ((track, heard), &target) in self.tracks.iter_mut().zip(heard).zip(&self.targets) {
            track.update(heard.map(|hz| hear::cents(hz, target)), passed);
        }
    }
}

impl Track {
    fn update(&mut self, heard: Option<f64>, passed: f64) {
        let agrees = |a: f64, b: Option<f64>| b.is_some_and(|b| (a - b).abs() < AGREE);
        if let Some(cents) = heard
            && agrees(cents, self.last)
        {
            self.silent = 0.0;
            // Calm, but at once where it was turned.
            let old = self.shown.filter(|s| s.sounding).map(|s| s.cents);
            let cents = match old {
                Some(old) if agrees(cents, Some(old)) => old + 0.4 * (cents - old),
                _ => cents,
            };
            self.shown = Some(Reading {
                cents,
                sounding: true,
            });
        } else {
            self.silent += passed;
            // One look that misses it is no silence.
            if self.silent > 3.5 * HOP
                && let Some(shown) = &mut self.shown
            {
                shown.sounding = false;
            }
            if self.silent > KEEP {
                self.shown = None;
            }
        }
        self.last = heard;
    }
}

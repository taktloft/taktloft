// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sounds that aren't a string's note (#185): the golpe, a knock on the guitar's top, and the
//! pick scrape, the pick's edge along a wound string. Both go the way of the strings' sum, through
//! the pickup or the body. Nothing allocates while it sounds.
//!
//! The knock's numbers are judgement (knowledge/guitar-physical-model.md, "Golpe and pick
//! scrape"); the scrape's were chosen by ear (#825, knowledge/pick-scrape.md).

use std::f64::consts::TAU;

use crate::dsp::{Biquad, Rng, pitch_to_hz};

/// A knock on the top: a click of the nail or the skin, and the top's own low resonances.
pub struct Knock {
    fs: f64,
    rng: Rng,
    /// The top's resonances: (phase step, phase, level, decay per sample).
    modes: [Mode; 2],
    click: f32,
    click_decay: f32,
    tone: Biquad,
}

#[derive(Clone, Copy, Default)]
struct Mode {
    step: f32,
    phase: f32,
    level: f32,
    decay: f32,
}

/// Below this a sound has died away.
const SILENT: f32 = 1e-5;
/// Peak level of a knock at full velocity, against a single note's −18 dBFS.
const KNOCK_LEVEL: f32 = 0.16;
const SCRAPE_LEVEL: f32 = 0.12;

/// The factor per sample of something that falls by 60 dB in `seconds`.
fn decay(seconds: f64, fs: f64) -> f32 {
    (-6.91 / (seconds * fs)).exp() as f32
}

impl Knock {
    pub fn new(fs: f64, seed: u32) -> Knock {
        Knock {
            fs,
            rng: Rng::new(seed),
            modes: [Mode::default(); 2],
            click: 0.0,
            click_decay: 0.0,
            tone: Biquad::lowpass(fs, 3000.0, 0.7),
        }
    }

    /// Knocks with the thumb (a dull thump) or a finger (its nail clicks, and the top answers
    /// higher).
    pub fn strike(&mut self, velocity: f32, thumb: bool) {
        let level = KNOCK_LEVEL * velocity.clamp(0.0, 1.0);
        let (modes, click, click_seconds, corner) = if thumb {
            (
                [(98.0, 0.9, 0.22), (187.0, 0.45, 0.12)],
                0.25,
                0.012,
                1200.0,
            )
        } else {
            ([(196.0, 0.5, 0.12), (410.0, 0.4, 0.07)], 0.8, 0.02, 4500.0)
        };
        for (mode, (hz, share, seconds)) in self.modes.iter_mut().zip(modes) {
            *mode = Mode {
                step: (TAU * hz / self.fs) as f32,
                phase: 0.0,
                level: level * share as f32,
                decay: decay(seconds, self.fs),
            };
        }
        self.click = level * click;
        self.click_decay = decay(click_seconds, self.fs);
        self.tone = Biquad::lowpass(self.fs, corner, 0.7);
    }

    pub fn is_active(&self) -> bool {
        self.click > SILENT || self.modes.iter().any(|m| m.level > SILENT)
    }

    /// Adds the knock to `out`.
    pub fn render(&mut self, out: &mut [f32]) {
        if !self.is_active() {
            return;
        }
        for sample in out {
            let mut x = self.tone.process(self.rng.bipolar() * self.click);
            self.click *= self.click_decay;
            for mode in &mut self.modes {
                x += mode.level * mode.phase.sin();
                mode.phase += mode.step;
                mode.level *= mode.decay;
            }
            *sample += x;
        }
    }
}

/// The pick's edge going along one wound string. The pick catches on the windings: hard, uneven
/// clicks. They ring in the piece of string between the pick and the bridge, whose pitch glides
/// as the pick moves, and the edge rubs on the metal in between.
pub struct Scrape {
    fs: f64,
    rng: Rng,
    /// The string it is on.
    string: u8,
    /// Frames it has to go, and all of them.
    left: u32,
    frames: u32,
    /// The pitch of the piece of string, in Hz: at the start and at the end.
    from: f64,
    to: f64,
    /// Frames until the pick catches again.
    next: f32,
    /// The click that sounds now: its level and how fast it dies.
    click: f32,
    click_decay: f32,
    /// How hard the hand presses and moves, wandering around 1, and where it is going.
    hand: f32,
    hand_to: f32,
    hand_step: f32,
    /// What travels on the piece of string.
    line: Vec<f32>,
    at: usize,
    damp: f32,
    level: f32,
    /// 1, or falling to 0 once it is stopped.
    fade: f32,
    fade_step: f32,
    previous: f32,
    /// The low part of the noise, and how fast it follows it.
    body: f32,
    body_step: f32,
}

/// How fast a scrape comes in and goes out.
const EDGE_SECONDS: f64 = 0.008;
/// The piece of string's lowest pitch over the open string's, and the highest over the lowest.
const LOW: f64 = 3.5;
const SPAN: f64 = 5.0;
/// How often the pick catches in a second, about.
const CATCHES: f32 = 260.0;
/// How long a click takes to die.
const CLICK_SECONDS: f64 = 0.0016;
/// How unevenly the hand moves: 0 is steady.
const UNSTEADY: f32 = 0.7;
/// How loud the edge rubs between the clicks, which are up to 2.
const RUB: f32 = 0.35;
/// What is left on the piece of string each time around, and of its treble.
const RING: f32 = 0.91;
const BRIGHT: f32 = 0.6;
/// How much of the clicks and the rubbing is heard as it is, without the string.
const DIRECT: f32 = 0.8;
/// The lowest pitch of the piece of string a scrape has room for.
const LOWEST_HZ: f64 = 60.0;

impl Scrape {
    pub fn new(fs: f64, seed: u32) -> Scrape {
        Scrape {
            fs,
            rng: Rng::new(seed),
            string: 0,
            left: 0,
            frames: 1,
            from: LOWEST_HZ,
            to: LOWEST_HZ,
            next: 0.0,
            click: 0.0,
            click_decay: decay(CLICK_SECONDS, fs),
            hand: 1.0,
            hand_to: 1.0,
            hand_step: (1.0 - (-TAU * 60.0 / fs).exp()) as f32,
            line: vec![0.0; (fs / LOWEST_HZ) as usize + 4],
            at: 0,
            damp: 0.0,
            level: 0.0,
            fade: 0.0,
            fade_step: 0.0,
            previous: 0.0,
            body: 0.0,
            body_step: (1.0 - (-TAU * 900.0 / fs).exp()) as f32,
        }
    }

    /// Scrapes along `string` (its open pitch is `open`) for `frames`, up or down in pitch.
    pub fn start(&mut self, string: u8, open: f64, velocity: f32, frames: u32, up: bool) {
        let low = (LOW * pitch_to_hz(open)).max(LOWEST_HZ);
        let high = SPAN * low;
        let (from, to) = if up { (low, high) } else { (high, low) };
        self.string = string;
        self.frames = frames.max(1);
        self.left = self.frames;
        self.from = from;
        self.to = to;
        self.next = 0.0;
        self.click = 0.0;
        self.hand = 1.0;
        self.line.fill(0.0);
        self.damp = 0.0;
        self.level = SCRAPE_LEVEL * velocity.clamp(0.0, 1.0);
        self.fade = 1.0;
        self.fade_step = 0.0;
    }

    /// The pick leaves `string`, if it is on it.
    pub fn stop(&mut self, string: u8) {
        if self.string == string && self.left > 0 {
            self.fade_step = (1.0 / (EDGE_SECONDS * self.fs)) as f32;
        }
    }

    pub fn is_active(&self) -> bool {
        self.left > 0 && self.fade > 0.0
    }

    /// Adds the scrape to `out`.
    pub fn render(&mut self, out: &mut [f32]) {
        let edge = EDGE_SECONDS * self.fs;
        for sample in out {
            if !self.is_active() {
                self.left = 0;
                return;
            }
            let done = f64::from(self.frames - self.left);
            let t = done / f64::from(self.frames);
            self.next -= self.hand;
            if self.next <= 0.0 {
                self.next += self.fs as f32 / CATCHES * (1.0 + 0.65 * self.rng.bipolar());
                // Most are light, a few catch hard.
                let hard = 0.5 * (1.0 + self.rng.bipolar());
                self.click = self.click.max(0.25 + 1.75 * hard.powi(3));
                self.hand_to = 1.0 + UNSTEADY * self.rng.bipolar();
            }
            self.hand += self.hand_step * (self.hand_to - self.hand);
            let white = self.rng.bipolar();
            let hiss = 0.6 * (white - self.previous);
            self.previous = white;
            self.body += self.body_step * (white - self.body);
            let metal = 0.5 * hiss + 3.0 * self.body;
            let struck = (self.click + RUB * self.hand) * metal;
            self.click *= self.click_decay;
            // Even steps in pitch.
            let pitch = self.from * (self.to / self.from).powf(t);
            let delay = (self.fs / pitch) as f32 - 0.5;
            let whole = delay as usize;
            let part = delay - whole as f32;
            let size = self.line.len();
            let tap = |n: usize| self.line[(self.at + size - n) % size];
            let back = tap(whole) * (1.0 - part) + tap(whole + 1) * part;
            self.damp += BRIGHT * (back - self.damp);
            let wave = struck + RING * self.damp;
            self.line[self.at] = wave;
            self.at = (self.at + 1) % size;
            let envelope = (done / edge).min(f64::from(self.left) / edge).min(1.0) as f32;
            let x = RING * self.damp + DIRECT * struck;
            *sample += self.level * envelope * self.fade * x;
            self.fade = (self.fade - self.fade_step).max(0.0);
            self.left -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f64 = 44100.0;

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    fn crossings(x: &[f32]) -> usize {
        x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
    }

    #[test]
    fn a_thumb_knocks_lower_than_a_finger_and_both_die_away() {
        let knock = |thumb: bool| {
            let mut knock = Knock::new(FS, 7);
            assert!(!knock.is_active());
            knock.strike(0.8, thumb);
            assert!(knock.is_active());
            let mut out = vec![0.0; FS as usize];
            knock.render(&mut out);
            assert!(!knock.is_active(), "still sounding after a second");
            out
        };
        let (thumb, finger) = (knock(true), knock(false));
        for sound in [&thumb, &finger] {
            assert!(rms(&sound[..2000]) > 0.01);
            assert!(rms(&sound[20_000..]) < 1e-3);
        }
        assert!(crossings(&finger[..2000]) > 2 * crossings(&thumb[..2000]));
    }

    #[test]
    fn a_harder_knock_is_louder() {
        let level = |velocity: f32| {
            let mut knock = Knock::new(FS, 7);
            knock.strike(velocity, false);
            let mut out = vec![0.0; 4000];
            knock.render(&mut out);
            rms(&out)
        };
        assert!(level(0.9) > 1.5 * level(0.4));
    }

    #[test]
    fn a_scrape_goes_up_or_down_for_its_length() {
        for up in [true, false] {
            let mut scrape = Scrape::new(FS, 3);
            assert!(!scrape.is_active());
            scrape.start(0, 40.0, 0.8, 20_000, up);
            let mut out = vec![0.0; 22_000];
            scrape.render(&mut out);
            assert!(!scrape.is_active());
            assert!(rms(&out[1000..19_000]) > 0.01);
            assert!(out[20_000..].iter().all(|&x| x == 0.0));
            // The glide: the sound repeats at the pitch of the piece of string, there and then.
            // How alike it is one period on; 1 is a clean tone, 0 is noise.
            let alike = |at: usize, periods: f64| {
                let low = LOW * pitch_to_hz(40.0);
                let t = at as f64 / 20_000.0;
                let pitch = low * SPAN.powf(if up { t } else { 1.0 - t });
                let lag = (periods * FS / pitch).round() as usize;
                let (a, b) = (
                    &out[at - 600..at + 600],
                    &out[at - 600 + lag..at + 600 + lag],
                );
                a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>() / (1200.0 * rms(a) * rms(b))
            };
            let mean = |periods: f64| {
                let places: Vec<usize> = (2000..18_000).step_by(1000).collect();
                places.iter().map(|&at| alike(at, periods)).sum::<f32>() / places.len() as f32
            };
            let (on, between) = (mean(1.0), mean(1.5));
            assert!(on > between + 0.4, "no pitch: {on} {between}");
            assert!(on < 0.9, "a whistle, not a scrape: {on}");
        }
    }

    #[test]
    fn a_scrape_stops_when_its_string_is_released() {
        let mut scrape = Scrape::new(FS, 3);
        scrape.start(2, 50.0, 0.8, 20_000, true);
        let mut out = vec![0.0; 1000];
        scrape.render(&mut out);
        scrape.stop(1);
        scrape.render(&mut out);
        assert!(scrape.is_active(), "another string's end");
        scrape.stop(2);
        out.fill(0.0);
        scrape.render(&mut out);
        assert!(!scrape.is_active());
        assert!(out[900..].iter().all(|&x| x == 0.0));
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's hands: how one performance differs from the next.
//!
//! A player never strikes twice the same way. Some of that is drift, slow wandering over a
//! phrase (the picking hand creeps towards the neck, the timing pushes ahead, the palm
//! settles), and some is scatter from stroke to stroke. Both are modelled here: drift as a
//! smooth random function of time (so it doesn't depend on the order notes are compiled in),
//! scatter as an independent draw per stroke.
//!
//! One [`Hand::stroke`] is one movement of the picking hand. A strum is one movement across
//! several strings, so every string of it shares the draw: the same pick position, angle,
//! depth, palm and timing. Fingers are separate: [`Hand::finger`] varies each plucked
//! string around the beat's draw.
//!
//! On top of that, each player sits a little ahead of or behind the beat for the whole song
//! ([`Hand::offset`]), so two tracks that play the same part are two players, a few
//! milliseconds apart, not one guitar heard twice (#570).
//!
//! The sizes of the variations are judgement, not measurement
//! (knowledge/guitar-physical-model.md, "Humanizing"). All of them scale with the song's
//! humanize amount (#586): at 1, the default, two tracks of one part land about 5 ms apart on
//! average from the timing alone and sit about 5 ms apart; at 0 every stroke is exact.

use crate::Touch;
use crate::dsp::Rng;

/// One movement of the picking hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// Seconds early (negative) or late against the written time.
    pub timing: f64,
    /// Factor on the written velocity.
    pub velocity: f32,
    pub touch: Touch,
    /// Factor on the speed of a strum across the strings (1 = average).
    pub speed: f64,
}

impl Stroke {
    /// An average stroke, exactly on time.
    pub const EXACT: Stroke = Stroke {
        timing: 0.0,
        velocity: 1.0,
        touch: Touch {
            position: 1.0,
            angle: 10.0,
            depth: 0.5,
            palm_position: 1.0,
            palm_pressure: 0.5,
        },
        speed: 1.0,
    };
}

/// The most a fretting finger sharpens a note, in cents.
const PRESSURE_CENTS: f64 = 4.0;

/// How much looser the timing is than a tight, practised player (±3 ms drift, ±1.5 ms per
/// stroke): with it two tracks' notes land about 5 ms apart on average (measured on a
/// palm-muted riff, #570).
const LOOSE: f64 = 2.9;

/// How far, in seconds, a player sits at most ahead of or behind the beat. Drawn evenly, two
/// players sit on average a third of twice that apart: 5 ms.
const SITS: f64 = 0.0075;

/// What drifts, each with its own random curve.
#[derive(Clone, Copy)]
enum Drift {
    Timing = 1,
    Velocity,
    Position,
    Angle,
    Depth,
    PalmPosition,
    PalmPressure,
}

pub struct Hand {
    /// How much the hand varies: 0 (exact) to 1 (the default).
    amount: f64,
    seed: u32,
    rng: Rng,
}

impl Hand {
    /// `amount` scales every variation, from 0 to 1 (the default); at 0 every stroke is
    /// [`Stroke::EXACT`] (apart from depth, which follows the velocity). The same `seed`
    /// draws the same performance at every amount, only larger or smaller.
    pub fn new(amount: f64, seed: u32) -> Hand {
        Hand {
            amount: amount.clamp(0.0, 1.0),
            seed,
            rng: Rng::new(seed ^ 0x5EED_4A2D),
        }
    }

    /// Scatter between −1 and 1, more often small than large (the mean of two uniform draws:
    /// a triangular distribution).
    fn scatter(&mut self) -> f64 {
        f64::from(self.rng.bipolar() + self.rng.bipolar()) / 2.0
    }

    /// Whether the hand varies at all.
    pub fn humanizes(&self) -> bool {
        self.amount > 0.0
    }

    /// Seconds ahead (negative) of or behind the beat that this player sits, the same for
    /// every stroke of the song: up to ±7.5 ms at the full amount.
    pub fn offset(&self) -> f64 {
        self.amount * SITS * hash(self.seed, 0x200, 0)
    }

    /// The drift of `what` at `seconds`, between −1 and 1.
    fn drift(&self, what: Drift, seconds: f64) -> f64 {
        let period = match what {
            Drift::Timing => 2.5,
            Drift::Velocity => 4.0,
            Drift::Position | Drift::PalmPosition => 3.0,
            Drift::Angle | Drift::Depth | Drift::PalmPressure => 5.0,
        };
        smooth_noise(self.seed, what as u32, seconds / period)
    }

    /// A stroke at `seconds` into the performance, written at `velocity` (0–1).
    pub fn stroke(&mut self, seconds: f64, velocity: f32) -> Stroke {
        // Harder strokes dig the pick in deeper.
        let base_depth = 0.5 + 0.6 * (f64::from(velocity) - 0.65);
        if !self.humanizes() {
            let mut exact = Stroke::EXACT;
            exact.touch.depth = base_depth.clamp(0.0, 1.0) as f32;
            return exact;
        }
        let (t, a) = (seconds, self.amount);
        // Timing (at the full amount): where the player sits, up to ±8.7 ms of drift (rushing,
        // dragging) and ±4.35 ms per stroke.
        let timing = self.offset()
            + a * LOOSE * (0.003 * self.drift(Drift::Timing, t) + 0.0015 * self.scatter());
        // Strength: ±4 % drift, ±6 % per stroke.
        let velocity = 1.0 + a * (0.04 * self.drift(Drift::Velocity, t) + 0.06 * self.scatter());
        // The pick wanders up to ±7 % along the string and lands within ±6 % of that.
        let position = 1.0 + a * (0.07 * self.drift(Drift::Position, t) + 0.06 * self.scatter());
        // Turned 10° on average, 4–16° as the grip shifts, ±5° per stroke.
        let angle = 10.0 + a * (6.0 * self.drift(Drift::Angle, t) + 5.0 * self.scatter());
        let depth = base_depth + a * (0.1 * self.drift(Drift::Depth, t) + 0.12 * self.scatter());
        // The palm creeps ±12 % along the string and presses ±12 % (each ±8–10 % per stroke).
        let palm_position =
            1.0 + a * (0.12 * self.drift(Drift::PalmPosition, t) + 0.08 * self.scatter());
        let palm_pressure =
            0.5 + a * (0.12 * self.drift(Drift::PalmPressure, t) + 0.1 * self.scatter());
        let speed = 1.0 + a * 0.15 * self.scatter();
        Stroke {
            timing,
            velocity: velocity as f32,
            touch: Touch {
                position: position as f32,
                angle: angle.clamp(0.0, 45.0) as f32,
                depth: depth.clamp(0.0, 1.0) as f32,
                palm_position: palm_position as f32,
                palm_pressure: palm_pressure.clamp(0.0, 1.0) as f32,
            },
            speed,
        }
    }

    /// One finger of a fingerpicked chord: the beat's stroke, with each finger a little
    /// early or late (±11.6 ms at the full amount), plucking a little nearer or further from
    /// the bridge and a little harder or softer than the others.
    pub fn finger(&mut self, stroke: &Stroke) -> Stroke {
        if !self.humanizes() {
            return *stroke;
        }
        let a = self.amount;
        let mut finger = *stroke;
        finger.timing += a * LOOSE * 0.004 * self.scatter();
        finger.velocity *= (1.0 + a * 0.06 * self.scatter()) as f32;
        finger.touch.position *= (1.0 + a * 0.08 * self.scatter()) as f32;
        finger.touch.depth =
            (f64::from(finger.touch.depth) + a * 0.1 * self.scatter()).clamp(0.0, 1.0) as f32;
        finger
    }

    /// A variation of up to ±`share` around 1, for small things (note ends, vibrato).
    pub fn vary(&mut self, share: f64) -> f64 {
        if self.humanizes() {
            1.0 + self.amount * share * self.scatter()
        } else {
            1.0
        }
    }

    /// How sharp, in semitones, the fretting finger pulls a note on `string` fretted at
    /// `seconds`: pressing a string onto the fret stretches it, more when pressed harder,
    /// and no two presses are alike (0–4 cents, 2 on average, at the full amount). It is keyed to the note's time
    /// rather than drawn in order, so it doesn't depend on the order notes are compiled in.
    pub fn pressure(&self, seconds: f64, string: u8) -> f64 {
        if !self.humanizes() {
            return 0.0;
        }
        let draw = hash(
            self.seed,
            0x100 + u32::from(string),
            (seconds * 1000.0).round() as i64,
        );
        self.amount * (PRESSURE_CENTS * (1.0 + draw) / 2.0) / 100.0
    }

    /// Up to ±`seconds`, for small timing differences.
    pub fn jitter(&mut self, seconds: f64) -> f64 {
        if self.humanizes() {
            self.amount * seconds * self.scatter()
        } else {
            0.0
        }
    }
}

/// A smooth random curve between −1 and 1: random values at whole `x`, joined by cosine
/// interpolation. The same `seed`, `channel` and `x` always give the same value.
fn smooth_noise(seed: u32, channel: u32, x: f64) -> f64 {
    let i = x.floor();
    let f = x - i;
    let a = hash(seed, channel, i as i64);
    let b = hash(seed, channel, i as i64 + 1);
    let w = 0.5 - 0.5 * (std::f64::consts::PI * f).cos();
    a + (b - a) * w
}

/// A random value in [−1, 1) for a knot (SplitMix64 finalizer).
pub(crate) fn hash(seed: u32, channel: u32, i: i64) -> f64 {
    let mut z = (u64::from(seed) << 32 | u64::from(channel))
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(i as u64);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drift_is_smooth_and_bounded() {
        let mut previous = smooth_noise(7, 1, 0.0);
        for k in 1..10_000 {
            let v = smooth_noise(7, 1, k as f64 * 0.001);
            assert!((-1.0..1.0).contains(&v));
            // A 1 ms step (at a 1 s drift period) moves the curve by very little.
            assert!((v - previous).abs() < 0.01, "jump at {k}");
            previous = v;
        }
        // Different curves for different channels.
        assert_ne!(smooth_noise(7, 1, 0.5), smooth_noise(7, 2, 0.5));
    }

    #[test]
    fn strokes_vary_within_bounds_and_exactly_without_humanizing() {
        let mut hand = Hand::new(1.0, 3);
        let strokes: Vec<Stroke> = (0..500)
            .map(|i| hand.stroke(i as f64 * 0.25, 0.65))
            .collect();
        for s in &strokes {
            assert!((s.timing - hand.offset()).abs() <= LOOSE * 0.0045 + 1e-9);
            assert!((0.89..=1.11).contains(&s.velocity));
            assert!((0.86..=1.14).contains(&s.touch.position));
            assert!((0.0..=1.0).contains(&s.touch.depth));
        }
        let spread = |f: fn(&Stroke) -> f64| {
            let values: Vec<f64> = strokes.iter().map(f).collect();
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64).sqrt()
        };
        // Things really vary.
        assert!(spread(|s| s.timing) > 0.0025);
        assert!(spread(|s| f64::from(s.touch.position)) > 0.02);
        assert!(spread(|s| f64::from(s.touch.angle)) > 1.5);

        let mut exact = Hand::new(0.0, 3);
        assert_eq!(exact.stroke(1.0, 0.65), Stroke::EXACT);
        assert_eq!(exact.finger(&Stroke::EXACT), Stroke::EXACT);
        assert_eq!(exact.offset(), 0.0);
        assert_eq!(exact.pressure(1.0, 2), 0.0);
    }

    #[test]
    fn the_amount_scales_the_same_performance() {
        let strokes = |amount: f64| {
            let mut hand = Hand::new(amount, 9);
            (0..50)
                .map(|i| hand.stroke(i as f64 * 0.3, 0.65))
                .collect::<Vec<_>>()
        };
        let (full, half) = (strokes(1.0), strokes(0.5));
        for (f, h) in full.iter().zip(&half) {
            assert!((h.timing - f.timing / 2.0).abs() < 1e-12);
            let half_way = 1.0 + (f64::from(f.velocity) - 1.0) / 2.0;
            assert!((f64::from(h.velocity) - half_way).abs() < 1e-5);
        }
        // Each player sits somewhere of their own, within ±7.5 ms, for the whole song.
        let offsets: Vec<f64> = (1..200).map(|seed| Hand::new(1.0, seed).offset()).collect();
        assert!(offsets.iter().all(|o| o.abs() <= SITS));
        let apart = offsets.windows(2).map(|w| (w[0] - w[1]).abs()).sum::<f64>()
            / (offsets.len() - 1) as f64;
        assert!((0.004..0.006).contains(&apart), "{apart}");
    }
}

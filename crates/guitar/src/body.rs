// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The body of an acoustic guitar (#344): what turns the strings' pull on the bridge into
//! sound.
//!
//! An acoustic guitar has no pickup. The string drives the bridge with a force proportional to
//! its slope there; the top plate, the air in the box (through the sound hole) and the back
//! answer with their resonances and radiate. Below about 1 kHz that response is a handful of
//! separate modes: the air mode A0 near 100 Hz, the top's first mode T(1,1) near 190–230 Hz
//! (the two coupled, so both peaks are strong), then plate modes up to about 800 Hz. Above it
//! the modes crowd together into a broad, bumpy response that rolls off in the treble
//! (knowledge/guitar-physical-model.md, "Acoustic guitars").
//!
//! The model is a filter bank, the method #344 chose: a chain of resonant peaks at the
//! measured mode frequencies, plus broad bands for the dense treble, a highpass for the box's
//! roll-off below the air mode and a lowpass for the top's treble. Each peak rings for as long
//! as its mode would (its Q), so a note's attack excites the body's own short ring. It costs a
//! dozen biquads per track, not per string: the strings' bridge forces add up first.

use crate::dsp::Biquad;

/// Which body (and strings) an acoustic guitar has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    /// A dreadnought-sized steel-string guitar with bronze strings.
    Steel,
    /// A classical guitar with nylon strings: a lighter top, softer and darker.
    Nylon,
}

/// One band of the body's response: frequency (Hz), Q, gain (dB).
type Band = (f64, f64, f64);

/// The steel-string body. Mode frequencies after Russell's modal analysis of a steel-string
/// folk guitar (103, 188, 203, 262, 315, 385, 481, 749 Hz) and the coupled A0/T(1,1) pair
/// of bridge-admittance measurements (≈ 100 and 200–230 Hz); the Qs, gains and treble bands
/// are judgement, to be tuned by ear (#344).
const STEEL: [Band; 12] = [
    (102.0, 18.0, 9.0),
    (190.0, 22.0, 10.0),
    (225.0, 26.0, 5.0),
    (262.0, 28.0, 4.0),
    (315.0, 28.0, 3.0),
    (385.0, 30.0, 2.0),
    (481.0, 30.0, 3.0),
    (580.0, 26.0, 2.0),
    (749.0, 24.0, 3.0),
    (1200.0, 2.0, 4.0),
    (2700.0, 1.0, 10.0),
    (5000.0, 1.2, 7.0),
];

/// The classical body: A0 a little lower, T(1,1) near 200 Hz, a second top mode near
/// 250–300 Hz; fewer strong plate modes and less treble than the steel-string body.
const NYLON: [Band; 12] = [
    (98.0, 16.0, 9.0),
    (200.0, 20.0, 9.0),
    (245.0, 22.0, 4.0),
    (290.0, 24.0, 3.0),
    (390.0, 24.0, 2.0),
    (460.0, 24.0, 2.0),
    (540.0, 22.0, 2.0),
    (680.0, 20.0, 1.5),
    (850.0, 18.0, 1.5),
    (1400.0, 2.0, 3.0),
    (2800.0, 1.2, 6.0),
    (4500.0, 1.2, 5.0),
];

/// The body's response as a filter: bridge force in, sound out.
#[derive(Clone, Debug)]
pub struct BodyFilter {
    bands: [Biquad; 12],
    highpass: Biquad,
    /// The "air": a high shelf for the sparkle a microphone near the sound hole hears.
    air: Biquad,
    lowpass: Biquad,
    /// The force above ~1 kHz, which the dense part of the body takes.
    split: Biquad,
    dense: Dense,
    /// How much of the force above the split still reaches the output directly.
    direct: f32,
    gain: f32,
}

impl BodyFilter {
    pub fn new(body: Body, fs: f64) -> BodyFilter {
        let (bands, highpass, air, lowpass, gain) = match body {
            // Below the air mode the box radiates little (12 dB per octave). The owner asked
            // for a crystal-clear, present treble (2026-12-18): presence bands near 3 and
            // 5 kHz and an air shelf, the classical guitar a little softer.
            Body::Steel => (&STEEL, 80.0, (8000.0, 6.0), 18000.0f64, STEEL_GAIN),
            Body::Nylon => (&NYLON, 75.0, (7000.0, 4.0), 13000.0, NYLON_GAIN),
        };
        let nyquist = 0.45 * fs;
        BodyFilter {
            bands: bands.map(|(f, q, db)| Biquad::peak(fs, f.min(nyquist), q, db)),
            highpass: Biquad::highpass(fs, highpass, 0.8),
            air: Biquad::high_shelf(fs, air.0, air.1),
            lowpass: Biquad::lowpass(fs, lowpass.min(nyquist), 0.7),
            split: Biquad::highpass(fs, SPLIT, 0.7),
            dense: Dense::new(fs),
            direct: DIRECT,
            gain,
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        // Above about 1 kHz a body has hundreds of modes, a few tens of hertz apart and
        // overlapping: each pluck's sharp corner sets them all ringing for a few tens of
        // milliseconds, which blurs the click it makes once per period at the bridge into a
        // steady treble. Most of the treble goes through that dense part; the separate low
        // modes and the treble bands shape all of it.
        let high = self.split.process(x);
        let x = x - (1.0 - self.direct) * high + DENSE_LEVEL * self.dense.process(high);
        let mut y = self.highpass.process(x);
        for band in &mut self.bands {
            y = band.process(y);
        }
        self.gain * self.lowpass.process(self.air.process(y))
    }
}

/// Where the dense part of the body takes over (Hz).
const SPLIT: f64 = 900.0;
/// Share of the treble that reaches the output without the dense modes.
const DIRECT: f32 = 0.3;
/// Level of the dense part, so the treble keeps about its level (measured on the
/// `tonecheck acoustic` demo, 2026-12-17: long-term spectrum within ~2 dB of the body
/// without it from 1 to 5 kHz, 3–5 dB lower above 6 kHz).
const DENSE_LEVEL: f32 = 0.55;

/// The dense, overlapping modes of the body above ~1 kHz, as their sum behaves: a small
/// feedback delay network (eight delay lines, a Hadamard mix, damping in each line) whose
/// echo density is that of a mode every ~30 Hz, decaying in ~45 ms at 2 kHz and ~20 ms at
/// 6 kHz (a body mode's Q of about 40: T60 ≈ 2.2·Q / (π·f)). A statistical model of the
/// body's treble, not its measured modes (knowledge/acoustic-guitar-body.md).
#[derive(Clone, Debug)]
struct Dense {
    lines: [Vec<f32>; 8],
    pos: [usize; 8],
    /// Per line: one-pole damping `y = b·x + a·y[n-1]` and its state.
    damping: [(f32, f32, f32); 8],
}

/// Delay lengths in milliseconds: mutually prime in samples at the usual rates, spread so
/// their echoes don't line up.
const DENSE_MS: [f64; 8] = [1.31, 1.73, 2.29, 2.83, 3.41, 4.07, 4.69, 5.37];
/// Decay (s, to −60 dB) at low and at high frequencies.
const DENSE_T60_LOW: f64 = 0.06;
const DENSE_T60_HIGH: f64 = 0.03;

impl Dense {
    fn new(fs: f64) -> Dense {
        let lines = DENSE_MS.map(|ms| vec![0.0f32; ((ms * 0.001 * fs) as usize).max(2)]);
        let damping = DENSE_MS.map(|ms| {
            let seconds = ms * 0.001;
            let low = 10f64.powf(-3.0 * seconds / DENSE_T60_LOW);
            let high = 10f64.powf(-3.0 * seconds / DENSE_T60_HIGH);
            // DC gain `low`, Nyquist gain `high`.
            let a = (low - high) / (low + high);
            ((low * (1.0 - a)) as f32, a as f32, 0.0f32)
        });
        Dense {
            lines,
            pos: [0; 8],
            damping,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let mut out = [0.0f32; 8];
        for (o, (line, &p)) in out.iter_mut().zip(self.lines.iter().zip(&self.pos)) {
            *o = line[p];
        }
        let sum = out.iter().sum::<f32>();
        // Hadamard mix of eight (unnormalized butterflies, then 1/√8).
        let mut h = out;
        let mut span = 1;
        while span < 8 {
            for i in (0..8).step_by(2 * span) {
                for j in i..i + span {
                    let (a, b) = (h[j], h[j + span]);
                    h[j] = a + b;
                    h[j + span] = a - b;
                }
            }
            span *= 2;
        }
        let norm = 1.0 / 8f32.sqrt();
        for i in 0..8 {
            let (b, a, z) = &mut self.damping[i];
            *z = *b * h[i] * norm + *a * *z;
            let line = &mut self.lines[i];
            line[self.pos[i]] = x + *z;
            self.pos[i] = (self.pos[i] + 1) % line.len();
        }
        sum * norm
    }
}

/// Output levels, so that an acoustic part comes out about as loud as the same part on the
/// electric DI (measured with `the_bodies_are_about_as_loud_as_the_electric_di`).
const STEEL_GAIN: f32 = 0.55;
const NYLON_GAIN: f32 = 0.71;

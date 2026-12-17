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
    (1200.0, 2.5, 3.0),
    (2500.0, 1.5, 6.0),
    (4500.0, 1.5, 5.0),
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
    (1400.0, 2.0, 2.0),
    (2600.0, 1.5, 3.0),
    (4000.0, 2.0, 0.0),
];

/// The body's response as a filter: bridge force in, sound out.
#[derive(Clone, Debug)]
pub struct BodyFilter {
    bands: [Biquad; 12],
    highpass: Biquad,
    lowpass: Biquad,
    gain: f32,
}

impl BodyFilter {
    pub fn new(body: Body, fs: f64) -> BodyFilter {
        let (bands, highpass, lowpass, gain) = match body {
            // Below the air mode the box radiates little (12 dB per octave); the top's
            // response falls above a few kHz, a steel-string top later than a classical one.
            Body::Steel => (&STEEL, 80.0, 11000.0f64, STEEL_GAIN),
            Body::Nylon => (&NYLON, 75.0, 7000.0, NYLON_GAIN),
        };
        let nyquist = 0.45 * fs;
        BodyFilter {
            bands: bands.map(|(f, q, db)| Biquad::peak(fs, f.min(nyquist), q, db)),
            highpass: Biquad::highpass(fs, highpass, 0.8),
            lowpass: Biquad::lowpass(fs, lowpass.min(nyquist), 0.7),
            gain,
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let mut y = self.highpass.process(x);
        for band in &mut self.bands {
            y = band.process(y);
        }
        self.gain * self.lowpass.process(y)
    }
}

/// Output levels, so that an acoustic part comes out about as loud as the same part on the
/// electric DI (measured with `the_bodies_are_about_as_loud_as_the_electric_di`).
const STEEL_GAIN: f32 = 0.77;
const NYLON_GAIN: f32 = 0.98;

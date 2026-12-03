// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The passive bass/middle/treble tone stack of Fender and Marshall amps.
//!
//! Provenance: the analog transfer function is D. T. Yeh and J. O. Smith, "Discretization of
//! the '59 Fender Bassman Tone Stack", DAFx-06 (2006), a third-order filter whose
//! coefficients are polynomials in the component values and the three pot positions; it is
//! discretized with the bilinear transform. The component values per amp are those Guitarix
//! (`src/LV2/faust/tonestack.dsp`, GPL-2.0-or-later) takes from the CAPS plugin's tone stack,
//! which in turn are read off the amps' schematics. As in Guitarix, the bass pot is log-taper
//! (`exp((l − 1)·3.4)`) and the filter runs in f64 (f32 loses the coefficients to
//! cancellation). See `knowledge/dsp-amp-modelling.md`.

/// The seven parts of the tone stack (Ω, F); R1 treble pot, R2 bass pot, R3 middle pot, R4
/// slope resistor, C1 treble, C2 bass and C3 middle capacitors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Components {
    pub r1: f64,
    pub r2: f64,
    pub r3: f64,
    pub r4: f64,
    pub c1: f64,
    pub c2: f64,
    pub c3: f64,
}

const K: f64 = 1e3;
const M: f64 = 1e6;
const N: f64 = 1e-9;
const P: f64 = 1e-12;

/// '59 Bassman 5F6-A (also the bass amp's stack).
pub(crate) const BASSMAN: Components = Components {
    r1: 250.0 * K,
    r2: 1.0 * M,
    r3: 25.0 * K,
    r4: 56.0 * K,
    c1: 250.0 * P,
    c2: 20.0 * N,
    c3: 20.0 * N,
};

/// '69 Twin Reverb AA270: the American clean combo.
pub(crate) const TWIN: Components = Components {
    r1: 250.0 * K,
    r2: 250.0 * K,
    r3: 10.0 * K,
    r4: 100.0 * K,
    c1: 120.0 * P,
    c2: 100.0 * N,
    c3: 47.0 * N,
};

/// JTM 45: British vintage.
pub(crate) const JTM45: Components = Components {
    r1: 250.0 * K,
    r2: 1.0 * M,
    r3: 25.0 * K,
    r4: 33.0 * K,
    c1: 270.0 * P,
    c2: 22.0 * N,
    c3: 22.0 * N,
};

/// JCM-800 2203: British high-gain stack.
pub(crate) const JCM800: Components = Components {
    r1: 220.0 * K,
    r2: 1.0 * M,
    r3: 22.0 * K,
    r4: 33.0 * K,
    c1: 470.0 * P,
    c2: 22.0 * N,
    c3: 22.0 * N,
};

/// Pot positions, 0–1 as on the amp's dial (0.5 = noon).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Knobs {
    pub bass: f64,
    pub middle: f64,
    pub treble: f64,
}

/// Coefficients `(b, a)` of the analog filter `H(s) = (b1·s + b2·s² + b3·s³) / (1 + a1·s +
/// a2·s² + a3·s³)` (Yeh and Smith).
fn analog(c: &Components, knobs: Knobs) -> ([f64; 4], [f64; 4]) {
    let Components {
        r1,
        r2,
        r3,
        r4,
        c1,
        c2,
        c3,
    } = *c;
    let t = knobs.treble.clamp(0.0, 1.0);
    let m = knobs.middle.clamp(0.0, 1.0);
    let l = ((knobs.bass.clamp(0.0, 1.0) - 1.0) * 3.4).exp();

    let b1 = t * c1 * r1 + m * c3 * r3 + l * (c1 * r2 + c2 * r2) + (c1 * r3 + c2 * r3);
    let b2 = t * (c1 * c2 * r1 * r4 + c1 * c3 * r1 * r4)
        - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
        + m * (c1 * c3 * r1 * r3 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
        + l * (c1 * c2 * r1 * r2 + c1 * c2 * r2 * r4 + c1 * c3 * r2 * r4)
        + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3)
        + (c1 * c2 * r1 * r3 + c1 * c2 * r3 * r4 + c1 * c3 * r3 * r4);
    let c123 = c1 * c2 * c3;
    let b3 = l * m * c123 * (r1 * r2 * r3 + r2 * r3 * r4)
        - m * m * c123 * (r1 * r3 * r3 + r3 * r3 * r4)
        + m * c123 * (r1 * r3 * r3 + r3 * r3 * r4)
        + t * c123 * r1 * r3 * r4
        - t * m * c123 * r1 * r3 * r4
        + t * l * c123 * r1 * r2 * r4;
    let a1 =
        (c1 * r1 + c1 * r3 + c2 * r3 + c2 * r4 + c3 * r4) + m * c3 * r3 + l * (c1 * r2 + c2 * r2);
    let a2 = m * (c1 * c3 * r1 * r3 - c2 * c3 * r3 * r4 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
        + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3)
        - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
        + l * (c1 * c2 * r2 * r4 + c1 * c2 * r1 * r2 + c1 * c3 * r2 * r4 + c2 * c3 * r2 * r4)
        + (c1 * c2 * r1 * r4
            + c1 * c3 * r1 * r4
            + c1 * c2 * r3 * r4
            + c1 * c2 * r1 * r3
            + c1 * c3 * r3 * r4
            + c2 * c3 * r3 * r4);
    let a3 = l * m * c123 * (r1 * r2 * r3 + r2 * r3 * r4)
        - m * m * c123 * (r1 * r3 * r3 + r3 * r3 * r4)
        + m * c123 * (r3 * r3 * r4 + r1 * r3 * r3 - r1 * r3 * r4)
        + l * c123 * r1 * r2 * r4
        + c123 * r1 * r3 * r4;
    ([0.0, b1, b2, b3], [1.0, a1, a2, a3])
}

/// The tone stack as a third-order digital filter (transposed direct form II, f64).
#[derive(Clone, Debug)]
pub(crate) struct ToneStack {
    b: [f64; 4],
    a: [f64; 3],
    z: [f64; 3],
}

impl ToneStack {
    pub(crate) fn new(components: &Components, knobs: Knobs, fs: f64) -> ToneStack {
        let mut stack = ToneStack {
            b: [0.0; 4],
            a: [0.0; 3],
            z: [0.0; 3],
        };
        stack.set(components, knobs, fs);
        stack
    }

    /// New pot positions: the coefficients change, the filter's state stays (no click).
    /// Allocates nothing, so it can run on the audio thread.
    pub(crate) fn set(&mut self, components: &Components, knobs: Knobs, fs: f64) {
        let (bs, as_) = analog(components, knobs);
        // Bilinear transform s = c·(1 − z⁻¹)/(1 + z⁻¹): multiply through by (1 + z⁻¹)³.
        // sᵏ·(1 + z⁻¹)³ expands to cᵏ·(1 − z⁻¹)ᵏ(1 + z⁻¹)³⁻ᵏ, whose coefficients are below.
        let c = 2.0 * fs;
        let expand = |p: [f64; 4]| -> [f64; 4] {
            const ROWS: [[f64; 4]; 4] = [
                [1.0, 3.0, 3.0, 1.0],   // (1 + z⁻¹)³
                [1.0, 1.0, -1.0, -1.0], // (1 − z⁻¹)(1 + z⁻¹)²
                [1.0, -1.0, -1.0, 1.0], // (1 − z⁻¹)²(1 + z⁻¹)
                [1.0, -3.0, 3.0, -1.0], // (1 − z⁻¹)³
            ];
            let mut out = [0.0; 4];
            let mut ck = 1.0;
            for (k, row) in ROWS.iter().enumerate() {
                for (o, r) in out.iter_mut().zip(row) {
                    *o += p[k] * ck * r;
                }
                ck *= c;
            }
            out
        };
        let num = expand(bs);
        let den = expand(as_);
        let a0 = den[0];
        self.b = num.map(|x| x / a0);
        self.a = [den[1] / a0, den[2] / a0, den[3] / a0];
    }

    #[inline]
    pub(crate) fn process(&mut self, x: f32) -> f32 {
        let x = f64::from(x);
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y + self.z[2];
        self.z[2] = self.b[3] * x - self.a[2] * y;
        // Keep decaying states out of the slow denormal range.
        for z in &mut self.z {
            if z.abs() < 1e-30 {
                *z = 0.0;
            }
        }
        y as f32
    }

    pub(crate) fn reset(&mut self) {
        self.z = [0.0; 3];
    }

    /// Magnitude of the digital filter at `hz`, for tests.
    #[cfg(test)]
    fn magnitude(&self, hz: f64, fs: f64) -> f64 {
        use realfft::num_complex::Complex;
        let w = 2.0 * std::f64::consts::PI * hz / fs;
        let zinv = Complex::new(w.cos(), -w.sin());
        let poly = |c: &[f64]| {
            c.iter()
                .rev()
                .fold(Complex::new(0.0, 0.0), |acc, &k| acc * zinv + k)
        };
        let den = [1.0, self.a[0], self.a[1], self.a[2]];
        (poly(&self.b) / poly(&den)).norm()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use realfft::num_complex::Complex;

    fn analog_magnitude(c: &Components, knobs: Knobs, hz: f64) -> f64 {
        let (b, a) = analog(c, knobs);
        let s = Complex::new(0.0, 2.0 * std::f64::consts::PI * hz);
        let poly = |k: &[f64; 4]| {
            k.iter()
                .rev()
                .fold(Complex::new(0.0, 0.0), |acc, &x| acc * s + x)
        };
        (poly(&b) / poly(&a)).norm()
    }

    /// The digital filter follows the analog one (bilinear warping aside) at every rate the
    /// amp runs at, including 8× oversampled 96 kHz, where f32 would fail.
    #[test]
    fn digital_matches_analog() {
        let knobs = Knobs {
            bass: 0.5,
            middle: 0.5,
            treble: 0.5,
        };
        for comps in [BASSMAN, TWIN, JTM45, JCM800] {
            for fs in [44_100.0, 48_000.0, 192_000.0, 768_000.0] {
                let ts = ToneStack::new(&comps, knobs, fs);
                for hz in [50.0, 200.0, 500.0, 1000.0, 3000.0] {
                    let d = 20.0 * ts.magnitude(hz, fs).log10();
                    let a = 20.0 * analog_magnitude(&comps, knobs, hz).log10();
                    assert!(
                        (d - a).abs() < 0.3,
                        "{comps:?} at {fs} Hz, {hz} Hz: {d} vs {a}"
                    );
                }
            }
        }
    }

    /// The Bassman stack at noon has its familiar mid scoop: less around 500 Hz than in the
    /// bass and treble.
    #[test]
    fn bassman_has_its_mid_scoop() {
        let knobs = Knobs {
            bass: 0.5,
            middle: 0.5,
            treble: 0.5,
        };
        let db = |hz| 20.0 * analog_magnitude(&BASSMAN, knobs, hz).log10();
        assert!(db(500.0) < db(80.0) - 3.0, "{} {}", db(500.0), db(80.0));
        assert!(db(500.0) < db(4000.0) - 3.0, "{} {}", db(500.0), db(4000.0));
        // Turning the treble up raises the treble.
        let bright = Knobs {
            treble: 1.0,
            ..knobs
        };
        let up = 20.0 * analog_magnitude(&BASSMAN, bright, 4000.0).log10();
        assert!(up > db(4000.0) + 1.0);
    }

    #[test]
    fn the_filter_is_stable_and_silent_on_silence() {
        let mut ts = ToneStack::new(
            &JCM800,
            Knobs {
                bass: 1.0,
                middle: 1.0,
                treble: 1.0,
            },
            384_000.0,
        );
        let mut y = 0.0;
        for n in 0..100_000 {
            y = ts.process(if n == 0 { 1.0 } else { 0.0 });
        }
        assert!(y.abs() < 1e-6, "{y}");
    }
}

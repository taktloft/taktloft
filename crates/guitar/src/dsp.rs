// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Small filters and helpers for the string model. Everything here is allocation-free once
//! constructed.

use std::f64::consts::PI;

/// Frequency in Hz of a MIDI pitch (fractional semitones allowed).
pub fn pitch_to_hz(pitch: f64) -> f64 {
    440.0 * ((pitch - 69.0) / 12.0).exp2()
}

/// Per-period gain that makes a sound at `f0` fall by 60 dB in `t60` seconds.
fn period_gain(f0: f64, t60: f64) -> f64 {
    10f64.powf(-3.0 / (t60.max(1e-4) * f0))
}

/// The string's loss filter, `H(z) = (b0 + b1·z⁻¹) / (1 − a·z⁻¹)` ([`Loss`]): a one-pole
/// lowpass with gain, or a shelf. Its DC gain is below 1; higher frequencies lose more per
/// round trip, so they decay faster, as on a real string.
#[derive(Clone, Copy, Debug, Default)]
pub struct LossFilter {
    b0: f32,
    b1: f32,
    a: f32,
    x1: f32,
    z: f32,
}

/// Coefficients of a [`LossFilter`]: `H(z) = (b0 + b1·z⁻¹) / (1 − a·z⁻¹)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loss {
    pub b0: f64,
    pub b1: f64,
    pub a: f64,
}

impl Loss {
    /// The one-pole lowpass `g(1−a) / (1 − a·z⁻¹)` ([`loss_coefficients`]).
    pub fn lowpass((g, a): (f64, f64)) -> Loss {
        Loss {
            b0: g * (1.0 - a),
            b1: 0.0,
            a,
        }
    }

    fn response(&self, w: f64) -> ((f64, f64), (f64, f64)) {
        let (s, c) = w.sin_cos();
        (
            (self.b0 + self.b1 * c, -self.b1 * s),
            (1.0 - self.a * c, self.a * s),
        )
    }

    /// Gain at angular frequency `w` (rad/sample).
    pub fn gain(&self, w: f64) -> f64 {
        let ((nr, ni), (dr, di)) = self.response(w);
        ((nr * nr + ni * ni) / (dr * dr + di * di)).sqrt()
    }

    /// Phase delay in samples at angular frequency `w`.
    pub fn phase_delay(&self, w: f64) -> f64 {
        let ((nr, ni), (dr, di)) = self.response(w);
        (di.atan2(dr) - ni.atan2(nr)) / w
    }
}

/// A shelf-shaped [`Loss`] for a loop of frequency `f0`: a partial at `f0` decays by 60 dB in
/// `t60` seconds; from about `corner` (Hz) up every partial decays alike, in `t60_high`
/// seconds (checked at `f_high`, where `other_high` is the gain of the rest of the loop: the
/// filter makes up for it). This is how sampled guitars decay: the decay time falls from the
/// low partials to about 1–2 kHz and then stays about level up to 11 kHz
/// (knowledge/guitar-physical-model.md, "Snarl"). A one-pole lowpass can't: fitted at two
/// points, it keeps the upper mids ringing too long and cuts the top treble.
///
/// A first-order analog shelf `(1 + s/ωz) / (1 + s/ωp)` with its corners around `corner`,
/// through the bilinear transform; its depth is corrected until the gain at `f_high` fits.
pub fn shelf_loss(
    f0: f64,
    t60: f64,
    corner: f64,
    t60_high: f64,
    f_high: f64,
    other_high: f64,
    fs: f64,
) -> Loss {
    let w0 = 2.0 * PI * f0 / fs;
    let wh = 2.0 * PI * f_high.clamp(f0 * 1.01, 0.45 * fs) / fs;
    let g0 = period_gain(f0, t60);
    // Making up for the rest of the loop would take a boost on the highest notes, which a
    // loss filter can't give: there the string's own decay is met instead.
    let string = period_gain(f0, t60_high.min(t60));
    let made_up = string / other_high.clamp(0.1, 1.0);
    let gh = if made_up < g0 {
        made_up
    } else {
        string.min(g0)
    };
    let k = |f: f64| 1.0 / (PI * f.clamp(1.0, 0.45 * fs) / fs).tan();
    let mut r = gh / g0;
    let mut loss = Loss::default();
    for _ in 0..6 {
        let (kp, kz) = (k(corner * r.sqrt()), k(corner / r.sqrt()));
        let shape = Loss {
            b0: (1.0 + kz) / (1.0 + kp),
            b1: (1.0 - kz) / (1.0 + kp),
            a: (kp - 1.0) / (kp + 1.0),
        };
        let g = g0 / shape.gain(w0);
        loss = Loss {
            b0: shape.b0 * g,
            b1: shape.b1 * g,
            ..shape
        };
        let got = loss.gain(wh) / g0;
        r = (r * (gh / g0) / got).clamp(1e-3, 1.0);
    }
    // The DC gain must stay below 1 or the loop is unstable.
    let dc = (loss.b0 + loss.b1) / (1.0 - loss.a);
    if dc > 0.99995 {
        let scale = 0.99995 / dc;
        loss.b0 *= scale;
        loss.b1 *= scale;
    }
    loss
}

/// Coefficients `(g, a)` of a [`LossFilter`] for a loop of frequency `f0`: a partial at `f0`
/// decays by 60 dB in `t60` seconds, one at `f_high` in `t60_high` seconds. `other_high` is
/// the gain the rest of the loop has at `f_high` (1 for none): the loss filter makes up for it.
pub fn loss_coefficients(
    f0: f64,
    t60: f64,
    f_high: f64,
    t60_high: f64,
    other_high: f64,
    fs: f64,
) -> (f64, f64) {
    let w0 = 2.0 * PI * f0 / fs;
    let wh = 2.0 * PI * f_high.clamp(f0 * 1.01, 0.45 * fs) / fs;
    let g0 = period_gain(f0, t60);
    let gh = (period_gain(f0, t60_high.min(t60)) / other_high.clamp(0.1, 1.0)).min(g0);
    // |H(w)|² = g²(1−a)² / (1 − 2a·cos w + a²). With r = |H(wh)| / |H(w0)| the condition
    // r²(1 − 2a·cos wh + a²) = 1 − 2a·cos w0 + a² is a quadratic in a whose roots multiply
    // to 1; the one inside (0, 1) is the filter.
    let r2 = (gh / g0).powi(2);
    let qa = r2 - 1.0;
    let qb = 2.0 * (w0.cos() - r2 * wh.cos());
    let a = if qa.abs() < 1e-12 {
        0.0
    } else {
        let disc = (qb * qb - 4.0 * qa * qa).max(0.0).sqrt();
        let (x1, x2) = ((-qb + disc) / (2.0 * qa), (-qb - disc) / (2.0 * qa));
        let a = if x1.abs() < 1.0 { x1 } else { x2 };
        a.clamp(0.0, 0.95)
    };
    let mag0 = (1.0 - a) / (1.0 - 2.0 * a * w0.cos() + a * a).sqrt();
    // The DC gain must stay below 1 or the loop is unstable.
    let g = (g0 / mag0).min(0.99995);
    (g, a)
}

impl LossFilter {
    pub fn set(&mut self, loss: Loss) {
        self.b0 = loss.b0 as f32;
        self.b1 = loss.b1 as f32;
        self.a = loss.a as f32;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.z = self.b0 * x + self.b1 * self.x1 + self.a * self.z;
        self.x1 = x;
        self.z
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.z = 0.0;
    }
}

/// Gain of [`DelayLine::read_lagrange`] at angular frequency `w` (rad/sample) for a delay
/// whose fractional part is `fraction`: Lagrange interpolation is a gentle lowpass, strongest
/// halfway between samples (−0.05 dB at 8 kHz, −0.44 dB at 12 kHz at 48 kHz). In a string's
/// loop that loss is taken once per period, so on a high string it would make the top treble
/// die fast, more on some notes than others.
pub fn lagrange_gain(fraction: f64, w: f64) -> f64 {
    let x = 2.0 + fraction.clamp(0.0, 1.0);
    let (mut re, mut im) = (0.0, 0.0);
    for k in 0..6 {
        let mut h = 1.0;
        for j in 0..6 {
            if j != k {
                h *= (x - j as f64) / (k as f64 - j as f64);
            }
        }
        re += h * (w * k as f64).cos();
        im -= h * (w * k as f64).sin();
    }
    (re * re + im * im).sqrt()
}

/// RBJ biquad, transposed direct form II.
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    pub fn lowpass(fs: f64, f: f64, q: f64) -> Biquad {
        let w = 2.0 * PI * f / fs;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha;
        Biquad::from_coefficients(
            [(1.0 - c) / 2.0 / a0, (1.0 - c) / a0, (1.0 - c) / 2.0 / a0],
            [-2.0 * c / a0, (1.0 - alpha) / a0],
        )
    }

    pub fn highpass(fs: f64, f: f64, q: f64) -> Biquad {
        let w = 2.0 * PI * f / fs;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha;
        Biquad::from_coefficients(
            [(1.0 + c) / 2.0 / a0, -(1.0 + c) / a0, (1.0 + c) / 2.0 / a0],
            [-2.0 * c / a0, (1.0 - alpha) / a0],
        )
    }

    /// Peaking EQ: `gain_db` at `f`, bandwidth set by `q`.
    pub fn peak(fs: f64, f: f64, q: f64, gain_db: f64) -> Biquad {
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * PI * f / fs;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        Biquad::from_coefficients(
            [
                (1.0 + alpha * a) / a0,
                -2.0 * c / a0,
                (1.0 - alpha * a) / a0,
            ],
            [-2.0 * c / a0, (1.0 - alpha / a) / a0],
        )
    }

    /// RBJ high shelf (slope 1): `gain_db` above about `f`.
    pub fn high_shelf(fs: f64, f: f64, gain_db: f64) -> Biquad {
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * PI * f / fs;
        let (s, c) = w.sin_cos();
        let beta = 2.0 * a.sqrt() * s / 2.0 * 2f64.sqrt();
        let a0 = (a + 1.0) - (a - 1.0) * c + beta;
        Biquad::from_coefficients(
            [
                a * ((a + 1.0) + (a - 1.0) * c + beta) / a0,
                -2.0 * a * ((a - 1.0) + (a + 1.0) * c) / a0,
                a * ((a + 1.0) + (a - 1.0) * c - beta) / a0,
            ],
            [
                2.0 * ((a - 1.0) - (a + 1.0) * c) / a0,
                ((a + 1.0) - (a - 1.0) * c - beta) / a0,
            ],
        )
    }

    fn from_coefficients(b: [f64; 3], a: [f64; 2]) -> Biquad {
        Biquad {
            b: b.map(|x| x as f32),
            a: a.map(|x| x as f32),
            z: [0.0; 2],
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// One-pole DC blocker, `y = x − x[n-1] + r·y[n-1]`.
#[derive(Clone, Copy, Debug)]
pub struct DcBlocker {
    r: f32,
    x1: f32,
    y1: f32,
}

impl DcBlocker {
    /// Corner frequency `f` in Hz.
    pub fn new(fs: f64, f: f64) -> DcBlocker {
        DcBlocker {
            r: (1.0 - 2.0 * PI * f / fs) as f32,
            x1: 0.0,
            y1: 0.0,
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
}

/// A delay line with a power-of-two length, read at fractional delays.
#[derive(Clone, Debug)]
pub struct DelayLine {
    buf: Vec<f32>,
    mask: usize,
    /// Index the next sample is written to.
    write: usize,
}

impl DelayLine {
    /// A line that can delay by at least `max_delay` samples.
    pub fn new(max_delay: usize) -> DelayLine {
        let len = (max_delay + 8).next_power_of_two();
        DelayLine {
            buf: vec![0.0; len],
            mask: len - 1,
            write: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.buf.len() - 8
    }

    pub fn clear(&mut self) {
        self.buf.fill(0.0);
    }

    #[inline]
    pub fn push(&mut self, x: f32) {
        self.buf[self.write] = x;
        self.write = (self.write + 1) & self.mask;
    }

    /// The sample written `n` pushes ago (`n` = 1: the latest).
    #[inline]
    fn at(&self, n: usize) -> f32 {
        self.buf[self.write.wrapping_sub(n) & self.mask]
    }

    /// Fifth-order Lagrange interpolation at `delay` ≥ 3 samples before the next write
    /// (`delay` = 1 would be the latest sample). Smooth under modulation, which bends and
    /// vibrato need. It rolls off the top a little ([`lagrange_gain`]): 0.05 dB at 8 kHz
    /// halfway between samples, where third order lost 0.23 dB, which on a high string,
    /// taken once per period, cut the top treble's ring to well under a second.
    #[inline]
    pub fn read_lagrange(&self, delay: f32) -> f32 {
        let delay = delay.max(3.0);
        let base = delay as usize - 2;
        let x = delay - base as f32; // in [2, 3)
        let (a, b, c, d, e, f) = (x, x - 1.0, x - 2.0, x - 3.0, x - 4.0, x - 5.0);
        let (ab, de, ef) = (a * b, d * e, e * f);
        let h0 = -b * c * d * ef / 120.0;
        let h1 = a * c * d * ef / 24.0;
        let h2 = -ab * d * ef / 12.0;
        let h3 = ab * c * ef / 12.0;
        let h4 = -ab * c * d * f / 24.0;
        let h5 = ab * c * de / 120.0;
        h0 * self.at(base)
            + h1 * self.at(base + 1)
            + h2 * self.at(base + 2)
            + h3 * self.at(base + 3)
            + h4 * self.at(base + 4)
            + h5 * self.at(base + 5)
    }

    /// Linear interpolation at `delay` ≥ 1 samples.
    #[inline]
    pub fn read_linear(&self, delay: f32) -> f32 {
        let delay = delay.max(1.0);
        let i = delay as usize;
        let f = delay - i as f32;
        self.at(i) * (1.0 - f) + self.at(i + 1) * f
    }
}

/// xorshift32: deterministic noise for excitations and humanizing, no allocation.
#[derive(Clone, Copy, Debug)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng(seed.max(1))
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Uniform in [−1, 1).
    #[inline]
    pub fn bipolar(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loss_filter_meets_both_decay_times() {
        let fs = 48000.0;
        for &(f0, t60, t60h) in &[(82.4, 10.0, 0.4), (329.6, 4.0, 0.8), (1318.5, 1.5, 0.6)] {
            let fh = 4000.0;
            let (g, a) = loss_coefficients(f0, t60, fh, t60h, 1.0, fs);
            let mag = |f: f64| {
                let w = 2.0 * PI * f / fs;
                g * (1.0 - a) / (1.0 - 2.0 * a * w.cos() + a * a).sqrt()
            };
            let t = |f: f64| -3.0 / (f0 * mag(f).log10());
            assert!((t(f0) - t60).abs() / t60 < 0.01, "{f0}: {}", t(f0));
            assert!((t(fh) - t60h).abs() / t60h < 0.02, "{f0}: {}", t(fh));
        }
    }

    #[test]
    fn shelf_loss_levels_the_treble_decay_off() {
        let fs = 48000.0;
        for &(f0, t60, t60h) in &[(82.4, 10.0, 0.6), (196.0, 7.0, 1.0), (329.6, 6.0, 1.8)] {
            let loss = shelf_loss(f0, t60, 2000.0, t60h, 8000.0, 1.0, fs);
            let t = |f: f64| -3.0 / (f0 * loss.gain(2.0 * PI * f / fs).log10());
            assert!((t(f0) - t60).abs() / t60 < 0.01, "{f0}: {}", t(f0));
            assert!(
                (t(8000.0) - t60h).abs() / t60h < 0.02,
                "{f0}: {}",
                t(8000.0)
            );
            // Level above the corner (a lowpass would halve it again by 16 kHz) ...
            assert!(t(16000.0) > 0.85 * t60h, "{f0}: {}", t(16000.0));
            // ... falling through the upper mids, not after them.
            assert!(t(2000.0) < 3.0 * t60h, "{f0}: {}", t(2000.0));
            assert!(t(400.0) > 0.5 * t60, "{f0}: {}", t(400.0));
            assert!(loss.a.abs() < 1.0 && (loss.b0 + loss.b1) / (1.0 - loss.a) < 1.0);
        }
    }

    #[test]
    fn lagrange_reads_integer_delays_exactly() {
        let mut line = DelayLine::new(64);
        for i in 0..40 {
            line.push(i as f32);
        }
        // The latest sample (39) is delay 1, so delay 5 is 35.
        assert!((line.read_lagrange(5.0) - 35.0).abs() < 1e-4);
        assert!((line.read_lagrange(5.5) - 34.5).abs() < 1e-4);
        assert!((line.read_linear(3.25) - 36.75).abs() < 1e-4);
    }
}

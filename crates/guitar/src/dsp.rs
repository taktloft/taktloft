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

/// The string's loss filter: a one-pole lowpass with gain, `y = b0·x + a·y[n-1]`, i.e.
/// `H(z) = g(1−a) / (1 − a z⁻¹)`. Its DC gain is `g`; higher frequencies lose more per
/// round trip, so they decay faster, as on a real string.
#[derive(Clone, Copy, Debug, Default)]
pub struct LossFilter {
    b0: f32,
    a: f32,
    z: f32,
}

/// Coefficients `(g, a)` of a [`LossFilter`] for a loop of frequency `f0`: a partial at `f0`
/// decays by 60 dB in `t60` seconds, one at `f_high` in `t60_high` seconds.
pub fn loss_coefficients(f0: f64, t60: f64, f_high: f64, t60_high: f64, fs: f64) -> (f64, f64) {
    let w0 = 2.0 * PI * f0 / fs;
    let wh = 2.0 * PI * f_high.clamp(f0 * 1.01, 0.45 * fs) / fs;
    let g0 = period_gain(f0, t60);
    let gh = period_gain(f0, t60_high.min(t60));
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

/// Phase delay in samples of a [`LossFilter`] with pole `a` at angular frequency `w`.
pub fn loss_phase_delay(a: f64, w: f64) -> f64 {
    (a * w.sin()).atan2(1.0 - a * w.cos()) / w
}

impl LossFilter {
    pub fn set(&mut self, g: f64, a: f64) {
        self.b0 = (g * (1.0 - a)) as f32;
        self.a = a as f32;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.z = self.b0 * x + self.a * self.z;
        self.z
    }

    pub fn reset(&mut self) {
        self.z = 0.0;
    }
}

/// A chain of identical first-order allpasses `(c + z⁻¹) / (1 + c·z⁻¹)`: with `c < 0`,
/// low frequencies are delayed more than high ones, so the upper partials of the loop come
/// out sharp, like on a stiff string (inharmonicity).
#[derive(Clone, Copy, Debug, Default)]
pub struct Dispersion {
    c: f32,
    /// Per stage: previous input and previous output.
    state: [(f32, f32); DISPERSION_STAGES],
}

pub const DISPERSION_STAGES: usize = 2;

/// Phase delay in samples of one allpass stage with coefficient `c` at angular frequency `w`.
pub fn allpass_phase_delay(c: f64, w: f64) -> f64 {
    let (s, co) = w.sin_cos();
    // arg((c + e^{−jw}) / (1 + c·e^{−jw}))
    let phase = (-s).atan2(c + co) - (-c * s).atan2(1.0 + c * co);
    -phase / w
}

impl Dispersion {
    pub fn set(&mut self, c: f64) {
        self.c = c as f32;
    }

    pub fn reset(&mut self) {
        self.state = Default::default();
    }

    #[inline]
    pub fn process(&mut self, mut x: f32) -> f32 {
        let c = self.c;
        for (x1, y1) in &mut self.state {
            let y = c * x + *x1 - c * *y1;
            *x1 = x;
            *y1 = y;
            x = y;
        }
        x
    }
}

/// Fits the dispersion coefficient so that partial `k` of a loop at `f0` lands where a stiff
/// string with inharmonicity `b` puts it: `f_k = k·f0·√(1 + b·k²) / √(1 + b)`. `fixed` is
/// the loop's delay excluding the allpasses, as a function of angular frequency.
pub fn fit_dispersion(f0: f64, b: f64, fs: f64, loop_delay: impl Fn(f64) -> f64) -> f64 {
    if b <= 0.0 {
        return 0.0;
    }
    let w0 = 2.0 * PI * f0 / fs;
    // The partial to match: around 2.5 kHz, where inharmonicity is audible, below 0.4·fs.
    let k = ((2500.0 / f0).round()).clamp(2.0, 40.0);
    let wk = w0 * k * ((1.0 + b * k * k) / (1.0 + b)).sqrt();
    if wk >= 0.8 * PI {
        return 0.0;
    }
    let stages = DISPERSION_STAGES as f64;
    // Phase error at partial k for coefficient c, with the loop tuned to f0.
    let error = |c: f64| {
        let d = 2.0 * PI / w0 - loop_delay(w0) - stages * allpass_phase_delay(c, w0);
        wk * (d + loop_delay(wk) + stages * allpass_phase_delay(c, wk)) - 2.0 * PI * k
    };
    // error(0) > 0 for a sharpened partial target (it needs less delay); more negative c
    // lowers it. Bisection on c in (−0.9, 0].
    let (mut lo, mut hi) = (-0.9, 0.0);
    if error(lo) > 0.0 {
        return lo;
    }
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if error(mid) > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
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

    /// Third-order Lagrange interpolation at `delay` ≥ 2 samples before the next write
    /// (`delay` = 1 would be the latest sample). Smooth under modulation, which bends and
    /// vibrato need; it rolls off the top octave slightly, which a string does anyway.
    #[inline]
    pub fn read_lagrange(&self, delay: f32) -> f32 {
        let delay = delay.max(2.0);
        let base = delay as usize - 1;
        let d = delay - base as f32; // in [1, 2)
        let (dm1, dm2, dm3) = (d - 1.0, d - 2.0, d - 3.0);
        let h0 = -dm1 * dm2 * dm3 / 6.0;
        let h1 = d * dm2 * dm3 / 2.0;
        let h2 = -d * dm1 * dm3 / 2.0;
        let h3 = d * dm1 * dm2 / 6.0;
        h0 * self.at(base)
            + h1 * self.at(base + 1)
            + h2 * self.at(base + 2)
            + h3 * self.at(base + 3)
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
            let (g, a) = loss_coefficients(f0, t60, fh, t60h, fs);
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
    fn allpass_phase_delay_at_dc_is_known() {
        let c: f64 = -0.5;
        let expected = (1.0 - c) / (1.0 + c);
        assert!((allpass_phase_delay(c, 1e-4) - expected).abs() < 1e-3);
        assert!((allpass_phase_delay(0.0, 1.0) - 1.0).abs() < 1e-9);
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

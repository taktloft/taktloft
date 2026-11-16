// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Oversampling around the amp's nonlinear stages: a polyphase interpolator and decimator
//! with the same linear-phase lowpass (Kaiser-windowed sinc).
//!
//! The lowpass is centred on the base rate's Nyquist frequency. Its passband reaches 20 kHz
//! (at most 42 % of the base rate) and its stopband starts where aliases would fold back into
//! that passband, at the base rate minus the passband edge; between the two lie only
//! frequencies above 20 kHz. The stopband attenuation is about 90 dB.

use std::f64::consts::PI;

/// The largest oversampling factor.
pub(crate) const MAX_FACTOR: usize = 8;

/// Stopband attenuation the filter is designed for (dB).
const ATTENUATION: f64 = 90.0;

pub(crate) struct Oversampler {
    factor: usize,
    /// Taps per phase of the interpolator (`K`); the filter has `factor·K` taps.
    taps: usize,
    /// Interpolator: for each phase, its `K` coefficients in the order of `up_history`.
    up_phases: Vec<f32>,
    /// The last `K` input samples, twice (so the newest `K` are always one slice).
    up_history: Vec<f32>,
    up_pos: usize,
    /// Decimator: all `factor·K` coefficients in the order of `down_history`.
    down_taps: Vec<f32>,
    down_history: Vec<f32>,
    down_pos: usize,
}

/// Zeroth-order modified Bessel function of the first kind (series).
pub(crate) fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let q = x * x / 4.0;
    for k in 1..50 {
        term *= q / (k * k) as f64;
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

impl Oversampler {
    /// `factor` is 1, 2, 4 or 8; `fs` the base rate.
    pub(crate) fn new(factor: usize, fs: f64) -> Oversampler {
        let factor = factor.clamp(1, MAX_FACTOR);
        if factor == 1 {
            return Oversampler {
                factor,
                taps: 0,
                up_phases: Vec::new(),
                up_history: Vec::new(),
                up_pos: 0,
                down_taps: Vec::new(),
                down_history: Vec::new(),
                down_pos: 0,
            };
        }
        let pass = (0.42 * fs).min(20_000.0);
        let transition = fs - 2.0 * pass;
        // Kaiser's estimate of the length for this attenuation and transition width.
        let beta = 0.1102 * (ATTENUATION - 8.7);
        let per_phase = (ATTENUATION - 8.0) * fs / (2.285 * 2.0 * PI * transition);
        let taps = (per_phase.ceil() as usize).max(8);
        let n = factor * taps;
        // Lowpass at the base Nyquist frequency, in cycles per oversampled sample.
        let cutoff = 0.5 / factor as f64;
        let centre = (n - 1) as f64 / 2.0;
        let mut h: Vec<f64> = (0..n)
            .map(|i| {
                let t = i as f64 - centre;
                let sinc = if t == 0.0 {
                    2.0 * cutoff
                } else {
                    (2.0 * PI * cutoff * t).sin() / (PI * t)
                };
                let r = t / centre;
                let window = bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / bessel_i0(beta);
                sinc * window
            })
            .collect();
        let sum: f64 = h.iter().sum();
        for x in &mut h {
            *x /= sum;
        }
        // Interpolator: phase p uses h[p + k·factor] on the input k samples ago, scaled by
        // `factor` (zero-stuffing leaves 1/factor of the level). History runs oldest first.
        let mut up_phases = Vec::with_capacity(n);
        for p in 0..factor {
            for j in 0..taps {
                let k = taps - 1 - j;
                up_phases.push((h[p + k * factor] * factor as f64) as f32);
            }
        }
        let down_taps = (0..n).map(|j| h[n - 1 - j] as f32).collect();
        Oversampler {
            factor,
            taps,
            up_phases,
            up_history: vec![0.0; 2 * taps],
            up_pos: 0,
            down_taps,
            down_history: vec![0.0; 2 * n],
            down_pos: 0,
        }
    }

    pub(crate) fn factor(&self) -> usize {
        self.factor
    }

    /// Latency of the interpolator and decimator together, in base-rate samples. Each
    /// filter delays by `(N − 1)/2` oversampled samples (`N = factor·K` taps), and the
    /// decimator's output belongs to the last of the `factor` samples it took, so the total
    /// is exactly `K − 1`.
    pub(crate) fn latency(&self) -> usize {
        self.taps.saturating_sub(1)
    }

    /// One base-rate sample in, `factor` oversampled samples out (into `out[..factor]`).
    #[inline]
    pub(crate) fn up(&mut self, x: f32, out: &mut [f32; MAX_FACTOR]) {
        if self.factor == 1 {
            out[0] = x;
            return;
        }
        let k = self.taps;
        self.up_history[self.up_pos] = x;
        self.up_history[self.up_pos + k] = x;
        self.up_pos = (self.up_pos + 1) % k;
        let recent = &self.up_history[self.up_pos..self.up_pos + k];
        for (o, phase) in out.iter_mut().zip(self.up_phases.chunks_exact(k)) {
            *o = dot(phase, recent);
        }
    }

    /// `factor` oversampled samples in, one base-rate sample out.
    #[inline]
    pub(crate) fn down(&mut self, input: &[f32]) -> f32 {
        if self.factor == 1 {
            return input[0];
        }
        let n = self.down_taps.len();
        for &x in &input[..self.factor] {
            self.down_history[self.down_pos] = x;
            self.down_history[self.down_pos + n] = x;
            self.down_pos = (self.down_pos + 1) % n;
        }
        dot(
            &self.down_taps,
            &self.down_history[self.down_pos..self.down_pos + n],
        )
    }

    pub(crate) fn reset(&mut self) {
        self.up_history.fill(0.0);
        self.down_history.fill(0.0);
    }
}

/// Dot product in four independent sums (lets the compiler vectorize it).
#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut acc = [0.0f32; 4];
    let chunks = a.len() / 4 * 4;
    let (qa, _) = a[..chunks].as_chunks::<4>();
    let (qb, _) = b[..chunks].as_chunks::<4>();
    for (ca, cb) in qa.iter().zip(qb) {
        for i in 0..4 {
            acc[i] += ca[i] * cb[i];
        }
    }
    let mut sum = (acc[0] + acc[1]) + (acc[2] + acc[3]);
    for (x, y) in a[chunks..].iter().zip(&b[chunks..]) {
        sum += x * y;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f64, fs: f64, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (2.0 * PI * hz * i as f64 / fs).sin() as f32)
            .collect()
    }

    /// Up and straight back down: a 1 kHz and a 15 kHz sine come out unchanged, delayed by
    /// the reported latency.
    #[test]
    fn round_trip_is_transparent() {
        for (factor, fs) in [(2, 48_000.0), (4, 48_000.0), (8, 44_100.0), (2, 96_000.0)] {
            let mut os = Oversampler::new(factor, fs);
            let latency = os.latency();
            for hz in [1000.0, 15_000.0] {
                os.reset();
                let x = sine(hz, fs, 4000);
                let mut buf = [0.0; MAX_FACTOR];
                let y: Vec<f32> = x
                    .iter()
                    .map(|&s| {
                        os.up(s, &mut buf);
                        os.down(&buf[..factor])
                    })
                    .collect();
                let err = (1000..3000)
                    .map(|i| (y[i + latency] - x[i]).abs())
                    .fold(0.0f32, f32::max);
                assert!(err < 0.02, "{factor}× at {fs}: {hz} Hz off by {err}");
            }
        }
    }

    /// The stopband: an oversampled tone between the base rate's Nyquist frequency and its
    /// image of 20 kHz is removed by the decimator.
    #[test]
    fn decimator_rejects_what_would_alias() {
        let fs = 48_000.0;
        let factor = 4;
        let mut os = Oversampler::new(factor, fs);
        // 30 kHz would fold to 18 kHz.
        let x = sine(30_000.0, fs * factor as f64, 4 * 4000);
        let y: Vec<f32> = x.chunks(factor).map(|c| os.down(c)).collect();
        let peak = y[500..].iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak < 1e-3, "{peak}");
    }
}

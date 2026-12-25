// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The spectrum of the last second or so, and what one decaying partial looks like in it.

use std::f64::consts::PI;
use std::sync::Arc;

use realfft::num_complex::Complex64;
use realfft::{RealFftPlanner, RealToComplex};

/// Points of the transform: more than the longest window, so that a peak has several.
const SIZE: usize = 16_384;

pub(crate) struct Transform {
    fft: Arc<dyn RealToComplex<f64>>,
    input: Vec<f64>,
    scratch: Vec<Complex64>,
    rate: f64,
}

/// A window's spectrum, scaled so that a steady tone's peak is its amplitude, with phases
/// counted from the middle of the window.
pub(crate) struct Spectrum {
    pub(crate) bins: Vec<Complex64>,
    /// Hertz from one bin to the next.
    pub(crate) step: f64,
    /// The window's length in seconds.
    pub(crate) seconds: f64,
}

impl Transform {
    pub(crate) fn new(rate: f64) -> Transform {
        let fft = RealFftPlanner::<f64>::new().plan_fft_forward(SIZE);
        Transform {
            input: fft.make_input_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
            rate,
        }
    }

    /// The spectrum of `samples` under a Hann window. Longer than the transform: of its end.
    pub(crate) fn of(&mut self, samples: &[f32]) -> Spectrum {
        let samples = &samples[samples.len().saturating_sub(SIZE)..];
        let length = samples.len().max(1) as f64;
        self.input.fill(0.0);
        for (n, (to, &x)) in self.input.iter_mut().zip(samples).enumerate() {
            let window = 0.5 - 0.5 * (2.0 * PI * (n as f64 + 0.5) / length).cos();
            *to = f64::from(x) * window * 4.0 / length;
        }
        let mut bins = self.fft.make_output_vec();
        let done = self
            .fft
            .process_with_scratch(&mut self.input, &mut bins, &mut self.scratch);
        debug_assert!(done.is_ok(), "the buffers are the transform's own");
        let middle = (length - 1.0) / 2.0;
        for (m, bin) in bins.iter_mut().enumerate() {
            *bin *= Complex64::cis(2.0 * PI * m as f64 * middle / SIZE as f64);
        }
        Spectrum {
            bins,
            step: self.rate / SIZE as f64,
            seconds: length / self.rate,
        }
    }
}

/// What a tone `offset` hertz above a bin that fades by `decay` (1/s, of its amplitude) puts
/// into that bin, for an amplitude of 1 in the middle of the window, and the derivative of
/// that by the complex frequency `2πj·offset − decay`. The window's transform in closed form.
pub(crate) fn tone(offset: f64, decay: f64, seconds: f64) -> (Complex64, Complex64) {
    let half = seconds / 2.0;
    let mut u = Complex64::new(-decay * half, 2.0 * PI * offset * half);
    // The formula is 0/0 at the middle of the peak and one bin beside it.
    for hole in [0.0, PI, -PI] {
        let from = u - Complex64::new(0.0, hole);
        if from.norm() < 1e-4 {
            u = Complex64::new(1e-4, hole);
        }
    }
    let below = u * (u * u + PI * PI);
    let slope = 3.0 * u * u + PI * PI;
    let (sinh, cosh) = (u.sinh(), u.cosh());
    let value = sinh / below;
    let derivative = cosh / below - sinh * slope / (below * below);
    (value * PI * PI, derivative * PI * PI * half)
}

impl Spectrum {
    /// The bin nearest to `hz`.
    pub(crate) fn bin(&self, hz: f64) -> usize {
        ((hz / self.step).round().max(0.0) as usize).min(self.bins.len() - 1)
    }
}

/// The level of the noise between the tones, per bin: the median around it, which partials
/// don't move as long as they fill less than half of the bins there.
pub(crate) fn noise_floor(magnitudes: &[f64], step: f64) -> Vec<f64> {
    const BAND: f64 = 150.0;
    let width = ((BAND / step) as usize).max(8);
    let mut floors = Vec::new();
    let mut sorted = Vec::with_capacity(width);
    for band in magnitudes.chunks(width) {
        sorted.clear();
        sorted.extend_from_slice(band);
        let middle = sorted.len() / 2;
        let (_, median, _) = sorted.select_nth_unstable_by(middle, f64::total_cmp);
        floors.push(*median);
    }
    let at = |m: usize| {
        let place = m as f64 / width as f64 - 0.5;
        let left = place.floor().max(0.0) as usize;
        let last = floors.len() - 1;
        let part = (place - left as f64).clamp(0.0, 1.0);
        floors[left.min(last)] * (1.0 - part) + floors[(left + 1).min(last)] * part
    };
    (0..magnitudes.len()).map(at).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_is_what_the_transform_sees() {
        let rate = 6000.0;
        let mut transform = Transform::new(rate);
        for (hz, decay, length) in [(82.4, 0.0, 6000), (146.9, 4.0, 3001), (330.2, 12.0, 1801)] {
            let middle = (f64::from(length) - 1.0) / 2.0;
            let samples: Vec<f32> = (0..length)
                .map(|n| {
                    let t = (f64::from(n) - middle) / rate;
                    ((2.0 * PI * hz * t + 0.7).cos() * (-decay * t).exp()) as f32
                })
                .collect();
            let seen = transform.of(&samples);
            let near = seen.bin(hz);
            for m in near - 12..near + 12 {
                let offset = hz - m as f64 * seen.step;
                let (value, slope) = tone(offset, decay, seen.seconds);
                let expected = value * Complex64::cis(0.7);
                assert!((seen.bins[m] - expected).norm() < 2e-3, "{hz} bin {m}");
                let moved = tone(offset + 1e-4, decay, seen.seconds).0;
                let numeric = (moved - value) / Complex64::new(0.0, 2.0 * PI * 1e-4);
                assert!((numeric - slope).norm() < 1e-3, "{hz} bin {m} slope");
            }
        }
    }

    #[test]
    fn the_floor_is_the_noise_not_the_tones() {
        let mut magnitudes = vec![1.0; 4000];
        for tone in (100..4000).step_by(200) {
            magnitudes[tone - 4..tone + 4].fill(500.0);
        }
        assert!(noise_floor(&magnitudes, 0.4).iter().all(|&f| f == 1.0));
    }
}

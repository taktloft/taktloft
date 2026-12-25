// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Brings the input down to about 6 kHz: the strings' partials the detector uses end at
//! [`crate::TOP`], and everything after this costs an eighth.

use std::f64::consts::PI;

/// The rate the detector works at, about: the input's divided by a whole number.
const RATE: f64 = 6000.0;

pub(crate) struct Decimator {
    factor: usize,
    /// A windowed sinc; one tap alone when nothing is taken out.
    taps: Vec<f32>,
    /// The latest input the filter still needs.
    held: Vec<f32>,
    /// Input samples until the next output.
    wait: usize,
}

impl Decimator {
    pub(crate) fn new(rate: f64) -> Decimator {
        let factor = (rate / RATE).round().max(1.0) as usize;
        let out = rate / factor as f64;
        let taps = if factor == 1 {
            vec![1.0]
        } else {
            // Passes up to TOP; stops what would fold back below it.
            let cutoff = out / 2.0 / rate;
            let width = (out - 2.0 * crate::TOP) / rate;
            let half = (3.2 / width).ceil() as i64;
            let tap = |n: i64| {
                let x = n as f64;
                let sinc = if n == 0 {
                    2.0 * cutoff
                } else {
                    (2.0 * PI * cutoff * x).sin() / (PI * x)
                };
                let phase = PI * x / (half + 1) as f64;
                sinc * (0.42 + 0.5 * phase.cos() + 0.08 * (2.0 * phase).cos())
            };
            (-half..=half).map(|n| tap(n) as f32).collect()
        };
        Decimator {
            factor,
            held: vec![0.0; taps.len() - 1],
            taps,
            wait: 0,
        }
    }

    pub(crate) fn factor(&self) -> usize {
        self.factor
    }

    /// Filters `input` and appends what is left of it to `out`.
    pub(crate) fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.held.extend_from_slice(input);
        let length = self.taps.len();
        let mut at = self.wait;
        while let Some(window) = self.held.get(at..at + length) {
            out.push(window.iter().zip(&self.taps).map(|(x, t)| x * t).sum());
            at += self.factor;
        }
        let done = at.min(self.held.len());
        self.held.drain(..done);
        self.wait = at - done;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(rate: f64, hz: f64) -> f32 {
        let mut decimator = Decimator::new(rate);
        let input: Vec<f32> = (0..rate as usize)
            .map(|n| (2.0 * PI * hz * n as f64 / rate).sin() as f32)
            .collect();
        let mut out = Vec::new();
        // In uneven pieces, as a device gives them.
        for piece in input.chunks(479) {
            decimator.push(piece, &mut out);
        }
        let expected = input.len() / decimator.factor();
        assert!(out.len().abs_diff(expected) <= 1, "{}", out.len());
        // Without the start, which has a click in it.
        out[out.len() / 4..]
            .iter()
            .fold(0.0, |a, &b| a.max(b.abs()))
    }

    #[test]
    fn passes_the_strings_and_stops_what_would_fold_back() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            for hz in [30.0, 440.0, 2100.0] {
                let level = level(rate, hz);
                assert!((level - 1.0).abs() < 0.02, "{rate} {hz}: {level}");
            }
            for hz in [4200.0, 5900.0, 6100.0, 11_000.0] {
                let level = level(rate, hz);
                assert!(level < 0.01, "{rate} {hz}: {level}");
            }
        }
        assert!((level(8000.0, 440.0) - 1.0).abs() < 0.01);
    }
}

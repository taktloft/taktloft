// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The stiffness of a string: its upper partials run sharp, because a stiff string's high
//! frequencies travel faster than its low ones (inharmonicity). On a wound guitar string the
//! treble's round trip at 5 kHz is ~40 % shorter than the fundamental's, so the sharp corner a
//! pick leaves on the string smears out within a few periods.
//!
//! The filter is a cascade of second-order allpasses designed from the stiff string's group
//! delay, after Abel and Smith's method for high-order dispersion filters: the phase the
//! filter must add (the integral of the extra group delay the low frequencies need) is split
//! into 2π-wide pieces, and each piece gets one allpass section with its poles at the piece's
//! centre and a bandwidth matching its width. A wound low E string needs about 18 sections, a
//! plain treble string one or none.
//!
//! (Before #344's follow-up the loop had two identical first-order allpasses fitted at one
//! partial near 2.5 kHz. Above ~3 kHz they left the partials nearly harmonic, so the treble
//! stayed locked to the fundamental and pulsed once per period: a buzzy, clipped sound.)

use std::f64::consts::PI;

/// The most sections one string at one fret gets.
pub const MAX_SECTIONS: usize = 32;

/// Up to where the partials follow the stiff string; above it they are left harmonic (the
/// treble above has little energy, and matching it would take many more sections).
const F_MAX: f64 = 7000.0;

/// How wide each section's group-delay bump is against its share of the band: larger is
/// narrower. 0.7 keeps the partials within ~±20 cents of the stiff string up to 6 kHz
/// (measured on the design, 2026-12-17).
const SHARPNESS: f64 = 0.7;

/// Grid of the design: points from 0 to the top of the dispersive band. Small, because every
/// fret of every string is designed when an instrument is built, before the first sound.
const GRID: usize = 256;

/// One section `(a1, a2)`: `H(z) = (a2 + a1·z⁻¹ + z⁻²) / (1 + a1·z⁻¹ + a2·z⁻²)`.
pub type Section = (f32, f32);

/// The sections for a loop at `f0` Hz on a string with inharmonicity `b`, into `out`;
/// returns how many. `max_phase_delay` (samples) caps the filter's delay at `f0`, which the
/// loop's delay line must make up for and so can't exceed it.
pub fn design(f0: f64, b: f64, fs: f64, max_phase_delay: f64, out: &mut [Section]) -> usize {
    if b <= 0.0 || f0 * 2.0 >= F_MAX {
        return 0;
    }
    let w0 = 2.0 * PI * f0 / fs;
    let w_max = 2.0 * PI * F_MAX.min(0.45 * fs) / fs;
    // The stiff string's partial k sits at w0·k·√((1 + b·k²) / (1 + b)); its group delay
    // (samples) at w is 2π·dk/dw, with k(w) from b·k⁴ + k² − s² = 0, s = w·√(1 + b) / w0.
    let group_delay = |w: f64| {
        let s = w * (1.0 + b).sqrt() / w0;
        let k2 = ((1.0 + 4.0 * b * s * s).sqrt() - 1.0) / (2.0 * b);
        let dw_dk = w0 / (1.0 + b).sqrt() * (1.0 + 2.0 * b * k2) / (1.0 + b * k2).sqrt();
        2.0 * PI / dw_dk
    };
    let floor = group_delay(w_max);
    let step = w_max / GRID as f64;
    // Cumulative phase the filter must add, on the grid.
    let mut phase = vec![0.0f64; GRID + 1];
    let extra = |w: f64| (group_delay(w) - floor).max(0.0);
    for i in 1..=GRID {
        let (w1, w2) = ((i - 1) as f64 * step, i as f64 * step);
        phase[i] = phase[i - 1] + 0.5 * (extra(w1.max(1e-9)) + extra(w2)) * step;
    }
    let total = phase[GRID];
    let mut n = ((total / (2.0 * PI)).round() as usize)
        .min(MAX_SECTIONS)
        .min(out.len());
    // The sections' delay at f0 must fit in the loop: fewer sections, less dispersion.
    loop {
        if n == 0 {
            return 0;
        }
        let scale = n as f64 * 2.0 * PI / total;
        // Frequency at which the scaled phase reaches `p`.
        let at = |p: f64| {
            let p = p / scale;
            let i = phase.partition_point(|&x| x < p).clamp(1, GRID);
            let (p1, p2) = (phase[i - 1], phase[i]);
            let t = if p2 > p1 { (p - p1) / (p2 - p1) } else { 0.0 };
            ((i - 1) as f64 + t) * step
        };
        for (i, section) in out.iter_mut().enumerate().take(n) {
            let i = i as f64;
            let centre = at(2.0 * PI * (i + 0.5));
            let width = at(2.0 * PI * (i + 1.0)) - at(2.0 * PI * i);
            let radius = (-SHARPNESS * width).exp().min(0.9995);
            *section = (
                (-2.0 * radius * centre.cos()) as f32,
                (radius * radius) as f32,
            );
        }
        if phase_delay(&out[..n], w0) <= max_phase_delay {
            return n;
        }
        n -= 1;
    }
}

/// Phase delay in samples of `sections` at angular frequency `w` (rad/sample).
pub fn phase_delay(sections: &[Section], w: f64) -> f64 {
    // H = e^{−2jw}·conj(D)/D with D = 1 + a1·e^{−jw} + a2·e^{−2jw}, whose zeros are inside
    // the unit circle, so arg D stays continuous: phase = −2w − 2·arg D.
    let (s1, c1) = w.sin_cos();
    let (s2, c2) = (2.0 * w).sin_cos();
    sections
        .iter()
        .map(|&(a1, a2)| {
            let (a1, a2) = (f64::from(a1), f64::from(a2));
            let arg = (-a1 * s1 - a2 * s2).atan2(1.0 + a1 * c1 + a2 * c2);
            (2.0 * w + 2.0 * arg) / w
        })
        .sum()
}

/// The filter: the sections and their state.
#[derive(Clone, Debug)]
pub struct Dispersion {
    sections: [Section; MAX_SECTIONS],
    count: usize,
    /// Per section: the last two inputs and outputs.
    state: [[f32; 4]; MAX_SECTIONS],
}

impl Default for Dispersion {
    fn default() -> Dispersion {
        Dispersion {
            sections: [(0.0, 0.0); MAX_SECTIONS],
            count: 0,
            state: [[0.0; 4]; MAX_SECTIONS],
        }
    }
}

impl Dispersion {
    /// Switches to `sections` (at most [`MAX_SECTIONS`]); sections that weren't in use start
    /// from silence.
    pub fn set(&mut self, sections: &[Section]) {
        let n = sections.len().min(MAX_SECTIONS);
        for i in self.count..n {
            self.state[i] = [0.0; 4];
        }
        self.sections[..n].copy_from_slice(&sections[..n]);
        self.count = n;
    }

    pub fn reset(&mut self) {
        self.state = [[0.0; 4]; MAX_SECTIONS];
    }

    #[inline]
    pub fn process(&mut self, mut x: f32) -> f32 {
        for (&(a1, a2), [x1, x2, y1, y2]) in self.sections[..self.count]
            .iter()
            .zip(self.state.iter_mut())
        {
            let y = a2 * x + a1 * *x1 + *x2 - a1 * *y1 - a2 * *y2;
            *x2 = *x1;
            *x1 = x;
            *y2 = *y1;
            *y1 = y;
            x = y;
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The loop's partial `k` for a delay line of `d` samples plus `sections`.
    fn partial(sections: &[Section], d: f64, k: f64, fs: f64) -> f64 {
        let (mut lo, mut hi) = (1e-6, PI * 0.999);
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            if mid * (d + phase_delay(sections, mid)) > 2.0 * PI * k {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        lo / (2.0 * PI) * fs
    }

    #[test]
    fn a_section_delays_low_frequencies_by_its_known_amount() {
        // At DC a second-order allpass delays by 2(1 − a2) / (1 + a1 + a2) samples; with no
        // poles (a1 = a2 = 0) it is two samples at every frequency.
        let (a1, a2) = (-1.2f32, 0.5f32);
        let expected = 2.0 * (1.0 - 0.5f64) / (1.0 - 1.2 + 0.5);
        assert!((phase_delay(&[(a1, a2)], 1e-5) - expected).abs() < 1e-3);
        assert!((phase_delay(&[(0.0, 0.0)], 1.0) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn the_partials_follow_a_stiff_string_up_to_6_khz() {
        let fs = 48000.0;
        // A wound low E (steel-string acoustic), a wound A, a nylon low E.
        for (f0, b) in [(82.41, 1.2e-4), (110.0, 1.2e-4), (82.41, 2.0e-5)] {
            let mut sections = [(0.0, 0.0); MAX_SECTIONS];
            let n = design(f0, b, fs, fs / f0 * 0.8, &mut sections);
            assert!(n > 4, "{f0} Hz, B {b}: {n} sections");
            let sections = &sections[..n];
            let w0 = 2.0 * PI * f0 / fs;
            let d = fs / f0 - phase_delay(sections, w0);
            let mut k = 2.0;
            loop {
                let ideal = f0 * k * ((1.0 + b * k * k) / (1.0 + b)).sqrt();
                if ideal > 6000.0 {
                    break;
                }
                let cents = 1200.0 * (partial(sections, d, k, fs) / ideal).log2();
                assert!(
                    cents.abs() < 25.0,
                    "{f0} Hz, B {b}, partial {k}: {cents:.1} cents"
                );
                k += 1.0;
            }
        }
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Preparing the blind listening test: the same excerpt from several sources, aligned in
//! time, cut, matched in loudness and written under neutral names. The test itself runs in
//! `abtest.html`, which hides which file is which until the end.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use realfft::RealFftPlanner;

use crate::wav::{self, Audio};

pub const RATE: u32 = 48000;

/// Loudness every excerpt is matched to (LUFS).
pub const TARGET_LUFS: f64 = -20.0;

/// The page that runs the test.
pub const PAGE: &str = include_str!("../abtest.html");

pub struct Source {
    pub label: String,
    pub path: PathBuf,
    /// Where the excerpt starts in this file, seconds, when known; otherwise it is searched
    /// for (which can miss in amped, heavily compressed audio).
    pub offset: Option<f64>,
}

/// Integrated loudness after ITU-R BS.1770-4 (K-weighting, 400 ms blocks, absolute and
/// relative gates) of mono `x` at 48 kHz, in LUFS.
pub fn loudness(x: &[f32]) -> f64 {
    // K-weighting at 48 kHz: the standard's two biquads.
    let stages = [
        (
            [
                1.535_124_859_586_97,
                -2.691_696_189_406_38,
                1.198_392_810_852_85,
            ],
            [-1.690_659_293_182_41, 0.732_480_774_215_85],
        ),
        (
            [1.0, -2.0, 1.0],
            [-1.990_047_454_833_98, 0.990_072_250_366_21],
        ),
    ];
    let mut y: Vec<f64> = x.iter().map(|&s| f64::from(s)).collect();
    for (b, a) in stages {
        let (mut z1, mut z2) = (0.0, 0.0);
        for s in &mut y {
            let out = b[0] * *s + z1;
            z1 = b[1] * *s - a[0] * out + z2;
            z2 = b[2] * *s - a[1] * out;
            *s = out;
        }
    }
    let block = (0.4 * f64::from(RATE)) as usize;
    let step = block / 4;
    let mut powers = Vec::new();
    let mut start = 0;
    while start + block <= y.len() {
        powers.push(y[start..start + block].iter().map(|s| s * s).sum::<f64>() / block as f64);
        start += step;
    }
    if powers.is_empty() {
        powers.push(y.iter().map(|s| s * s).sum::<f64>() / y.len().max(1) as f64);
    }
    let lufs = |p: f64| -0.691 + 10.0 * p.max(1e-20).log10();
    let mean = |list: &[f64]| list.iter().sum::<f64>() / list.len().max(1) as f64;
    let above: Vec<f64> = powers
        .iter()
        .copied()
        .filter(|&p| lufs(p) > -70.0)
        .collect();
    let relative = lufs(mean(&above)) - 10.0;
    let gated: Vec<f64> = above.into_iter().filter(|&p| lufs(p) > relative).collect();
    lufs(mean(&gated))
}

/// Amplitude envelope at 1 kHz (mean of |x| per millisecond), without its mean.
fn envelope(x: &[f32]) -> Vec<f32> {
    let step = (RATE / 1000) as usize;
    let mut env: Vec<f32> = x
        .chunks(step)
        .map(|c| c.iter().map(|s| s.abs()).sum::<f32>() / c.len() as f32)
        .collect();
    let mean = env.iter().sum::<f32>() / env.len().max(1) as f32;
    for e in &mut env {
        *e -= mean;
    }
    env
}

/// Where `excerpt` (a part of the reference) starts in `candidate`, in samples: the lag with
/// the highest correlation of the two envelopes (1 ms resolution).
pub fn find_offset(excerpt: &[f32], candidate: &[f32]) -> usize {
    let a = envelope(excerpt);
    let b = envelope(candidate);
    let n = (a.len() + b.len()).next_power_of_two();
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let ifft = planner.plan_fft_inverse(n);
    let mut ta = vec![0.0f32; n];
    ta[..a.len()].copy_from_slice(&a);
    let mut tb = vec![0.0f32; n];
    tb[..b.len()].copy_from_slice(&b);
    let mut fa = fft.make_output_vec();
    let mut fb = fft.make_output_vec();
    fft.process(&mut ta, &mut fa).expect("sizes match");
    fft.process(&mut tb, &mut fb).expect("sizes match");
    // Cross-correlation: B · conj(A); lag k means the excerpt starts at k in the candidate.
    let mut product: Vec<_> = fb.iter().zip(&fa).map(|(b, a)| b * a.conj()).collect();
    product[0].im = 0.0;
    if let Some(last) = product.last_mut() {
        last.im = 0.0;
    }
    let mut corr = vec![0.0f32; n];
    ifft.process(&mut product, &mut corr).expect("sizes match");
    let max_lag = b.len().saturating_sub(a.len().min(b.len()) / 2);
    let best = (0..=max_lag.min(n - 1))
        .max_by(|&i, &j| corr[i].total_cmp(&corr[j]))
        .unwrap_or(0);
    best * (RATE / 1000) as usize
}

/// Writes `<name>__<label>.wav` for each source into `out`, plus the test page. The first
/// source is the reference: `start..end` (seconds) is cut from it, and found in the others.
pub fn prepare(
    out: &Path,
    name: &str,
    sources: &[Source],
    start: f64,
    end: Option<f64>,
) -> Result<()> {
    if sources.len() < 2 {
        bail!("a comparison needs at least two sources");
    }
    if name.contains("__") || name.contains(['/', '\\']) {
        bail!("the excerpt name must not contain \"__\" or slashes");
    }
    std::fs::create_dir_all(out)?;
    let loaded: Vec<Vec<f32>> = sources
        .iter()
        .map(|s| {
            let audio: Audio = wav::read_mono(&s.path)?;
            Ok(wav::resample(&audio, RATE))
        })
        .collect::<Result<_>>()?;
    let reference = &loaded[0];
    let from = ((start * f64::from(RATE)) as usize).min(reference.len());
    let to = end.map_or(reference.len(), |e| {
        ((e * f64::from(RATE)) as usize).min(reference.len())
    });
    if to <= from + RATE as usize / 10 {
        bail!("the excerpt is shorter than 0.1 s");
    }
    let excerpt = &reference[from..to];
    let length = excerpt.len();
    println!("excerpt {name}: {:.2} s", length as f64 / f64::from(RATE));
    for (source, audio) in sources.iter().zip(&loaded) {
        let offset = if std::ptr::eq(audio, reference) {
            from
        } else if let Some(seconds) = source.offset {
            (seconds.max(0.0) * f64::from(RATE)).round() as usize
        } else {
            find_offset(excerpt, audio)
        };
        let mut cut: Vec<f32> = audio
            .get(offset..)
            .unwrap_or(&[])
            .iter()
            .copied()
            .chain(std::iter::repeat(0.0))
            .take(length)
            .collect();
        let fade = (0.01 * f64::from(RATE)) as usize;
        for i in 0..fade.min(length / 2) {
            let g = i as f32 / fade as f32;
            cut[i] *= g;
            cut[length - 1 - i] *= g;
        }
        let before = loudness(&cut);
        let gain = 10f64.powf((TARGET_LUFS - before) / 20.0) as f32;
        for s in &mut cut {
            *s *= gain;
        }
        let peak = cut.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let path = out.join(format!("{name}__{}.wav", source.label));
        wav::write_stereo(&path, &cut, RATE)?;
        println!(
            "  {:<12} offset {:>8.3} s, {:>6.1} LUFS → {TARGET_LUFS} LUFS, peak {:>6.1} dBFS{}",
            source.label,
            offset as f64 / f64::from(RATE),
            before,
            20.0 * peak.max(1e-9).log10(),
            if peak > 1.0 {
                " (clips: lower TARGET_LUFS)"
            } else {
                ""
            }
        );
    }
    std::fs::write(out.join("abtest.html"), PAGE)?;
    println!(
        "wrote {} (open it in a browser and load the .wav files)",
        out.join("abtest.html").display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loudness_of_a_full_scale_sine() {
        // BS.1770: a 997 Hz sine at 0 dBFS in one channel reads −3.01 LUFS.
        let x: Vec<f32> = (0..RATE * 2)
            .map(|i| (2.0 * std::f32::consts::PI * 997.0 * i as f32 / RATE as f32).sin())
            .collect();
        let l = loudness(&x);
        assert!((l + 3.01).abs() < 0.05, "{l}");
    }

    #[test]
    fn finds_where_an_excerpt_starts() {
        // Bursts at irregular times, then the same signal delayed by 1.234 s.
        let mut x = vec![0.0f32; RATE as usize * 6];
        for (k, &t) in [0.3, 0.9, 1.15, 2.0, 2.6, 2.75, 3.9, 4.4]
            .iter()
            .enumerate()
        {
            let at = (t * f64::from(RATE)) as usize;
            for i in 0..2000 {
                x[at + i] = ((i * (k + 3)) as f32 * 0.01).sin() * (1.0 - i as f32 / 2000.0);
            }
        }
        let delay = (1.234 * f64::from(RATE)) as usize;
        let mut y = vec![0.0f32; delay];
        y.extend_from_slice(&x);
        let excerpt = &x[RATE as usize..RATE as usize * 4];
        let found = find_offset(excerpt, &y);
        let expected = delay + RATE as usize;
        assert!(found.abs_diff(expected) <= 96, "{found} vs {expected}");
    }
}

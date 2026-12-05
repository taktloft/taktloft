// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Measuring and writing what the checks render: loudness, peaks and WAV files.

use std::path::Path;

use anyhow::{Context, Result};

/// Integrated loudness after ITU-R BS.1770-4 (K-weighting, 400 ms blocks, absolute and
/// relative gates) of mono `x` at 48 kHz, in LUFS.
pub(crate) fn loudness(x: &[f32]) -> f64 {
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
    let block = (0.4 * 48_000.0) as usize;
    let mut powers = Vec::new();
    let mut start = 0;
    while start + block <= y.len() {
        powers.push(y[start..start + block].iter().map(|s| s * s).sum::<f64>() / block as f64);
        start += block / 4;
    }
    if powers.is_empty() {
        powers.push(y.iter().map(|s| s * s).sum::<f64>() / y.len().max(1) as f64);
    }
    let lufs = |p: f64| -0.691 + 10.0 * p.max(1e-20).log10();
    let mean = |list: &[f64]| list.iter().sum::<f64>() / list.len().max(1) as f64;
    let above: Vec<f64> = powers.into_iter().filter(|&p| lufs(p) > -70.0).collect();
    let relative = lufs(mean(&above)) - 10.0;
    let gated: Vec<f64> = above.into_iter().filter(|&p| lufs(p) > relative).collect();
    lufs(mean(&gated))
}

pub(crate) fn dbfs(peak: f32) -> String {
    if peak <= 0.0 {
        "silent".into()
    } else {
        format!("{:.1} dBFS", 20.0 * peak.log10())
    }
}

/// Writes interleaved stereo `samples` as a 16-bit PCM WAV file.
pub(crate) fn write_wav(path: &Path, samples: &[f32], sample_rate: u32) -> Result<()> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // channels
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, out).with_context(|| format!("writing {}", path.display()))
}

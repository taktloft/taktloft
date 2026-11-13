// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading and writing WAV files, and changing their sample rate.

use std::path::Path;

use anyhow::{Context, Result, bail};

/// Audio as mono samples.
pub struct Audio {
    pub sample_rate: u32,
    pub samples: Vec<f32>,
}

/// Reads a PCM (16/24/32-bit) or float (32-bit) WAV file and mixes it down to mono.
pub fn read_mono(path: &Path) -> Result<Audio> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        bail!("{} is not a WAV file", path.display());
    }
    let mut pos = 12;
    let mut format = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into()?) as usize;
        let body = &bytes[pos + 8..(pos + 8 + len).min(bytes.len())];
        match id {
            b"fmt " if body.len() >= 16 => {
                let tag = u16::from_le_bytes([body[0], body[1]]);
                let channels = u16::from_le_bytes([body[2], body[3]]);
                let rate = u32::from_le_bytes(body[4..8].try_into()?);
                let bits = u16::from_le_bytes([body[14], body[15]]);
                // WAVE_FORMAT_EXTENSIBLE: the real tag is the sub-format's first two bytes.
                let tag = if tag == 0xFFFE && body.len() >= 26 {
                    u16::from_le_bytes([body[24], body[25]])
                } else {
                    tag
                };
                format = Some((tag, channels, rate, bits));
            }
            b"data" => {
                let Some((tag, channels, rate, bits)) = format else {
                    bail!("{}: data before format", path.display());
                };
                let channels = usize::from(channels.max(1));
                let width = usize::from(bits / 8);
                let decode = |s: &[u8]| -> f32 {
                    match (tag, bits) {
                        (1, 16) => f32::from(i16::from_le_bytes([s[0], s[1]])) / 32768.0,
                        (1, 24) => {
                            (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f32 / 8_388_608.0
                        }
                        (1, 32) => {
                            i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2_147_483_648.0
                        }
                        (3, 32) => f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
                        _ => f32::NAN,
                    }
                };
                if decode(&[0; 4]).is_nan() {
                    bail!(
                        "{}: unsupported WAV format (tag {tag}, {bits} bits)",
                        path.display()
                    );
                }
                let samples = body
                    .chunks_exact(width * channels)
                    .map(|frame| {
                        frame.chunks_exact(width).map(decode).sum::<f32>() / channels as f32
                    })
                    .collect();
                return Ok(Audio {
                    sample_rate: rate,
                    samples,
                });
            }
            _ => {}
        }
        pos += 8 + len + (len & 1);
    }
    bail!("{}: no audio data", path.display())
}

/// Writes mono `samples` as a 32-bit float stereo WAV (both channels the same). Float, so
/// a loud amp model's output above 0 dBFS is kept rather than clipped.
pub fn write_stereo(path: &Path, samples: &[f32], sample_rate: u32) -> Result<()> {
    let data_len = (samples.len() * 8) as u32;
    let mut out = Vec::with_capacity(58 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(50 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&18u32.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
    out.extend_from_slice(&2u16.to_le_bytes()); // channels
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 8).to_le_bytes());
    out.extend_from_slice(&8u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // no extension
    out.extend_from_slice(b"fact");
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let b = s.to_le_bytes();
        out.extend_from_slice(&b);
        out.extend_from_slice(&b);
    }
    std::fs::write(path, out).with_context(|| format!("writing {}", path.display()))
}

/// Resamples with a windowed sinc (32 zero crossings each side, Blackman window), lowering
/// the cutoff when the rate goes down.
pub fn resample(audio: &Audio, rate: u32) -> Vec<f32> {
    if audio.sample_rate == rate {
        return audio.samples.clone();
    }
    let ratio = f64::from(audio.sample_rate) / f64::from(rate);
    let cutoff = (1.0 / ratio).min(1.0) * 0.97;
    const HALF: f64 = 32.0;
    let reach = (HALF / cutoff).ceil() as i64;
    let x = &audio.samples;
    let len = (x.len() as f64 / ratio) as usize;
    (0..len)
        .map(|n| {
            let t = n as f64 * ratio;
            let centre = t.floor() as i64;
            let mut acc = 0.0;
            for i in centre - reach + 1..=centre + reach {
                let Some(&s) = usize::try_from(i).ok().and_then(|i| x.get(i)) else {
                    continue;
                };
                let d = (t - i as f64) * cutoff;
                if d.abs() >= HALF {
                    continue;
                }
                let sinc = if d == 0.0 {
                    1.0
                } else {
                    (std::f64::consts::PI * d).sin() / (std::f64::consts::PI * d)
                };
                let w = d / HALF;
                let blackman = 0.42
                    + 0.5 * (std::f64::consts::PI * w).cos()
                    + 0.08 * (2.0 * std::f64::consts::PI * w).cos();
                acc += f64::from(s) * sinc * blackman * cutoff;
            }
            acc as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_back() {
        let dir = std::env::temp_dir().join(format!("tonecheck-wav-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.wav");
        // Above full scale on purpose: float output keeps it.
        let samples: Vec<f32> = (0..1000).map(|i| (i as f32 * 0.05).sin() * 2.5).collect();
        write_stereo(&path, &samples, 48000).unwrap();
        let back = read_mono(&path).unwrap();
        assert_eq!(back.sample_rate, 48000);
        assert_eq!(back.samples.len(), samples.len());
        assert!(
            back.samples
                .iter()
                .zip(&samples)
                .all(|(a, b)| (a - b).abs() < 1e-6)
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn resampling_keeps_a_sine() {
        let audio = Audio {
            sample_rate: 44100,
            samples: (0..44100)
                .map(|i| (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 44100.0).sin())
                .collect(),
        };
        let out = resample(&audio, 48000);
        assert_eq!(out.len(), 48000);
        for (n, s) in out.iter().enumerate().skip(1000).take(1000) {
            let expected = (2.0 * std::f32::consts::PI * 1000.0 * n as f32 / 48000.0).sin();
            assert!((s - expected).abs() < 2e-3, "{n}: {s} vs {expected}");
        }
    }
}

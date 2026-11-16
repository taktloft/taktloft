// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The built-in cabinets: impulse responses embedded in the binary (`cabinets/`, with their
//! licences and sources in `cabinets/README.md`), read and resampled to the engine's rate.

use std::f64::consts::PI;

use super::oversample::bessel_i0;

/// A built-in cabinet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cabinet {
    /// 1×12 combo (Guitarix `cab_data_1x12`), for clean sounds.
    Combo1x12,
    /// Closed 4×12 (Guitarix `cab_data_4x12`), for crunch and high gain.
    Closed4x12,
    /// 4×10 bass cabinet (Guitarix `cab_data_Bassman`).
    Bass4x10,
}

impl Cabinet {
    fn wav(self) -> &'static [u8] {
        match self {
            Cabinet::Combo1x12 => include_bytes!("../../cabinets/guitarix-1x12.wav"),
            Cabinet::Closed4x12 => include_bytes!("../../cabinets/guitarix-4x12.wav"),
            Cabinet::Bass4x10 => include_bytes!("../../cabinets/guitarix-4x10-bass.wav"),
        }
    }

    /// The impulse response at `sample_rate`, normalized so its loudest frequency passes at
    /// 0 dB. Allocates.
    pub fn impulse(self, sample_rate: u32) -> Vec<f32> {
        let (rate, samples) = read_wav(self.wav()).expect("built-in cabinets are valid WAV files");
        let mut ir = resample(&samples, rate, sample_rate);
        crate::normalize_impulse(&mut ir);
        ir
    }
}

/// Reads a mono WAV file (PCM 16/24/32-bit or 32-bit float; the first channel of a
/// multichannel file). Returns the rate and the samples.
pub(crate) fn read_wav(bytes: &[u8]) -> Option<(u32, Vec<f32>)> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(bytes.get(i..i + 2)?.try_into().ok()?));
    let u32_at = |i: usize| Some(u32::from_le_bytes(bytes.get(i..i + 4)?.try_into().ok()?));
    if bytes.get(0..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut pos = 12;
    let mut format = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32_at(pos + 4)? as usize;
        let body = pos + 8;
        if id == b"fmt " {
            let tag = u16_at(body)?;
            let channels = usize::from(u16_at(body + 2)?);
            let rate = u32_at(body + 4)?;
            let bits = u16_at(body + 14)?;
            // WAVE_FORMAT_EXTENSIBLE: the real tag is the first two bytes of the sub-format.
            let tag = if tag == 0xFFFE {
                u16_at(body + 24)?
            } else {
                tag
            };
            format = Some((tag, channels.max(1), rate, bits));
        } else if id == b"data" {
            let (tag, channels, rate, bits) = format?;
            let data = bytes.get(body..body + len.min(bytes.len() - body))?;
            let width = usize::from(bits / 8);
            let frame = width * channels;
            if width == 0 || frame == 0 {
                return None;
            }
            let samples = data
                .chunks_exact(frame)
                .map(|f| match (tag, bits) {
                    (3, 32) => Some(f32::from_le_bytes(f[..4].try_into().ok()?)),
                    (1, 16) => Some(f32::from(i16::from_le_bytes([f[0], f[1]])) / 32768.0),
                    (1, 24) => {
                        Some(i32::from_le_bytes([0, f[0], f[1], f[2]]) as f32 / 2_147_483_648.0)
                    }
                    (1, 32) => {
                        Some(i32::from_le_bytes(f[..4].try_into().ok()?) as f32 / 2_147_483_648.0)
                    }
                    _ => None,
                })
                .collect::<Option<Vec<f32>>>()?;
            return Some((rate, samples));
        }
        pos = body + len + (len & 1);
    }
    None
}

/// Band-limited resampling of a short signal (an impulse response) by direct evaluation of
/// a Kaiser-windowed sinc; slow, for start-up only.
pub(crate) fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || x.is_empty() {
        return x.to_vec();
    }
    let ratio = f64::from(to) / f64::from(from);
    // Lowpass just under the lower of the two Nyquist frequencies, in input samples.
    let cutoff = 0.5 * ratio.min(1.0) * 0.94;
    const HALF: f64 = 32.0;
    let half = HALF / ratio.min(1.0);
    let beta = 9.0;
    let i0_beta = bessel_i0(beta);
    let len = ((x.len() as f64) * ratio).ceil() as usize;
    (0..len)
        .map(|m| {
            let t = m as f64 / ratio;
            let lo = (t - half).ceil().max(0.0) as usize;
            let hi = ((t + half).floor() as usize).min(x.len() - 1);
            let mut sum = 0.0;
            for (n, &s) in x.iter().enumerate().take(hi + 1).skip(lo) {
                let d = t - n as f64;
                let sinc = if d == 0.0 {
                    2.0 * cutoff
                } else {
                    (2.0 * PI * cutoff * d).sin() / (PI * d)
                };
                let r = d / half;
                let w = bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / i0_beta;
                sum += f64::from(s) * sinc * w;
            }
            sum as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_cabinets_load_at_every_rate() {
        for cab in [Cabinet::Combo1x12, Cabinet::Closed4x12, Cabinet::Bass4x10] {
            let (rate, raw) = read_wav(cab.wav()).unwrap();
            assert_eq!(rate, 48_000);
            assert!(raw.len() >= 128, "{cab:?}");
            for sr in [44_100, 48_000, 88_200, 96_000] {
                let ir = cab.impulse(sr);
                let expected = (raw.len() as f64 * f64::from(sr) / 48_000.0).ceil() as usize;
                assert_eq!(ir.len(), expected, "{cab:?} at {sr}");
                assert!(ir.iter().all(|s| s.is_finite()));
                assert!(ir.iter().any(|s| s.abs() > 1e-3));
            }
        }
    }

    #[test]
    fn resampling_keeps_a_tone() {
        // A 1 kHz sine at 48 kHz, resampled to 44.1 kHz, is a 1 kHz sine there.
        let x: Vec<f32> = (0..4800)
            .map(|i| (2.0 * PI * 1000.0 * i as f64 / 48_000.0).sin() as f32)
            .collect();
        let y = resample(&x, 48_000, 44_100);
        for (m, &s) in y.iter().enumerate().skip(200).take(3000) {
            let expected = (2.0 * PI * 1000.0 * m as f64 / 44_100.0).sin() as f32;
            assert!((s - expected).abs() < 2e-3, "{m}: {s} vs {expected}");
        }
    }

    #[test]
    fn reads_pcm_wav() {
        // 16-bit PCM, two channels: the first one is read.
        let samples: [i16; 4] = [16384, -1, -16384, 7];
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        for v in [1u16, 2] {
            wav.extend_from_slice(&v.to_le_bytes());
        }
        wav.extend_from_slice(&44_100u32.to_le_bytes());
        wav.extend_from_slice(&(44_100u32 * 4).to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wav.extend_from_slice(&data);
        let (rate, x) = read_wav(&wav).unwrap();
        assert_eq!(rate, 44_100);
        assert_eq!(x, vec![0.5, -0.5]);
        assert!(read_wav(b"RIFF....WAVE").is_none());
        assert!(read_wav(&wav[..30]).is_none());
    }
}

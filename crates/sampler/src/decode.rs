// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sample files: WAV (hound) and FLAC (claxon), decoded to 16-bit, several files at a time.

use std::io::Cursor;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::SampleSource;

/// Frames of padding in front of and behind the audio, so the interpolator never has to check
/// the edges (the front repeats the first frame, the back is silence).
pub(crate) const PAD_FRONT: usize = 1;
pub(crate) const PAD_BACK: usize = 2;

/// A decoded sample: 16-bit, interleaved, mono or stereo, at the file's own rate.
pub(crate) struct Sample {
    /// `PAD_FRONT` frames, the audio, `PAD_BACK` frames.
    pub data: Box<[i16]>,
    pub channels: usize,
    pub rate: u32,
    /// Frames of audio, without the padding.
    pub frames: usize,
}

impl Sample {
    fn new(mut audio: Vec<i16>, channels: usize, rate: u32) -> Sample {
        let frames = audio.len() / channels;
        audio.truncate(frames * channels);
        let mut data = Vec::with_capacity(audio.len() + (PAD_FRONT + PAD_BACK) * channels);
        if frames > 0 {
            data.extend_from_slice(&audio[..channels]);
        } else {
            data.extend(std::iter::repeat_n(0, channels));
        }
        data.extend_from_slice(&audio);
        data.extend(std::iter::repeat_n(0, PAD_BACK * channels));
        Sample {
            data: data.into_boxed_slice(),
            channels,
            rate,
            frames,
        }
    }

    /// Bytes of memory the sample holds.
    pub fn bytes(&self) -> usize {
        self.data.len() * 2
    }

    /// The audio without the padding, interleaved.
    #[cfg(test)]
    pub fn audio(&self) -> &[i16] {
        &self.data[PAD_FRONT * self.channels..(PAD_FRONT + self.frames) * self.channels]
    }
}

/// Rounds a signed integer sample of `bits` bits to 16 bits.
fn to_i16(value: i32, bits: u32) -> i16 {
    match bits {
        16 => value as i16,
        b if b < 16 => (value << (16 - b)) as i16,
        b => {
            let shift = b - 16;
            let rounded = (i64::from(value) + (1i64 << (shift - 1))) >> shift;
            rounded.clamp(-32768, 32767) as i16
        }
    }
}

/// Decodes a WAV or FLAC file from its bytes.
pub(crate) fn decode(bytes: &[u8]) -> Result<Sample, String> {
    if bytes.starts_with(b"fLaC") {
        decode_flac(bytes)
    } else if bytes.starts_with(b"RIFF") {
        decode_wav(bytes)
    } else {
        Err("not a WAV or FLAC file".into())
    }
}

fn decode_wav(bytes: &[u8]) -> Result<Sample, String> {
    let mut reader = hound::WavReader::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    let channels = usize::from(spec.channels);
    if channels == 0 || channels > 2 {
        return Err(format!(
            "{channels} channels (only mono and stereo are supported)"
        ));
    }
    let audio: Vec<i16> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .map(|s| s.map(|v| (v * 32768.0).round().clamp(-32768.0, 32767.0) as i16))
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?,
        hound::SampleFormat::Int => {
            let bits = u32::from(spec.bits_per_sample);
            reader
                .samples::<i32>()
                .map(|s| s.map(|v| to_i16(v, bits)))
                .collect::<Result<_, _>>()
                .map_err(|e| e.to_string())?
        }
    };
    Ok(Sample::new(audio, channels, spec.sample_rate))
}

fn decode_flac(bytes: &[u8]) -> Result<Sample, String> {
    let mut reader = claxon::FlacReader::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let info = reader.streaminfo();
    let channels = info.channels as usize;
    if channels == 0 || channels > 2 {
        return Err(format!(
            "{channels} channels (only mono and stereo are supported)"
        ));
    }
    let bits = info.bits_per_sample;
    let mut audio = Vec::with_capacity(info.samples.unwrap_or(0) as usize * channels);
    for s in reader.samples() {
        audio.push(to_i16(s.map_err(|e| e.to_string())?, bits));
    }
    Ok(Sample::new(audio, channels, info.sample_rate))
}

/// Decodes the files at `paths` on `threads` threads; the results are in the order of `paths`.
pub(crate) fn decode_all(
    paths: &[String],
    source: &dyn SampleSource,
    threads: usize,
) -> Vec<Result<Sample, String>> {
    let next = AtomicUsize::new(0);
    let threads = threads.clamp(1, paths.len().max(1));
    let mut results: Vec<Option<Result<Sample, String>>> = (0..paths.len()).map(|_| None).collect();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(path) = paths.get(i) else { break };
                        let sample = source
                            .read(path)
                            .map_err(|e| e.to_string())
                            .and_then(|bytes| decode(&bytes));
                        done.push((i, sample));
                    }
                    done
                })
            })
            .collect();
        for worker in workers {
            // A panic in a decoder is a bug in a dependency; report it as a failed sample.
            if let Ok(done) = worker.join() {
                for (i, sample) in done {
                    results[i] = Some(sample);
                }
            }
        }
    });
    results
        .into_iter()
        .map(|r| r.unwrap_or_else(|| Err("decoder thread failed".into())))
        .collect()
}

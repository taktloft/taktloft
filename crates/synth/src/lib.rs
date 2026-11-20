// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Built-in sound sources.
//!
//! **Status: spike S3** (ADR 0002). A SoundFont player on top of `rustysynth` (MIT), which
//! reads SF2 only; SF3 files such as MuseScore General are converted to SF2 in memory first
//! ([`sf3`]). The guitar engine and the SFZ player come later (plan §12.3).

use std::any::Any;
use std::sync::Arc;
use std::time::{Duration, Instant};

use audio::{BEND_RANGE, Event, EventKind, Processor};
use rustysynth::{Synthesizer, SynthesizerSettings};

pub mod sf3;

pub use rustysynth::SoundFont;
pub use sf3::Conversion;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("SoundFont structure: {0}")]
    Riff(String),
    #[error("Vorbis sample: {0}")]
    Vorbis(String),
    #[error("SoundFont: {0}")]
    SoundFont(#[from] rustysynth::SoundFontError),
    #[error("synthesizer: {0}")]
    Synth(#[from] rustysynth::SynthesizerError),
}

/// A loaded SoundFont and what loading it took.
pub struct LoadedFont {
    pub font: Arc<SoundFont>,
    /// Set if the file was an SF3 and had to be converted.
    pub conversion: Option<Conversion>,
    /// Time to decode the samples (SF3 only).
    pub decode_time: Duration,
    /// Total load time, from the file's bytes to the parsed font.
    pub load_time: Duration,
}

/// Loads an SF2 or SF3 file from its bytes, decoding SF3 samples on all cores.
pub fn load_soundfont(file: &[u8]) -> Result<LoadedFont, Error> {
    let start = Instant::now();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let (font, conversion, decode_time) = if sf3::is_sf3(file)? {
        let (sf2, conversion) = sf3::sf3_to_sf2(file, threads)?;
        let decode_time = start.elapsed();
        let font = SoundFont::new(&mut &sf2[..])?;
        (font, Some(conversion), decode_time)
    } else {
        (SoundFont::new(&mut &file[..])?, None, Duration::ZERO)
    };
    Ok(LoadedFont {
        font: Arc::new(font),
        conversion,
        decode_time,
        load_time: start.elapsed(),
    })
}

/// A program to select on a MIDI channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelProgram {
    pub channel: u8,
    /// 0 for General MIDI melodic sounds, 128 for drum kits.
    pub bank: u8,
    pub program: u8,
}

/// A General MIDI style SoundFont instrument (16 channels; channel 10, index 9, is drums).
pub struct SoundFontInstrument {
    name: String,
    synth: Synthesizer,
}

impl SoundFontInstrument {
    pub fn new(
        name: &str,
        font: &Arc<SoundFont>,
        sample_rate: u32,
        programs: &[ChannelProgram],
    ) -> Result<SoundFontInstrument, Error> {
        let settings = SynthesizerSettings::new(sample_rate as i32);
        let mut synth = Synthesizer::new(font, &settings)?;
        // Every channel bends over the range pitch-bend events use: RPN 0 (pitch-bend
        // sensitivity), data entry in semitones and cents. rustysynth honours it (its default
        // is 2 semitones).
        for channel in 0..16 {
            let semitones = BEND_RANGE as i32;
            synth.process_midi_message(channel, 0xB0, 0x65, 0);
            synth.process_midi_message(channel, 0xB0, 0x64, 0);
            synth.process_midi_message(channel, 0xB0, 0x06, semitones);
            synth.process_midi_message(channel, 0xB0, 0x26, 0);
            // Close the RPN so later data entry controllers change nothing.
            synth.process_midi_message(channel, 0xB0, 0x65, 127);
            synth.process_midi_message(channel, 0xB0, 0x64, 127);
        }
        for p in programs {
            let channel = i32::from(p.channel);
            // Bank select (CC 0), then program change.
            synth.process_midi_message(channel, 0xB0, 0x00, i32::from(p.bank));
            synth.process_midi_message(channel, 0xC0, i32::from(p.program), 0);
        }
        Ok(SoundFontInstrument {
            name: name.to_string(),
            synth,
        })
    }

    /// Sets the pitch bend of `channel` to `semitones` (14 bits over ±[`BEND_RANGE`]).
    fn bend(&mut self, channel: i32, semitones: f32) {
        let value = (8192.0 + semitones.clamp(-BEND_RANGE, BEND_RANGE) / BEND_RANGE * 8192.0)
            .round()
            .clamp(0.0, 16383.0) as i32;
        self.synth
            .process_midi_message(channel, 0xE0, value & 0x7F, value >> 7);
    }

    fn apply(&mut self, kind: EventKind) {
        match kind {
            EventKind::NoteOn {
                channel,
                key,
                velocity,
            } => {
                let velocity = (velocity * 127.0).round().clamp(1.0, 127.0) as i32;
                self.synth
                    .note_on(i32::from(channel), i32::from(key), velocity);
            }
            EventKind::NoteOff { channel, key } => {
                self.synth.note_off(i32::from(channel), i32::from(key));
            }
            EventKind::AllNotesOff => {
                self.synth.note_off_all(false);
                // Notes stopped while bent or faded must not leave the channel that way.
                for channel in 0..16 {
                    self.bend(channel, 0.0);
                    self.synth.process_midi_message(channel, 0xB0, 0x0B, 127);
                }
            }
            EventKind::PitchBend { channel, semitones } => {
                self.bend(i32::from(channel), semitones);
            }
            EventKind::Expression { channel, value } => {
                // The synthesizer squares the expression to get the gain, so the square
                // root makes the factor on the loudness the curve asks for.
                let cc = (value.clamp(0.0, 1.0).sqrt() * 127.0).round() as i32;
                self.synth
                    .process_midi_message(i32::from(channel), 0xB0, 0x0B, cc);
            }
            // Another instrument's own events.
            EventKind::Action { .. } => {}
        }
    }
}

impl Processor for SoundFontInstrument {
    fn name(&self) -> &str {
        &self.name
    }

    /// Renders between events, so each event takes effect at its frame. (rustysynth renders
    /// in internal blocks of 64 frames, so an event can sound up to 64 frames late.)
    fn process(&mut self, events: &[Event], left: &mut [f32], right: &mut [f32]) {
        let mut pos = 0;
        for event in events {
            let frame = (event.frame as usize).min(left.len());
            if frame > pos {
                self.synth
                    .render(&mut left[pos..frame], &mut right[pos..frame]);
                pos = frame;
            }
            self.apply(event.kind);
        }
        if pos < left.len() {
            self.synth.render(&mut left[pos..], &mut right[pos..]);
        }
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

/// The presets of a font as (bank, program, name), sorted.
pub fn presets(font: &SoundFont) -> Vec<(i32, i32, String)> {
    let mut list: Vec<(i32, i32, String)> = font
        .get_presets()
        .iter()
        .map(|p| {
            (
                p.get_bank_number(),
                p.get_patch_number(),
                p.get_name().to_string(),
            )
        })
        .collect();
    list.sort();
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font() -> Option<Arc<SoundFont>> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/desktop/sounds/MuseScore_General.sf3");
        Some(load_soundfont(&std::fs::read(path).ok()?).ok()?.font)
    }

    /// Renders half a second of key 60 on channel 0 with `before` applied first.
    fn render(font: &Arc<SoundFont>, before: &[EventKind]) -> Vec<f32> {
        let programs = [ChannelProgram {
            channel: 0,
            bank: 0,
            program: 0,
        }];
        let mut synth = SoundFontInstrument::new("test", font, 44100, &programs).unwrap();
        let mut events: Vec<Event> = before
            .iter()
            .map(|&kind| Event { frame: 0, kind })
            .collect();
        events.push(Event {
            frame: 0,
            kind: EventKind::NoteOn {
                channel: 0,
                key: 60,
                velocity: 0.8,
            },
        });
        let mut left = vec![0.0; 22050];
        let mut right = vec![0.0; 22050];
        synth.process(&events, &mut left, &mut right);
        left
    }

    /// Strength of frequency `f` in `x` (a Hann-windowed DFT bin).
    fn magnitude(x: &[f32], f: f64) -> f64 {
        let n = x.len() as f64;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &s) in x.iter().enumerate() {
            let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n).cos();
            let phase = std::f64::consts::TAU * f * i as f64 / 44100.0;
            re += f64::from(s) * w * phase.cos();
            im += f64::from(s) * w * phase.sin();
        }
        (re * re + im * im).sqrt()
    }

    #[test]
    fn pitch_bend_events_bend_over_the_whole_range() {
        let Some(font) = font() else {
            eprintln!("no SoundFont here; skipped");
            return;
        };
        // Key 60 is 261.6 Hz; bent up 7 semitones (more than a General MIDI default of 2,
        // so the bend range is set) it is 392 Hz.
        let plain = render(&font, &[]);
        let bent = render(
            &font,
            &[EventKind::PitchBend {
                channel: 0,
                semitones: 7.0,
            }],
        );
        let g4 = 261.6256 * 2f64.powf(7.0 / 12.0);
        assert!(magnitude(&bent, g4) > 4.0 * magnitude(&plain, g4));
        assert!(magnitude(&bent, 261.6256) < 0.25 * magnitude(&plain, 261.6256));
    }

    #[test]
    fn expression_fades_a_channel_and_a_stop_resets_it() {
        let Some(font) = font() else {
            eprintln!("no SoundFont here; skipped");
            return;
        };
        let energy = |x: &[f32]| x.iter().map(|s| f64::from(s * s)).sum::<f64>();
        let plain = render(&font, &[]);
        let faded = render(
            &font,
            &[EventKind::Expression {
                channel: 0,
                value: 0.25,
            }],
        );
        // A factor of 0.25 on the amplitude is 1/16 of the energy.
        let ratio = energy(&faded) / energy(&plain);
        assert!((ratio - 1.0 / 16.0).abs() < 0.02, "{ratio}");
        // Stopping puts the bend and the expression back.
        let reset = render(
            &font,
            &[
                EventKind::PitchBend {
                    channel: 0,
                    semitones: 7.0,
                },
                EventKind::Expression {
                    channel: 0,
                    value: 0.25,
                },
                EventKind::AllNotesOff,
            ],
        );
        let ratio = energy(&reset) / energy(&plain);
        assert!((ratio - 1.0).abs() < 0.05, "{ratio}");
    }
}

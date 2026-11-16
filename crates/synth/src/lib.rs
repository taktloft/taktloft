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

use audio::{Event, EventKind, Processor};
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
            EventKind::AllNotesOff => self.synth.note_off_all(false),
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

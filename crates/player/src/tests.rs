// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the player, by topic: one module per topic in `tests/`. The helpers every topic
//! uses are here.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use audio::{EventKind, Processor, Sequence, Track};
use model::Score;
use playback::Performance;
use timing::Rational;

use super::*;
use crate::plan::{Origin, Plan, mixer_for, swappable};
use crate::sounds::Available;
use crate::timeline::{CLICK_ACCENT, chased};

mod amp_insert;
mod automation;
mod cost;
mod gp_sounds;
mod guitar_engine;
mod humanize;
mod inserts;
mod kit;
mod mixer;
mod presets;
mod recue;
mod session;
mod timeline;
mod track_sounds;

// Counts allocations on threads marked as the audio thread.
#[global_allocator]
static ALLOC: audio::CountingAllocator = audio::CountingAllocator;

const RATE: f64 = 1000.0;

/// A fixture, machine-exact (humanize 0, #606): the tests of the timeline count on notes
/// sounding where they are written. The humanizing has tests of its own (`tests/humanize.rs`).
fn score(file: &str) -> Score {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../io-gp/tests/alphatab")
        .join(file);
    let mut score = io_gp::import(&std::fs::read(path).unwrap()).unwrap().score;
    for track in &mut score.tracks {
        track.humanize = model::Humanize::NONE;
    }
    score
}

/// Every track on the SoundFont, as before the guitar engine: for the tests of the timeline
/// that count note-ons.
fn soundfont() -> Settings {
    Settings {
        sounds: vec![SoundChoice::SoundFont; 64],
        ..Settings::default()
    }
}

/// Every track that can on the guitar engine (Taktloft DI). The guitar fixtures are mostly
/// Guitar Pro's default steel-string guitars, which default to the SoundFont (#512).
fn di() -> Settings {
    Settings {
        sounds: vec![SoundChoice::Guitar; 64],
        ..Settings::default()
    }
}

/// Note-on frames of a sequence over its first `frames` frames.
fn note_ons(sequence: &mut Sequence, frames: u32) -> Vec<(u32, u8)> {
    let mut out = Vec::with_capacity(4096);
    sequence.seek(0);
    sequence.collect(0, frames, &mut out);
    out.iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, .. } => Some((e.frame, key)),
            _ => None,
        })
        .collect()
}

/// A rate at which a frame is short against the guitar's timing (strums, humanizing).
const GUITAR_RATE: f64 = 48_000.0;

/// Frames at which the guitar's strings start a note (pluck or legato), by string, over the
/// first `frames` frames of its sequence.
fn guitar_onsets(sequence: &Sequence, frames: u64) -> Vec<(u64, u8)> {
    let mut sequence = sequence.clone();
    let table = sequence
        .actions()
        .and_then(|a| a.downcast_ref::<guitar::GuitarActions>())
        .expect("a guitar sequence")
        .0
        .clone();
    let mut out = Vec::with_capacity(512);
    let mut onsets = Vec::new();
    sequence.seek(0);
    let mut position = 0;
    while position < frames {
        out.clear();
        sequence.collect(position, 1024, &mut out);
        for event in &out {
            if let EventKind::Action { index } = event.kind {
                let (string, action) = table[index as usize];
                if matches!(
                    action,
                    ::guitar::Action::Pluck { .. } | ::guitar::Action::Legato { .. }
                ) {
                    onsets.push((position + u64::from(event.frame), string));
                }
            }
        }
        position += 1024;
    }
    onsets
}

fn score_with_drums() -> Score {
    score("gp5/percussion-all.gp5")
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("taktloft-player-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sounds")).unwrap();
    dir
}

/// A kit zip with a sine sample on each of `keys`.
fn kit_zip_with_keys(dir: &Path, keys: &[u8]) -> std::path::PathBuf {
    use std::io::{Cursor, Write};
    let mut wav = Cursor::new(Vec::new());
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::new(&mut wav, spec).unwrap();
    for i in 0..22050 {
        let fade = 1.0 - i as f32 / 22050.0;
        w.write_sample((12000.0 * fade * (i as f32 * 0.07).sin()) as i16)
            .unwrap();
    }
    w.finalize().unwrap();
    let path = dir.join(KIT_FILE);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("kit.sfz", stored).unwrap();
    for key in keys {
        zip.write_all(format!("<region> key={key} sample=a.wav\n").as_bytes())
            .unwrap();
    }
    zip.start_file("a.wav", stored).unwrap();
    zip.write_all(&wav.into_inner()).unwrap();
    zip.finish().unwrap();
    path
}

fn drum_track(score: &Score) -> usize {
    score
        .tracks
        .iter()
        .position(|t| t.instrument.kind == model::InstrumentKind::Drums)
        .expect("a drum track")
}

/// A score with the settings a session reported, as the document holds them.
fn with_settings(score: &Score, song: &SavedSong) -> Score {
    let mut score = score.clone();
    score.mixer = saved::to_mixer(&score, song).0;
    score
}

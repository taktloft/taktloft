// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Playing a score without a device: the same plan, instruments and graph as [`Player`],
//! rendered as fast as possible, for checks (levels, onsets, render cost) in tests and tools.
//!
//! [`Player`]: crate::Player

use std::sync::Arc;
use std::time::{Duration, Instant};

use audio::{Cue, Graph};
use model::Score;
use synth::SoundFont;

use crate::SoundChoice;
use crate::ampinsert::{AmpHandle, AmpSettings};
use crate::plan::{Plan, mixer_for, tracks};
use crate::sounds::{Available, default_amp};
use crate::{Error, Inserts, Settings, Sound, initial_mix};

/// What the instruments of a render are made of.
#[derive(Clone)]
pub struct Sounds {
    pub font: Arc<SoundFont>,
    /// The drum kit drum tracks play on, if it is loaded.
    pub kit: Option<Arc<sampler::Kit>>,
    /// Instrument plugins by track (`Settings::sounds` must choose them too).
    pub plugins: Vec<(usize, plugins::PluginInfo)>,
}

impl Sounds {
    /// The SoundFont alone: no kit, no plugins.
    pub fn new(font: &Arc<SoundFont>) -> Sounds {
        Sounds {
            font: Arc::clone(font),
            kit: None,
            plugins: Vec::new(),
        }
    }
}

/// What [`render`] produced.
pub struct Rendered {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub sample_rate: u32,
    /// How long each block took to render.
    pub block_times: Vec<Duration>,
    /// Graph tracks (the metronome included) and how many of them play on the guitar engine.
    pub tracks: usize,
    pub guitar_tracks: usize,
    /// How many of the tracks play on the drum kit and on instrument plugins.
    pub kit_tracks: usize,
    pub plugin_tracks: usize,
    /// How many of the guitar tracks play through the built-in amp.
    pub amped_tracks: usize,
    /// Threads that helped the rendering thread.
    pub workers: usize,
    /// Allocations on the rendering thread while it rendered.
    pub allocations: u64,
}

/// Plays `score` from master bar `from_bar` for `seconds`, in blocks of `block` frames, on
/// `workers` helper threads (`None`: as many as the app would use).
#[allow(clippy::too_many_arguments)]
pub fn render(
    sounds: &Sounds,
    score: &Score,
    from_bar: usize,
    settings: &Settings,
    sample_rate: u32,
    seconds: f64,
    block: usize,
    workers: Option<usize>,
) -> Result<Rendered, Error> {
    // Instrument plugins live on the plugin host thread, like in the app.
    let mut inserts = Inserts::new();
    for (track, info) in &sounds.plugins {
        inserts
            .load_instrument(*track, info, sample_rate)
            .map_err(Error::Plugin)?;
    }
    let available = Available {
        kit_keys: sounds.kit.as_ref().map(|kit| kit.keys()),
        plugin_tracks: inserts.instrument_tracks(),
    };
    let plan = Plan::with(score, from_bar, settings, &available)?;
    let (mut tracks, mut latencies) = tracks(
        &sounds.font,
        sounds.kit.as_ref(),
        &plan.instruments,
        sample_rate,
        |track| inserts.take_instrument(track),
    )?;
    let kit_tracks = plan
        .instruments
        .iter()
        .filter(|s| matches!(s, Sound::Kit))
        .count();
    let plugin_tracks = plan
        .instruments
        .iter()
        .filter(|s| matches!(s, Sound::Plugin { .. }))
        .count();
    let guitar_tracks = plan
        .instruments
        .iter()
        .filter(|s| matches!(s, Sound::Guitar(..)))
        .count();
    // Guitars play through the built-in amp insert, as a song without saved chains does in
    // the player (issue #382), unless told otherwise: those without a stored choice (their
    // default is the DI, #482) and those on the DI, like `saved::migrate_amps`.
    let mut amps = Vec::new();
    for (i, sound) in plan.instruments.iter().enumerate() {
        let choice = settings.sounds.get(i).unwrap_or(&SoundChoice::Auto);
        let wants = matches!(choice, SoundChoice::Auto | SoundChoice::Guitar)
            && !settings.no_amp_tracks.contains(&i);
        let preset = match (sound, score.tracks.get(i)) {
            (Sound::Guitar(_), Some(track)) if wants => default_amp(track),
            _ => None,
        };
        if let Some(preset) = preset {
            let (handle, processor) =
                AmpHandle::new(AmpSettings::preset(preset), sample_rate, false)
                    .map_err(Error::Plugin)?;
            let mut insert = audio::Insert::new(i as u64, Box::new(processor));
            insert.latency = handle.latency() as u32;
            tracks[i].inserts.push(insert);
            latencies[i] += handle.latency();
            amps.push(handle);
        }
    }
    let amped_tracks = amps.len();
    let track_count = tracks.len();
    let mix = settings.mix.clone().unwrap_or_else(|| initial_mix(score));
    let mixer = mixer_for(&mix, plan.instruments.len());
    let mut graph = match workers {
        Some(workers) => Graph::with_mixer(tracks, Vec::new(), workers, mixer),
        None => Graph::new_mixed(tracks, Vec::new(), mixer),
    };
    let mut cue = Cue {
        sequences: plan.sequences(score, f64::from(sample_rate), &latencies),
        automation: plan.automation(f64::from(sample_rate)),
        position: 0,
        at: None,
        keep_notes: false,
        instruments: Vec::new(),
    };
    graph.cue(&mut cue);
    graph.set_playing(true);

    let total = (seconds * f64::from(sample_rate)) as usize;
    let block = block.clamp(1, audio::MAX_BLOCK);
    let mut left = vec![0.0f32; total];
    let mut right = vec![0.0f32; total];
    let mut block_times = Vec::with_capacity(total / block + 1);
    let mut allocations = 0;
    // On its own thread, like a device callback.
    std::thread::scope(|scope| {
        scope.spawn(|| {
            audio::set_audio_thread(true);
            let before = audio::audio_thread_allocations();
            graph.start();
            for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
                let started = Instant::now();
                graph.render(l, r);
                block_times.push(started.elapsed());
            }
            graph.stop();
            allocations = audio::audio_thread_allocations() - before;
            audio::set_audio_thread(false);
        });
    });
    let workers = graph.workers();
    // Instrument plugins go back to their host to be shut down properly.
    for (track, instrument) in graph.take_instruments() {
        if matches!(plan.instruments.get(track), Some(Sound::Plugin { .. })) {
            inserts.park_instrument(track, instrument);
        }
    }
    drop(graph.into_processors());
    drop(inserts);
    drop(amps);
    Ok(Rendered {
        left,
        right,
        sample_rate,
        block_times,
        tracks: track_count,
        guitar_tracks,
        kit_tracks,
        plugin_tracks,
        amped_tracks,
        workers,
        allocations,
    })
}

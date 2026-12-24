// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `audiocheck transport`: a score through the app's player, live or offline.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use audio::OutputRequest;
use clap::Args;
use plugins::PluginInfo;

use crate::play::find_plugin;
use crate::report::{loudness, write_wav};

#[derive(Args)]
pub(crate) struct TransportArgs {
    /// Guitar Pro file
    #[arg(required_unless_present = "demo")]
    song: Option<PathBuf>,
    /// Play the demo song (the one the app shows without a file) instead of a file
    #[arg(long)]
    demo: bool,
    /// Drum kit (a .zip, .sfz or folder) for the drum tracks (default: $TAKTLOFT_KIT or the
    /// kit next to the SoundFont's folder, if there is one)
    #[arg(long)]
    kit: Option<PathBuf>,
    /// Drums on the SoundFont even if a kit is found
    #[arg(long)]
    no_kit: bool,
    /// With --offline: an instrument plugin as the sound of a track, TRACK=NAME (NAME as in
    /// `play --instrument`; repeatable)
    #[arg(long = "instrument")]
    instruments: Vec<String>,
    /// With --instrument: extra plugin folder or file (repeatable)
    #[arg(long = "path")]
    paths: Vec<PathBuf>,
    /// SoundFont (SF2/SF3)
    #[arg(long)]
    soundfont: PathBuf,
    /// Master bar to start at (1 = the first)
    #[arg(long, default_value_t = 1)]
    from: usize,
    /// Playback speed (1.0 = as written)
    #[arg(long, default_value_t = 1.0)]
    speed: f64,
    #[arg(long)]
    metronome: bool,
    #[arg(long)]
    count_in: bool,
    /// Loop master bars FIRST..LAST (1-based, inclusive)
    #[arg(long = "loop")]
    looping: Option<String>,
    /// Stop after this many seconds
    #[arg(long, default_value_t = 20.0)]
    seconds: f64,
    /// Audio host, e.g. ALSA, JACK, WASAPI, ASIO
    #[arg(long)]
    host: Option<String>,
    /// Output device (part of its name)
    #[arg(long)]
    device: Option<String>,
    /// Requested device buffer in frames (offline: block size, default 128)
    #[arg(long)]
    buffer: Option<u32>,
    /// Render without a device, as fast as possible
    #[arg(long)]
    offline: bool,
    /// With --offline: write the result to a 16-bit WAV file
    #[arg(long)]
    wav: Option<PathBuf>,
    /// With --offline: sample rate
    #[arg(long, default_value_t = 48_000)]
    rate: u32,
    /// With --offline: play every track N times (a load test)
    #[arg(long, default_value_t = 1)]
    copies: usize,
    /// With --offline: helper threads (default: as many as the app uses)
    #[arg(long)]
    workers: Option<usize>,
    /// Play this track (0-based) on the SoundFont even if it is a guitar, bass or drum track
    /// (repeatable)
    #[arg(long = "soundfont-track")]
    soundfont_tracks: Vec<usize>,
    /// Play every guitar and bass on the SoundFont
    #[arg(long)]
    soundfont_only: bool,
    /// Play this guitar or bass track (0-based) as the clean DI, without the built-in amp
    /// (repeatable)
    #[arg(long = "no-amp-track")]
    no_amp_tracks: Vec<usize>,
    /// Play every guitar and bass as the clean DI, without the built-in amp
    #[arg(long)]
    no_amp: bool,
    /// Keep only this track (0-based; repeatable; default: all)
    #[arg(long = "track")]
    tracks: Vec<usize>,
    /// Mixer: mute this track (0-based, after --track; repeatable)
    #[arg(long = "mute")]
    mute: Vec<usize>,
    /// Mixer: solo this track (repeatable)
    #[arg(long = "solo")]
    solo: Vec<usize>,
    /// Mixer: track volume in dB as TRACK=DB (repeatable)
    #[arg(long = "volume")]
    volume: Vec<String>,
    /// Mixer: track pan as TRACK=PAN, -1 (left) to 1 (right) (repeatable)
    #[arg(long = "pan")]
    pan: Vec<String>,
    /// Mixer: master volume in dB
    #[arg(long = "master")]
    master: Option<f32>,
}

pub(crate) fn transport(args: TransportArgs) -> Result<()> {
    let mut score = match &args.song {
        Some(song) => {
            let bytes =
                std::fs::read(song).with_context(|| format!("reading {}", song.display()))?;
            io_gp::import(&bytes)?.score
        }
        None => engine::demo::score(),
    };
    if !args.tracks.is_empty() {
        let mut index = 0;
        score.tracks.retain(|_| {
            index += 1;
            args.tracks.contains(&(index - 1))
        });
    }
    let original = score.tracks.len();
    for _ in 1..args.copies.max(1) {
        let copies: Vec<model::Track> = score.tracks[..original].to_vec();
        score.tracks.extend(copies);
    }
    let soundfont_tracks: Vec<usize> = if args.soundfont_only {
        (0..score.tracks.len()).collect()
    } else {
        (0..score.tracks.len())
            .filter(|t| args.soundfont_tracks.contains(&(t % original)))
            .collect()
    };
    let no_amp_tracks = if args.no_amp {
        (0..score.tracks.len()).collect()
    } else {
        (0..score.tracks.len())
            .filter(|t| args.no_amp_tracks.contains(&(t % original)))
            .collect()
    };
    let font = std::fs::read(&args.soundfont)
        .with_context(|| format!("reading {}", args.soundfont.display()))?;
    let font = synth::load_soundfont(&font)?.font;
    let looping = match &args.looping {
        None => None,
        Some(text) => {
            let (a, b) = text
                .split_once("..")
                .ok_or_else(|| anyhow!("--loop takes FIRST..LAST"))?;
            let first: usize = a.trim().parse()?;
            let last: usize = b.trim().parse()?;
            if first == 0 || last < first {
                bail!("--loop takes FIRST..LAST, counting from 1");
            }
            Some(first - 1..last)
        }
    };
    // The file's mixer, then the flags on top.
    let mut mix = player::initial_mix(&score);
    let pair = |text: &str| -> Result<(usize, f32)> {
        let (track, value) = text
            .split_once('=')
            .ok_or_else(|| anyhow!("{text:?}: expected TRACK=VALUE"))?;
        Ok((track.trim().parse()?, value.trim().parse()?))
    };
    let change = |mix: &mut player::MixState, track: usize, update: player::MixUpdate| {
        mix.update(Some(track), &update);
    };
    for &track in &args.mute {
        let update = player::MixUpdate {
            mute: Some(true),
            ..Default::default()
        };
        change(&mut mix, track, update);
    }
    for &track in &args.solo {
        let update = player::MixUpdate {
            solo: Some(true),
            ..Default::default()
        };
        change(&mut mix, track, update);
    }
    for text in &args.volume {
        let (track, db) = pair(text)?;
        let update = player::MixUpdate {
            volume_db: Some(db),
            ..Default::default()
        };
        change(&mut mix, track, update);
    }
    for text in &args.pan {
        let (track, pan) = pair(text)?;
        let update = player::MixUpdate {
            pan: Some(pan),
            ..Default::default()
        };
        change(&mut mix, track, update);
    }
    mix.update(
        None,
        &player::MixUpdate {
            master_db: args.master,
            ..Default::default()
        },
    );
    // Instrument plugins chosen with --instrument TRACK=NAME.
    let mut plugin_tracks: Vec<(usize, PluginInfo)> = Vec::new();
    // --soundfont-track and --soundfont-only: the SoundFont, as chosen in the Track tab.
    let mut sounds: Vec<player::SoundChoice> = (0..score.tracks.len())
        .map(|t| {
            if soundfont_tracks.contains(&t) {
                player::SoundChoice::SoundFont
            } else {
                player::SoundChoice::Auto
            }
        })
        .collect();
    if !args.instruments.is_empty() {
        let (found, _) = plugins::scan(&args.paths);
        for text in &args.instruments {
            let (track, selector) = text
                .split_once('=')
                .ok_or_else(|| anyhow!("{text:?}: expected TRACK=NAME"))?;
            let track: usize = track.trim().parse()?;
            if track >= score.tracks.len() {
                bail!("the song has no track {track}");
            }
            let info = find_plugin(&found, selector.trim())?.clone();
            sounds[track] = player::SoundChoice::Plugin(player::plugin_key(&info));
            plugin_tracks.push((track, info));
        }
    }
    let settings = player::Settings {
        speed: args.speed,
        metronome: args.metronome,
        count_in: u32::from(args.count_in),
        silent_count_in: false,
        trainer: None,
        looping,
        loop_start: 0.0,
        loop_end: None,
        no_amp_tracks,
        sounds,
        mix: Some(mix),
    };
    let kit = if args.no_kit {
        None
    } else {
        match player::find_kit(args.kit.as_deref(), None) {
            Some(path) => Some(Arc::new(
                sampler::load(&path).with_context(|| format!("loading {}", path.display()))?,
            )),
            None => None,
        }
    };
    if args.offline {
        let sounds = player::Sounds {
            font: font.clone(),
            kit,
            plugins: plugin_tracks,
        };
        return transport_offline(&args, &score, &sounds, &settings);
    }
    let request = OutputRequest {
        host: args.host,
        device: args.device,
        buffer_frames: args.buffer,
        ..OutputRequest::default()
    };
    let mut player = player::Player::new(font, request);
    player.set_kit(kit);
    let started = Instant::now();
    player.play(&score, args.from.saturating_sub(1), &settings)?;
    println!(
        "play → cued in {:.1} ms",
        started.elapsed().as_secs_f64() * 1e3
    );
    let mut last = None;
    while started.elapsed().as_secs_f64() < args.seconds {
        let status = player.status();
        let line = match status {
            player::Status::Stopped => "stopped".to_string(),
            player::Status::CountIn { beat, beats, .. } => format!("count-in {beat}/{beats}"),
            player::Status::Playing(c) => format!(
                "bar {} (occurrence {}), {:.3} whole notes in",
                c.bar + 1,
                c.occurrence + 1,
                c.offset
            ),
        };
        println!("{:6.2} s  {line}", started.elapsed().as_secs_f64());
        if status == player::Status::Stopped && last.is_some() {
            break;
        }
        last = Some(status);
        std::thread::sleep(Duration::from_millis(250));
    }
    player.pause();
    Ok(())
}

/// `transport --offline`: renders the player's graph and reports what came out.
fn transport_offline(
    args: &TransportArgs,
    score: &model::Score,
    sounds: &player::Sounds,
    settings: &player::Settings,
) -> Result<()> {
    let block = args.buffer.unwrap_or(128) as usize;
    let rendered = player::render(
        sounds,
        score,
        args.from.saturating_sub(1),
        settings,
        args.rate,
        args.seconds,
        block,
        args.workers,
    )?;
    let rate = f64::from(rendered.sample_rate);
    println!(
        "{} tracks ({} on the guitar engine, {} of them through the amp; {} on the drum kit, {} on instrument plugins) + metronome, {} workers, blocks of {block} frames",
        rendered.tracks - 1,
        rendered.guitar_tracks,
        rendered.amped_tracks,
        rendered.kit_tracks,
        rendered.plugin_tracks,
        rendered.workers
    );
    let block_seconds = block as f64 / rate;
    let pct = |d: Duration| d.as_secs_f64() / block_seconds * 100.0;
    let over: Vec<String> = rendered
        .block_times
        .iter()
        .enumerate()
        .filter(|(_, t)| pct(**t) >= 50.0)
        .map(|(i, t)| format!("#{i} ({:.0} %)", pct(*t)))
        .collect();
    let mut times = rendered.block_times.clone();
    times.sort();
    let quantile = |q: f64| times[((times.len() - 1) as f64 * q) as usize];
    let total: Duration = times.iter().sum();
    println!(
        "render: {:.1} s of audio in {:.2} s; per block median {:.1} %, 99 % {:.1} %, max {:.1} % of real time; {} allocations on the audio thread",
        args.seconds,
        total.as_secs_f64(),
        pct(quantile(0.5)),
        pct(quantile(0.99)),
        pct(*times.last().unwrap_or(&Duration::ZERO)),
        rendered.allocations
    );
    if !over.is_empty() {
        println!(
            "blocks over half the budget: {} ({})",
            over.len(),
            over.iter().take(8).cloned().collect::<Vec<_>>().join(", ")
        );
    }
    let samples = &rendered.left;
    let peak = samples.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    let rms = (samples.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>()
        / samples.len().max(1) as f64)
        .sqrt();
    let clipped = samples.iter().filter(|x| x.abs() >= 1.0).count();
    let db = |x: f64| 20.0 * x.max(1e-12).log10();
    println!(
        "level: peak {:.1} dBFS, RMS {:.1} dBFS, {clipped} clipped samples{}",
        db(f64::from(peak)),
        db(rms),
        if rendered.sample_rate == 48_000 {
            format!(", {:.1} LUFS (left channel)", loudness(samples))
        } else {
            String::new()
        }
    );
    let channel_rms = |s: &[f32]| {
        (s.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / s.len().max(1) as f64).sqrt()
    };
    println!(
        "channels: left RMS {:.2} dBFS, right RMS {:.2} dBFS",
        db(channel_rms(&rendered.left)),
        db(channel_rms(&rendered.right))
    );
    // Onsets: 10 ms windows whose RMS jumps by 6 dB over the window before.
    let window = (rate / 100.0) as usize;
    let energies: Vec<f64> = samples
        .chunks(window)
        .map(|w| (w.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / w.len() as f64).sqrt())
        .collect();
    let onsets: Vec<String> = energies
        .windows(2)
        .enumerate()
        .filter(|(_, e)| e[1] > 1e-4 && e[1] > 2.0 * e[0])
        .map(|(i, _)| format!("{:.2}", (i + 1) as f64 * 0.01))
        .take(12)
        .collect();
    println!("first onsets (s): {}", onsets.join(" "));
    if let Some(path) = &args.wav {
        let interleaved: Vec<f32> = rendered
            .left
            .iter()
            .zip(&rendered.right)
            .flat_map(|(l, r)| [*l, *r])
            .collect();
        write_wav(path, &interleaved, rendered.sample_rate)?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

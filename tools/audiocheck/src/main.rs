// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `audiocheck`: audio devices, SoundFont playback and plugin hosting (spike S3).
//!
//! ```text
//! audiocheck devices                               # output devices of every audio host
//! audiocheck soundfont MuseScore_General.sf3      # load time of an SF2/SF3
//! audiocheck scan [--path DIR] [--load]            # find (and load) CLAP and VST3 plugins
//! audiocheck play --soundfont F.sf3 --buffer 128  # play the test riff, report the load
//! audiocheck play --instrument "clap:Surge XT" --effect "Dragonfly Room Reverb" --editor
//! audiocheck play --song song.gp --track 0 ...     # a track of a score instead of the riff
//! audiocheck play ... --offline --wav out.wav      # render without a device
//! audiocheck transport song.gp --soundfont F.sf3 --count-in --loop 4..8 --speed 0.75
//! audiocheck transport song.gp --soundfont F.sf3 --offline --wav out.wav --copies 8
//! audiocheck kit Taktloft_Rock_Kit.zip --wav groove.wav   # the drum kit: cost, levels, checks
//! audiocheck transport --demo --soundfont F.sf3 --kit K.zip --offline --wav drums.wav --track 3
//! audiocheck transport --demo --soundfont F.sf3 --offline --instrument 0="clap:Surge XT"
//! ```
//!
//! `transport` plays a score through the app's player (`crates/player`) and prints where the
//! cursor is every quarter second, to check the timing on a real device. With `--offline` it
//! renders the same tracks without a device instead (guitars and basses on the guitar engine
//! unless `--soundfont-track` names them) and reports levels, onsets and the render cost per
//! block; `--copies` plays every track several times over for a load test.
//!
//! Track names of scores are never printed, so the output can be shared.

mod kit;
mod notes;

use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use audio::{Engine, Graph, Output, OutputRequest, Processor, Sequence, StatsSnapshot, Track};
use clap::{Args, Parser, Subcommand};
use plugins::{AudioSetup, HostInfo, Kind, MainLoop, Plugin, PluginInfo};
use synth::{ChannelProgram, SoundFontInstrument};

#[global_allocator]
static ALLOCATOR: audio::CountingAllocator = audio::CountingAllocator;

#[derive(Parser)]
#[command(about = "Audio devices, SoundFont playback and plugin hosting checks (spike S3)")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List the output devices of every audio host
    Devices,
    /// Load a SoundFont (SF2 or SF3) and report what it took
    Soundfont {
        file: PathBuf,
        /// Also list its presets
        #[arg(long)]
        presets: bool,
    },
    /// Find CLAP and VST3 plugins in the standard folders and in --path
    Scan {
        /// Extra folder or plugin file (repeatable)
        #[arg(long = "path")]
        paths: Vec<PathBuf>,
        /// Also load each plugin, process a few blocks and unload it
        #[arg(long)]
        load: bool,
        /// With --load: open each editor for two seconds
        #[arg(long)]
        editor: bool,
    },
    /// Play an instrument and effects, live or offline, and report the load
    Play(Box<PlayArgs>),
    /// Play a score through the app's player and print the cursor
    Transport(Box<TransportArgs>),
    /// Load a drum kit, render a dense pattern and report cost and levels (ADR 0006)
    Kit(kit::KitArgs),
}

#[derive(Args)]
struct TransportArgs {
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

#[derive(Args)]
struct PlayArgs {
    /// SoundFont (SF2/SF3) as the instrument
    #[arg(long)]
    soundfont: Option<PathBuf>,
    /// General MIDI program for the riff's melody on the SoundFont
    #[arg(long, default_value_t = 0)]
    program: u8,
    /// Plugin instrument: name, optionally prefixed with "clap:" or "vst3:"
    #[arg(long)]
    instrument: Option<String>,
    /// Insert effect plugin, same syntax (repeatable, in order)
    #[arg(long = "effect")]
    effects: Vec<String>,
    /// Extra plugin folder or file (repeatable)
    #[arg(long = "path")]
    paths: Vec<PathBuf>,
    /// Guitar Pro file to play instead of the test riff
    #[arg(long)]
    song: Option<PathBuf>,
    /// Track of --song to play (repeatable; default: all)
    #[arg(long = "track")]
    tracks: Vec<usize>,
    /// Load everything N times (CPU headroom test)
    #[arg(long, default_value_t = 1)]
    copies: usize,
    /// Threads that help the audio thread render tracks (default: one fewer than the cores,
    /// at most 7); 0 renders every track on the audio thread
    #[arg(long)]
    workers: Option<usize>,
    /// How long to play
    #[arg(long, default_value_t = 10.0)]
    seconds: f64,
    /// Requested device buffer in frames (offline: block size, default 128)
    #[arg(long)]
    buffer: Option<u32>,
    /// Audio host, e.g. ALSA, JACK, WASAPI, ASIO
    #[arg(long)]
    host: Option<String>,
    /// Output device (part of its name)
    #[arg(long)]
    device: Option<String>,
    /// Sample rate (default: the device's)
    #[arg(long)]
    rate: Option<u32>,
    /// Render as fast as possible without a device
    #[arg(long)]
    offline: bool,
    /// With --offline: write the result to a 16-bit WAV file
    #[arg(long)]
    wav: Option<PathBuf>,
    /// Open the plugins' editors; play until they are closed or --seconds have passed
    #[arg(long)]
    editor: bool,
}

fn transport(args: TransportArgs) -> Result<()> {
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
    let soundfont_tracks = if args.soundfont_only {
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
    let mut sounds = vec![player::SoundChoice::Auto; score.tracks.len()];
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
        count_in: args.count_in,
        looping,
        soundfont_tracks,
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
        sample_rate: None,
        buffer_frames: args.buffer,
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
            player::Status::CountIn { beat, beats } => format!("count-in {beat}/{beats}"),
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

fn host_info() -> HostInfo {
    HostInfo {
        name: "Taktloft audiocheck".into(),
        vendor: "Taktloft".into(),
        url: "https://github.com/".into(),
        version: env!("CARGO_PKG_VERSION").into(),
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Devices => devices(),
        Command::Soundfont { file, presets } => soundfont(&file, presets),
        Command::Scan {
            paths,
            load,
            editor,
        } => scan(&paths, load, editor),
        Command::Play(args) => play(*args),
        Command::Transport(args) => transport(*args),
        Command::Kit(args) => kit::run(args),
    }
}

fn devices() -> Result<()> {
    for d in audio::list_devices() {
        let mark = if d.is_default { "*" } else { " " };
        println!("{mark} {:<8} {}  [{}]", d.host, d.name, d.default_format);
    }
    println!("(* = default output of that host)");
    Ok(())
}

fn soundfont(file: &Path, presets: bool) -> Result<()> {
    let start = Instant::now();
    let bytes = std::fs::read(file).with_context(|| format!("reading {}", file.display()))?;
    let read_time = start.elapsed();
    let loaded = synth::load_soundfont(&bytes)?;
    println!(
        "{}: {:.1} MB, read in {:.0} ms, loaded in {:.0} ms",
        plugins::short_path(file),
        bytes.len() as f64 / 1e6,
        read_time.as_secs_f64() * 1e3,
        loaded.load_time.as_secs_f64() * 1e3
    );
    if let Some(c) = &loaded.conversion {
        println!(
            "SF3: {} samples ({} compressed) decoded to {:.1} M frames ({:.0} MB as 16-bit) in {:.0} ms on {} threads; loops out of range: {}",
            c.samples,
            c.compressed,
            c.decoded_frames as f64 / 1e6,
            c.decoded_frames as f64 * 2.0 / 1e6,
            loaded.decode_time.as_secs_f64() * 1e3,
            std::thread::available_parallelism().map_or(1, |n| n.get()),
            c.loops_out_of_range
        );
    }
    let list = synth::presets(&loaded.font);
    println!("{} presets", list.len());
    if presets {
        for (bank, program, name) in list {
            println!("  {bank:3}:{program:3}  {name}");
        }
    }
    Ok(())
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Instrument => "instrument",
        Kind::Effect => "effect",
        Kind::Other => "other",
    }
}

fn scan(paths: &[PathBuf], load: bool, editor: bool) -> Result<()> {
    let start = Instant::now();
    let (found, failures) = plugins::scan(paths);
    println!(
        "{} plugins in {:.0} ms",
        found.len(),
        start.elapsed().as_secs_f64() * 1e3
    );
    for p in &found {
        println!(
            "  {:<4} {:<10} {:<36} {:<22} {:<10} {}",
            p.format.name(),
            kind_name(p.kind),
            p.name,
            p.vendor,
            p.version,
            plugins::short_path(&p.path)
        );
    }
    for (path, e) in &failures {
        println!("  FAILED {}: {e}", path.display());
    }
    if !load {
        return Ok(());
    }
    println!();
    let mut main_loop = MainLoop::new();
    let setup = AudioSetup {
        sample_rate: 48_000.0,
        max_frames: audio::MAX_BLOCK as u32,
    };
    let mut ok = 0;
    for info in &found {
        print!("{} {}: ", info.format.name(), info.name);
        let start = Instant::now();
        let (mut plugin, mut processor) = match Plugin::load(info, &host_info(), setup) {
            Ok(loaded) => loaded,
            Err(e) => {
                println!("LOAD FAILED: {e}");
                continue;
            }
        };
        let load_ms = start.elapsed().as_secs_f64() * 1e3;
        let instrument = info.kind == Kind::Instrument;
        // On its own thread, like a device callback: plugins may check which thread they're on.
        let peak = std::thread::scope(|scope| {
            scope
                .spawn(|| smoke_process(processor.as_mut(), instrument))
                .join()
        })
        .unwrap_or(0.0);
        print!(
            "loaded in {load_ms:.0} ms; {}; latency {}; output peak {}",
            plugin.ports(),
            plugin.latency(),
            dbfs(peak)
        );
        if editor && plugin.has_editor() {
            let mut plugins = [plugin];
            match main_loop.open_editor(&mut plugins[0]) {
                Ok(()) => {
                    let until = Instant::now() + Duration::from_secs(2);
                    while Instant::now() < until {
                        main_loop.run_once(&mut plugins, Duration::from_millis(16));
                    }
                    main_loop.close_editor(&mut plugins[0]);
                    print!("; editor opened");
                }
                Err(e) => print!("; EDITOR FAILED: {e}"),
            }
            let [p] = plugins;
            plugin = p;
        }
        println!();
        plugin.shutdown(&mut main_loop, Some(processor.into_any()));
        ok += 1;
    }
    println!("{ok} of {} plugins loaded", found.len());
    Ok(())
}

/// Processes one second in blocks of 512 (a chord for instruments, a click for effects) and
/// returns the output peak.
fn smoke_process(p: &mut dyn Processor, instrument: bool) -> f32 {
    let mut left = vec![0.0f32; 512];
    let mut right = vec![0.0f32; 512];
    let mut peak = 0.0f32;
    audio::set_audio_thread(true);
    p.start();
    for block in 0..94 {
        let mut events = Vec::new();
        left.fill(0.0);
        right.fill(0.0);
        if instrument && block == 0 {
            for key in [48, 52, 55] {
                events.push(audio::Event {
                    frame: 0,
                    kind: audio::EventKind::NoteOn {
                        channel: 0,
                        key,
                        velocity: 0.8,
                    },
                });
            }
        }
        if instrument && block == 60 {
            events.push(audio::Event {
                frame: 0,
                kind: audio::EventKind::AllNotesOff,
            });
        }
        if !instrument && block % 20 == 0 {
            left[0] = 0.5;
            right[0] = 0.5;
        }
        p.process(&events, &mut left, &mut right);
        peak = left
            .iter()
            .chain(right.iter())
            .fold(peak, |m, x| m.max(x.abs()));
    }
    p.stop();
    audio::set_audio_thread(false);
    peak
}

fn dbfs(peak: f32) -> String {
    if peak <= 0.0 {
        "silent".into()
    } else {
        format!("{:.1} dBFS", 20.0 * peak.log10())
    }
}

/// One instrument source for a track.
enum Source {
    Font(Arc<synth::SoundFont>),
    Plugin(PluginInfo),
}

fn find_plugin<'a>(list: &'a [PluginInfo], selector: &str) -> Result<&'a PluginInfo> {
    let matches = plugins::select(list, selector);
    match matches.as_slice() {
        [one] => Ok(one),
        [] => bail!("no plugin matches {selector:?} (try `audiocheck scan`)"),
        many => {
            let names: Vec<String> = many
                .iter()
                .map(|p| format!("{}:{}", p.format.name().to_lowercase(), p.name))
                .collect();
            bail!(
                "{selector:?} matches several plugins: {}; add clap: or vst3:",
                names.join(", ")
            )
        }
    }
}

fn play(args: PlayArgs) -> Result<()> {
    if args.soundfont.is_some() == args.instrument.is_some() {
        bail!("give exactly one of --soundfont and --instrument");
    }
    let output = if args.offline {
        None
    } else {
        let output = Output::open(&OutputRequest {
            host: args.host.clone(),
            device: args.device.clone(),
            sample_rate: args.rate,
            buffer_frames: args.buffer,
        })?;
        println!("device: {}", output.description());
        Some(output)
    };
    let sample_rate = output
        .as_ref()
        .map_or(args.rate.unwrap_or(48_000), |o| o.sample_rate());
    let setup = AudioSetup {
        sample_rate: f64::from(sample_rate),
        max_frames: audio::MAX_BLOCK as u32,
    };

    // What to play: (notes, loop seconds, channel programs for a SoundFont).
    let parts: Vec<(Vec<audio::Note>, f64, Vec<ChannelProgram>)> = match &args.song {
        None => {
            let font_mode = args.soundfont.is_some();
            let programs = vec![
                ChannelProgram {
                    channel: 0,
                    bank: 0,
                    program: args.program,
                },
                // Electric bass (finger) under the arpeggio.
                ChannelProgram {
                    channel: 1,
                    bank: 0,
                    program: 33,
                },
            ];
            let bass_channel = if font_mode { 1 } else { 0 };
            vec![(
                notes::riff(bass_channel, font_mode),
                notes::RIFF_SECONDS,
                programs,
            )]
        }
        Some(path) => {
            let bytes =
                std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
            let score = io_gp::import(&bytes)?.score;
            let selected: Vec<usize> = if args.tracks.is_empty() {
                (0..score.tracks.len()).collect()
            } else {
                args.tracks.clone()
            };
            let performance = playback::Performance::compile(&score);
            let mut parts = Vec::new();
            for t in selected {
                let part = notes::track_part(&performance, t)
                    .ok_or_else(|| anyhow!("the song has no track {t}"))?;
                println!(
                    "track {t}: {} notes, {:.1} s, {}",
                    part.notes.len(),
                    part.seconds,
                    if part.is_drums {
                        "drums".to_string()
                    } else {
                        format!("GM program {}", part.program)
                    }
                );
                let programs = vec![ChannelProgram {
                    channel: part.channel,
                    bank: if part.is_drums { 128 } else { 0 },
                    program: if part.is_drums { 0 } else { part.program },
                }];
                parts.push((part.notes, part.seconds, programs));
            }
            parts
        }
    };

    let source = match (&args.soundfont, &args.instrument) {
        (Some(file), _) => {
            let bytes =
                std::fs::read(file).with_context(|| format!("reading {}", file.display()))?;
            let loaded = synth::load_soundfont(&bytes)?;
            println!(
                "soundfont: {} loaded in {:.0} ms",
                plugins::short_path(file),
                loaded.load_time.as_secs_f64() * 1e3
            );
            Source::Font(loaded.font)
        }
        (None, Some(selector)) => {
            let (list, _) = plugins::scan(&args.paths);
            Source::Plugin(find_plugin(&list, selector)?.clone())
        }
        (None, None) => unreachable!(),
    };
    let effect_infos: Vec<PluginInfo> = if args.effects.is_empty() {
        Vec::new()
    } else {
        let (list, _) = plugins::scan(&args.paths);
        args.effects
            .iter()
            .map(|s| find_plugin(&list, s).cloned())
            .collect::<Result<_>>()?
    };

    let mut loaded_plugins: Vec<Plugin> = Vec::new();
    let mut tracks = Vec::new();
    let load_start = Instant::now();
    for copy in 0..args.copies.max(1) {
        for (i, (notes, seconds, programs)) in parts.iter().enumerate() {
            let instrument: Box<dyn Processor> = match &source {
                Source::Font(font) => Box::new(SoundFontInstrument::new(
                    "SoundFont",
                    font,
                    sample_rate,
                    programs,
                )?),
                Source::Plugin(info) => {
                    let (plugin, processor) = Plugin::load(info, &host_info(), setup)?;
                    loaded_plugins.push(plugin);
                    processor
                }
            };
            let mut inserts = Vec::new();
            for info in &effect_infos {
                let (plugin, processor) = Plugin::load(info, &host_info(), setup)?;
                loaded_plugins.push(plugin);
                inserts.push(audio::Insert::new(inserts.len() as u64, processor));
            }
            tracks.push(Track {
                name: format!("copy {copy} part {i}"),
                instrument,
                inserts,
                sequence: Sequence::new(notes, *seconds, f64::from(sample_rate)),
                gain: 0.7 / (parts.len() as f32).sqrt(),
            });
        }
    }
    println!(
        "{} tracks, {} plugin instances, loaded in {:.0} ms",
        tracks.len(),
        loaded_plugins.len(),
        load_start.elapsed().as_secs_f64() * 1e3
    );
    for p in &loaded_plugins {
        println!("  {}: {}; latency {}", p.name(), p.ports(), p.latency());
    }

    let mut main_loop = MainLoop::new();
    let graph = match args.workers {
        Some(workers) => Graph::with_workers(tracks, Vec::new(), workers),
        None => Graph::new(tracks, Vec::new()),
    };
    println!(
        "rendering on the audio thread + {} workers",
        graph.workers()
    );
    let graph = match output {
        None => render_offline(graph, &args, sample_rate)?,
        Some(output) => play_live(graph, &output, &args, &mut main_loop, &mut loaded_plugins)?,
    };

    // Hand every processor back to its plugin, so it is deactivated on this thread.
    let mut returned: Vec<Box<dyn Any + Send>> = graph
        .into_processors()
        .into_iter()
        .map(|p| p.into_any())
        .collect();
    for plugin in loaded_plugins {
        let index = returned.iter().position(|p| plugin.owns(p.as_ref()));
        let processor = index.map(|i| returned.swap_remove(i));
        plugin.shutdown(&mut main_loop, processor);
    }
    Ok(())
}

fn render_offline(mut graph: Graph, args: &PlayArgs, sample_rate: u32) -> Result<Graph> {
    let block = args.buffer.unwrap_or(128) as usize;
    let total = (args.seconds * f64::from(sample_rate)) as usize;
    let mut left = vec![0.0f32; block];
    let mut right = vec![0.0f32; block];
    let mut wav = args.wav.as_ref().map(|_| Vec::with_capacity(total * 2));
    let mut times = Vec::with_capacity(total / block + 1);
    let allocations_before = audio::audio_thread_allocations();
    graph.set_playing(true);
    let started = Instant::now();
    // On its own thread, like a device callback: plugins may check which thread they're on.
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut done = 0;
            audio::set_audio_thread(true);
            graph.start();
            while done < total {
                let n = block.min(total - done);
                let t = Instant::now();
                graph.render(&mut left[..n], &mut right[..n]);
                times.push(t.elapsed());
                if let Some(wav) = wav.as_mut() {
                    for i in 0..n {
                        wav.push(left[i]);
                        wav.push(right[i]);
                    }
                }
                done += n;
            }
            graph.stop();
            audio::set_audio_thread(false);
        });
    });
    let elapsed = started.elapsed();
    let allocations = audio::audio_thread_allocations() - allocations_before;

    let block_seconds = block as f64 / f64::from(sample_rate);
    let pct = |d: Duration| d.as_secs_f64() / block_seconds * 100.0;
    // Which blocks went over budget: the first one (plugins warming up) is harmless, a
    // recurring one is not.
    let over: Vec<String> = times
        .iter()
        .enumerate()
        .filter(|(_, t)| pct(**t) >= 100.0)
        .map(|(i, t)| format!("#{i} ({:.0} %)", pct(*t)))
        .take(10)
        .collect();
    times.sort();
    let quantile = |q: f64| times[((times.len() - 1) as f64 * q) as usize];
    println!(
        "offline: {:.1} s of audio in {:.2} s ({:.0}× real time), blocks of {block} frames ({:.2} ms)",
        args.seconds,
        elapsed.as_secs_f64(),
        args.seconds / elapsed.as_secs_f64(),
        block_seconds * 1e3
    );
    println!(
        "block time as % of its duration: median {:.1} %, p99 {:.1} %, p99.9 {:.1} %, max {:.1} %",
        pct(quantile(0.5)),
        pct(quantile(0.99)),
        pct(quantile(0.999)),
        pct(*times.last().unwrap())
    );
    println!(
        "blocks over budget: {} of {}{}; allocations while rendering: {allocations}",
        times.iter().filter(|&&t| pct(t) >= 100.0).count(),
        times.len(),
        if over.is_empty() {
            String::new()
        } else {
            format!(" ({})", over.join(", "))
        }
    );
    if let (Some(path), Some(samples)) = (&args.wav, wav) {
        write_wav(path, &samples, sample_rate)?;
        let peak = samples.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        println!("wrote {} (peak {})", path.display(), dbfs(peak));
    }
    Ok(graph)
}

fn print_interval(seconds: f64, delta: &StatsSnapshot, sample_rate: f64) {
    println!(
        "{seconds:6.1} s  load {:5.1} %  buffers {}–{}  callbacks {:5}  overruns {}  late {}  xruns {}",
        delta.average_load_percent(sample_rate),
        delta.min_frames,
        delta.max_frames,
        delta.callbacks,
        delta.overruns(),
        delta.late_callbacks,
        delta.xruns
    );
}

fn play_live(
    graph: Graph,
    output: &Output,
    args: &PlayArgs,
    main_loop: &mut MainLoop,
    plugins: &mut [Plugin],
) -> Result<Graph> {
    let mut engine = Engine::start(output, graph)?;
    let sample_rate = engine.sample_rate();
    engine.play();
    let mut editors = 0;
    if args.editor {
        for p in plugins.iter_mut() {
            match main_loop.open_editor(p) {
                Ok(()) => editors += 1,
                Err(e) => println!("{}: {e}", p.name()),
            }
        }
    }
    let start = Instant::now();
    let mut last = engine.stats().snapshot();
    let mut last_print = start;
    let mut after_warmup: Option<u64> = None;
    loop {
        main_loop.run_once(plugins, Duration::from_millis(10));
        let now = Instant::now();
        if now.duration_since(last_print) >= Duration::from_secs(1) {
            let snap = engine.stats().snapshot();
            print_interval(
                now.duration_since(start).as_secs_f64(),
                &snap.since(&last),
                sample_rate,
            );
            if after_warmup.is_none() {
                after_warmup = Some(audio::audio_thread_allocations());
            }
            last = snap;
            last_print = now;
        }
        let elapsed = now.duration_since(start).as_secs_f64();
        let editors_closed = editors > 0 && plugins.iter().all(|p| !p.editor_is_open());
        if elapsed >= args.seconds || editors_closed {
            break;
        }
    }
    let total = engine.stats().snapshot();
    let errors = engine.reported_errors();
    let callback_realtime = engine.realtime();
    let realtime_workers = engine.realtime_workers();
    let played = start.elapsed().as_secs_f64();
    let allocations = audio::audio_thread_allocations();
    let graph = engine.stop()?;

    println!();
    println!(
        "played {played:.1} s: {} callbacks of {}–{} frames",
        total.callbacks, total.min_frames, total.max_frames
    );
    println!(
        "real-time priority: callback thread {}, {realtime_workers} workers",
        match callback_realtime {
            Some(true) => "yes",
            Some(false) => "no (refused)",
            None => "set by the driver",
        }
    );
    println!(
        "DSP load: average {:.1} %, highest single callback {:.1} % of its buffer",
        total.average_load_percent(sample_rate),
        total.max_load_permille as f64 / 10.0
    );
    let h = total.load_histogram;
    println!(
        "callbacks by load: <10% {}, <25% {}, <50% {}, <75% {}, <100% {}, overrun {}",
        h[0], h[1], h[2], h[3], h[4], h[5]
    );
    println!(
        "late callbacks {}, xruns {}, other driver errors {}{}",
        total.late_callbacks,
        total.xruns,
        total.errors,
        if errors.is_empty() {
            String::new()
        } else {
            format!(" (reported: {})", errors.join(", "))
        }
    );
    println!(
        "allocations on the audio thread: {allocations} in total, {} after the first second; dropped events {}",
        allocations - after_warmup.unwrap_or(allocations),
        total.dropped_events
    );
    Ok(graph)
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

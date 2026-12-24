// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `audiocheck play`: the test riff (or one track of a score) through plugins or a SoundFont.

use std::any::Any;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use audio::{Engine, Graph, Output, OutputRequest, Processor, Sequence, StatsSnapshot, Track};
use clap::Args;
use plugins::{AudioSetup, MainLoop, Plugin, PluginInfo};
use synth::{ChannelProgram, SoundFontInstrument};

use crate::host_info;
use crate::report::{dbfs, write_wav};

#[derive(Args)]
pub(crate) struct PlayArgs {
    /// SoundFont (SF2/SF3) as the instrument
    #[arg(long)]
    soundfont: Option<PathBuf>,
    /// General MIDI program for the riff's melody on the SoundFont
    #[arg(long, default_value_t = 0)]
    program: u8,
    /// SoundFont bank of that program (variations of it; bank 17 holds the "Expr." presets)
    #[arg(long, default_value_t = 0)]
    bank: u8,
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

/// One instrument source for a track.
enum Source {
    Font(Arc<synth::SoundFont>),
    Plugin(PluginInfo),
}

pub(crate) fn find_plugin<'a>(list: &'a [PluginInfo], selector: &str) -> Result<&'a PluginInfo> {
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

pub(crate) fn play(args: PlayArgs) -> Result<()> {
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
            ..OutputRequest::default()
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
                    bank: args.bank,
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
                crate::notes::riff(bass_channel, font_mode),
                crate::notes::RIFF_SECONDS,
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
                let part = crate::notes::track_part(&performance, t)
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
    let mut engine = Engine::start(output, graph).map_err(audio::Error::from)?;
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

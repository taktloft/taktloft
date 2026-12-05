// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `audiocheck devices`, `soundfont` and `scan`: what the machine and its plugins offer.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use audio::Processor;
use plugins::{AudioSetup, Kind, MainLoop, Plugin};

use crate::host_info;
use crate::report::dbfs;

pub(crate) fn devices() -> Result<()> {
    for d in audio::list_devices() {
        let mark = if d.is_default { "*" } else { " " };
        println!("{mark} {:<8} {}  [{}]", d.host, d.name, d.default_format);
    }
    println!("(* = default output of that host)");
    Ok(())
}

pub(crate) fn soundfont(file: &Path, presets: bool) -> Result<()> {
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

pub(crate) fn scan(paths: &[PathBuf], load: bool, editor: bool) -> Result<()> {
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

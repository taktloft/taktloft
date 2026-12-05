// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `audiocheck kit`: loads a drum kit (ADR 0006), renders a dense synthetic pattern through the
//! sampler and reports the cost, the levels and a few sanity checks (round robins differ,
//! velocity raises the level, a closed hi-hat chokes the open one).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use audio::{Event, EventKind, Processor};
use clap::Args;
use sampler::{Kit, KitInstrument};

#[derive(Args)]
pub struct KitArgs {
    /// The kit (.zip, .sfz or folder); default: where the app looks (TAKTLOFT_KIT, sounds/)
    file: Option<PathBuf>,
    /// Write the rendered pattern to a 16-bit WAV file
    #[arg(long)]
    wav: Option<PathBuf>,
    /// Seconds of pattern
    #[arg(long, default_value_t = 30.0)]
    seconds: f64,
    /// Sample rate
    #[arg(long, default_value_t = 48_000)]
    rate: u32,
    /// Frames per block
    #[arg(long, default_value_t = 128)]
    block: usize,
    /// Also write a tour of the kit to a WAV file: every key at three velocities, then the
    /// chokes
    #[arg(long)]
    tour: Option<PathBuf>,
}

const BPM: f64 = 200.0;

/// Seeded numbers for the velocity variation.
struct Lcg(u32);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

fn on(key: u8, velocity: f32) -> EventKind {
    EventKind::NoteOn {
        channel: 9,
        key,
        velocity: velocity.clamp(0.05, 1.0),
    }
}

/// The dense pattern: double kick on every 16th (35 and 36 alternating), ride on every 16th,
/// crash on every bar, snare on 2 and 4, a tom fill in the last beat of every fourth bar.
/// Returns (frame, event), sorted.
fn pattern(seconds: f64, rate: u32) -> Vec<(usize, EventKind)> {
    let step = 60.0 / BPM / 4.0;
    let steps = (seconds / step) as usize;
    let mut rng = Lcg(7);
    let mut events = Vec::new();
    for n in 0..steps {
        let frame = (n as f64 * step * f64::from(rate)) as usize;
        let in_bar = n % 16;
        let bar = n / 16;
        let fill = bar % 4 == 3 && in_bar >= 12;
        let accent = if in_bar % 4 == 0 { 0.1 } else { 0.0 };
        if fill {
            let key = [48, 47, 45, 41][in_bar - 12];
            events.push((frame, on(key, 0.75 + 0.25 * rng.next())));
        } else {
            let kick = if n % 2 == 0 { 36 } else { 35 };
            events.push((frame, on(kick, 0.7 + 0.2 * rng.next())));
        }
        events.push((frame, on(51, 0.45 + accent + 0.2 * rng.next())));
        if in_bar == 4 || in_bar == 12 {
            events.push((frame, on(38, 0.85 + 0.15 * rng.next())));
        }
        if in_bar == 0 {
            events.push((frame, on(49, 0.9)));
        }
    }
    events
}

/// Renders `events` through `inst` in blocks; returns the audio and each block's time and the
/// voices sounding before and after it.
struct Run {
    left: Vec<f32>,
    right: Vec<f32>,
    times: Vec<Duration>,
    voices: Vec<(usize, usize)>,
}

fn render(
    inst: &mut KitInstrument,
    events: &[(usize, EventKind)],
    frames: usize,
    block: usize,
) -> Run {
    let mut run = Run {
        left: vec![0.0; frames],
        right: vec![0.0; frames],
        times: Vec::new(),
        voices: Vec::new(),
    };
    let mut next = 0;
    let mut block_events: Vec<Event> = Vec::with_capacity(64);
    let mut start = 0;
    while start < frames {
        let len = block.min(frames - start);
        block_events.clear();
        while next < events.len() && events[next].0 < start + len {
            block_events.push(Event {
                frame: (events[next].0 - start) as u32,
                kind: events[next].1,
            });
            next += 1;
        }
        let before = inst.active_voices();
        audio::set_audio_thread(true);
        let t = Instant::now();
        inst.process(
            &block_events,
            &mut run.left[start..start + len],
            &mut run.right[start..start + len],
        );
        let elapsed = t.elapsed();
        audio::set_audio_thread(false);
        run.times.push(elapsed);
        run.voices.push((before, inst.active_voices()));
        start += len;
    }
    run
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

fn rms_db(x: &[f32]) -> f32 {
    let p = x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32;
    10.0 * p.max(1e-20).log10()
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-10).log10()
}

pub fn run(args: KitArgs) -> Result<()> {
    let path = args
        .file
        .clone()
        .or_else(|| player::find_kit(None, None))
        .ok_or_else(|| {
            anyhow!(
                "no kit given and none found (TAKTLOFT_KIT, sounds/{})",
                player::KIT_FILE
            )
        })?;
    let kit = sampler::load(&path).with_context(|| format!("loading {}", path.display()))?;
    let info = kit.info().clone();
    println!(
        "{}: {} regions, {} samples, {:.1} M frames, {:.1} MB decoded; loaded in {:.2} s (decoding {:.2} s on {} threads)",
        path.display(),
        info.regions,
        info.samples,
        info.frames as f64 / 1e6,
        info.bytes as f64 / 1e6,
        info.load_time.as_secs_f64(),
        info.decode_time.as_secs_f64(),
        std::thread::available_parallelism().map_or(1, |n| n.get())
    );
    for w in &info.warnings {
        println!("warning: {w}");
    }
    let kit = Arc::new(kit);
    let rate = args.rate;
    let frames = (args.seconds * f64::from(rate)) as usize;

    // The dense pattern.
    let events = pattern(args.seconds, rate);
    let mut inst = KitInstrument::new(&kit, rate);
    let allocations_before = audio::audio_thread_allocations();
    let run = render(&mut inst, &events, frames + rate as usize * 2, args.block);
    let allocations = audio::audio_thread_allocations() - allocations_before;
    let block_seconds = args.block as f64 / f64::from(rate);
    let pct = |d: Duration| d.as_secs_f64() / block_seconds * 100.0;
    let mut sorted = run.times.clone();
    sorted.sort();
    let q = |p: f64| sorted[((sorted.len() - 1) as f64 * p) as usize];
    let total: f64 = run.times.iter().map(Duration::as_secs_f64).sum();
    let voice_frames: f64 = run
        .voices
        .iter()
        .map(|(a, b)| (*a + *b) as f64 / 2.0 * args.block as f64)
        .sum();
    let peak_voices = run.voices.iter().map(|v| v.1).max().unwrap_or(0);
    let ns_per = total / voice_frames * 1e9;
    println!(
        "pattern: {} notes in {:.0} s at {BPM} bpm; peak voices {peak_voices}; allocations on the audio thread {allocations}",
        events.len(),
        args.seconds
    );
    println!(
        "block cost ({} frames, {:.2} ms): median {:.2} %, p99 {:.2} %, max {:.2} % (budget: 3 % and 10 %); {ns_per:.1} ns per voice-frame (budget 15)",
        args.block,
        block_seconds * 1e3,
        pct(q(0.5)),
        pct(q(0.99)),
        pct(*sorted.last().unwrap()),
    );
    let mono: Vec<f32> = run
        .left
        .iter()
        .zip(&run.right)
        .map(|(l, r)| (l + r) / 2.0)
        .collect();
    let pk = peak(&run.left).max(peak(&run.right));
    let loud = if rate == 48_000 {
        format!(", {:.1} LUFS", crate::report::loudness(&mono[..frames]))
    } else {
        String::new()
    };
    let max_step = run
        .left
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    println!(
        "levels: peak {:.1} dBFS, RMS {:.1} dBFS{loud}; largest step between samples {:.2} of the peak; non-finite samples {}",
        db(pk),
        rms_db(&run.left[..frames]),
        max_step / pk,
        run.left
            .iter()
            .chain(&run.right)
            .filter(|v| !v.is_finite())
            .count()
    );

    checks(&kit, rate, args.block);
    sweep(&kit, rate, args.block);

    if let Some(path) = &args.tour {
        let (events, seconds) = tour(&kit, rate);
        let mut inst = KitInstrument::new(&kit, rate);
        let run = render(
            &mut inst,
            &events,
            (seconds * f64::from(rate)) as usize,
            args.block,
        );
        let interleaved: Vec<f32> = run
            .left
            .iter()
            .zip(&run.right)
            .flat_map(|(l, r)| [*l, *r])
            .collect();
        println!(
            "tour: {:.0} s, peak {:.1} dBFS",
            seconds,
            db(peak(&run.left).max(peak(&run.right)))
        );
        crate::report::write_wav(path, &interleaved, rate)?;
        println!("wrote {}", path.display());
    }
    if let Some(path) = &args.wav {
        let interleaved: Vec<f32> = run
            .left
            .iter()
            .zip(&run.right)
            .flat_map(|(l, r)| [*l, *r])
            .collect();
        crate::report::write_wav(path, &interleaved, rate)?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

/// Every key of the kit at three velocities, 1.4 s apart (a bar of rest after the cymbals),
/// then the chokes.
fn tour(kit: &Kit, rate: u32) -> (Vec<(usize, EventKind)>, f64) {
    let keys = kit.keys();
    let mut events = Vec::new();
    let mut t = 0.3;
    let at = |t: f64| (t * f64::from(rate)) as usize;
    let order = [
        36u8, 35, 38, 91, 37, 42, 44, 46, 92, 48, 47, 45, 41, 51, 93, 53, 59, 126, 127, 49, 55, 57,
        52,
    ];
    for key in order.into_iter().filter(|k| keys[usize::from(*k)]) {
        let cymbal = matches!(
            key,
            51 | 93 | 53 | 59 | 126 | 127 | 49 | 55 | 57 | 52 | 46 | 92
        );
        for velocity in [0.3, 0.6, 1.0] {
            events.push((at(t), on(key, velocity)));
            t += if cymbal { 2.2 } else { 1.0 };
        }
        t += 0.4;
    }
    // Chokes: crash then choke, ride then choke, open hi-hat then closed.
    for (hit, choke) in [(49u8, 97u8), (51, 94), (57, 98), (52, 96), (46, 42)] {
        if keys[usize::from(hit)] && keys[usize::from(choke)] {
            events.push((at(t), on(hit, 0.9)));
            events.push((at(t + 0.6), on(choke, 0.9)));
            t += 2.5;
        }
    }
    events.sort_by_key(|e| e.0);
    (events, t + 2.0)
}

/// One hit (or several) rendered alone for `seconds`.
fn solo(
    kit: &Arc<Kit>,
    rate: u32,
    block: usize,
    events: &[(usize, EventKind)],
    seconds: f64,
) -> Run {
    let mut inst = KitInstrument::new(kit, rate);
    render(
        &mut inst,
        events,
        (seconds * f64::from(rate)) as usize,
        block,
    )
}

fn checks(kit: &Arc<Kit>, rate: u32, block: usize) {
    let keys = kit.keys();
    let ok = |b: bool| if b { "ok" } else { "FAILED" };

    if keys[38] {
        // Velocity raises the level.
        let peaks: Vec<f32> = [0.2f32, 0.5, 0.8, 1.0]
            .iter()
            .map(|&v| peak(&solo(kit, rate, block, &[(0, on(38, v))], 0.5).left))
            .collect();
        let rising = peaks.windows(2).all(|w| w[1] >= w[0]);
        println!(
            "snare peak at velocity 0.2/0.5/0.8/1.0: {:.1} / {:.1} / {:.1} / {:.1} dBFS: {}",
            db(peaks[0]),
            db(peaks[1]),
            db(peaks[2]),
            db(peaks[3]),
            ok(rising)
        );
        // Round robins: the same hit eight times in a row, in one instrument.
        for (key, name) in [(38u8, "snare"), (36, "kick"), (42, "closed hi-hat")] {
            if !keys[usize::from(key)] {
                continue;
            }
            let mut inst = KitInstrument::new(kit, rate);
            let mut renders: Vec<Vec<f32>> = Vec::new();
            for _ in 0..8 {
                let mut r = render(&mut inst, &[(0, on(key, 0.8))], rate as usize / 2, block);
                r.left.truncate(4000);
                renders.push(r.left);
            }
            let mut distinct: Vec<&Vec<f32>> = Vec::new();
            for r in &renders {
                if !distinct.iter().any(|d| {
                    d.iter()
                        .zip(r)
                        .map(|(a, b)| (a - b).abs())
                        .fold(0.0, f32::max)
                        < 1e-4
                }) {
                    distinct.push(r);
                }
            }
            println!(
                "{name}: 8 hits at the same velocity sound like {} different samples: {}",
                distinct.len(),
                ok(distinct.len() >= 2)
            );
        }
    }

    // Choke: a closed hi-hat 200 ms after an open one ends the open one.
    if keys[46] && keys[42] {
        let secs = 1.6;
        let at = rate as usize / 5;
        let open = solo(kit, rate, block, &[(0, on(46, 0.8))], secs);
        let closed = solo(kit, rate, block, &[(at, on(42, 0.8))], secs);
        let both = solo(
            kit,
            rate,
            block,
            &[(0, on(46, 0.8)), (at, on(42, 0.8))],
            secs,
        );
        // What the closed hit leaves of the open one: both minus the closed hit alone.
        let from = (0.3 * f64::from(rate)) as usize;
        let to = (1.5 * f64::from(rate)) as usize;
        let left_over: Vec<f32> = both.left[from..to]
            .iter()
            .zip(&closed.left[from..to])
            .map(|(b, c)| b - c)
            .collect();
        let ring = rms_db(&open.left[from..to]);
        let rest = rms_db(&left_over);
        println!(
            "open hi-hat ring at 0.3-1.5 s: {ring:.1} dB RMS; after a closed hit at 0.2 s: {rest:.1} dB RMS ({:.0} dB lower): {}",
            ring - rest,
            ok(ring - rest > 30.0)
        );
    }
    // Crash choke.
    if keys[49] && keys[97] {
        let alone = solo(kit, rate, block, &[(0, on(49, 0.9))], 3.0);
        let choked = solo(
            kit,
            rate,
            block,
            &[(0, on(49, 0.9)), (rate as usize / 2, on(97, 0.9))],
            3.0,
        );
        let from = (1.0 * f64::from(rate)) as usize;
        let to = (3.0 * f64::from(rate)) as usize;
        println!(
            "crash at 1-3 s: {:.1} dB RMS; choked at 0.5 s: {:.1} dB RMS: {}",
            rms_db(&alone.left[from..to]),
            rms_db(&choked.left[from..to]),
            ok(rms_db(&choked.left[from..to]) < -90.0)
        );
    }
}

/// Cost per voice-frame at about 32, 64 and 128 voices: several instances, each holding the
/// cymbals of the kit ringing (one hit per cymbal key, up to four hits each).
fn sweep(kit: &Arc<Kit>, rate: u32, block: usize) {
    let keys = kit.keys();
    let cymbals: Vec<u8> = [49u8, 57, 51, 53, 59, 127, 52, 55, 93, 126]
        .into_iter()
        .filter(|k| keys[usize::from(*k)])
        .collect();
    if cymbals.is_empty() {
        return;
    }
    let mut line = String::from("sweep:");
    for target in [32usize, 64, 128] {
        let per = cymbals.len() * 2;
        let count = target.div_ceil(per);
        let mut instruments: Vec<KitInstrument> =
            (0..count).map(|_| KitInstrument::new(kit, rate)).collect();
        let events: Vec<Event> = cymbals
            .iter()
            .flat_map(|&k| (0..2).map(move |i| (k, i)))
            .enumerate()
            .map(|(n, (k, _))| Event {
                frame: n as u32,
                kind: on(k, 0.9),
            })
            .collect();
        let (mut l, mut r) = (vec![0.0f32; block], vec![0.0f32; block]);
        for inst in &mut instruments {
            inst.process(&events, &mut l, &mut r);
        }
        let voices: usize = instruments.iter().map(KitInstrument::active_voices).sum();
        let blocks = 400;
        let t = Instant::now();
        for _ in 0..blocks {
            for inst in &mut instruments {
                inst.process(&[], &mut l, &mut r);
            }
        }
        let secs = t.elapsed().as_secs_f64();
        let ns = secs / (blocks * block) as f64 / voices as f64 * 1e9;
        let pct = secs / blocks as f64 / (block as f64 / f64::from(rate)) * 100.0;
        line += &format!("  {voices} voices: {ns:.1} ns per voice-frame, {pct:.1} % of a block;");
    }
    println!("{line}");
}

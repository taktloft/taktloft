// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `perfbench`: times what the performance budgets of plan §16 name, on songs it generates
//! ([`song`]), and prints the results as one line of JSON. `scripts/perf.mjs` runs it for a
//! pull request and its base in turns and compares the two (#174).
//!
//! ```text
//! perfbench --song benchmark --soundfont apps/desktop/sounds/MuseScore_General.sf3
//! ```
//!
//! What it leaves out, because it needs a window or a sound card: sending an answer to the
//! webview and drawing it (`ui/scripts/measure.mjs`), and opening the audio device with its
//! latency (about 32 ms on Windows; `docs/windows-test-session.md`).
//!
//! `scripts/perf.mjs` also builds this folder's code against the base, so that both sides do
//! the same work: use only API that has been there for a while.

mod song;

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, ensure};
use clap::Parser;
use engine::edit::{
    CursorRef, EditCode, EditCommand, FLAG_AFTER, Selection, encode_edit, encode_selection,
};
use engine::native::{FORMAT_LEVEL, NativeOut, write};
use engine::protocol::{Command, CommandKind, encode_command};
use engine::{Engine, ViewMode};
use layout::{Layout, Options};
use model::NotePitch;
use serde_json::{Map, Value, json};
use song::Size;

#[derive(Parser)]
#[command(about = "Times the performance budgets on generated songs; prints JSON")]
struct Args {
    #[arg(long, value_enum)]
    song: Size,
    /// How often to repeat each measurement but the keystrokes.
    #[arg(long, default_value_t = 9)]
    repeat: usize,
    /// How many keystrokes of each kind.
    #[arg(long, default_value_t = 1000)]
    keys: usize,
    /// The SoundFont for "play"; without one it is left out.
    #[arg(long)]
    soundfont: Option<PathBuf>,
    /// Writes the song to this file (`.gp`) and measures nothing.
    #[arg(long)]
    write: Option<PathBuf>,
}

/// The first screen in staff spaces: 1,600 pixels at 8 pixels per staff space.
const SCREEN: f32 = 200.0;
/// Budget "paste 32 bars × 7 tracks".
const PASTE_BARS: usize = 32;
const PASTE_TRACKS: usize = 7;

fn main() -> Result<()> {
    let args = Args::parse();
    let gp = song::guitar_pro_file(args.song)?;
    if let Some(path) = &args.write {
        return std::fs::write(path, &gp).with_context(|| format!("writing {}", path.display()));
    }
    let repeat = args.repeat.max(1);
    let mut results = Map::new();
    let mut best = Map::new();
    let mut add = |name: &str, times: Times| {
        results.insert(name.to_string(), json!(times.median));
        best.insert(name.to_string(), json!(times.best));
    };

    // Guitar Pro file → first page.
    add(
        "import",
        measure(repeat, || {
            Ok(Engine::from_bytes(&gp)?
                .0
                .view(SCREEN, ViewMode::Horizontal))
        })?,
    );

    // Saving: the snapshot and the file around it (writing it to the disk measures the disk).
    let mut engine = Engine::from_gp(&gp)?;
    let native = save(&engine)?;
    add("save", measure(repeat, || save(&engine))?);

    // Taktloft file → first page.
    add(
        "open",
        measure(repeat, || {
            Ok(Engine::from_bytes(&native)?
                .0
                .view(SCREEN, ViewMode::Horizontal))
        })?,
    );

    let score = engine.document().score().clone();
    add(
        "layout",
        measure(repeat, || {
            let mut layout = Layout::new(&score, Options::default());
            layout.lay_out(&score, 0..score.master_bars.len());
            Ok(layout)
        })?,
    );

    // Play → first sound without a device: compile the song, make the instruments and the
    // graph, render the first 10 ms. On this thread only, so the number of cores doesn't
    // matter.
    if let Some(path) = &args.soundfont {
        let file = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let font = synth::load_soundfont(&file)?.font;
        let sounds = player::Sounds::new(&font);
        let settings = player::Settings::default();
        add(
            "play",
            measure(repeat, || {
                Ok(player::render(
                    &sounds,
                    &score,
                    0,
                    &settings,
                    48_000,
                    0.01,
                    480,
                    Some(0),
                )?)
            })?,
        );
    }

    engine.view(SCREEN, ViewMode::Horizontal);
    let mut frets = fret_changes(&mut engine, args.keys)?;
    add("fret_p50", Times::one(quantile(&mut frets, 0.5)));
    add("fret_p99", Times::one(quantile(&mut frets, 0.99)));
    let mut typed = typed_notes(&mut engine, args.keys)?;
    add("type_p50", Times::one(quantile(&mut typed, 0.5)));
    add("type_p99", Times::one(quantile(&mut typed, 0.99)));
    add("paste", paste(&mut engine, repeat)?);

    let notes: usize = score
        .bars()
        .flat_map(|b| b.beats())
        .map(|b| b.notes.len())
        .sum();
    let line = json!({
        "song": args.song.name(),
        "tracks": score.tracks.len(),
        "bars": score.master_bars.len(),
        "notes": notes,
        "ms": Value::Object(results),
        "best": Value::Object(best),
    });
    println!("{line}");
    Ok(())
}

fn save(engine: &Engine) -> Result<Vec<u8>> {
    let snapshot = engine.document().snapshot()?;
    Ok(write(&NativeOut {
        title: "Performance test",
        snapshot: &snapshot,
        level: FORMAT_LEVEL,
        ..Default::default()
    })?)
}

/// 1,000 keystrokes that change the fret of notes all over the song: one edit, its layout and
/// the answer for the UI each. In milliseconds.
fn fret_changes(engine: &mut Engine, count: usize) -> Result<Vec<f64>> {
    let targets = fretted_notes(engine);
    ensure!(!targets.is_empty(), "the song has fretted notes");
    let step = (targets.len() / count.max(1)).max(1);
    let mut times = Vec::with_capacity(count);
    for k in 0..count {
        let mut command = targets[(k * step) % targets.len()];
        command.fret = (command.fret + 1 + (k % 9) as u8) % 25;
        let bytes = encode_command(&command);
        times.push(timed(|| Ok(engine.edit(&bytes)?))?);
    }
    Ok(times)
}

/// 1,000 keystrokes that type notes at the end of the song, a new bar after every eighth
/// (inserting the bar isn't timed). In milliseconds.
fn typed_notes(engine: &mut Engine, count: usize) -> Result<Vec<f64>> {
    let last = |engine: &Engine| -> Result<model::Id> {
        let bars = &engine.document().score().master_bars;
        Ok(bars.last().context("the song has bars")?.id)
    };
    let mut times = Vec::with_capacity(count);
    for k in 0..count {
        if k % 8 == 0 {
            let mut insert = EditCommand::new(EditCode::InsertBars, at(engine, last(engine)?));
            insert.flags = FLAG_AFTER;
            engine.edit(&encode_edit(&insert))?;
        }
        let mut note = EditCommand::new(EditCode::SetFret, at(engine, last(engine)?));
        note.a = (k % 12) as u8;
        let bytes = encode_edit(&note);
        times.push(timed(|| Ok(engine.edit(&bytes)?))?);
    }
    Ok(times)
}

/// Pastes 32 bars of seven tracks over themselves.
fn paste(engine: &mut Engine, repeat: usize) -> Result<Times> {
    let score = engine.document().score();
    let first = score.master_bars[0].id;
    let selection = Selection {
        start_bar: first,
        start_beat: None,
        end_bar: score.master_bars[PASTE_BARS - 1].id,
        end_beat: None,
        staves: score.tracks[..PASTE_TRACKS]
            .iter()
            .flat_map(|t| t.staves.iter().map(|s| s.id))
            .collect(),
        voices: 15,
        pieces: None,
        notes: None,
        whole_bars: true,
        whole_tracks: false,
    };
    let mut bytes = Vec::new();
    encode_selection(&selection, &mut bytes);
    engine.copy(&bytes)?;
    let paste = encode_edit(&EditCommand::new(EditCode::Paste, at(engine, first)));
    let undo = encode_edit(&EditCommand::new(EditCode::Undo, at(engine, first)));
    let mut times = Vec::with_capacity(repeat);
    for _ in 0..repeat {
        times.push(timed(|| Ok(engine.edit(&paste)?))?);
        // Back to the song as it was, so that every run pastes the same.
        engine.edit(&undo)?;
    }
    Ok(Times::of(&mut times))
}

/// The cursor on the first staff's third string in `bar`.
fn at(engine: &Engine, bar: model::Id) -> CursorRef {
    CursorRef {
        staff: engine.document().score().tracks[0].staves[0].id,
        bar,
        voice: 0,
        beat: None,
        string: 2,
    }
}

/// One command per fretted note, bar by bar.
fn fretted_notes(engine: &Engine) -> Vec<Command> {
    let score = engine.document().score();
    let mut commands = Vec::new();
    for (index, master_bar) in score.master_bars.iter().enumerate() {
        for staff in score.tracks.iter().flat_map(|t| &t.staves) {
            for voice in &staff.bars[index].voices {
                for beat in &voice.beats {
                    for note in &beat.notes {
                        if let NotePitch::Fretted { string, fret } = note.pitch {
                            commands.push(Command {
                                kind: CommandKind::SetFret,
                                voice: voice.slot,
                                string,
                                fret,
                                staff: staff.id,
                                bar: master_bar.id,
                                beat: beat.id,
                                note: Some(note.id),
                            });
                        }
                    }
                }
            }
        }
    }
    commands
}

/// How long `run` takes in milliseconds, without dropping what it made.
fn timed<T>(run: impl FnOnce() -> Result<T>) -> Result<f64> {
    let started = Instant::now();
    let made = run()?;
    let time = started.elapsed().as_secs_f64() * 1000.0;
    drop(std::hint::black_box(made));
    Ok(time)
}

/// What a run reports of a measurement, in milliseconds: the median, which the budgets are
/// about, and the best, which other work on the machine disturbs least, for comparing.
struct Times {
    median: f64,
    best: f64,
}

impl Times {
    fn of(times: &mut [f64]) -> Times {
        Times {
            median: quantile(times, 0.5),
            best: quantile(times, 0.0),
        }
    }

    fn one(time: f64) -> Times {
        Times {
            median: time,
            best: time,
        }
    }
}

fn measure<T>(repeat: usize, mut run: impl FnMut() -> Result<T>) -> Result<Times> {
    let mut times = (0..repeat)
        .map(|_| timed(&mut run))
        .collect::<Result<Vec<_>>>()?;
    Ok(Times::of(&mut times))
}

fn quantile(times: &mut [f64], q: f64) -> f64 {
    times.sort_by(f64::total_cmp);
    times[((times.len() as f64 * q) as usize).min(times.len() - 1)]
}

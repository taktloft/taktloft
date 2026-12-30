// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Times what spike S2 adds between the document and the screen (ADR 0004): laying out the
//! first screen and the whole song, and the engine's share of a keystroke (operation,
//! layout, encoding), with message sizes. Without a file it uses the small test song.

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result};
use clap::Parser;
use engine::Engine;
use engine::protocol::{Command, CommandKind, encode_command};
use layout::{Layout, Options};
use model::NotePitch;

#[derive(Parser)]
#[command(about = "Times layout and the engine's share of a keystroke")]
struct Args {
    /// A Guitar Pro 7/8 file; without one, the small test song (`engine::demo`).
    file: Option<PathBuf>,
    /// How often to repeat the layout measurements.
    #[arg(long, default_value_t = 10)]
    repeat: usize,
    /// How many fret changes to time.
    #[arg(long, default_value_t = 2000)]
    edits: usize,
    /// Width of the first screen in staff spaces (1,600 pixels at 8 pixels per staff space).
    #[arg(long, default_value_t = 200.0)]
    width: f32,
    /// Measure the page view (systems of `--width` staff spaces) instead of the horizontal one.
    #[arg(long)]
    page: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let bytes = match &args.file {
        Some(path) => {
            Some(std::fs::read(path).with_context(|| format!("reading {}", path.display()))?)
        }
        None => None,
    };
    let mode = if args.page {
        engine::ViewMode::Page
    } else {
        engine::ViewMode::Horizontal
    };
    let open = || -> Result<Engine> {
        Ok(match &bytes {
            Some(bytes) => Engine::from_gp(bytes)?,
            None => Engine::demo(),
        })
    };

    let mut engine = open()?;
    let timings = engine.open_timings();
    let score = engine.document().score().clone();
    let columns = score.master_bars.len();
    let notes: usize = score
        .bars()
        .flat_map(|b| b.beats())
        .map(|b| b.notes.len())
        .sum();
    println!(
        "Song           {} tracks, {} master bars, {} notes, {} drawn staves",
        score.tracks.len(),
        columns,
        notes,
        engine.layout().staves().len()
    );
    println!(
        "Open           import {:.1} ms + document {:.1} ms",
        timings.import, timings.document
    );

    // First screen and full layout, on fresh layouts.
    let mut first = Vec::new();
    let mut full_parallel = Vec::new();
    let mut first_message = 0;
    for _ in 0..args.repeat {
        let mut engine = open()?;
        let started = Instant::now();
        first_message = engine.view(args.width, mode).len();
        first.push(ms(started));
        let started = Instant::now();
        let mut layout = Layout::new(&score, Options::default());
        layout.lay_out(&score, 0..columns);
        full_parallel.push(ms(started));
    }
    let mut serial = Layout::new(&score, Options::default());
    let started = Instant::now();
    for index in 0..columns {
        serial.lay_out(&score, index..index + 1);
    }
    let full_serial = ms(started);
    let (mut glyphs, mut quads, mut beats) = (0, 0, 0);
    for index in 0..columns {
        let column = serial.column(index).unwrap();
        glyphs += column.display.glyphs.len();
        quads += column.display.quads.len();
        beats += column.beats.len();
    }
    let started = Instant::now();
    let all = engine.columns(0..columns);
    let encode_all = ms(started);
    println!(
        "First screen   {} staff spaces: {}, message {} KB",
        args.width,
        summary(&mut first, "ms"),
        first_message / 1024
    );
    println!(
        "Full layout    {} (all cores); {:.1} ms on one core",
        summary(&mut full_parallel, "ms"),
        full_serial
    );
    println!(
        "Items          {glyphs} glyphs, {quads} quads, {beats} beat targets; all columns as one message: {:.1} MB, {:.1} ms",
        all.len() as f64 / 1e6,
        encode_all
    );

    if args.page {
        // The page view with its systems, what an edit re-breaks.
        engine.view(args.width, mode);
        println!("Systems        {}", engine.layout().systems().len());
    }
    // Edits: change the fret of notes spread over the song, as the UI sends them.
    let targets: Vec<Command> = fretted_notes(&engine);
    if targets.is_empty() {
        println!("Edits          no fretted notes");
        return Ok(());
    }
    let step = (targets.len() / args.edits.max(1)).max(1);
    let mut operation = Vec::new();
    let mut layout = Vec::new();
    let mut encoding = Vec::new();
    let mut total = Vec::new();
    let mut wall = Vec::new();
    let mut sizes = Vec::new();
    for k in 0..args.edits {
        let mut command = targets[(k * step) % targets.len()];
        command.fret = (command.fret + 1 + (k % 9) as u8) % 25;
        let bytes = encode_command(&command);
        let started = Instant::now();
        let message = engine.edit(&bytes)?;
        wall.push(us(started));
        let read = |offset: usize| {
            f32::from_le_bytes(message[offset..offset + 4].try_into().unwrap()) as f64
        };
        operation.push(read(16));
        layout.push(read(20));
        encoding.push(read(24));
        total.push(read(28));
        sizes.push(message.len() as f64 / 1024.0);
    }
    println!("Edit (µs)      engine total {}", summary(&mut total, ""));
    println!("               operation {}", summary(&mut operation, ""));
    println!("               layout    {}", summary(&mut layout, ""));
    println!("               encoding  {}", summary(&mut encoding, ""));
    println!("               wall      {}", summary(&mut wall, ""));
    println!("Edit message   {} KB", summary(&mut sizes, ""));
    editor_commands(&mut engine)?;
    Ok(())
}

/// The editor's commands (protocol version 2): typing at the end slot, and pasting 32 bars of
/// every staff, against the budgets of plan §16 (8 ms for a keystroke including drawing; the
/// engine's share is a few hundred µs; 50 ms for a paste).
fn editor_commands(engine: &mut Engine) -> Result<()> {
    use engine::edit::{
        CursorRef, EditCode, EditCommand, FLAG_AFTER, Selection, encode_edit, encode_selection,
    };

    let score = engine.document().score();
    let first_staff = score.tracks[0].staves[0].id;
    let last_bar = score.master_bars[score.master_bars.len() - 1].id;
    let at = |bar| CursorRef {
        staff: first_staff,
        bar,
        voice: 0,
        beat: None,
        string: 2,
    };
    let read = |message: &[u8], offset: usize| {
        f32::from_le_bytes(message[offset..offset + 4].try_into().unwrap()) as f64
    };

    // 1,000 keystrokes at the end slot of the first staff, a new bar after every eighth.
    let mut command = EditCommand::new(EditCode::InsertBars, at(last_bar));
    command.flags = FLAG_AFTER;
    let (mut total, mut wall) = (Vec::new(), Vec::new());
    let mut bar = last_bar;
    for k in 0..1000 {
        if k % 8 == 0 {
            command.cursor.bar = bar;
            engine.edit(&encode_edit(&command))?;
            bar = *engine
                .document()
                .score()
                .master_bars
                .last()
                .map(|b| &b.id)
                .unwrap();
        }
        let mut type_note = EditCommand::new(EditCode::SetFret, at(bar));
        type_note.a = (k % 12) as u8;
        let bytes = encode_edit(&type_note);
        let started = Instant::now();
        let message = engine.edit(&bytes)?;
        wall.push(us(started));
        total.push(read(&message, 28));
    }
    println!("Type (v2, µs)  engine total {}", summary(&mut total, ""));
    println!("               wall         {}", summary(&mut wall, ""));

    // Paste 32 bars of every staff: overwrite onto themselves, insert before them.
    let score = engine.document().score();
    let bars = score.master_bars.len().min(32);
    let staves: Vec<_> = score
        .tracks
        .iter()
        .flat_map(|t| t.staves.iter().map(|s| s.id))
        .collect();
    let selection = Selection {
        start_bar: score.master_bars[0].id,
        start_beat: None,
        end_bar: score.master_bars[bars - 1].id,
        end_beat: None,
        staves,
        voices: 15,
        pieces: None,
        notes: None,
        whole_bars: true,
        whole_tracks: true,
    };
    let mut bytes = Vec::new();
    encode_selection(&selection, &mut bytes);
    let started = Instant::now();
    let json = engine.copy(&bytes)?;
    println!(
        "Copy           {bars} bars × {} staves: {:.1} ms, {} bytes of text",
        selection.staves.len(),
        ms(started),
        json.len()
    );
    for (name, mode) in [("overwrite", 0u8), ("insert", 1)] {
        let (mut total, mut wall) = (Vec::new(), Vec::new());
        for _ in 0..5 {
            let mut paste = EditCommand::new(EditCode::Paste, at(selection.start_bar));
            paste.a = mode;
            let bytes = encode_edit(&paste);
            let started = Instant::now();
            let message = engine.edit(&bytes)?;
            wall.push(ms(started));
            total.push(read(&message, 28) / 1000.0);
            // Back to the song as it was, so that every run pastes the same.
            let undo = EditCommand::new(EditCode::Undo, at(selection.start_bar));
            engine.edit(&encode_edit(&undo))?;
        }
        println!(
            "Paste {name:<9} engine total {}; wall {}",
            summary(&mut total, " ms"),
            summary(&mut wall, " ms")
        );
    }
    Ok(())
}

/// One command per fretted note of the song (first voice), in song order.
fn fretted_notes(engine: &Engine) -> Vec<Command> {
    let score = engine.document().score();
    let mut commands = Vec::new();
    for track in &score.tracks {
        for staff in &track.staves {
            for (index, bar) in staff.bars.iter().enumerate() {
                for voice in &bar.voices {
                    for beat in &voice.beats {
                        for note in &beat.notes {
                            if let NotePitch::Fretted { string, fret } = note.pitch {
                                commands.push(Command {
                                    kind: CommandKind::SetFret,
                                    voice: voice.slot,
                                    string,
                                    fret,
                                    staff: staff.id,
                                    bar: score.master_bars[index].id,
                                    beat: beat.id,
                                    note: Some(note.id),
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    // Spread over the song rather than track by track.
    commands.sort_by_key(|c| (c.bar.counter, c.staff.counter));
    commands
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn us(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1e6
}

fn summary(values: &mut [f64], unit: &str) -> String {
    values.sort_by(f64::total_cmp);
    let at = |q: f64| values[((values.len() as f64 * q) as usize).min(values.len() - 1)];
    format!(
        "median {:.1}{unit}, 99 % {:.1}{unit}, max {:.1}{unit}",
        at(0.5),
        at(0.99),
        values[values.len() - 1]
    )
}

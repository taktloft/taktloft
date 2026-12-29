// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `gpstat`: what's in a Guitar Pro 3–8 file, and how fast we import it (spike S0).
//!
//! ```text
//! gpstat stats bench/corpus/*.gp           # numbers as in plan §6, plus import time
//! gpstat monster in.gp out.gp              # the monster benchmark file (plan §6, finding 4)
//! ```
//!
//! Track names are only printed with `--names`, so the output can be pasted into documents
//! without revealing private songs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use model::{InstrumentKind, Score};
use timing::Rational;

mod monster;

#[derive(Parser)]
#[command(version, about = "Statistics and benchmarks for Guitar Pro 3–8 files")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print what a file contains and how long the import takes.
    Stats {
        /// Guitar Pro 3–8 files (.gp3, .gp4, .gp5, .gpx, .gp).
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// How often to repeat the import for the timing.
        #[arg(long, default_value_t = 20)]
        repeat: usize,
        /// Also print track names (they can be private).
        #[arg(long)]
        names: bool,
    },
    /// Write a bigger benchmark file: every track copied, all bars repeated.
    Monster {
        input: PathBuf,
        output: PathBuf,
        /// How many times each track appears in the result.
        #[arg(long, default_value_t = 4)]
        tracks: usize,
        /// How many times the song's bars are played through in the result.
        #[arg(long, default_value_t = 2)]
        bars: usize,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Stats {
            files,
            repeat,
            names,
        } => {
            let mut failures = 0;
            for (index, file) in files.iter().enumerate() {
                if index > 0 {
                    println!();
                }
                if let Err(err) = print_stats(file, repeat.max(1), names) {
                    println!("{}\n  ERROR: {err:#}", file.display());
                    failures += 1;
                }
            }
            if failures > 0 {
                anyhow::bail!("{failures} of {} files failed to import", files.len());
            }
            Ok(())
        }
        Command::Monster {
            input,
            output,
            tracks,
            bars,
        } => {
            let file =
                std::fs::read(&input).with_context(|| format!("can't read {}", input.display()))?;
            let monster = monster::make_monster(&file, tracks.max(1), bars.max(1))?;
            std::fs::write(&output, &monster)
                .with_context(|| format!("can't write {}", output.display()))?;
            println!(
                "Wrote {} ({}): tracks ×{tracks}, bars ×{bars}",
                output.display(),
                format_bytes(monster.len())
            );
            Ok(())
        }
    }
}

fn print_stats(path: &Path, repeat: usize, names: bool) -> Result<()> {
    let file = std::fs::read(path).with_context(|| format!("can't read {}", path.display()))?;
    let timing = time_import(&file, repeat)?;
    let import = io_gp::import(&file)?;
    let score = &import.score;
    let info = &import.info;

    println!("{}", path.display());
    println!(
        "  Format         Guitar Pro {}, GPIF revision {}",
        info.gp_version, info.gpif_revision
    );
    println!(
        "  Size           {} file, {} score XML",
        format_bytes(file.len()),
        format_bytes(timing.xml_bytes)
    );

    // Tracks
    let staff_count: usize = score.tracks.iter().map(|t| t.staves.len()).sum();
    println!(
        "  Tracks         {} ({} staves)",
        score.tracks.len(),
        staff_count
    );
    for (index, track) in score.tracks.iter().enumerate() {
        let (beats, notes) = track_counts(track);
        let kind = match track.instrument.kind {
            InstrumentKind::Fretted => {
                let tuning = &track.staves[0].tuning;
                let capo = match track.staves[0].capo_fret {
                    0 => String::new(),
                    fret => format!(", capo {fret}"),
                };
                format!(
                    "{} strings: {}{capo}",
                    tuning.len(),
                    tuning
                        .iter()
                        .map(|&p| pitch_name(p))
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            }
            InstrumentKind::Drums => {
                format!("drums, {} pieces", track.instrument.drum_pieces.len())
            }
            InstrumentKind::Pitched => "pitched".to_string(),
        };
        let name = if names {
            format!("  \"{}\"", track.name)
        } else {
            String::new()
        };
        println!(
            "    {:>2} {:<17} GM {:>3}  {:<34} {:>8} notes {:>7} beats{name}",
            index + 1,
            track.instrument.gp_type,
            track.instrument.midi_program,
            kind,
            format_count(notes),
            format_count(beats),
        );
    }

    // Master bars
    let mut signatures: BTreeMap<(u8, u8), usize> = BTreeMap::new();
    for bar in &score.master_bars {
        let ts = bar.time_signature;
        *signatures
            .entry((ts.numerator, ts.denominator))
            .or_default() += 1;
    }
    let mut signatures: Vec<_> = signatures.into_iter().collect();
    signatures.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let signatures: Vec<String> = signatures
        .iter()
        .map(|((n, d), count)| format!("{n}/{d} ×{count}"))
        .collect();
    println!(
        "  Master bars    {}: {}",
        format_count(score.master_bars.len()),
        signatures.join(", ")
    );
    let repeat_ends = score
        .master_bars
        .iter()
        .filter(|b| b.repeat_end.is_some())
        .count();
    let endings = score
        .master_bars
        .iter()
        .filter(|b| b.alternate_endings != 0)
        .count();
    let jumps: usize = score.master_bars.iter().map(|b| b.jumps.len()).sum();
    println!(
        "  Structure      {} sections, {repeat_ends} repeats, {endings} alternate endings, {jumps} jumps",
        score.sections.len()
    );
    println!("  Tempo          {}", describe_tempo(score));

    // Counts
    let bars = score.bars().count();
    let beats: usize = score.bars().map(|b| b.beats().count()).sum();
    let notes: usize = score
        .bars()
        .flat_map(|b| b.beats())
        .map(|b| b.notes.len())
        .sum();
    println!(
        "  As displayed   {} bars, {} beats, {} notes",
        format_count(bars),
        format_count(beats),
        format_count(notes)
    );
    let stored = info.stored;
    println!(
        "  As stored      {} bars, {} voices, {} beats, {} notes, {} rhythms",
        format_count(stored.bars),
        format_count(stored.voices),
        format_count(stored.beats),
        format_count(stored.notes),
        format_count(stored.rhythms)
    );
    println!("  Bar check      {}", check_bar_lengths(score));

    if !info.warnings.is_empty() {
        println!("  Warnings");
        for (warning, count) in &info.warnings {
            println!("    {count:>6} × {warning}");
        }
    }
    if !info.not_imported.is_empty() {
        let skipped: Vec<String> = info
            .not_imported
            .iter()
            .map(|(what, count)| format!("{what} ×{count}"))
            .collect();
        println!("  Not imported   {}", wrap(&skipped.join(", "), 17, 95));
    }

    println!(
        "  Import time    {} median of {} runs (min {}, first run {})",
        format_ms(timing.median.total()),
        repeat,
        format_ms(timing.min_total),
        format_ms(timing.first_total)
    );
    println!(
        "                 = unzip {} + parse XML {} + build model {}",
        format_ms(timing.median.unzip),
        format_ms(timing.median.parse),
        format_ms(timing.median.build)
    );
    Ok(())
}

/// Beats and notes of a track, in all staves.
fn track_counts(track: &model::Track) -> (usize, usize) {
    let mut beats = 0;
    let mut notes = 0;
    for bar in track.staves.iter().flat_map(|s| s.bars.iter()) {
        for beat in bar.beats() {
            beats += 1;
            notes += beat.notes.len();
        }
    }
    (beats, notes)
}

fn describe_tempo(score: &Score) -> String {
    let changes = &score.tempo_changes;
    if changes.is_empty() {
        return "none set".to_string();
    }
    let min = changes
        .iter()
        .map(|c| c.quarters_per_minute)
        .fold(f64::MAX, f64::min);
    let max = changes
        .iter()
        .map(|c| c.quarters_per_minute)
        .fold(f64::MIN, f64::max);
    let ramps = changes.iter().filter(|c| c.ramp_to_next).count();
    let range = if min == max {
        format!("{min}")
    } else {
        format!("{min}–{max}")
    };
    format!(
        "{} tempo marks ({} changes), {range} quarter notes per minute, {ramps} ramps",
        changes.len(),
        changes.len().saturating_sub(1)
    )
}

/// Compares every voice's total duration with its bar's time signature. A clean import of a
/// clean file gives (almost) all exact; a wrong reading of dots or tuplets shows up here.
fn check_bar_lengths(score: &Score) -> String {
    let mut exact = 0;
    let mut short = 0;
    let mut long = 0;
    for track in &score.tracks {
        for staff in &track.staves {
            for (bar, master) in staff.bars.iter().zip(&score.master_bars) {
                let expected: Rational = master.time_signature.bar_length();
                for voice in &bar.voices {
                    let filled: Rational = voice.beats.iter().map(|b| b.bar_fill()).sum();
                    match filled.cmp(&expected) {
                        std::cmp::Ordering::Equal => exact += 1,
                        std::cmp::Ordering::Less => short += 1,
                        std::cmp::Ordering::Greater => long += 1,
                    }
                }
            }
        }
    }
    format!(
        "{} voices fill their bar exactly, {short} are shorter, {long} are longer",
        format_count(exact)
    )
}

// ---- Timing ---------------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct Phases {
    unzip: Duration,
    parse: Duration,
    build: Duration,
}

impl Phases {
    fn total(&self) -> Duration {
        self.unzip + self.parse + self.build
    }
}

struct Timing {
    xml_bytes: usize,
    first_total: Duration,
    min_total: Duration,
    /// The run with the median total time.
    median: Phases,
}

/// Times the import from file bytes in memory (the disk read is not included). "Parse XML" is
/// measured separately by parsing the same XML once more; "build model" is the rest of the
/// import.
fn time_import(file: &[u8], repeat: usize) -> Result<Timing> {
    let mut runs = Vec::with_capacity(repeat);
    let mut xml_bytes = 0;
    for _ in 0..repeat {
        // Guitar Pro 3 to 5 files are binary: there is only the import to time.
        if !file.starts_with(b"PK") && !file.starts_with(b"BCF") {
            let start = Instant::now();
            drop(io_gp::import(file)?);
            runs.push(Phases {
                unzip: std::time::Duration::ZERO,
                parse: std::time::Duration::ZERO,
                build: start.elapsed(),
            });
            continue;
        }
        let start = Instant::now();
        let xml = io_gp::read_score_xml(file)?;
        let unzip = start.elapsed();
        xml_bytes = xml.len();

        let start = Instant::now();
        let import = io_gp::import_gpif(&xml)?;
        let import_time = start.elapsed();
        drop(import);

        let start = Instant::now();
        let doc = roxmltree::Document::parse(&xml)?;
        let parse = start.elapsed();
        drop(doc);

        runs.push(Phases {
            unzip,
            parse,
            build: import_time.saturating_sub(parse),
        });
    }
    let first_total = runs[0].total();
    let min_total = runs.iter().map(|r| r.total()).min().unwrap_or_default();
    runs.sort_by_key(|r| r.total());
    Ok(Timing {
        xml_bytes,
        first_total,
        min_total,
        median: runs[runs.len() / 2],
    })
}

// ---- Formatting -----------------------------------------------------------------------------

/// Scientific pitch name: MIDI 60 = C4, 33 = A1.
fn pitch_name(midi: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = i32::from(midi) / 12 - 1;
    format!("{}{octave}", NAMES[usize::from(midi % 12)])
}

fn format_count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Decimal units (1 kB = 1,000 bytes), as in the plan.
fn format_bytes(n: usize) -> String {
    if n >= 1_000_000 {
        format!("{:.1} MB", n as f64 / 1e6)
    } else {
        format!("{} kB", (n + 500) / 1000)
    }
}

fn format_ms(d: Duration) -> String {
    format!("{:.1} ms", d.as_secs_f64() * 1000.0)
}

/// Wraps a comma-separated list at `width` columns, indenting continuation lines.
fn wrap(text: &str, indent: usize, width: usize) -> String {
    let mut out = String::new();
    let mut column = indent;
    for (i, item) in text.split(", ").enumerate() {
        let piece = if i == 0 {
            item.to_string()
        } else {
            format!(", {item}")
        };
        if column + piece.len() > width && i > 0 {
            out.push_str(",\n");
            out.push_str(&" ".repeat(indent));
            out.push_str(item);
            column = indent + item.len();
        } else {
            out.push_str(&piece);
            column += piece.len();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_names() {
        assert_eq!(pitch_name(60), "C4");
        assert_eq!(pitch_name(33), "A1");
        assert_eq!(pitch_name(64), "E4");
    }

    #[test]
    fn counts_get_separators() {
        assert_eq!(format_count(0), "0");
        assert_eq!(format_count(999), "999");
        assert_eq!(format_count(25407), "25,407");
        assert_eq!(format_count(1234567), "1,234,567");
    }
}

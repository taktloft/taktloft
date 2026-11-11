// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `docbench`: how fast is the document store on a real song (spike S1, ADR 0003)?
//!
//! ```text
//! docbench bench/corpus/*.gp
//! ```
//!
//! For each Guitar Pro file it measures what the performance budgets of plan §16 depend on:
//! turning the imported score into a document, saving it, opening it again, editing (a
//! thousand note changes and a thousand typed notes), inserting bars, pasting 32 bars into
//! all tracks, undo, and syncing the edits to a second replica. It also checks, after all
//! that, that the read model still equals the store and that both replicas agree.
//!
//! Nothing from the song is printed except counts.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use document::{BeatRef, Document, NoteRef, Op, VoiceRef};
use model::{Beat, Id, NotePitch, NoteValue, Score};

#[derive(Parser)]
#[command(version, about = "Times the document store on Guitar Pro 7/8 files")]
struct Cli {
    /// Guitar Pro 7/8 files (.gp).
    #[arg(required = true)]
    files: Vec<PathBuf>,
    /// How often to repeat building, saving and opening for the timing.
    #[arg(long, default_value_t = 10)]
    repeat: usize,
    /// How many of the edits to undo and redo in a row.
    #[arg(long, default_value_t = 1000)]
    undo_steps: usize,
    /// Write the snapshot of the first file's document here (it contains the song: keep it
    /// out of the repository).
    #[arg(long)]
    save_snapshot: Option<PathBuf>,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    for (index, file) in cli.files.iter().enumerate() {
        if index > 0 {
            println!();
        }
        let save_snapshot = cli.save_snapshot.as_deref().filter(|_| index == 0);
        bench(file, cli.repeat.max(1), cli.undo_steps, save_snapshot)?;
    }
    Ok(())
}

fn bench(
    path: &Path,
    repeat: usize,
    undo_steps: usize,
    save_snapshot: Option<&Path>,
) -> Result<()> {
    let file = std::fs::read(path).with_context(|| format!("can't read {}", path.display()))?;
    println!("{}", path.display());

    // ---- Import and build -------------------------------------------------------------------
    let memory_before = resident_memory();
    let started = Instant::now();
    let score = io_gp::import(&file)?.score;
    let first_import = started.elapsed();
    let started = Instant::now();
    let mut document = Document::from_score(score)?;
    let first_build = started.elapsed();
    let memory_open = resident_memory();

    let score = document.score().clone();
    let (beats, notes) = count(&score);
    println!(
        "  Song           {} tracks, {} master bars, {} beats, {} notes",
        score.tracks.len(),
        score.master_bars.len(),
        format_count(beats),
        format_count(notes)
    );

    let import = median(repeat, || {
        io_gp::import(&file).map(|_| ()).map_err(Into::into)
    })?;
    let mut scores: Vec<Score> = (0..repeat).map(|_| score.clone()).collect();
    let build = median(repeat, || {
        let score = scores.pop().context("one score per run")?;
        Document::from_score(score)?;
        Ok(())
    })?;
    println!(
        "  Import         {} Guitar Pro import + {} into the store = {} (first run {})",
        format_ms(import),
        format_ms(build),
        format_ms(import + build),
        format_ms(first_import + first_build)
    );
    if let (Some(before), Some(open)) = (memory_before, memory_open) {
        println!(
            "  Memory         {} MB more than before the import, with the document open",
            (open.saturating_sub(before)) / 1_000_000
        );
    }

    // ---- Save and open ----------------------------------------------------------------------
    let started = Instant::now();
    let snapshot = document.snapshot()?;
    let first_save = started.elapsed();
    let save = median(repeat, || {
        document.snapshot().map(|_| ()).map_err(Into::into)
    })?;
    let compact = document.compact_snapshot()?;
    if let Some(target) = save_snapshot {
        std::fs::write(target, &snapshot)
            .with_context(|| format!("can't write {}", target.display()))?;
    }
    println!(
        "  Save           {} first time, {} after that; {} with history, {} without",
        format_ms(first_save),
        format_ms(save),
        format_bytes(snapshot.len()),
        format_bytes(compact.len())
    );
    let open = median(repeat, || {
        Document::open(&snapshot).map(|_| ()).map_err(Into::into)
    })?;
    let open_compact = median(repeat, || {
        Document::open(&compact).map(|_| ()).map_err(Into::into)
    })?;
    println!(
        "  Open           {} with history, {} without (store and read model)",
        format_ms(open),
        format_ms(open_compact)
    );
    ensure!(
        Document::open(&snapshot)?.score() == &score,
        "the opened document differs from the imported score"
    );

    // A second replica, as a band member would have it, and where it stands.
    let mut other = Document::open(&snapshot)?;
    let version_before_edits = other.version();

    // ---- Editing ----------------------------------------------------------------------------
    let targets = spread_notes(&score, 1000);
    if targets.is_empty() {
        bail!("the song has no notes to edit");
    }
    let mut times = Vec::with_capacity(targets.len());
    for (note, pitch) in &targets {
        let op = Op::SetPitch {
            note: *note,
            pitch: shifted(*pitch),
        };
        let started = Instant::now();
        document.apply(op)?;
        times.push(started.elapsed());
    }
    println!(
        "  Change a note  {}  ({} changes all over the song)",
        format_spread(&mut times),
        times.len()
    );

    // Typing: a new beat with one note, over and over, into the first voice of bar after bar.
    let staff = score.tracks[0].staves[0].id;
    let mut times = Vec::with_capacity(1000);
    for index in 0..1000 {
        let voice = VoiceRef {
            staff,
            bar: score.master_bars[index % score.master_bars.len()].id,
            voice: 0,
        };
        let started = Instant::now();
        let beat = document
            .apply(Op::InsertBeat {
                voice,
                before: None,
                duration: sixteenth(),
            })?
            .context("InsertBeat returns the new beat")?;
        document.apply(Op::AddNote {
            beat: BeatRef { voice, beat },
            pitch: NotePitch::Fretted { string: 0, fret: 5 },
        })?;
        times.push(started.elapsed());
    }
    println!(
        "  Type a note    {}  (1,000 times a new beat and a note in it)",
        format_spread(&mut times)
    );

    let mut times = Vec::with_capacity(undo_steps);
    while document.can_undo() && times.len() < undo_steps {
        let started = Instant::now();
        document.undo()?;
        times.push(started.elapsed());
    }
    println!("  Undo           {}", format_series(&times));
    let mut times = Vec::with_capacity(undo_steps);
    while document.can_redo() {
        let started = Instant::now();
        document.redo()?;
        times.push(started.elapsed());
    }
    println!("  Redo           {}", format_series(&times));

    // The usual case: open a file, change something, take it back.
    let mut opened = Document::open(&snapshot)?;
    let mut times = Vec::new();
    for (note, pitch) in targets.iter().take(5) {
        opened.apply(Op::SetPitch {
            note: *note,
            pitch: shifted(*pitch),
        })?;
    }
    while opened.can_undo() {
        let started = Instant::now();
        opened.undo()?;
        times.push(started.elapsed());
    }
    println!(
        "                 in a document just opened from a file: {}",
        format_series(&times)
    );

    // Bars: insert one in the middle of the song, delete it again.
    let middle = score.master_bars[score.master_bars.len() / 2].id;
    let mut insert_times = Vec::new();
    let mut delete_times = Vec::new();
    for _ in 0..50 {
        let started = Instant::now();
        let bar = document
            .apply(Op::InsertMasterBar {
                before: Some(middle),
                time_signature: score.master_bars[0].time_signature,
            })?
            .context("InsertMasterBar returns the new bar")?;
        insert_times.push(started.elapsed());
        let started = Instant::now();
        document.apply(Op::DeleteMasterBar { bar })?;
        delete_times.push(started.elapsed());
    }
    println!("  Insert a bar   {}", format_spread(&mut insert_times));
    println!("  Delete a bar   {}", format_spread(&mut delete_times));

    // Paste: the first 32 bars of every track over the 32 bars from the middle on.
    let bars = 32.min(score.master_bars.len() / 2);
    let offset = score.master_bars.len() / 2;
    let mut paste = Vec::new();
    for staff in score.tracks.iter().flat_map(|track| track.staves.iter()) {
        for index in 0..bars {
            for voice in &staff.bars[index].voices {
                paste.push(Op::SetVoice {
                    voice: VoiceRef {
                        staff: staff.id,
                        bar: score.master_bars[offset + index].id,
                        voice: voice.slot,
                    },
                    beats: voice.beats.clone(),
                });
            }
        }
    }
    let voices = paste.len();
    let pasted_notes: usize = paste
        .iter()
        .map(|op| match op {
            Op::SetVoice { beats, .. } => beats.iter().map(|beat| beat.notes.len()).sum(),
            _ => 0,
        })
        .sum();
    let started = Instant::now();
    document.apply_group(paste)?;
    let paste_time = started.elapsed();
    let started = Instant::now();
    document.undo()?;
    let undo_paste = started.elapsed();
    let started = Instant::now();
    document.redo()?;
    let redo_paste = started.elapsed();
    println!(
        "  Paste          {} for {bars} bars × {} staves ({voices} voices, {} notes); undo {}, redo {}",
        format_ms(paste_time),
        score
            .tracks
            .iter()
            .map(|track| track.staves.len())
            .sum::<usize>(),
        format_count(pasted_notes),
        format_ms(undo_paste),
        format_ms(redo_paste)
    );

    // ---- Checks, save again, sync -----------------------------------------------------------
    let started = Instant::now();
    let reread = document.read_from_store()?;
    let reread_time = started.elapsed();
    ensure!(
        document.score() == &reread,
        "after editing, the read model differs from the store"
    );
    println!(
        "  Read model     equals the store after all edits (reading everything again: {})",
        format_ms(reread_time)
    );

    let started = Instant::now();
    let edited = document.snapshot()?;
    println!(
        "  Save again     {}; {} with the history of these edits",
        format_ms(started.elapsed()),
        format_bytes(edited.len())
    );

    let started = Instant::now();
    let updates = document.updates_since(&version_before_edits)?;
    let export_time = started.elapsed();
    let started = Instant::now();
    other.apply_updates(&updates)?;
    let merge_time = started.elapsed();
    ensure!(
        other.score() == document.score(),
        "the second replica differs after syncing"
    );
    println!(
        "  Sync           all of the above as one update: {}, written in {}, merged by a second replica in {}",
        format_bytes(updates.len()),
        format_ms(export_time),
        format_ms(merge_time)
    );

    // One more keystroke on each side, synced on its own: what live editing sends.
    let (note, pitch) = targets[targets.len() / 2];
    let before = other.version();
    document.apply(Op::SetPitch { note, pitch })?;
    let update = document.updates_since(&before)?;
    let started = Instant::now();
    other.apply_updates(&update)?;
    let merge_time = started.elapsed();
    ensure!(
        other.score() == document.score(),
        "the second replica differs after one more edit"
    );
    println!(
        "                 one note change: {}, merged in {}",
        format_bytes(update.len()),
        format_micros(merge_time)
    );

    // Live editing with a delay: each side changes one note before it has the other's change.
    let (note, pitch) = targets[targets.len() / 3];
    let (other_note, other_pitch) = targets[targets.len() / 3 * 2];
    let before = other.version();
    document.apply(Op::SetPitch {
        note,
        pitch: shifted(pitch),
    })?;
    other.apply(Op::SetPitch {
        note: other_note,
        pitch: shifted(shifted(other_pitch)),
    })?;
    let update = document.updates_since(&before)?;
    let started = Instant::now();
    other.apply_updates(&update)?;
    let merge_time = started.elapsed();
    let back = other.updates_since(&document.version())?;
    document.apply_updates(&back)?;
    ensure!(
        other.score() == document.score(),
        "the second replica differs after two crossing edits"
    );
    println!(
        "                 one note change crossing one from the other side: merged in {}",
        format_ms(merge_time)
    );

    // Both sides offline: each changes notes all over the song, half of them the same ones.
    // Merging has to find the beats both changed and report the changes it threw away. Notes
    // the paste above replaced are skipped.
    let before = other.version();
    let (mut changed, mut changed_there, mut collisions) = (0, 0, 0);
    for (index, (note, pitch)) in targets.iter().enumerate() {
        let mine = shifted(shifted(*pitch));
        match document.apply(Op::SetPitch {
            note: *note,
            pitch: mine,
        }) {
            Ok(_) => changed += 1,
            Err(document::Error::NotFound(..)) => continue,
            Err(error) => return Err(error.into()),
        }
        if index % 2 == 0 {
            let theirs = shifted(mine);
            other.apply(Op::SetPitch {
                note: *note,
                pitch: theirs,
            })?;
            changed_there += 1;
            collisions += usize::from(theirs != mine);
        }
    }
    let update = document.updates_since(&before)?;
    let started = Instant::now();
    let reported = other.apply_updates(&update)?;
    let merge_time = started.elapsed();
    let back = other.updates_since(&document.version())?;
    document.apply_updates(&back)?;
    ensure!(
        other.score() == document.score(),
        "the second replica differs after merging offline edits"
    );
    println!(
        "                 {} offline note changes against {} on the other side: merged in {}, {} overrides reported ({} beats changed on both sides)",
        format_count(changed),
        format_count(changed_there),
        format_ms(merge_time),
        format_count(reported.len()),
        format_count(collisions)
    );
    Ok(())
}

fn count(score: &Score) -> (usize, usize) {
    let beats = score.bars().map(|bar| bar.beats().count()).sum();
    let notes = score
        .bars()
        .flat_map(|bar| bar.beats())
        .map(|beat| beat.notes.len())
        .sum();
    (beats, notes)
}

/// Up to `wanted` notes spread evenly over the whole song, all tracks.
fn spread_notes(score: &Score, wanted: usize) -> Vec<(NoteRef, NotePitch)> {
    let mut all = Vec::new();
    for staff in score.tracks.iter().flat_map(|track| track.staves.iter()) {
        for (master, bar) in score.master_bars.iter().zip(&staff.bars) {
            for voice in &bar.voices {
                for beat in &voice.beats {
                    if let Some(note) = beat.notes.first() {
                        all.push((
                            note_ref(staff.id, master.id, voice.slot, beat, note.id),
                            note.pitch,
                        ));
                    }
                }
            }
        }
    }
    let step = (all.len() / wanted).max(1);
    all.into_iter().step_by(step).take(wanted).collect()
}

fn note_ref(staff: Id, bar: Id, voice: u8, beat: &Beat, note: Id) -> NoteRef {
    NoteRef {
        beat: BeatRef {
            voice: VoiceRef { staff, bar, voice },
            beat: beat.id,
        },
        note,
    }
}

/// A different pitch of the same kind.
fn shifted(pitch: NotePitch) -> NotePitch {
    match pitch {
        NotePitch::Fretted { string, fret } => NotePitch::Fretted {
            string,
            fret: (fret + 1) % 25,
        },
        NotePitch::Pitched { midi } => NotePitch::Pitched {
            midi: (midi + 1) % 128,
        },
        NotePitch::Drum { piece } => NotePitch::Drum { piece: piece ^ 1 },
    }
}

fn sixteenth() -> model::Duration {
    model::Duration {
        value: NoteValue::Sixteenth,
        dots: 0,
        tuplet: None,
    }
}

/// Runs `run` `repeat` times and returns the median duration.
fn median(repeat: usize, mut run: impl FnMut() -> Result<()>) -> Result<Duration> {
    let mut times = Vec::with_capacity(repeat);
    for _ in 0..repeat {
        let started = Instant::now();
        run()?;
        times.push(started.elapsed());
    }
    times.sort();
    Ok(times[times.len() / 2])
}

/// Median, 99th percentile and maximum of single operations.
fn format_spread(times: &mut [Duration]) -> String {
    if times.is_empty() {
        return "nothing to measure".to_string();
    }
    times.sort();
    let p99 = times[(times.len() * 99 / 100).min(times.len() - 1)];
    format!(
        "median {}, 99 % under {}, slowest {}",
        format_micros(times[times.len() / 2]),
        format_micros(p99),
        format_micros(times[times.len() - 1])
    )
}

/// Steps taken one after the other, where the position matters: the first, the median and
/// the last.
fn format_series(times: &[Duration]) -> String {
    let (Some(first), Some(last)) = (times.first(), times.last()) else {
        return "nothing to measure".to_string();
    };
    let mut sorted = times.to_vec();
    sorted.sort();
    format!(
        "first step {}, median {}, step {} {}",
        format_micros(*first),
        format_micros(sorted[sorted.len() / 2]),
        times.len(),
        format_micros(*last)
    )
}

fn format_ms(duration: Duration) -> String {
    format!("{:.1} ms", duration.as_secs_f64() * 1e3)
}

fn format_micros(duration: Duration) -> String {
    format!("{:.0} µs", duration.as_secs_f64() * 1e6)
}

fn format_bytes(bytes: usize) -> String {
    if bytes < 1000 {
        format!("{bytes} bytes")
    } else if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1e6)
    } else {
        format!("{:.0} KB", bytes as f64 / 1e3)
    }
}

/// 25407 → "25,407".
fn format_count(count: usize) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// The memory this process occupies, in bytes. Only known on Linux.
fn resident_memory() -> Option<usize> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
    let kilobytes: usize = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kilobytes * 1024)
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compiles every alphaTab test file, and every song in `bench/corpus/` if there is one
//! (private, git-ignored; plan §13), and checks that the result is playable.

use std::path::{Path, PathBuf};

use playback::Performance;

fn files() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in [
        root.join("../io-gp/tests/alphatab/gp5"),
        root.join("../io-gp/tests/alphatab/gpx"),
        root.join("../io-gp/tests/alphatab/gp"),
        root.join("../../bench/corpus"),
    ] {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        files.extend(
            entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension()
                        .is_some_and(|e| e == "gp" || e == "gpx" || e == "gp5")
                }),
        );
    }
    files.sort();
    files
}

fn check(name: &str, performance: &Performance) {
    let end = performance.seconds();
    assert!(end.is_finite() && end >= 0.0, "{name}: length {end}");
    assert!(
        performance.bar_seconds.windows(2).all(|w| w[0] < w[1]),
        "{name}: bar starts must increase"
    );
    for part in &performance.parts {
        assert!(
            part.notes.windows(2).all(|w| w[0].start <= w[1].start),
            "{name}: notes unsorted"
        );
        for note in &part.notes {
            assert!(
                note.start.is_finite() && note.length.is_finite() && note.length > 0.0,
                "{name}: bad note {note:?}"
            );
            // Grace notes start a little before their bar; let ring may sound past the end.
            assert!(
                note.start > -1.0 && note.start < end,
                "{name}: note outside {note:?}"
            );
            assert!(note.key < 128 && (0.0..=1.0).contains(&note.velocity));
        }
    }
    // The playhead finds the bar every occurrence starts in.
    for (i, &start) in performance
        .bar_seconds
        .iter()
        .enumerate()
        .take(performance.bars.len())
    {
        let cursor = performance.locate(start + 1e-9).unwrap();
        assert_eq!(cursor.occurrence, i, "{name}: locate bar {i}");
        assert!(cursor.offset < 1e-6, "{name}: offset {}", cursor.offset);
    }
    assert!(performance.locate(end + 1.0).is_none());
}

#[test]
fn every_file_compiles() {
    let files = files();
    assert!(files.len() >= 100, "test files missing");
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let bytes = std::fs::read(&path).unwrap();
        let score = io_gp::import(&bytes).unwrap().score;
        let performance = Performance::compile(&score);
        assert_eq!(performance.parts.len(), score.tracks.len());
        check(&name, &performance);
    }
}

#[test]
fn notes_play_in_time() {
    // alphaTab's notes.gp: a single track at 120 quarters per minute, no repeats.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp/notes.gp");
    let score = io_gp::import(&std::fs::read(path).unwrap()).unwrap().score;
    let performance = Performance::compile(&score);
    let qpm = performance.tempo.qpm(timing::Rational::ZERO);
    let bar = 240.0 / qpm * score.master_bars[0].time_signature.bar_length().to_f64();
    assert!((performance.bar_seconds[1] - bar).abs() < 1e-9);
    let notes: usize = score
        .bars()
        .flat_map(|b| b.beats())
        .map(|b| b.notes.len())
        .sum();
    let played: usize = performance.parts.iter().map(|p| p.notes.len()).sum();
    // Tied notes merge into the note they continue.
    assert!(played > 0 && played <= notes);
}

#[test]
fn ties_merge_and_repeats_replay() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp5");
    let score = io_gp::import(&std::fs::read(dir.join("repeat-close.gp5")).unwrap())
        .unwrap()
        .score;
    let performance = Performance::compile(&score);
    // Bars 0 and 1 play twice: the notes of the first occurrence of bar 0 come again,
    // shifted by the length of two bars.
    let shift = performance.bar_seconds[2] - performance.bar_seconds[0];
    let part = &performance.parts[0];
    let first: Vec<_> = part
        .notes
        .iter()
        .filter(|n| n.start < performance.bar_seconds[1])
        .collect();
    assert!(!first.is_empty());
    for note in first {
        assert!(
            part.notes
                .iter()
                .any(|m| m.id == note.id && (m.start - note.start - shift).abs() < 1e-9),
            "note {note:?} isn't repeated"
        );
    }
}

#[test]
fn metronome_and_count_in() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp");
    let score = io_gp::import(&std::fs::read(dir.join("time-signatures.gp")).unwrap())
        .unwrap()
        .score;
    let performance = Performance::compile(&score);
    let clicks = performance.metronome(0..performance.bars.len());
    let accents = clicks.iter().filter(|c| c.accent).count();
    assert_eq!(accents, performance.bars.len());
    assert!(clicks.windows(2).all(|w| w[0].start < w[1].start));
    let (count_in, length) = performance.count_in(0);
    assert!(!count_in.is_empty() && count_in[0].accent && count_in[0].start == 0.0);
    assert!(count_in.last().unwrap().start < length);
}

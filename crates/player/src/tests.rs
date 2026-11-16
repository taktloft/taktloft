// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use super::*;
use audio::EventKind;

const RATE: f64 = 1000.0;

fn score(file: &str) -> Score {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../io-gp/tests/alphatab")
        .join(file);
    io_gp::import(&std::fs::read(path).unwrap()).unwrap().score
}

/// Note-on frames of a sequence over its first `frames` frames.
fn note_ons(sequence: &mut Sequence, frames: u32) -> Vec<(u32, u8)> {
    let mut out = Vec::with_capacity(4096);
    sequence.seek(0);
    sequence.collect(0, frames, &mut out);
    out.iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, .. } => Some((e.frame, key)),
            _ => None,
        })
        .collect()
}

#[test]
fn plain_play_follows_the_performance() {
    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 0, &Settings::default()).unwrap();
    let t = &plan.timeline;
    let sequences = plan.sequences(RATE);
    assert_eq!(sequences.len(), score.tracks.len() + 1);
    // Every note of track 0 is cued at its performance time.
    let mut first = sequences[0].clone();
    let ons = note_ons(&mut first, 1_000_000);
    let notes = &t.performance.parts[0].notes;
    assert_eq!(ons.len(), notes.len());
    for (on, note) in ons.iter().zip(notes) {
        assert_eq!(u64::from(on.0), (note.start * RATE).round() as u64);
    }
    // The cursor at the start of the second occurrence is in its bar.
    let second = t.performance.bar_seconds[1];
    assert_eq!(
        t.status(second + 0.001),
        Status::Playing(t.performance.locate(second + 0.001).unwrap())
    );
    // No metronome, no count-in: the click track is empty.
    assert_eq!(sequences.last().unwrap().event_count(), 0);
}

#[test]
fn starting_later_skips_earlier_notes_and_shifts_time() {
    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 2, &Settings::default()).unwrap();
    let t = &plan.timeline;
    // Bar 2 comes after the repeat: its first occurrence is the fifth.
    assert_eq!(t.from, t.performance.bar_seconds[4]);
    match t.status(0.0) {
        Status::Playing(cursor) => assert_eq!(cursor.bar, 2),
        other => panic!("{other:?}"),
    }
}

#[test]
fn count_in_and_metronome_click() {
    let score = score("gp/time-signatures.gp");
    let settings = Settings {
        count_in: true,
        metronome: true,
        ..Settings::default()
    };
    let plan = Plan::new(&score, 0, &settings).unwrap();
    let t = &plan.timeline;
    assert!(t.count_in > 0.0);
    assert_eq!(
        t.status(0.0),
        Status::CountIn {
            beat: 1,
            beats: t.count_in_beats
        }
    );
    let mut clicks = plan.sequences(RATE).pop().unwrap();
    let ons = note_ons(&mut clicks, (t.count_in * RATE) as u32 + 10);
    // The count-in's beats, the first accented, then the first bar's accent at its end.
    assert_eq!(ons.len() as u32, t.count_in_beats + 1);
    assert_eq!(ons[0], (0, CLICK_ACCENT));
    assert_eq!(ons.last().unwrap().1, CLICK_ACCENT);
    // The music starts after the count-in.
    match t.status(t.count_in + 0.001) {
        Status::Playing(cursor) => assert_eq!(cursor.occurrence, 0),
        other => panic!("{other:?}"),
    }
}

#[test]
fn half_speed_doubles_the_times() {
    let score = score("gp5/repeat-close.gp5");
    let normal = Plan::new(&score, 0, &Settings::default()).unwrap();
    let half = Plan::new(
        &score,
        0,
        &Settings {
            speed: 0.5,
            ..Settings::default()
        },
    )
    .unwrap();
    let a = note_ons(&mut normal.sequences(RATE)[0].clone(), 1_000_000);
    let b = note_ons(&mut half.sequences(RATE)[0].clone(), 1_000_000);
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert!((i64::from(y.0) - 2 * i64::from(x.0)).abs() <= 1);
    }
    // The cursor maps back: 2 s at half speed is 1 s of music.
    assert_eq!(
        half.timeline.performance_seconds(2.0),
        normal.timeline.performance_seconds(1.0)
    );
}

#[test]
fn loop_repeats_its_bars() {
    let score = score("gp5/repeat-close.gp5");
    let settings = Settings {
        looping: Some(2..3),
        ..Settings::default()
    };
    // Starting before the loop starts at the loop.
    let plan = Plan::new(&score, 0, &settings).unwrap();
    let t = &plan.timeline;
    let (start, end) = t.looping.unwrap();
    assert_eq!(t.from, start);
    let length = end - start;
    for k in 0..3 {
        let at = f64::from(k) * length + 0.25 * length;
        match t.status(at) {
            Status::Playing(cursor) => assert_eq!(cursor.bar, 2),
            other => panic!("{other:?}"),
        }
    }
    // The sequence wraps: the bar's notes come again one loop later.
    let mut seq = plan.sequences(RATE)[0].clone();
    let span = (length * RATE).round() as u32;
    let ons = note_ons(&mut seq, 3 * span);
    let per_pass = ons.iter().filter(|o| o.0 < span).count();
    assert!(per_pass > 0);
    assert_eq!(ons.len(), 3 * per_pass);
}

#[test]
fn the_end_stops() {
    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 0, &Settings::default()).unwrap();
    let t = &plan.timeline;
    assert!(matches!(t.status(t.end - 0.1), Status::Playing(_)));
    assert_eq!(t.status(t.end + 0.1), Status::Stopped);
    assert!(Plan::new(&score, 99, &Settings::default()).is_err());
}

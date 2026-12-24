// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fermatas (#175) hold the whole band: the song of the pickup tests, two quarters and then a
//! bar of 4/4 in quarters, at 120 beats per minute (a quarter is half a second).

use std::path::Path;

use model::{Fermata, FermataKind, Score, set_fermata};
use playback::Performance;
use timing::Rational;

/// The song with fermatas at (bar, quarter).
fn song(fermatas: &[(usize, i64, FermataKind)]) -> Score {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp");
    let file = std::fs::read(dir.join("anacrusis.gp")).unwrap();
    let mut score = io_gp::import(&file).unwrap().score;
    for &(bar, quarter, kind) in fermatas {
        let fermata = Fermata::new(Rational::new(quarter, 4), kind);
        set_fermata(&mut score.master_bars[bar].fermatas, fermata);
    }
    score
}

fn starts(performance: &Performance) -> Vec<f64> {
    performance.parts[0].notes.iter().map(|n| n.start).collect()
}

fn close(a: &[f64], b: &[f64]) {
    let same = a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
    assert!(same, "{a:?} is not {b:?}");
}

#[test]
fn a_fermata_holds_its_beat_and_moves_what_follows() {
    for (kind, held) in [
        (FermataKind::Short, 0.75),
        (FermataKind::Medium, 1.0),
        (FermataKind::Long, 1.5),
    ] {
        let performance = Performance::compile(&song(&[(1, 1, kind)]));
        let on = 1.5 + held;
        close(&starts(&performance), &[0.0, 0.5, 1.0, 1.5, on, on + 0.5]);
        close(&performance.bar_seconds, &[0.0, 1.0, 2.5 + held]);
        let note = &performance.parts[0].notes[3];
        assert!((note.length - held).abs() < 0.05, "it rings on: {note:?}");
        // The playhead waits with it: half the time is half the beat.
        let there = performance.locate(1.5 + held / 2.0).unwrap();
        assert!((there.offset - 0.375).abs() < 1e-9);
    }
}

#[test]
fn a_fermata_holds_every_time_it_is_played() {
    let mut song = song(&[(1, 3, FermataKind::Medium)]);
    song.master_bars[1].repeat_start = true;
    song.master_bars[1].repeat_end = Some(2);
    let performance = Performance::compile(&song);
    close(&performance.bar_seconds, &[0.0, 1.0, 3.5, 6.0]);
}

#[test]
fn the_count_in_doesnt_wait_for_a_fermata_on_the_first_beat() {
    let performance = Performance::compile(&song(&[(1, 0, FermataKind::Long)]));
    let (clicks, length) = performance.count_in(1, 1);
    assert_eq!(clicks.len(), 4);
    assert!((length - 2.0).abs() < 1e-9);
}

#[test]
fn a_range_of_bars_is_held_too() {
    let once = playback::bars_once(&song(&[(1, 0, FermataKind::Medium)]), 1..2);
    let quarter = Rational::new(1, 4);
    assert!((once.tempo.seconds(quarter) - 1.0).abs() < 1e-9);
    assert!((once.tempo.seconds(quarter + quarter) - 1.5).abs() < 1e-9);
}

#[test]
fn the_metronomes_beat_waits_with_the_fermata() {
    let performance = Performance::compile(&song(&[(1, 1, FermataKind::Long)]));
    let clicks: Vec<f64> = performance
        .metronome(1..2)
        .iter()
        .map(|c| c.start)
        .collect();
    close(&clicks, &[1.0, 1.5, 3.0, 3.5]);
    let beat = |seconds| {
        let cursor = performance.locate(seconds).unwrap();
        performance.beat_at(&cursor).0
    };
    assert_eq!([1.4, 1.5, 2.9, 3.0, 3.5].map(beat), [1, 2, 2, 3, 4]);
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A song that starts with a pickup bar (#399): two quarters before a bar of 4/4, at 120 beats
//! per minute (a quarter is half a second).

use std::path::Path;

use model::{Groove, GrooveTemplate, Score, SwingGrid, TripletFeel};
use playback::{BarFeel, Click, Performance};
use timing::Rational;

fn song() -> Score {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp");
    let file = std::fs::read(dir.join("anacrusis.gp")).unwrap();
    io_gp::import(&file).unwrap().score
}

fn close(a: &[f64], b: &[f64]) {
    let same = a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
    assert!(same, "{a:?} is not {b:?}");
}

/// When the clicks are, and which are accented.
fn heard(clicks: &[Click]) -> (Vec<f64>, Vec<usize>) {
    let accents = clicks.iter().enumerate().filter(|(_, c)| c.accent);
    let accents = accents.map(|(k, _)| k).collect();
    (clicks.iter().map(|c| c.start).collect(), accents)
}

#[test]
fn the_first_full_bar_follows_the_pickup_at_once() {
    let performance = Performance::compile(&song());
    close(&performance.bar_seconds, &[0.0, 1.0, 3.0]);
    let starts: Vec<f64> = performance.parts[0].notes.iter().map(|n| n.start).collect();
    close(&starts, &[0.0, 0.5, 1.0, 1.5, 2.0, 2.5]);
}

#[test]
fn the_metronome_accents_the_first_full_bar() {
    let performance = Performance::compile(&song());
    let (at, accents) = heard(&performance.metronome(0..2));
    close(&at, &[0.0, 0.5, 1.0, 1.5, 2.0, 2.5]);
    assert_eq!(accents, [2], "the pickup is the end of a bar");
}

#[test]
fn the_count_in_goes_on_until_the_pickups_beat() {
    let performance = Performance::compile(&song());
    let (clicks, length) = performance.count_in(0, 1);
    let (at, accents) = heard(&clicks);
    close(&at, &[0.0, 0.5, 1.0, 1.5, 2.0, 2.5]);
    assert_eq!(accents, [0, 4], "1 2 3 4 1 2");
    assert!((length - 3.0).abs() < 1e-9);
    // Later in the song it is one bar.
    let (clicks, length) = performance.count_in(1, 1);
    assert_eq!(clicks.len(), 4);
    assert!((length - 2.0).abs() < 1e-9);
}

#[test]
fn more_bars_of_count_in_end_at_the_pickups_beat_too() {
    let performance = Performance::compile(&song());
    for bars in 1..=4 {
        let (at, accents) = heard(&performance.count_in(0, bars).0);
        let every: Vec<f64> = (0..4 * bars + 2).map(|k| f64::from(k) * 0.5).collect();
        close(&at, &every);
        let ones: Vec<usize> = (0..=bars as usize).map(|bar| 4 * bar).collect();
        assert_eq!(accents, ones);
        let length = performance.count_in(0, bars).1;
        assert!((length - 2.0 * f64::from(bars) - 1.0).abs() < 1e-9);
    }
}

#[test]
fn the_pickup_has_the_last_beats_of_its_bar() {
    let beat_at = |performance: &Performance, seconds: f64| {
        performance.beat_at(&performance.locate(seconds).unwrap())
    };
    let performance = Performance::compile(&song());
    let beats = [0.0, 0.4, 0.5, 1.0, 1.5, 2.9].map(|t| beat_at(&performance, t).0);
    assert_eq!(beats, [3, 3, 4, 1, 2, 4]);
    assert_eq!(beat_at(&performance, 0.0).1, 4);
}

#[test]
fn a_pickup_off_the_beat_comes_after_the_last_click() {
    let mut score = song();
    // One eighth: it is the "and" of beat 4.
    let bar = &mut score.tracks[0].staves[0].bars[0].voices[0];
    bar.beats.truncate(1);
    bar.beats[0].duration.value = model::NoteValue::Eighth;
    let performance = Performance::compile(&score);
    let (clicks, length) = performance.count_in(0, 1);
    assert_eq!(clicks.len(), 8, "1 2 3 4 1 2 3 4");
    assert!((length - 3.75).abs() < 1e-9);
    // No click falls on the pickup itself: beat 4 is before it.
    let (at, accents) = heard(&performance.metronome(0..2));
    close(&at, &[0.25, 0.75, 1.25, 1.75]);
    assert_eq!(accents, [0]);
}

#[test]
fn a_feel_counts_from_the_bar_the_pickup_belongs_to() {
    let mut score = song();
    score.master_bars[0].triplet_feel = TripletFeel::Triplet8th;
    // Three eighths before the bar line: "and 4 and".
    let bar = &mut score.tracks[0].staves[0].bars[0].voices[0];
    let mut third = bar.beats[1].clone();
    third.id.counter += 1000;
    bar.beats.push(third);
    for beat in &mut bar.beats {
        beat.duration.value = model::NoteValue::Eighth;
    }
    let performance = Performance::compile(&score);
    let notes = &performance.parts[0].notes;
    // On the "and": a third of a quarter, then two thirds and one third.
    let (short, long) = (0.5 / 3.0, 1.0 / 3.0);
    let starts: Vec<f64> = notes.iter().take(4).map(|n| n.start).collect();
    let bar = performance.bar_seconds[1];
    close(
        &starts,
        &[
            bar - 2.0 * short - long,
            bar - short - long,
            bar - short,
            bar,
        ],
    );
}

#[test]
fn a_repeat_back_to_the_start_plays_the_pickup_again() {
    let mut score = song();
    score.master_bars[1].repeat_end = Some(2);
    let bars = |score: &Score| -> Vec<usize> {
        let performance = Performance::compile(score);
        performance.bars.iter().map(|o| o.bar).collect()
    };
    assert_eq!(bars(&score), [0, 1, 0, 1]);
    // With a repeat sign after the pickup only the full bar comes again.
    score.master_bars[1].repeat_start = true;
    assert_eq!(bars(&score), [0, 1, 1]);
}

#[test]
fn a_template_shifts_the_pickup_as_the_end_of_its_bar() {
    let half = Rational::new(1, 2);
    let feel = BarFeel {
        groove: Some(Groove {
            grid: SwingGrid::Eighth,
            swing: Groove::straight(),
            template: Some(GrooveTemplate::LaidBack),
            amount: 100,
        }),
        ..BarFeel::of(&song(), 0, half)
    };
    assert_eq!((feel.length, feel.gap), (Rational::ONE, half));
    // The second sixteenth of a beat is 16 % of a sixteenth late, the bar line 8 %.
    let sixteenth = Rational::new(1, 16);
    assert_eq!(feel.place(sixteenth), sixteenth + Rational::new(1, 100));
    assert_eq!(feel.place(half), half + Rational::new(1, 200));
}

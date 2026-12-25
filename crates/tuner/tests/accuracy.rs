// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! How well the detector hears generated strings: exact pitches, but with everything that
//! makes real ones hard: stiffness, decay, a strum's delays, noise and hum.

use audio::{FakeString, strum};
use proptest::prelude::*;
use tuner::{Detector, Reading, pitch};

const RATE: u32 = 48_000;

const STANDARD: &[u8] = &[40, 45, 50, 55, 59, 64];
const TUNINGS: &[(&str, &[u8])] = &[
    ("standard", STANDARD),
    ("half a step down", &[39, 44, 49, 54, 58, 63]),
    ("drop D", &[38, 45, 50, 55, 59, 64]),
    ("drop B", &[35, 42, 47, 52, 56, 61]),
    ("DADGAD", &[38, 45, 50, 55, 57, 62]),
    ("open G", &[38, 43, 50, 55, 59, 62]),
    ("open D", &[38, 45, 50, 54, 57, 62]),
    ("7 strings", &[35, 40, 45, 50, 55, 59, 64]),
    ("8 strings", &[30, 35, 40, 45, 50, 55, 59, 64]),
    ("bass", &[28, 33, 38, 43]),
    ("bass, 5 strings", &[23, 28, 33, 38, 43]),
    ("bass, 6 strings", &[23, 28, 33, 38, 43, 48]),
    ("ukulele", &[67, 60, 64, 69]),
];

/// The strings of `tuning`, each `off` by so many cents; `None` isn't played.
fn strings(tuning: &[u8], off: &[Option<f64>]) -> Vec<FakeString> {
    let mut order: Vec<usize> = (0..tuning.len()).collect();
    order.sort_by_key(|&i| tuning[i]);
    let place = |i: usize| order.iter().position(|&o| o == i).unwrap();
    (0..tuning.len())
        .filter_map(|i| {
            let hz = pitch(tuning[i], 440.0) * (off[i]? / 1200.0).exp2();
            let bass = tuning.iter().max().unwrap() < &50;
            // A strum takes 60 ms; thick strings are stiffer, thin ones fade faster.
            Some(FakeString {
                stiffness: if bass { 2e-4 } else { [1e-4, 4e-5][i % 2] },
                decay: 0.4 + f64::from(tuning[i]) / 60.0,
                level: 0.08 + 0.02 * ((i * 7) % 4) as f64,
                pick: 0.13 + 0.03 * ((i * 5) % 3) as f64,
                at: 0.3 + 0.06 * place(i) as f64 / tuning.len() as f64,
                ..FakeString::new(hz)
            })
        })
        .collect()
}

/// What the detector says after every 10 ms of a sound.
fn listen(tuning: &[u8], rate: u32, sound: &[f32]) -> Vec<Vec<Option<Reading>>> {
    let targets: Vec<f64> = tuning.iter().map(|&m| pitch(m, 440.0)).collect();
    let mut detector = Detector::new(f64::from(rate), &targets);
    sound
        .chunks(rate as usize / 100)
        .map(|piece| {
            detector.push(piece);
            detector.readings()
        })
        .collect()
}

fn random(seed: &mut u64) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 11) as f64 / (1_u64 << 53) as f64
}

/// How well a strummed tuning is heard, from 0.7 s after the strum on.
#[derive(Clone, Copy, Default)]
struct Score {
    moments: usize,
    shown: usize,
    /// More than 2 cents off.
    wrong: usize,
    worst: f64,
}

/// `cases` strums, each string up to `spread` cents off.
fn score(tuning: &[u8], cases: usize, spread: f64, noise: f64, hum: f64, seed: &mut u64) -> Score {
    let mut score = Score::default();
    for _ in 0..cases {
        let off: Vec<Option<f64>> = tuning
            .iter()
            .map(|_| Some(spread * (2.0 * random(seed) - 1.0)))
            .collect();
        let sound = strum(RATE, 2.0, &strings(tuning, &off), noise, hum, *seed);
        for readings in &listen(tuning, RATE, &sound)[110..] {
            for (r, off) in readings.iter().zip(&off) {
                let error = r.map_or(0.0, |r| (r.cents - off.unwrap()).abs());
                score.moments += 1;
                score.shown += usize::from(r.is_some());
                score.wrong += usize::from(error > 2.0);
                score.worst = score.worst.max(error);
            }
        }
    }
    score
}

/// In tune, out of tune, and out of tune with noise and hum: spread, noise, hum.
const KINDS: [(&str, f64, f64, f64); 3] = [
    ("in tune", 2.0, 0.0005, 0.0),
    ("detuned", 40.0, 0.0005, 0.0),
    ("noisy", 40.0, 0.005, 0.004),
];

#[test]
fn hears_all_strings_of_every_tuning_at_once() {
    let mut seed = 88_172_645_463_325_252;
    // More for work on the detector: `TUNER_CASES=8 cargo test --release -p tuner -- --nocapture`.
    let cases = std::env::var("TUNER_CASES").map_or(1, |n| n.parse().unwrap());
    let mut all = Score::default();
    for &(name, tuning) in TUNINGS {
        for (kind, spread, noise, hum) in KINDS {
            let s = score(tuning, cases, spread, noise, hum, &mut seed);
            let shown = s.shown as f64 / s.moments as f64;
            println!(
                "{name:18} {kind:8} shown {:5.1} %, wrong {:5.2} %, worst {:5.1}",
                100.0 * shown,
                100.0 * s.wrong as f64 / s.moments as f64,
                s.worst
            );
            assert!(shown > 0.3, "{name}, {kind}: shown {shown}");
            all.moments += s.moments;
            all.shown += s.shown;
            all.wrong += s.wrong;
        }
    }
    // Strings whose partials coincide are left out at times, but hardly ever wrong.
    assert!(all.shown * 100 > all.moments * 80, "{} shown", all.shown);
    assert!(all.wrong * 250 < all.moments, "{} wrong", all.wrong);
}

/// All that is said about `sound` in the end.
fn end(tuning: &[u8], rate: u32, sound: &[f32]) -> Vec<Option<Reading>> {
    listen(tuning, rate, sound).pop().unwrap()
}

#[test]
fn hears_one_string_alone_and_no_other() {
    for &(name, tuning) in TUNINGS {
        for string in 0..tuning.len() {
            let off = 23.0 - 9.0 * string as f64;
            let mut only = vec![None; tuning.len()];
            only[string] = Some(off);
            let sound = strum(RATE, 1.8, &strings(tuning, &only), 0.0005, 0.0, 3);
            for (s, reading) in end(tuning, RATE, &sound).iter().enumerate() {
                if s == string {
                    let cents = reading.map(|r| r.cents);
                    assert!(
                        cents.is_some_and(|c| (c - off).abs() < 1.0),
                        "{name}, string {string}: {cents:?}, not {off}"
                    );
                } else {
                    assert_eq!(*reading, None, "{name}, string {s} while {string} sounds");
                }
            }
        }
    }
}

#[test]
fn recognises_a_string_far_off() {
    for (string, off) in [(0, -230.0), (0, 180.0), (2, -200.0), (5, -150.0)] {
        let mut only = vec![None; 6];
        only[string] = Some(off);
        let sound = strum(RATE, 1.8, &strings(STANDARD, &only), 0.0005, 0.0, 3);
        let readings = end(STANDARD, RATE, &sound);
        let cents = readings[string].map(|r| r.cents);
        assert!(
            cents.is_some_and(|c| (c - off).abs() < 1.5),
            "{string}, {off}: {readings:?}"
        );
        assert_eq!(readings.iter().flatten().count(), 1, "{readings:?}");
    }
}

#[test]
fn says_nothing_about_silence_noise_and_hum() {
    for &(name, tuning) in TUNINGS {
        for (noise, hum) in [
            (0.0, 0.0),
            (0.0001, 0.0),
            (0.02, 0.0),
            (0.0005, 0.02),
            (0.01, 0.01),
        ] {
            let sound = strum(RATE, 2.0, &[], noise, hum, 11);
            for readings in listen(tuning, RATE, &sound) {
                assert!(
                    readings.iter().all(Option::is_none),
                    "{name}, noise {noise}, hum {hum}: {readings:?}"
                );
            }
        }
    }
}

#[test]
fn hears_the_same_at_every_rate() {
    let off = [5.0, -12.0, 20.0, -3.0, 14.0, -25.0].map(Some);
    for rate in [8_000, 16_000, 22_050, 44_100, 96_000, 192_000] {
        let sound = strum(rate, 2.0, &strings(STANDARD, &off), 0.0005, 0.0, 3);
        let readings = end(STANDARD, rate, &sound);
        for (reading, off) in readings.iter().zip(off) {
            let error = reading.map(|r| (r.cents - off.unwrap()).abs());
            assert!(error.is_some_and(|e| e < 1.0), "{rate} Hz: {readings:?}");
        }
    }
}

#[test]
fn two_strings_on_one_note_share_their_reading() {
    let tuning = [40, 45, 50, 55, 59, 59];
    let off = [None, None, None, None, Some(7.0), None];
    let sound = strum(RATE, 1.8, &strings(&tuning, &off), 0.0005, 0.0, 3);
    let readings = end(&tuning, RATE, &sound);
    assert!(
        (readings[4].unwrap().cents - 7.0).abs() < 1.0,
        "{readings:?}"
    );
    assert_eq!(readings[4], readings[5]);
}

#[test]
fn keeps_a_reading_for_a_while_after_the_string_is_damped() {
    let mut sound = strum(RATE, 1.5, &strings(&[40], &[Some(9.0)]), 0.0, 0.0, 3);
    sound.resize(RATE as usize * 7, 0.0);
    let said = listen(&[40], RATE, &sound);
    // Pieces of 10 ms.
    assert!(said[149][0].unwrap().sounding);
    let after = said[349][0].unwrap();
    assert!(
        !after.sounding && (after.cents - 9.0).abs() < 1.0,
        "{after:?}"
    );
    assert_eq!(said[699][0], None);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Any string, from a five-string bass's low B to a ukulele's A, within 1.5 cents.
    /// Exactly at the mains' 50 or 60 Hz a string can't be told from hum: there it may show
    /// nothing, but never something wrong.
    #[test]
    fn hears_any_string(
        midi in 23_u8..70,
        off in -50.0..50.0_f64,
        stiffness in 1e-5..3e-4_f64,
        decay in 0.3..2.0_f64,
        pick in 0.08..0.3_f64,
        level in 0.02..0.3_f64,
        noise in 0.0..0.002_f64,
        seed in 1_u64..1_000_000,
    ) {
        let hz = pitch(midi, 440.0) * (off / 1200.0).exp2();
        let string = FakeString { level, stiffness, decay, pick, at: 0.2, ..FakeString::new(hz) };
        let sound = strum(RATE, 1.8, &[string], noise, 0.0, seed);
        let heard = end(&[midi], RATE, &sound)[0].map(|r| r.cents);
        let like_hum = [50.0, 60.0].iter().any(|mains| (hz - mains).abs() < 0.25);
        let right = heard.map_or(like_hum, |c| (c - off).abs() < 1.5);
        prop_assert!(right, "{heard:?}, not {off}");
    }
}

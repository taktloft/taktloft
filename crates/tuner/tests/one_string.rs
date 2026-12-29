// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! One string at a time (#827), with what makes a real one hard: a first partial that the pickup
//! or microphone hardly passes, and the other strings ringing along.

use audio::{FakeString, strum};
use proptest::prelude::*;
use tuner::{Detector, Reading, pitch};

const RATE: u32 = 48_000;
const TUNINGS: &[(&str, &[u8])] = &[
    ("standard", &[40, 45, 50, 55, 59, 64]),
    ("drop B", &[35, 42, 47, 52, 56, 61]),
    ("DADGAD", &[38, 45, 50, 55, 57, 62]),
    ("8 strings", &[30, 35, 40, 45, 50, 55, 59, 64]),
    ("bass", &[28, 33, 38, 43]),
    ("bass, 5 strings", &[23, 28, 33, 38, 43]),
    ("ukulele", &[67, 60, 64, 69]),
];

/// Takes the lows away below `hz`, 12 dB per octave, as a small microphone does.
fn thin(sound: &mut [f32], hz: f64) {
    let k = (-std::f64::consts::TAU * hz / f64::from(RATE)).exp();
    for _ in 0..2 {
        let mut low = 0.0;
        for x in &mut *sound {
            low = k * low + (1.0 - k) * f64::from(*x);
            *x = (f64::from(*x) - low) as f32;
        }
    }
}

/// `string` of `tuning` played `off` cents from its pitch, the others ringing along at `along` of
/// its level, each a little out of tune.
fn played(tuning: &[u8], string: usize, off: f64, along: f64) -> Vec<FakeString> {
    let at = |i: usize, cents: f64| pitch(tuning[i], 440.0) * (cents / 1200.0).exp2();
    (0..tuning.len())
        .filter(|&i| i == string || along > 0.0)
        .map(|i| FakeString {
            level: if i == string { 0.1 } else { 0.1 * along },
            at: 0.2,
            ..FakeString::new(at(
                i,
                if i == string {
                    off
                } else {
                    7.0 - 5.0 * i as f64
                },
            ))
        })
        .collect()
}

/// What is said at the end of `sound`, and whether ever a string other than `string` sounded.
fn listen(tuning: &[u8], sound: &[f32], string: usize) -> (Vec<Option<Reading>>, bool) {
    let targets: Vec<f64> = tuning.iter().map(|&m| pitch(m, 440.0)).collect();
    let mut detector = Detector::new(f64::from(RATE), &targets).one_string(true);
    let mut other = false;
    for piece in sound.chunks(RATE as usize / 100) {
        detector.push(piece);
        let heard = detector.readings();
        other |= heard
            .iter()
            .enumerate()
            .any(|(i, r)| i != string && r.is_some());
    }
    (detector.readings(), other)
}

/// Which strings of all tunings aren't heard right (within 1.5 cents, and no other shown), with
/// the lows below `cut` Hz weakened and the others at `along` of the level.
fn missed(cut: f64, along: f64) -> Vec<String> {
    let mut missed = Vec::new();
    for &(name, tuning) in TUNINGS {
        for string in 0..tuning.len() {
            let off = 23.0 - 9.0 * string as f64;
            let strings = played(tuning, string, off, along);
            let mut sound = strum(RATE, 1.6, &strings, 0.0005, 0.0, 3);
            if cut > 0.0 {
                thin(&mut sound, cut);
            }
            let (heard, other) = listen(tuning, &sound, string);
            if other || !heard[string].is_some_and(|r| (r.cents - off).abs() < 1.5) {
                missed.push(format!("{name}, string {string}: {heard:?}"));
            }
        }
    }
    missed
}

#[test]
fn hears_the_string_that_is_played() {
    assert_eq!(missed(0.0, 0.0), [""; 0]);
}

#[test]
fn hears_it_with_a_weak_first_partial() {
    assert_eq!(missed(300.0, 0.0), [""; 0]);
}

#[test]
fn hears_it_while_the_others_ring_along() {
    assert_eq!(missed(0.0, 0.1), [""; 0]);
    assert_eq!(missed(300.0, 0.1), [""; 0]);
}

#[test]
fn recognises_a_string_far_off() {
    let tuning = TUNINGS[0].1;
    for (string, off) in [(0, -350.0), (0, 180.0), (2, -200.0), (5, 300.0)] {
        let sound = strum(RATE, 1.6, &played(tuning, string, off, 0.0), 0.0005, 0.0, 3);
        let (heard, other) = listen(tuning, &sound, string);
        let cents = heard[string].map(|r| r.cents);
        assert!(
            !other && cents.is_some_and(|c| (c - off).abs() < 1.5),
            "{string}, {off}: {heard:?}"
        );
    }
}

/// Each string for a second, one after the other: the reading goes along, and in the end only the
/// last one sounds.
#[test]
fn follows_from_string_to_string() {
    let tuning = TUNINGS[0].1;
    let strings: Vec<FakeString> = (0..6)
        .map(|i| FakeString {
            at: 0.2 + f64::from(i),
            decay: 3.0,
            ..FakeString::new(pitch(tuning[i as usize], 440.0))
        })
        .collect();
    let sound = strum(RATE, 6.2, &strings, 0.0005, 0.0, 3);
    let targets: Vec<f64> = tuning.iter().map(|&m| pitch(m, 440.0)).collect();
    let mut detector = Detector::new(f64::from(RATE), &targets).one_string(true);
    for (second, piece) in sound[RATE as usize / 5..].chunks(RATE as usize).enumerate() {
        for part in piece.chunks(480) {
            detector.push(part);
        }
        let heard = detector.readings();
        let sounding = |r: &Option<Reading>| r.is_some_and(|r| r.sounding);
        let now: Vec<usize> = (0..6).filter(|&i| sounding(&heard[i])).collect();
        assert_eq!(now, [second], "{heard:?}");
    }
}

#[test]
fn says_nothing_about_silence_noise_and_hum() {
    for &(name, tuning) in TUNINGS {
        for (noise, hum) in [(0.0, 0.0), (0.02, 0.0), (0.0005, 0.02), (0.01, 0.01)] {
            let sound = strum(RATE, 2.0, &[], noise, hum, 11);
            let (heard, other) = listen(tuning, &sound, usize::MAX);
            assert!(!other, "{name}, noise {noise}, hum {hum}: {heard:?}");
        }
    }
}

/// A stiff string's higher partials lie far from the multiples, one beside the next one's place.
#[test]
fn hears_a_stiff_string() {
    let tuning = TUNINGS[0].1;
    let off = -40.25790313678985;
    let own = FakeString {
        level: 0.0538506408509365,
        stiffness: 0.0002748987819690155,
        decay: 0.9760243287641471,
        pick: 0.10841988730788804,
        at: 0.2,
        ..FakeString::new(pitch(tuning[5], 440.0) * (off / 1200.0_f64).exp2())
    };
    let sound = strum(RATE, 1.6, &[own], 4.932844793987451e-5, 0.0, 41291);
    let (heard, other) = listen(tuning, &sound, 5);
    let right = heard[5].is_some_and(|r| (r.cents - off).abs() < 0.5);
    assert!(right && !other, "{heard:?}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Any string of a guitar, up to a quarter tone off, whatever it is made of.
    #[test]
    fn hears_any_string(
        string in 0..6_usize,
        off in -50.0..50.0_f64,
        stiffness in 1e-5..3e-4_f64,
        decay in 0.3..2.0_f64,
        pick in 0.08..0.3_f64,
        level in 0.02..0.3_f64,
        noise in 0.0..0.002_f64,
        seed in 1_u64..1_000_000,
    ) {
        let tuning = TUNINGS[0].1;
        let hz = pitch(tuning[string], 440.0) * (off / 1200.0).exp2();
        let own = FakeString { level, stiffness, decay, pick, at: 0.2, ..FakeString::new(hz) };
        let sound = strum(RATE, 1.6, &[own], noise, 0.0, seed);
        let (heard, other) = listen(tuning, &sound, string);
        let right = heard[string].is_some_and(|r| (r.cents - off).abs() < 1.5);
        prop_assert!(right && !other, "{heard:?}, not {off}");
    }
}

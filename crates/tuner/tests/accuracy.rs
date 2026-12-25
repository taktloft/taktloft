// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! How well the detector hears generated strings: exact pitches, but with everything that
//! makes real ones hard: stiffness, decay, a strum's delays, noise and hum.

use audio::{FakeString, strum};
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

/// What the detector says at each `step` of a sound.
fn listen(tuning: &[u8], sound: &[f32]) -> Vec<Vec<Option<Reading>>> {
    let targets: Vec<f64> = tuning.iter().map(|&m| pitch(m, 440.0)).collect();
    let mut detector = Detector::new(f64::from(RATE), &targets);
    sound
        .chunks(480)
        .map(|piece| {
            detector.push(piece);
            detector.readings()
        })
        .collect()
}

#[derive(Default)]
struct Score {
    strings: usize,
    missed: usize,
    worst: f64,
    wrong: usize,
}

fn random(seed: &mut u64) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 11) as f64 / (1_u64 << 53) as f64
}

#[test]
#[ignore = "prints how well it does, for work on the detector"]
fn table() {
    let mut seed = 88_172_645_463_325_252;
    for &(name, tuning) in TUNINGS {
        for (what, spread, noise, hum) in [
            ("in tune", 2.0, 0.0005, 0.0),
            ("detuned", 40.0, 0.0005, 0.0),
            ("noisy", 40.0, 0.005, 0.004),
        ] {
            let mut late = Score::default();
            let mut started = std::time::Duration::ZERO;
            for _ in 0..8 {
                let off: Vec<Option<f64>> = tuning
                    .iter()
                    .map(|_| Some(spread * (2.0 * random(&mut seed) - 1.0)))
                    .collect();
                let sound = strum(RATE, 2.0, &strings(tuning, &off), noise, hum, seed);
                let clock = std::time::Instant::now();
                let said = listen(tuning, &sound);
                started += clock.elapsed();
                for (moment, readings) in said.iter().enumerate() {
                    for (r, off) in readings.iter().zip(&off) {
                        let error = r.map(|r| (r.cents - off.unwrap()).abs());
                        if moment == said.len() - 1 {
                            late.strings += 1;
                            late.missed += usize::from(error.is_none());
                            late.worst = late.worst.max(error.unwrap_or(0.0));
                        }
                        late.wrong += usize::from(error.is_some_and(|e| e > 3.0));
                    }
                }
            }
            println!(
                "{name:18} {what:8} strings {:3} missed {:2} worst {:5.2} wrong moments {:4} cpu {:?}/s",
                late.strings,
                late.missed,
                late.worst,
                late.wrong,
                started / 16
            );
        }
    }
}

#[test]
#[ignore = "debug"]
fn debug() {
    let mut seed = 5;
    let which = std::env::var("T").unwrap();
    let &(_, tuning) = TUNINGS.iter().find(|t| t.0 == which).unwrap();
    let spread: f64 = std::env::var("S").unwrap().parse().unwrap();
    for case in 0..25 {
        let off: Vec<Option<f64>> = tuning
            .iter()
            .map(|_| Some(spread * (2.0 * random(&mut seed) - 1.0)))
            .collect();
        let sound = strum(RATE, 2.0, &strings(tuning, &off), 0.0005, 0.0, seed);
        let said = listen(tuning, &sound);
        let mut last = String::new();
        for (moment, r) in said.iter().enumerate() {
            let text: Vec<String> = r
                .iter()
                .zip(&off)
                .map(|(r, o)| {
                    r.map_or("  --  ".into(), |r| format!("{:6.1}", r.cents - o.unwrap()))
                })
                .collect();
            let text = text.join(" ");
            let bad = r
                .iter()
                .zip(&off)
                .any(|(r, o)| r.is_none_or(|r| (r.cents - o.unwrap()).abs() > 1.5));
            if text != last && bad && moment > 90 {
                println!(
                    "{case} {moment}: {text}   off {:.0?}",
                    off.iter().map(|o| o.unwrap()).collect::<Vec<_>>()
                );
            }
            last = text;
        }
    }
}

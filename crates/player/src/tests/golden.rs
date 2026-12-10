// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Golden test for #465: the guitar events the player's timeline hands to the guitar engine
//! (repeats, speed, count-in, loops, a meter region, graces) must not change when the guitar
//! stops depending on the playback compiler. Each case reduces the events of every guitar
//! track's sequence to the count and a 64-bit FNV-1a hash of their `Debug` text. Temporary:
//! removed once the new path is shown equal (the hashes stay in git history).
//!
//! To read the current values after a change: `GOLDEN_PRINT=1 cargo test -p player golden --
//! --nocapture`.

use super::*;

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// (events, hash) of the guitar tracks' sequences, in track order.
fn digest(score: &Score, from: usize, settings: &Settings) -> (usize, u64) {
    let plan = Plan::new(score, from, settings).unwrap();
    let sequences = plan.sequences(score, GUITAR_RATE, &[]);
    let frames = ((plan.timeline.end + 4.0) * GUITAR_RATE) as u64;
    let mut text = String::new();
    let mut events = 0;
    for (sequence, sound) in sequences.iter().zip(&plan.instruments) {
        if !matches!(sound, Sound::Guitar(..)) {
            continue;
        }
        let mut sequence = sequence.clone();
        let table = sequence
            .actions()
            .and_then(|a| a.downcast_ref::<guitar::GuitarActions>())
            .expect("a guitar sequence")
            .0
            .clone();
        text.push_str(&format!(
            "track {} frames {}\n",
            events,
            sequence.event_count()
        ));
        let mut out = Vec::with_capacity(512);
        sequence.seek(0);
        let mut position = 0;
        while position < frames {
            out.clear();
            sequence.collect(position, 1024, &mut out);
            for event in &out {
                events += 1;
                let action = match event.kind {
                    EventKind::Action { index } => Some(table[index as usize]),
                    _ => None,
                };
                text.push_str(&format!(
                    "{} {:?} {:?}\n",
                    position + u64::from(event.frame),
                    event.kind,
                    action
                ));
            }
            position += 1024;
        }
    }
    (events, fnv(&text))
}

fn cases() -> Vec<(String, (usize, u64))> {
    let mut out = Vec::new();
    let plain = Settings::default();
    for file in [
        "gp5/repeat-close.gp5",
        "gp5/effects.gp5",
        "gp5/bends.gp5",
        "gp5/harmonics.gp5",
        "gp5/grace.gp5",
        "gp5/hammer.gp5",
    ] {
        out.push((file.to_string(), digest(&score(file), 0, &plain)));
    }
    let score = score("gp5/repeat-close.gp5");
    let slow = Settings {
        speed: 0.8,
        count_in: true,
        metronome: true,
        ..Settings::default()
    };
    out.push((
        "repeat-close slow, count-in".into(),
        digest(&score, 0, &slow),
    ));
    out.push(("repeat-close from bar 2".into(), digest(&score, 2, &plain)));
    let looping = Settings {
        looping: Some(1..3),
        ..Settings::default()
    };
    out.push(("repeat-close loop 1..3".into(), digest(&score, 0, &looping)));
    out.push((
        "repeat-close loop from inside".into(),
        digest(&score, 2, &looping),
    ));

    let demo = engine::demo::score();
    out.push(("demo".into(), digest(&demo, 0, &plain)));
    let fast = Settings {
        speed: 1.25,
        ..Settings::default()
    };
    out.push(("demo from bar 17, fast".into(), digest(&demo, 17, &fast)));
    out
}

/// (name, events, hash) of every case, as the code before #465 made them.
const GOLDEN: &[(&str, usize, u64)] = &[
    ("gp5/repeat-close.gp5", 40, 0x67d8f98c4341629b),
    ("gp5/effects.gp5", 437, 0x9b873baaebe22454),
    ("gp5/bends.gp5", 10, 0xd02adf9594b90502),
    ("gp5/harmonics.gp5", 8, 0xb5dcaa2b7b00b99b),
    ("gp5/grace.gp5", 8, 0xdf61370d0fa87a16),
    ("gp5/hammer.gp5", 30, 0xfb91432a90d1f6e2),
    ("repeat-close slow, count-in", 40, 0x5fc7e36204ad728a),
    ("repeat-close from bar 2", 8, 0xef65a3a5d6e7a84b),
    ("repeat-close loop 1..3", 68, 0x7cbe6bd7a48657eb),
    ("repeat-close loop from inside", 31, 0xd3ee9bc3d886fafc),
    ("demo", 2172, 0x89b90858ee476ffd),
    ("demo from bar 17, fast", 950, 0x0562f76b0158681d),
];

#[test]
fn the_timeline_hands_the_guitar_the_same_events_as_before_465() {
    let got = cases();
    if std::env::var_os("GOLDEN_PRINT").is_some() {
        for (name, (events, hash)) in &got {
            println!("    ({name:?}, {events}, {hash:#018x}),");
        }
    }
    let want: Vec<_> = GOLDEN
        .iter()
        .map(|&(n, e, h)| (n.to_string(), (e, h)))
        .collect();
    assert_eq!(got, want);
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Held strings under a hairpin (#390).

use super::tests::{FS, bar_of, fretted, quarter, render, rms};
use super::*;
use crate::score::Performance;
use model::{BeatMarks, Dynamic, Hairpin, NoteEffects, NoteValue};

fn pluck(velocity: f32) -> Action {
    Action::Pluck {
        pitch: 45.0,
        velocity,
        attack: Attack::Pick,
        mute: Mute::Open,
        harmonic: 1,
        upstroke: false,
        touch: Touch::default(),
    }
}

/// The level in dB of the 50 ms from `at` seconds.
fn level(x: &[f32], at: f64) -> f64 {
    let start = (at * f64::from(FS)) as usize;
    20.0 * rms(&x[start..start + FS as usize / 20]).log10()
}

#[test]
fn a_swell_is_as_loud_as_a_harder_pluck_at_its_end() {
    let setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
    let swell = |from: f32, to: f32| Action::Swell {
        from,
        to,
        frames: FS,
    };
    let plain = render(&setup, &[(0.0, 1, pluck(0.4))], 2.0);
    let louder = render(
        &setup,
        &[(0.0, 1, pluck(0.4)), (0.0, 1, swell(0.4, 0.8))],
        2.0,
    );
    let softer = render(
        &setup,
        &[(0.0, 1, pluck(0.4)), (0.0, 1, swell(0.8, 0.4))],
        2.0,
    );
    let gain = |ratio: f64| 26.0 * ratio.log10();
    for (at, up, down) in [
        (0.475, 1.5, 0.75),
        (1.1, 2.0, 0.5),
        // It stays there.
        (1.8, 2.0, 0.5),
    ] {
        let plain = level(&plain, at);
        let up_by = level(&louder, at) - plain;
        assert!((up_by - gain(up)).abs() < 0.3, "{up_by} at {at}");
        let down_by = level(&softer, at) - plain;
        assert!((down_by - gain(down)).abs() < 0.3, "{down_by} at {at}");
    }
}

#[test]
fn even_an_abrupt_swell_stays_in_bounds_and_the_next_pluck_ends_it() {
    let setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
    let events = [
        (0.0, 1, pluck(0.3)),
        (
            0.1,
            1,
            Action::Swell {
                from: 0.05,
                to: 1.0,
                frames: 20,
            },
        ),
        (
            0.2,
            1,
            Action::Swell {
                from: 0.3,
                to: 1.0,
                frames: 10 * FS,
            },
        ),
        (0.3, 1, pluck(0.3)),
    ];
    let x = render(&setup, &events, 2.0);
    assert!(x.iter().all(|s| s.is_finite() && s.abs() < 1.0));
    let plain = render(&setup, &[(0.0, 1, pluck(0.3))], 2.0);
    let off = level(&x, 1.3) - level(&plain, 1.0);
    assert!(off.abs() < 1.0, "{off}");
}

/// (velocity of the plucks, swells as (from, to, seconds)) of string 0.
#[allow(clippy::type_complexity)]
fn played(performance: &Performance) -> (Vec<f32>, Vec<(f32, f32, f64)>) {
    let round = |v: f32| (v * 1e4).round() / 1e4;
    let mut plucks = Vec::new();
    let mut swells = Vec::new();
    for (_, _, action) in &performance.events {
        match *action {
            Action::Pluck { velocity, .. } => plucks.push(round(velocity)),
            Action::Swell { from, to, frames } => {
                let seconds = f64::from(frames) / f64::from(FS);
                swells.push((round(from), round(to), (seconds * 1e3).round() / 1e3));
            }
            _ => {}
        }
    }
    (plucks, swells)
}

/// Half notes on string 0: p under a crescendo with these effects and marks, then f.
fn half_notes(effects: NoteEffects, tremolo: u8) -> Performance {
    let beat = |id: u32, dynamic, marks, effects: NoteEffects| {
        let mut beat = quarter(marks, vec![fretted(0, 5, effects)]);
        beat.id.counter = id;
        beat.duration.value = NoteValue::Half;
        beat.dynamic = dynamic;
        beat
    };
    let marks = BeatMarks {
        hairpin: Some(Hairpin::Crescendo),
        tremolo_picking: tremolo,
        ..BeatMarks::default()
    };
    bar_of(vec![
        beat(1, Dynamic::P, marks, effects),
        beat(2, Dynamic::F, BeatMarks::default(), NoteEffects::default()),
    ])
}

#[test]
fn the_compiler_strikes_and_swells_along_the_hairpin() {
    let (plucks, swells) = played(&half_notes(NoteEffects::default(), 0));
    assert_eq!(plucks, [0.45, 0.75]);
    assert_eq!(swells, [(0.45, 0.75, 1.0)]);
    // A staccato note stops half way, on the same slope.
    let staccato = NoteEffects {
        accent_flags: 1,
        ..NoteEffects::default()
    };
    assert_eq!(played(&half_notes(staccato, 0)).1, [(0.45, 0.75, 1.0)]);
    // Four picked eighths, each from where the one before it ends.
    let (plucks, swells) = played(&half_notes(NoteEffects::default(), 1));
    assert_eq!(plucks, [0.45, 0.525, 0.6, 0.675, 0.75]);
    assert_eq!(swells.len(), 4);
    assert_eq!(swells[3], (0.675, 0.75, 0.25));
    let dead = NoteEffects {
        dead: true,
        ..NoteEffects::default()
    };
    assert!(played(&half_notes(dead, 0)).1.is_empty());
}

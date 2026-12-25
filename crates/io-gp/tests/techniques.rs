// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Slashes (#176) and the guitar effects of #185 in files that Guitar Pro wrote.

use std::path::Path;

use model::{Beat, Golpe, Rasgueado, Score, Vibrato, slide};

fn import(file: &str) -> Score {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/alphatab");
    let import = io_gp::import(&std::fs::read(folder.join(file)).unwrap()).unwrap();
    assert!(import.info.report().is_empty(), "{file}");
    import.score
}

/// The beats of the first track's first voice.
fn beats(score: &Score) -> Vec<&Beat> {
    let bars = score.tracks[0].staves[0].bars.iter();
    bars.flat_map(|bar| bar.voices.first())
        .flat_map(|voice| &voice.beats)
        .collect()
}

/// A slashed beat keeps its notes.
#[test]
fn slashed_beats() {
    let score = import("gp/beat-slash.gp");
    let slashed: Vec<bool> = beats(&score).iter().map(|b| b.marks.slashed).collect();
    let count = slashed.iter().filter(|&&s| s).count();
    assert!(count >= 8 && count < slashed.len(), "{slashed:?}");
    let kept = |b: &&Beat| b.marks.slashed && !b.notes.is_empty();
    assert_eq!(beats(&score).into_iter().filter(kept).count(), count);
}

#[test]
fn golpe_with_finger_and_thumb() {
    let score = import("gp/golpe.gp");
    let golpes: Vec<_> = beats(&score).iter().filter_map(|b| b.marks.golpe).collect();
    assert!(golpes.contains(&Golpe::Finger) && golpes.contains(&Golpe::Thumb));
}

/// The file has every pattern once.
#[test]
fn every_rasgueado() {
    let score = import("gp/rasgueado.gp");
    let patterns: Vec<_> = beats(&score)
        .iter()
        .filter_map(|b| b.marks.rasgueado)
        .collect();
    for pattern in Rasgueado::ALL {
        assert!(patterns.contains(&pattern), "{pattern:?}");
    }
}

/// Slight and wide vibrato of the hand (a note's) and with the whammy bar (a beat's).
#[test]
fn vibratos() {
    let score = import("gp/tremolo-vibrato.gp");
    let found: Vec<_> = beats(&score)
        .iter()
        .map(|b| {
            let hand = b.notes.iter().filter_map(|n| n.effects.vibrato).max();
            (hand, b.marks.bar_vibrato)
        })
        .collect();
    for vibrato in [Vibrato::Slight, Vibrato::Wide] {
        assert!(found.iter().any(|v| v.0 == Some(vibrato)), "{vibrato:?}");
        assert!(found.iter().any(|v| v.1 == Some(vibrato)), "{vibrato:?}");
    }
    // Guitar Pro 3 to 5 have one kind of each.
    for file in ["gp3/vibrato.gp3", "gp4/vibrato.gp4", "gp5/vibrato.gp5"] {
        let score = import(file);
        let bar: Vec<_> = beats(&score)
            .iter()
            .filter_map(|b| b.marks.bar_vibrato)
            .collect();
        assert!(!bar.is_empty() && bar.iter().all(|&v| v == Vibrato::Slight));
    }
}

#[test]
fn pick_scrapes_both_ways() {
    let score = import("gp/pick-slide.gp");
    let flags: Vec<u8> = beats(&score)
        .iter()
        .flat_map(|b| b.notes.iter().map(|n| n.effects.slide_flags))
        .collect();
    assert!(flags.contains(&slide::SCRAPE_DOWN) && flags.contains(&slide::SCRAPE_UP));
}

/// A legato slur is on the beat it begins at, not on the one it goes to.
#[test]
fn legato_slurs() {
    let score = import("gp/slash.gp");
    let legato: Vec<bool> = beats(&score).iter().map(|b| b.marks.legato).collect();
    let first = legato.iter().position(|&l| l).unwrap();
    assert!(!legato[first + 1], "{legato:?}");
}

/// Notes and beats with other effects have no vibrato, in the old formats too.
#[test]
fn other_effects_are_no_vibrato() {
    for file in [
        "gp3/bends.gp3",
        "gp3/strokes.gp3",
        "gp4/bends.gp4",
        "gp5/bends.gp5",
        "gp5/hammer.gp5",
    ] {
        let score = import(file);
        let beats = beats(&score);
        assert!(
            beats
                .iter()
                .any(|b| b.stroke.is_some()
                    || b.notes.iter().any(|n| n.effects != Default::default())),
            "{file}"
        );
        for beat in beats {
            assert_eq!(beat.marks.bar_vibrato, None, "{file}");
            assert!(
                beat.notes.iter().all(|n| n.effects.vibrato.is_none()),
                "{file}"
            );
        }
    }
}

/// A bend is no hammer-on or pull-off.
#[test]
fn bends_are_no_hammer_ons() {
    for file in ["gp3/bends.gp3", "gp4/bends.gp4", "gp5/bends.gp5"] {
        let score = import(file);
        let notes: Vec<_> = beats(&score).into_iter().flat_map(|b| &b.notes).collect();
        assert!(notes.iter().any(|n| n.effects.bend.is_some()), "{file}");
        assert!(notes.iter().all(|n| !n.effects.hammer_pull), "{file}");
    }
}

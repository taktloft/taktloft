// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The main song of the test checklist (#729): `docs/testing/m05/files/m05-test-song.tlft` is
//! the song that `fixtures/m05_song.rs` makes, and has what the checklist's steps look at.
//!
//! After a change of the song, write the file again and check the steps in
//! `docs/testing/m05/README.md`:
//!
//! ```text
//! TAKTLOFT_UPDATE_SONG=1 cargo test -p engine --test checklist
//! ```

use engine::native::{FORMAT_LEVEL, NativeOut, write};
use engine::{Engine, Opened};
use model::{Dynamic, Hairpin, MAX_STRUM_EARLY, StrokeKind, TripletFeel};
use timing::Rational;

#[path = "fixtures/m05_song.rs"]
mod m05_song;

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/testing/m05/files/m05-test-song.tlft"
);

#[test]
fn the_file_is_the_song() {
    let made = Engine::from_score(m05_song::score()).unwrap();
    let song = made.document().score();
    if std::env::var_os("TAKTLOFT_UPDATE_SONG").is_some() {
        let file = write(&NativeOut {
            title: &song.meta.title,
            level: FORMAT_LEVEL,
            snapshot: &made.document().snapshot().unwrap(),
            ..Default::default()
        });
        std::fs::write(FILE, file.unwrap()).unwrap();
    }
    let (opened, kind) = Engine::from_bytes(&std::fs::read(FILE).unwrap()).unwrap();
    assert!(matches!(kind, Opened::Native));
    assert!(
        opened.document().score() == song,
        "the file isn't the song of the code: see the head of this test"
    );
}

/// Every bar that has notes is full.
#[test]
fn the_bars_are_full() {
    let song = m05_song::score();
    for track in &song.tracks {
        assert_eq!(track.staves[0].bars.len(), song.master_bars.len());
        for (n, bar) in track.staves[0].bars.iter().enumerate() {
            for voice in &bar.voices {
                let fill: Rational = voice.beats.iter().map(|b| b.bar_fill()).sum();
                assert_eq!(fill, Rational::ONE, "{}, bar {}", track.name, n + 1);
            }
        }
    }
}

/// The bars that the checklist's steps name hold what the steps say (bars count from 1).
#[test]
fn the_song_has_what_the_steps_look_at() {
    let song = m05_song::score();
    let names: Vec<_> = song.tracks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Guitar", "Tab guitar", "Strings", "Bass", "Drums"]);
    assert_eq!(song.master_bars.len(), 52);
    let beats = |track: usize, bar: usize| {
        let staff = &song.tracks[track].staves[0];
        &staff.bars[bar - 1].voices[0].beats
    };
    let texts = |bar: usize| -> Vec<_> {
        let texts = beats(0, bar).iter().map(|b| b.text.as_str());
        texts.filter(|t| !t.is_empty()).collect()
    };
    let near = ["clean", "let ring", "near the bridge", "hold the last note"];
    assert_eq!(texts(5), near);
    assert_eq!(texts(6), ["rubato"]);
    let bar = |bar: usize| &song.master_bars[bar - 1];
    assert!(bar(6).free_time && !bar(7).free_time);
    assert_eq!(bar(12).repeat_end, Some(2));
    assert_eq!(bar(17).triplet_feel, TripletFeel::Triplet8th);
    assert_eq!(bar(39).time_signature.denominator, 2);
    assert!(song.section_at(20).unwrap().groove.is_some());

    // The same chord twice, then another one.
    assert_eq!(beats(0, 1)[0].chord, beats(0, 2)[0].chord);
    assert_ne!(beats(0, 2)[0].chord, beats(0, 3)[0].chord);
    let strums = |bar: usize| {
        let kinds = beats(0, bar).iter().map(|b| b.stroke.unwrap().kind);
        kinds.collect::<Vec<_>>()
    };
    let brush = |length, early| StrokeKind::Brush { length, early };
    let (natural, eighth) = (Rational::ZERO, Rational::new(1, 8));
    assert_eq!(strums(7), [brush(natural, 0), brush(eighth, 0)]);
    let quarter = Rational::new(1, 4);
    let slow = [brush(quarter, 0), brush(quarter, MAX_STRUM_EARLY)];
    assert_eq!(strums(8), slow);

    // f, two empty bars, f; and a held chord that swells over a bar line.
    for bar in [25, 28] {
        assert_eq!(beats(0, bar)[0].dynamic, Dynamic::F);
    }
    for track in &song.tracks {
        assert!(
            track.staves[0].bars[25..27]
                .iter()
                .all(|b| b.voices.is_empty())
        );
    }
    for bar in [33, 34] {
        let held = &beats(2, bar)[0];
        assert_eq!(held.marks.hairpin, Some(Hairpin::Crescendo));
        assert!(held.notes.iter().all(|n| n.tied == (bar == 34)));
    }
}

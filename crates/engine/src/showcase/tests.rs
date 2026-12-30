// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use model::{Beat, NoteEffects, slide};
use timing::Rational;

use super::*;
use crate::Engine;

fn beats(score: &Score) -> impl Iterator<Item = &Beat> {
    score.bars().flat_map(|bar| bar.beats())
}

#[test]
fn every_bar_of_every_track_is_full() {
    let score = try_score().unwrap();
    for track in &score.tracks {
        let staff = &track.staves[0];
        assert_eq!(staff.bars.len(), BARS, "{}", track.name);
        assert!(score.region_problems(staff).is_empty(), "{}", track.name);
        for (i, bar) in score.staff_timeline(staff).iter().enumerate() {
            for voice in &bar.bar.voices {
                let fill = voice
                    .beats
                    .iter()
                    .fold(Rational::ZERO, |sum, b| sum + b.bar_fill());
                assert_eq!(fill, bar.length, "{}, bar {}", track.name, i + 1);
            }
        }
    }
}

#[test]
fn a_tie_continues_the_same_note() {
    let score = score();
    for track in &score.tracks {
        let beats: Vec<&Beat> = track.staves[0]
            .bars
            .iter()
            .flat_map(|b| b.beats())
            .collect();
        for pair in beats.windows(2) {
            for note in pair[1].notes.iter().filter(|n| n.tied) {
                let before = pair[0].notes.iter().any(|n| n.pitch == note.pitch);
                assert!(before, "{}: a tie from nowhere", track.name);
            }
        }
    }
}

/// Every sung line ends on the last note of its phrase, so words and notes were counted right.
#[test]
fn the_words_fit_the_melody() {
    let score = score();
    let voice = score.tracks.iter().find(|t| t.name == "Vocals");
    let voice = &voice.unwrap().staves[0];
    let last = |bars: std::ops::Range<usize>, line: usize| {
        let sung = voice.bars[bars].iter().flat_map(|b| b.beats());
        let words = sung.filter(|b| b.is_sung());
        let words = words.map(|b| b.lyrics.get(line).cloned().unwrap_or_default());
        words.filter(|w| !w.is_empty()).last().unwrap_or_default()
    };
    for (bars, line, word) in [
        (8..10, 0, "floor"),
        (10..12, 0, "more"),
        (12..14, 0, "eye"),
        (14..16, 0, "night"),
        (16..20, 0, "town"),
        (20..24, 0, "night"),
        (24..28, 0, "light"),
        (38..40, 0, "why"),
        (50..52, 0, "light"),
        (52..54, 0, "it?"),
        (56..58, 0, "name,"),
        (58..60, 0, "er!"),
        (74..76, 0, "light"),
        (82..84, 0, "light"),
        (76..80, 1, "bright"),
        (84..86, 1, "light"),
        (91..92, 0, "down!"),
    ] {
        assert_eq!(last(bars.clone(), line), word, "bars {bars:?}");
    }
    assert_eq!(
        last(82..84, 1),
        "",
        "the second pass skips the first ending"
    );
}

#[test]
fn it_shows_what_taktloft_can_do() {
    let score = score();
    let note = |test: fn(&NoteEffects) -> bool| {
        beats(&score).any(|b| b.notes.iter().any(|n| test(&n.effects)))
    };
    assert!(note(|e| e.bend.is_some()));
    assert!(note(|e| e.palm_mute));
    assert!(note(|e| e.dead));
    assert!(note(|e| e.hammer_pull));
    assert!(note(|e| e.vibrato.is_some()));
    assert!(note(|e| e.slide_flags & slide::TO_NEXT != 0));
    assert!(note(|e| e.slide_flags & slide::SCRAPE != 0));
    assert!(note(|e| e
        .harmonic
        .as_ref()
        .is_some_and(|h| h.kind == "Natural")));
    assert!(note(|e| e
        .harmonic
        .as_ref()
        .is_some_and(|h| h.kind == "Pinch")));
    assert!(beats(&score).any(|b| b.marks.whammy.is_some()));
    assert!(beats(&score).any(|b| b.marks.tremolo_picking > 0));
    assert!(beats(&score).any(|b| b.chord.is_some()));
    assert!(score.tracks.iter().any(|t| !t.staves[0].regions.is_empty()));
    assert_eq!(score.automation.len(), 5);
    // About three minutes, the repeat played.
    let seconds = playback::Performance::compile(&score).seconds();
    assert!((170.0..215.0).contains(&seconds), "{seconds} s");
}

#[test]
fn it_comes_back_from_its_file_as_it_was() {
    let engine = Engine::showcase();
    let document = engine.document();
    let bytes = crate::native::write(&crate::native::NativeOut {
        title: "x",
        level: crate::native::FORMAT_LEVEL,
        snapshot: &document.snapshot().unwrap(),
        ..Default::default()
    })
    .unwrap();
    let (opened, _) = Engine::from_bytes(&bytes).unwrap();
    assert_eq!(opened.document().score(), document.score());
    assert_eq!(*document.score(), score(), "nothing is lost on the way in");
}

#[test]
fn a_mistake_in_the_text_is_named() {
    let mut ids = IdGen::default();
    let mut error = |text: &str| notation::bar(&mut ids, GUITAR, &[], text).unwrap_err();
    assert_eq!(error("q:6/0 z:6/0"), "z:6/0: no such length");
    assert_eq!(error("q:7/0"), "q:7/0: no such string");
    assert_eq!(error("q:@H5"), "q:@H5: no such chord");
    assert_eq!(error("q:6/0,?"), "q:6/0,?: no flag ?");
    assert_eq!(error("q:6/0!?"), "q:6/0!?: no mark ?");
    assert_eq!(error("q:H4"), "q:H4: no such pitch");
    assert!(error("q:6/0*x").contains("how many times?"));
    let drums = notation::drum_bar(&mut ids, "K:x...").unwrap_err();
    assert_eq!(drums, "K:x...: 4 steps");
}

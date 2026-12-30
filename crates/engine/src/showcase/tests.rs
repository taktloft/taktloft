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

/// The syllables on the sung notes of these bars ("" where a note has none).
fn sung(score: &Score, bars: std::ops::Range<usize>, line: usize) -> Vec<String> {
    let voice = score.tracks.iter().find(|t| t.name == "Vocals").unwrap();
    let beats = voice.staves[0].bars[bars].iter().flat_map(|b| b.beats());
    beats
        .filter(|b| b.is_sung())
        .map(|b| model::lyric_line(&b.lyrics, line).to_string())
        .collect()
}

/// Every phrase begins on its first note and ends on its last one (held notes, `_`, aside), so
/// words and notes were counted right.
#[test]
fn the_words_fit_the_melody() {
    let score = score();
    for (bars, line, first, last) in [
        (8..10, 0, "Mid-", "floor"),
        (10..12, 0, "Neigh-", "more"),
        (12..14, 0, "Red", "eye"),
        (14..16, 0, "No-", "night"),
        (16..18, 0, "You", "down"),
        (18..20, 0, "But", "town"),
        (20..24, 0, "Burn,", "night"),
        (24..28, 0, "Call", "light"),
        (32..34, 0, "Lip-", "strings"),
        (34..36, 0, "Bro-", "brings"),
        (36..38, 0, "Spend", "dry"),
        (38..40, 0, "Kiss", "why"),
        (40..42, 0, "You", "down"),
        (42..44, 0, "But", "town"),
        (44..48, 0, "Burn,", "night"),
        (48..52, 0, "Call", "light"),
        (52..54, 0, "Hush,", "it?"),
        (54..56, 0, "Fire", "wire"),
        (56..58, 0, "And", "name,"),
        (58..60, 0, "loud-", "er!"),
        (68..72, 0, "Burn,", "night"),
        (72..76, 0, "Call", "light"),
        (76..80, 0, "Burn,", "night"),
        (80..84, 0, "Call", "light"),
        (76..80, 1, "Burn,", "bright"),
        (80..82, 1, "Love", "ren,"),
        (84..86, 1, "we'll", "light"),
        (86..88, 0, "Burn", "it!"),
        (88..90, 0, "Burn", "it!"),
        (90..92, 0, "Burn", "down!"),
    ] {
        let words = sung(&score, bars.clone(), line);
        assert_eq!(words[0], first, "bars {bars:?}, line {line}");
        let end = words.iter().rfind(|w| *w != "_").unwrap();
        assert_eq!(end, last, "bars {bars:?}, line {line}");
    }
}

/// No sung note is left without a syllable or the line of the one before, in either pass of
/// the last chorus.
#[test]
fn every_sung_note_has_its_syllable() {
    let score = score();
    // The first pass skips the second ending, the second pass the first one.
    for (bars, line) in [(0..84, 0), (86..92, 0), (76..82, 1), (84..86, 1)] {
        let words = sung(&score, bars.clone(), line);
        let empty = words.iter().position(String::is_empty);
        assert_eq!(empty, None, "bars {bars:?}, line {line}: {words:?}");
    }
    for (bars, line) in [(84..86, 0), (82..84, 1)] {
        let words = sung(&score, bars.clone(), line);
        assert!(
            words.iter().all(String::is_empty),
            "bars {bars:?}: {words:?}"
        );
    }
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

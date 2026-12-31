// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an audition plays, on the demo song: its first bar is eighths, the first one a chord
//! of three notes, at 112 quarters a minute.

use engine::Engine;
use model::{BeatPlace, NoteValue};
use playback::Performance;
use timing::Rational;

use super::*;
use crate::plan::Plan;
use crate::{SoundChoice, TrackMix};

fn demo() -> Score {
    Engine::demo().document().score().clone()
}

/// The place `offset` into the first bar of track `track`.
fn place(score: &Score, track: usize, offset: Rational) -> BeatPlace {
    BeatPlace {
        staff: score.tracks[track].staves[0].id,
        bar: score.master_bars[0].id,
        offset,
    }
}

#[test]
fn it_holds_the_edited_beat_of_its_track_alone() {
    let score = demo();
    let audition = Audition::of(&score, &place(&score, 0, Rational::new(1, 8))).unwrap();
    assert_eq!(audition.track, 0);
    assert_eq!(audition.score.master_bars.len(), 1);
    assert_eq!(audition.score.tracks.len(), score.tracks.len());
    let performance = Performance::compile(&audition.score);
    for part in &performance.parts {
        let written = &score.tracks[0].staves[0].bars[0].voices[0].beats[1];
        let expected = if part.track == 0 {
            written.notes.len()
        } else {
            0
        };
        assert_eq!(part.notes.len(), expected, "track {}", part.track);
        // Heard at once, though the beat is the bar's second.
        assert!(part.notes.iter().all(|n| n.start.abs() < 1e-9));
    }
    // An eighth at 112 a minute, and the time it rings.
    let written = 60.0 / 112.0 / 2.0;
    assert!((audition.duration().as_secs_f64() - written - RING.as_secs_f64()).abs() < 1e-6);
}

#[test]
fn nothing_starting_there_is_no_audition() {
    let score = demo();
    assert!(Audition::of(&score, &place(&score, 0, Rational::new(1, 64))).is_none());
}

#[test]
fn a_very_long_or_short_beat_is_heard_within_the_limits() {
    for (value, seconds) in [
        (NoteValue::Whole, LONGEST),
        (NoteValue::SixtyFourth, SHORTEST),
    ] {
        let mut score = demo();
        score.tempo_changes[0].quarters_per_minute = if value == NoteValue::Whole {
            40.0
        } else {
            240.0
        };
        let beat = &mut score.tracks[0].staves[0].bars[0].voices[0].beats[0];
        beat.duration.value = value;
        let audition = Audition::of(&score, &place(&score, 0, Rational::ZERO)).unwrap();
        assert_eq!(audition.length.as_secs_f64(), seconds, "{value:?}");
        // The tempo of the copy brings the beat to that length.
        let notes = &Performance::compile(&audition.score).parts[0].notes;
        assert!(
            notes.iter().all(|n| n.length <= seconds + 1e-6),
            "{value:?}"
        );
    }
}

#[test]
fn its_track_is_heard_though_muted_or_another_is_soloed() {
    let mut mix = MixState {
        tracks: vec![TrackMix::default(); 3],
        ..MixState::default()
    };
    mix.tracks[0].mute = true;
    assert!(!hearing(&mix, 0).tracks[0].mute);
    assert!(
        !hearing(&mix, 0).tracks[0].solo,
        "no solo anywhere: none needed"
    );
    mix.tracks[1].solo = true;
    let heard = hearing(&mix, 0);
    assert!(heard.tracks[0].solo && heard.tracks[1].solo && !heard.tracks[2].solo);
    assert!(mix.tracks[0].mute, "the song's own mix is left alone");
}

/// Events per track of what an audition plays with `sound` on every track.
fn events(audition: &Audition, sound: SoundChoice) -> Vec<usize> {
    let settings = Settings {
        sounds: vec![sound; 8],
        ..Settings::default()
    };
    let plan = Plan::new(&audition.score, 0, &settings).unwrap();
    let sequences = plan.sequences(&audition.score, 48_000.0, &[]);
    sequences.iter().map(|s| s.event_count()).collect()
}

#[test]
fn only_its_track_gets_events_on_the_guitar_engine_too() {
    let score = demo();
    let audition = Audition::of(&score, &place(&score, 0, Rational::ZERO)).unwrap();
    for sound in [SoundChoice::Guitar, SoundChoice::SoundFont] {
        let events = events(&audition, sound.clone());
        assert!(events[0] > 0, "{sound:?}");
        assert!(
            events[1..score.tracks.len()].iter().all(|&e| e == 0),
            "{sound:?}"
        );
    }
}

#[test]
fn a_tied_note_and_a_grace_note_before_the_beat_are_struck() {
    let mut score = demo();
    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    let mut grace = beats[0].clone();
    grace.grace = Some(model::Grace::BeforeBeat);
    grace.notes.truncate(1);
    grace.id.counter += 1_000_000;
    grace.notes[0].id.counter += 1_000_000;
    for note in &mut beats[0].notes {
        note.tied = true;
    }
    beats.insert(0, grace);
    let audition = Audition::of(&score, &place(&score, 0, Rational::ZERO)).unwrap();
    let performance = Performance::compile(&audition.score);
    assert_eq!(performance.parts[0].notes.len(), 4);
}

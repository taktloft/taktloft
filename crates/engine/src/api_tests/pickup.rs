// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pickup bar (#399): ticked and unticked in the inspector, and what editing it does.

use document::{Op, VoiceRef};
use model::{Beat, NoteValue};

use super::bars::set_bar;
use super::*;
use crate::protocol::FLAG_PICKUP;

fn plain(value: NoteValue) -> model::Duration {
    model::Duration {
        value,
        dots: 0,
        tuplet: None,
    }
}

/// A blank song whose first bar holds these beats: a fret, or a rest.
fn song(beats: &[(NoteValue, Option<u8>)]) -> Engine {
    let mut engine = Engine::blank("Guitar");
    put(&mut engine, 0, beats);
    engine
}

fn put(engine: &mut Engine, bar: usize, beats: &[(NoteValue, Option<u8>)]) {
    let own = engine.document().score();
    let voice = VoiceRef {
        staff: own.tracks[0].staves[0].id,
        bar: own.master_bars[bar].id,
        voice: 0,
    };
    let beats: Vec<Beat> = beats
        .iter()
        .map(|&(value, fret)| {
            let notes = fret.map(|fret| NotePitch::Fretted { string: 0, fret });
            crate::edit::new_beat(plain(value), notes.into_iter().map(new_note).collect())
        })
        .collect();
    engine
        .document
        .apply(Op::SetVoice { voice, beats })
        .unwrap();
    engine.relayout();
}

fn new_note(pitch: NotePitch) -> model::Note {
    model::Note {
        id: crate::edit::new_beat(plain(NoteValue::Quarter), Vec::new()).id,
        pitch,
        tied: false,
        effects: Default::default(),
    }
}

/// The first bar's beats as 64ths, rests negative.
fn first_bar(engine: &Engine) -> Vec<i64> {
    let voices = &engine.document().score().tracks[0].staves[0].bars[0].voices;
    let sixty_fourths = |b: &Beat| {
        let length = (b.bar_fill() * Rational::integer(64)).num();
        if b.is_rest() { -length } else { length }
    };
    voices[0].beats.iter().map(sixty_fourths).collect()
}

fn tick(engine: &mut Engine, on: bool) -> Vec<u8> {
    set_bar(engine, 0, json!({"bar": {"pickup": on}})).unwrap()
}

use NoteValue::{Eighth, Half, Quarter};

#[test]
fn ticking_takes_the_filler_rests_away_and_unticking_brings_them_back() {
    let mut engine = song(&[(Half, None), (Quarter, None), (Quarter, Some(3))]);
    let update = tick(&mut engine, true);
    assert_eq!(
        flags(&update) & (FLAG_PICKUP | FLAG_RESET),
        FLAG_PICKUP | FLAG_RESET
    );
    assert_eq!(first_bar(&engine), [16]);
    let score = engine.document().score();
    assert!(score.is_pickup(0));
    assert_eq!(score.bar_length(0), Rational::new(1, 4));
    let read = inspect(&engine, cursor_on(&engine, 0));
    assert_eq!(read["bar"]["pickup"], true);

    let update = tick(&mut engine, false);
    assert_eq!(flags(&update) & FLAG_PICKUP, 0);
    assert_eq!(first_bar(&engine), [-32, -16, 16]);

    // Each is one undo step.
    undo(&mut engine);
    assert_eq!(first_bar(&engine), [16]);
    undo(&mut engine);
    assert_eq!(first_bar(&engine), [-32, -16, 16]);
    assert!(!engine.document().score().is_pickup(0));
    redo(&mut engine);
    assert_eq!(first_bar(&engine), [16]);
}

#[test]
fn rests_on_both_sides_go_and_a_long_one_is_cut() {
    // The note starts on the last eighth but one: a half rest before it is cut in two.
    let mut engine = song(&[(Half, Some(1)), (Quarter, None), (Quarter, None)]);
    tick(&mut engine, true);
    assert_eq!(first_bar(&engine), [32]);

    // A second voice begins later: its rest before the note stays as far as voice 1 plays.
    let mut engine = song(&[(Half, None), (Quarter, Some(1)), (Quarter, Some(2))]);
    let own = engine.document().score();
    let voice = VoiceRef {
        staff: own.tracks[0].staves[0].id,
        bar: own.master_bars[0].id,
        voice: 1,
    };
    let second = [(Half, None), (Quarter, None), (Quarter, Some(5))];
    let beats = second
        .iter()
        .map(|&(value, fret)| {
            let notes = fret.map(|fret| new_note(NotePitch::Fretted { string: 0, fret }));
            crate::edit::new_beat(plain(value), notes.into_iter().collect())
        })
        .collect();
    engine
        .document
        .apply(Op::SetVoice { voice, beats })
        .unwrap();
    engine.relayout();
    tick(&mut engine, true);
    let voices = &engine.document().score().tracks[0].staves[0].bars[0].voices;
    assert_eq!(voices[0].length(), Rational::new(1, 2));
    assert_eq!(voices[1].length(), Rational::new(1, 2));
    assert!(voices[1].beats[0].is_rest());
}

#[test]
fn a_bar_that_is_not_full_keeps_its_beats() {
    let mut engine = song(&[(Eighth, None), (Eighth, Some(2))]);
    tick(&mut engine, true);
    assert_eq!(first_bar(&engine), [-8, 8]);
    assert_eq!(engine.document().score().bar_length(0), Rational::new(1, 4));
}

#[test]
fn an_empty_first_bar_can_be_a_pickup_to_write_into() {
    let mut engine = Engine::blank("Guitar");
    let target = json!({"cursor": {
        "staff": engine.document().score().tracks[0].staves[0].id.to_string(),
        "bar": engine.document().score().master_bars[0].id.to_string(),
        "voice": 0, "beat": null, "string": 255,
    }});
    set(&mut engine, target, json!({"bar": {"pickup": true}})).unwrap();
    // Nothing says how long it is yet.
    assert_eq!(engine.document().score().bar_length(0), Rational::ONE);
    put(&mut engine, 0, &[(Quarter, Some(3))]);
    assert_eq!(engine.document().score().bar_length(0), Rational::new(1, 4));
}

#[test]
fn only_the_first_bar_can_be_one() {
    let mut engine = Engine::demo();
    let refused = set_bar(&mut engine, 1, json!({"bar": {"pickup": true}}));
    assert!(matches!(refused, Err(Error::Request(_))));
    assert_eq!(
        inspect(&engine, cursor_on(&engine, 1))["bar"]["pickup"],
        false
    );
}

#[test]
fn tempo_changes_stay_with_their_notes() {
    let mut engine = song(&[
        (Half, None),
        (Quarter, None),
        (Eighth, Some(3)),
        (Eighth, Some(5)),
    ]);
    let bar = engine.document().score().master_bars[0].id;
    let tempo = model::Tempo {
        quarters_per_minute: 90.0,
        beats_per_minute: 90.0,
        beat_unit: Rational::new(1, 4),
        ramp_to_next: false,
        text: String::new(),
    };
    engine
        .document
        .apply(Op::AddTempoChange {
            bar,
            offset: Rational::new(7, 8),
            tempo,
        })
        .unwrap();
    let offsets = |engine: &Engine| -> Vec<Rational> {
        let changes = &engine.document().score().tempo_changes;
        changes.iter().map(|c| c.offset).collect()
    };
    tick(&mut engine, true);
    assert_eq!(offsets(&engine), [Rational::ZERO, Rational::new(1, 8)]);
    tick(&mut engine, false);
    assert_eq!(offsets(&engine), [Rational::ZERO, Rational::new(7, 8)]);
}

#[test]
fn bars_put_in_front_of_a_pickup_leave_none() {
    // A pickup only is one at the start of the song.
    let mut engine = song(&[(Quarter, Some(3))]);
    tick(&mut engine, true);
    let cursor = crate::edit::CursorRef {
        staff: engine.document().score().tracks[0].staves[0].id,
        bar: engine.document().score().master_bars[0].id,
        voice: 0,
        beat: None,
        string: 255,
    };
    engine
        .edit(&encode_edit(&EditCommand::new(
            EditCode::InsertBars,
            cursor,
        )))
        .unwrap();
    let score = engine.document().score();
    assert!(!score.master_bars[1].pickup || !score.is_pickup(1));
    assert_eq!(score.bar_length(1), Rational::ONE);
}

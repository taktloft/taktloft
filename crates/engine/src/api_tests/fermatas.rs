// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fermatas (#175): on the place in the bar where the cursor's beat starts.

use document::{Op, VoiceRef};
use model::NoteValue::{self, Half, Quarter};

use super::bars::set_bar;
use super::*;
use crate::edit::CursorRef;

/// The fermatas of a bar: at which quarter, and the kind's name.
fn fermatas(engine: &Engine, bar: usize) -> Vec<(i64, String)> {
    let bar = &engine.document().score().master_bars[bar];
    let quarter = |offset: Rational| (offset * Rational::integer(4)).num();
    let all = bar.fermatas.iter();
    all.map(|f| (quarter(f.offset), format!("{:?}", f.kind)))
        .collect()
}

/// A blank song with these beats in bar 1, and the cursor on one of them.
fn song(values: &[NoteValue], on: usize) -> (Engine, CursorRef) {
    let mut engine = Engine::blank("Guitar");
    let own = engine.document().score();
    let voice = VoiceRef {
        staff: own.tracks[0].staves[0].id,
        bar: own.master_bars[0].id,
        voice: 0,
    };
    let beat = |(k, &value): (usize, &NoteValue)| {
        let duration = model::Duration {
            value,
            dots: 0,
            tuplet: None,
        };
        // Only the cursor's beat sounds.
        let note = model::Note {
            id: model::Id {
                origin: 0,
                counter: 0,
            },
            pitch: NotePitch::Fretted { string: 0, fret: 3 },
            tied: false,
            effects: Default::default(),
        };
        crate::edit::new_beat(duration, vec![note; usize::from(k == on)])
    };
    let beats = values.iter().enumerate().map(beat).collect();
    engine
        .document
        .apply(Op::SetVoice { voice, beats })
        .unwrap();
    engine.relayout();
    let beats = &engine.document().score().tracks[0].staves[0].bars[0].voices[0].beats;
    let cursor = CursorRef {
        staff: voice.staff,
        bar: voice.bar,
        voice: 0,
        beat: Some(beats[on].id),
        string: 0,
    };
    (engine, cursor)
}

fn press(engine: &mut Engine, cursor: CursorRef, fx: u8) -> Vec<u8> {
    let mut command = EditCommand::new(EditCode::ToggleBeatEffect, cursor);
    command.a = fx;
    engine.edit(&encode_edit(&command)).unwrap()
}

#[test]
fn the_key_sets_one_and_takes_it_away() {
    let (mut engine, cursor) = song(&[Quarter, Quarter, Half], 2);
    let update = press(&mut engine, cursor, 15);
    assert_eq!(fermatas(&engine, 0), [(2, "Medium".to_string())]);
    // The first one of the song makes room over every staff.
    assert_eq!(flags(&update) & FLAG_RESET, FLAG_RESET);
    // Another kind changes it.
    press(&mut engine, cursor, 17);
    assert_eq!(fermatas(&engine, 0), [(2, "Long".to_string())]);
    press(&mut engine, cursor, 16);
    assert_eq!(fermatas(&engine, 0), [(2, "Short".to_string())]);
    press(&mut engine, cursor, 16);
    assert_eq!(fermatas(&engine, 0), []);
    undo(&mut engine);
    assert_eq!(fermatas(&engine, 0), [(2, "Short".to_string())]);
}

#[test]
fn the_inspector_reads_and_sets_it() {
    let (mut engine, _) = song(&[Quarter, Quarter, Half], 2);
    let target = cursor_on(&engine, 0);
    let read = |engine: &Engine| inspect(engine, target.clone())["beats"]["fermata"].clone();
    assert_eq!(read(&engine), Value::Null);
    let on = json!({"beatEffects": {"fermata": "long"}});
    set(&mut engine, target.clone(), on).unwrap();
    assert_eq!(read(&engine), "long");
    assert_eq!(fermatas(&engine, 0), [(0, "Long".to_string())]);
    let off = json!({"beatEffects": {"fermata": null}});
    set(&mut engine, target.clone(), off).unwrap();
    assert_eq!(read(&engine), Value::Null);
    let wrong = json!({"beatEffects": {"fermata": "eternal"}});
    assert!(set(&mut engine, target.clone(), wrong).is_err());
}

#[test]
fn the_length_from_guitar_pro_stays_with_another_kind() {
    let (mut engine, cursor) = song(&[Quarter, Quarter, Half], 0);
    let bar = engine.document().score().master_bars[0].clone();
    let mut properties = bar.properties();
    properties.fermatas = vec![model::Fermata {
        offset: Rational::ZERO,
        kind: model::FermataKind::Medium,
        gp_length: Some(26),
    }];
    let op = Op::SetMasterBarProperties {
        bar: bar.id,
        properties,
    };
    engine.document.apply(op).unwrap();
    press(&mut engine, cursor, 17);
    let fermata = engine.document().score().master_bars[0].fermatas[0];
    assert_eq!(
        (fermata.kind, fermata.gp_length),
        (model::FermataKind::Long, Some(26))
    );
}

#[test]
fn a_beat_behind_the_end_of_its_bar_gets_none() {
    let (mut engine, cursor) = song(&[Half, Half, Quarter], 2);
    press(&mut engine, cursor, 15);
    assert_eq!(fermatas(&engine, 0), []);
    assert_eq!(fermatas(&engine, 1), []);
}

#[test]
fn it_stays_over_its_note_when_the_bar_becomes_a_pickup() {
    let (mut engine, cursor) = song(&[Half, Quarter, Quarter], 2);
    press(&mut engine, cursor, 15);
    assert_eq!(fermatas(&engine, 0), [(3, "Medium".to_string())]);
    set_bar(&mut engine, 0, json!({"bar": {"pickup": true}})).unwrap();
    assert_eq!(fermatas(&engine, 0), [(0, "Medium".to_string())]);
    set_bar(&mut engine, 0, json!({"bar": {"pickup": false}})).unwrap();
    assert_eq!(fermatas(&engine, 0), [(3, "Medium".to_string())]);
}

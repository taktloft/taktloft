// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of adding, removing and tuning tracks.

use super::*;

#[test]
fn adding_a_drum_track_resets_the_view_and_removing_it_can_be_undone() {
    let mut engine = Engine::demo();
    let tracks = engine.document().score().tracks.len();
    let target = cursor_on(&engine, 0);
    let update = set(
        &mut engine,
        target.clone(),
        json!({"addTrack": {"preset": "drums", "name": "Kit"}}),
    )
    .unwrap();
    assert_ne!(flags(&update) & FLAG_RESET, 0);
    let score = score(&engine);
    assert_eq!(score.tracks.len(), tracks + 1);
    let added = score.tracks.last().unwrap();
    assert_eq!(added.instrument.kind, InstrumentKind::Drums);
    assert_eq!(added.staves[0].bars[0].clef, Clef::Neutral);
    assert!(!added.instrument.drum_pieces.is_empty());

    let before = engine.document().score().clone();
    set(
        &mut engine,
        target,
        json!({"removeTrack": added.id.to_string()}),
    )
    .unwrap();
    assert_eq!(engine.document().score().tracks.len(), tracks);
    undo(&mut engine);
    assert_eq!(engine.document().score(), &before);
}

#[test]
fn a_track_can_be_added_before_or_after_another_one() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    let names = |engine: &Engine| -> Vec<String> {
        engine
            .document()
            .score()
            .tracks
            .iter()
            .map(|t| t.name.clone())
            .collect()
    };
    let ids: Vec<String> = engine
        .document()
        .score()
        .tracks
        .iter()
        .map(|t| t.id.to_string())
        .collect();
    let original = names(&engine);
    assert!(original.len() >= 2);

    // Before the first track: the new one is first.
    set(
        &mut engine,
        target.clone(),
        json!({"addTrack": {"instrument": "bass", "name": "Top", "before": ids[0]}}),
    )
    .unwrap();
    let now = names(&engine);
    assert_eq!(now[0], "Top");
    assert_eq!(now[1..], original[..]);

    // After the first track (now the second): the new one is third.
    set(
        &mut engine,
        target.clone(),
        json!({"addTrack": {"instrument": "bass", "name": "Below", "after": ids[0]}}),
    )
    .unwrap();
    let now = names(&engine);
    assert_eq!(
        now[..3],
        ["Top".to_string(), original[0].clone(), "Below".to_string()]
    );

    // Before the second original track: between "Below" and it.
    set(
        &mut engine,
        target.clone(),
        json!({"addTrack": {"instrument": "bass", "name": "Mid", "before": ids[1]}}),
    )
    .unwrap();
    assert_eq!(names(&engine)[3], "Mid");

    // Both at once, or an unknown track, change nothing.
    let before = engine.document().score().clone();
    assert!(
        set(
            &mut engine,
            target.clone(),
            json!({"addTrack": {"instrument": "bass", "before": ids[0], "after": ids[1]}}),
        )
        .is_err()
    );
    assert!(
        set(
            &mut engine,
            target,
            json!({"addTrack": {"instrument": "bass", "before": "99999999"}}),
        )
        .is_err()
    );
    assert_eq!(engine.document().score(), &before);
}

#[test]
fn the_last_track_stays() {
    let mut engine = Engine::demo();
    let ids: Vec<String> = engine
        .document()
        .score()
        .tracks
        .iter()
        .map(|t| t.id.to_string())
        .collect();
    let target = cursor_on(&engine, 0);
    for id in &ids[1..] {
        set(&mut engine, target.clone(), json!({"removeTrack": id})).unwrap();
    }
    let result = set(&mut engine, target, json!({"removeTrack": ids[0]}));
    assert!(matches!(
        result,
        Err(Error::Rejected(crate::edit::Problem::LastTrack, _))
    ));
}

fn sounding(score: &Score) -> Vec<i32> {
    let staff = &score.tracks[0].staves[0];
    staff
        .bars
        .iter()
        .flat_map(|b| b.beats())
        .flat_map(|b| &b.notes)
        .filter_map(|n| match n.pitch {
            NotePitch::Fretted { string, fret } => Some(
                i32::from(staff.tuning[usize::from(string)])
                    + i32::from(staff.capo_fret)
                    + i32::from(fret),
            ),
            _ => None,
        })
        .collect()
}

#[test]
fn a_new_tuning_that_keeps_the_pitches_fingers_the_notes_again() {
    let mut engine = Engine::demo();
    let before = sounding(engine.document().score());
    let staff = engine.document().score().tracks[0].staves[0].clone();
    let lower: Vec<u8> = staff.tuning.iter().map(|t| t - 2).collect();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target,
        json!({"tuning": {"staff": staff.id.to_string(), "strings": lower, "keep": "pitches"}}),
    )
    .unwrap();
    let after = score(&engine);
    assert_eq!(after.tracks[0].staves[0].tuning, lower);
    assert_eq!(sounding(&after), before);
}

#[test]
fn a_tuning_that_cannot_finger_a_note_changes_nothing() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    let staff = before.tracks[0].staves[0].clone();
    let target = cursor_on(&engine, 0);
    let result = set(
        &mut engine,
        target,
        json!({"tuning": {"staff": staff.id.to_string(), "strings": [120, 121], "keep": "pitches"}}),
    );
    assert!(matches!(
        result,
        Err(Error::Rejected(crate::edit::Problem::NoString, _))
    ));
    assert_eq!(score(&engine), before);
}

#[test]
fn a_bad_request_is_an_error_not_a_panic() {
    let mut engine = Engine::demo();
    assert!(matches!(engine.inspect("{"), Err(Error::Request(_))));
    let target = cursor_on(&engine, 0);
    let result = set(&mut engine, target, json!({"duration": {"value": "nope"}}));
    assert!(matches!(result, Err(Error::Request(_))));
}

/// The document keeps a removed track's settings, so that undoing the removal gives them
/// back; what the player writes afterwards doesn't clear them (#579).
#[test]
fn a_removed_tracks_settings_stay_in_the_song() {
    let mut engine = Engine::demo();
    let kept = engine.document().score().tracks[0].id;
    let removed = engine.document().score().tracks[1].id;
    let chain = || {
        vec![model::InsertSpec {
            id: 0,
            plugin_key: "builtin:amp".into(),
            name: "Taktloft Amp".into(),
            bypass: false,
            state: None,
            amp: None,
        }]
    };
    let sound = model::SoundSpec {
        kind: "soundfont".into(),
        plugin_key: String::new(),
        name: String::new(),
        state: None,
    };
    let full = model::Mixer {
        chains: vec![(Some(kept), chain()), (Some(removed), chain())],
        sounds: vec![(removed, sound)],
        ..model::Mixer::default()
    };
    engine.set_song_state(&full, Vec::new(), false).unwrap();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target,
        json!({"removeTrack": removed.to_string()}),
    )
    .unwrap();
    // The player has nothing for the track that is gone, and writes what it has.
    let without = model::Mixer {
        chains: vec![(Some(kept), chain())],
        ..model::Mixer::default()
    };
    engine.set_song_state(&without, Vec::new(), false).unwrap();
    let mixer = &engine.document().score().mixer;
    assert_eq!(mixer.chain(Some(removed)).len(), 1, "its chain stays");
    assert!(mixer.sound(removed).is_some(), "and its sound");
    // Undo brings the track back with both.
    undo(&mut engine);
    assert!(
        engine
            .document()
            .score()
            .tracks
            .iter()
            .any(|t| t.id == removed)
    );
    let mixer = &engine.document().score().mixer;
    assert_eq!(mixer.chain(Some(removed)).len(), 1);
    assert!(mixer.sound(removed).is_some());
}

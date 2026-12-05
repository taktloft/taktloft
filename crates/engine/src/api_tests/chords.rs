// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of chords.

use super::*;

/// A cursor on the beat `index` of voice 0 of bar `bar` of the first staff.
pub(super) fn cursor_at(engine: &Engine, bar: usize, index: usize) -> Value {
    let score = engine.document().score();
    let staff = &score.tracks[0].staves[0];
    let beat = staff.bars[bar].voices[0].beats[index].id;
    json!({"cursor": {
        "staff": staff.id.to_string(),
        "bar": score.master_bars[bar].id.to_string(),
        "voice": 0,
        "beat": beat.to_string(),
        "string": 255,
    }})
}

#[test]
fn the_inspector_lists_the_chords_of_the_staff_and_the_chord_of_the_beat() {
    let engine = Engine::demo();
    let info = inspect(&engine, cursor_on(&engine, 0));
    let chords = info["chords"].as_array().unwrap();
    assert_eq!(chords.len(), 3);
    let first = &chords[0];
    assert_eq!(first["name"], "E5");
    assert_eq!(first["showDiagram"], true);
    assert_eq!(first["firstFret"], 1);
    assert_eq!(first["frets"], json!([0, 2, 2, null, null, null]),);
    assert_eq!(info["beats"]["chord"], first["id"]);
    // A beat without a chord says so.
    let plain = inspect(&engine, cursor_at(&engine, 0, 1));
    assert_eq!(plain["beats"]["chord"], Value::Null);
}

#[test]
fn a_chord_gets_its_fingers_through_set_chord() {
    let mut engine = Engine::demo();
    let target = cursor_at(&engine, 1, 0);
    set(
        &mut engine,
        target.clone(),
        json!({"addChord": {"chord": {"name": "Am", "showDiagram": true,
                                      "frets": [null, 0, 2, 2, 1, 0]},
                            "setOnBeat": true}}),
    )
    .unwrap();
    let id = engine.document().score().tracks[0].staves[0]
        .chords
        .iter()
        .find(|c| c.name == "Am")
        .unwrap()
        .id;
    let fingers = |engine: &Engine| {
        score(engine).tracks[0].staves[0]
            .chords
            .iter()
            .find(|c| c.id == id)
            .unwrap()
            .diagram
            .fingers
            .clone()
    };
    assert!(fingers(&engine).is_empty());
    set(
        &mut engine,
        target.clone(),
        json!({"setChord": {"id": id.to_string(), "name": "Am", "showDiagram": true,
                            "frets": [null, 0, 2, 2, 1, 0],
                            "fingers": [null, null, 2, 3, 1, 0]}}),
    )
    .unwrap();
    use model::Finger::{Index, Middle, Ring, Thumb};
    assert_eq!(
        fingers(&engine),
        [
            None,
            None,
            Some(Middle),
            Some(Ring),
            Some(Index),
            Some(Thumb)
        ]
    );
    // Without `fingers` they stay while the frets do.
    set(
        &mut engine,
        target.clone(),
        json!({"setChord": {"id": id.to_string(), "name": "Am7", "showDiagram": true,
                            "frets": [null, 0, 2, 2, 1, 0]}}),
    )
    .unwrap();
    assert_eq!(fingers(&engine).len(), 6);
    // A finger that doesn't exist is refused.
    assert!(
        set(
            &mut engine,
            target,
            json!({"setChord": {"id": id.to_string(), "frets": [], "fingers": [5]}}),
        )
        .is_err()
    );
}

#[test]
fn a_chord_is_added_changed_set_and_removed_in_one_undo_step_each() {
    let mut engine = Engine::demo();
    let target = cursor_at(&engine, 1, 0);
    let before = score(&engine);
    set(
        &mut engine,
        target.clone(),
        json!({"addChord": {
            "chord": {"name": " Am7 ", "showDiagram": true, "firstFret": 1,
                      "frets": [null, 0, 2, 0, 1, 0]},
            "setOnBeat": true,
        }}),
    )
    .unwrap();
    let after = score(&engine);
    let staff = &after.tracks[0].staves[0];
    assert_eq!(staff.chords.len(), 4);
    let added = staff.chords.iter().find(|c| c.name == "Am7").unwrap();
    assert_eq!(added.diagram.frets.len(), 6, "padded to the strings");
    assert_eq!(staff.bars[1].voices[0].beats[0].chord, Some(added.id));
    undo(&mut engine);
    assert_eq!(score(&engine), before);

    // The same again, then change it, then take it off the beat, then remove it.
    set(
        &mut engine,
        target.clone(),
        json!({"addChord": {"chord": {"name": "Am7", "frets": [null, 0, 2, 0, 1, 0]},
                            "setOnBeat": true}}),
    )
    .unwrap();
    let id = engine.document().score().tracks[0].staves[0]
        .chords
        .iter()
        .find(|c| c.name == "Am7")
        .unwrap()
        .id;
    set(
        &mut engine,
        target.clone(),
        json!({"setChord": {"id": id.to_string(), "name": "Am", "showDiagram": true,
                            "firstFret": 1, "frets": [null, 0, 2, 2, 1, 0]}}),
    )
    .unwrap();
    let staff = &score(&engine).tracks[0].staves[0];
    let changed = staff.chords.iter().find(|c| c.id == id).unwrap();
    assert_eq!(changed.name, "Am");
    assert!(changed.show_diagram);
    assert_eq!(changed.diagram.frets[3], Some(2));

    set(&mut engine, target.clone(), json!({"chord": null})).unwrap();
    assert_eq!(
        score(&engine).tracks[0].staves[0].bars[1].voices[0].beats[0].chord,
        None
    );
    set(
        &mut engine,
        target.clone(),
        json!({"chord": id.to_string()}),
    )
    .unwrap();
    assert_eq!(
        score(&engine).tracks[0].staves[0].bars[1].voices[0].beats[0].chord,
        Some(id)
    );

    // Removing a chord takes it off every beat that showed it, as one step.
    let with_chord = score(&engine);
    set(&mut engine, target, json!({"removeChord": id.to_string()})).unwrap();
    let staff = &score(&engine).tracks[0].staves[0];
    assert!(staff.chords.iter().all(|c| c.id != id));
    assert!(
        staff
            .bars
            .iter()
            .flat_map(|b| b.beats())
            .all(|b| b.chord != Some(id))
    );
    undo(&mut engine);
    assert_eq!(score(&engine), with_chord);
}

#[test]
fn a_chord_that_is_not_the_staffs_is_refused() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    let target = cursor_on(&engine, 0);
    let foreign = engine.document().score().tracks[2].staves[0].id.to_string();
    let result = set(&mut engine, target.clone(), json!({"chord": foreign}));
    assert!(matches!(result, Err(Error::Document(_))), "{result:?}");
    let result = set(&mut engine, target, json!({"setChord": {"name": "X"}}));
    assert!(matches!(result, Err(Error::Request(_))));
    assert_eq!(score(&engine), before);
}

#[test]
fn a_chord_is_made_from_the_notes_of_the_beat() {
    let mut engine = Engine::demo();
    // Bar 8 plays the riff's E root again: E5, which the staff has already.
    let target = cursor_at(&engine, 8, 0);
    let known = engine.document().score().tracks[0].staves[0].chords[0].id;
    set(&mut engine, target, json!({"chordFromNotes": true})).unwrap();
    let staff = &score(&engine).tracks[0].staves[0];
    assert_eq!(staff.chords.len(), 3, "the same chord is not added twice");
    assert_eq!(staff.bars[8].voices[0].beats[0].chord, Some(known));

    // A single note names no chord, but still gets a diagram of its own.
    let target = cursor_at(&engine, 0, 3);
    set(&mut engine, target, json!({"chordFromNotes": true})).unwrap();
    let staff = &score(&engine).tracks[0].staves[0];
    assert_eq!(staff.chords.len(), 4);
    let made = staff.chords.last().unwrap();
    assert_eq!(made.name, "");
    assert_eq!(made.diagram.frets, [Some(0), None, None, None, None, None]);
    assert_eq!(staff.bars[0].voices[0].beats[3].chord, Some(made.id));
    undo(&mut engine);
    assert_eq!(score(&engine).tracks[0].staves[0].chords.len(), 3);
}

#[test]
fn a_rest_has_no_notes_to_name_a_chord_from() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    // Bar 3 ends its riff with a quarter rest: its third beat.
    let target = cursor_at(&engine, 3, 2);
    let result = set(&mut engine, target, json!({"chordFromNotes": true}));
    assert!(matches!(
        result,
        Err(Error::Rejected(crate::edit::Problem::NoNotes, _))
    ));
    assert_eq!(score(&engine), before);
}

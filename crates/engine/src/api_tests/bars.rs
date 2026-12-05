// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of bar properties: signatures, tempo, navigation marks and section grooves.

use super::*;

#[test]
fn a_key_signature_stops_at_the_next_change() {
    let mut engine = Engine::demo();
    let bar2 = {
        let score = engine.document().score();
        json!({"cursor": {
            "staff": score.tracks[0].staves[0].id.to_string(),
            "bar": score.master_bars[2].id.to_string(),
        }})
    };
    set(
        &mut engine,
        bar2,
        json!({"keySignature": {"value": {"accidentals": 2, "minor": false}, "scope": "bar"}}),
    )
    .unwrap();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target,
        json!({"keySignature": {"value": {"accidentals": -3, "minor": true}, "scope": "untilNextChange"}}),
    )
    .unwrap();
    let keys: Vec<i8> = engine
        .document()
        .score()
        .master_bars
        .iter()
        .take(4)
        .map(|b| b.key_signature.accidentals)
        .collect();
    assert_eq!(&keys[..3], &[-3, -3, 2], "{keys:?}");
}

#[test]
fn a_tempo_is_set_and_removed_at_a_bar() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 1);
    set(
        &mut engine,
        target.clone(),
        json!({"tempo": {"beatsPerMinute": 90.0, "beatUnit": [1, 4], "ramp": false}}),
    )
    .unwrap();
    let found = engine
        .document()
        .score()
        .tempo_changes
        .iter()
        .find(|c| c.bar == 1 && c.offset.is_zero())
        .cloned();
    assert_eq!(found.map(|c| c.beats_per_minute), Some(90.0));
    let info = inspect(&engine, target.clone());
    assert_eq!(info["bar"]["tempo"]["beatsPerMinute"], 90.0);
    // The text: set with the tempo, kept when only the count changes, drawn in the score.
    let column_has = |engine: &mut Engine, c: char| {
        let _ = engine.columns(0..3);
        let glyph = layout::glyphs::text_glyph(c);
        engine
            .layout()
            .column(1)
            .is_some_and(|col| col.display.glyphs.iter().any(|g| g.glyph == glyph))
    };
    assert!(!column_has(&mut engine, 'Q'));
    set(
        &mut engine,
        target.clone(),
        json!({"tempo": {"beatsPerMinute": 90.0, "beatUnit": [1, 4], "ramp": false, "text": " Quasi presto "}}),
    )
    .unwrap();
    let info = inspect(&engine, target.clone());
    assert_eq!(info["bar"]["tempo"]["text"], "Quasi presto");
    assert!(column_has(&mut engine, 'Q'), "the score draws the text");
    set(
        &mut engine,
        target.clone(),
        json!({"tempo": {"beatsPerMinute": 100.0, "beatUnit": [1, 4], "ramp": false}}),
    )
    .unwrap();
    let info = inspect(&engine, target.clone());
    assert_eq!(info["bar"]["tempo"]["text"], "Quasi presto");
    assert_eq!(info["bar"]["tempo"]["beatsPerMinute"], 100.0);
    set(&mut engine, target, json!({"tempo": null})).unwrap();
    assert!(
        !engine
            .document()
            .score()
            .tempo_changes
            .iter()
            .any(|c| c.bar == 1 && c.offset.is_zero())
    );
}

#[test]
fn a_tempo_change_is_added_at_an_offset_moved_by_id_and_listed_for_the_lane_panel() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 2);
    set(
        &mut engine,
        target,
        json!({"tempo": {"beatsPerMinute": 100.0, "beatUnit": [1, 4], "ramp": true},
               "tempoOffset": [1, 2]}),
    )
    .unwrap();
    let read: Value = serde_json::from_str(&engine.automation()).unwrap();
    assert_eq!(read["bars"].as_array().unwrap().len(), 32);
    assert_eq!(read["bars"][0], json!([1, 1]));
    let tempo = read["tempo"].as_array().unwrap();
    assert_eq!(tempo.len(), 2);
    assert_eq!(
        (
            tempo[1]["bar"].clone(),
            tempo[1]["offset"].clone(),
            tempo[1]["ramp"].clone()
        ),
        (json!(2), json!([1, 2]), json!(true))
    );
    // The same change moved to bar 3, a quarter in, with another tempo: one undo step.
    let id = tempo[1]["id"].as_str().unwrap().to_string();
    let target = cursor_on(&engine, 3);
    set(
        &mut engine,
        target,
        json!({"tempo": {"beatsPerMinute": 80.0}, "tempoOffset": [1, 4], "tempoChange": id}),
    )
    .unwrap();
    let read: Value = serde_json::from_str(&engine.automation()).unwrap();
    let tempo = read["tempo"].as_array().unwrap();
    assert_eq!(tempo.len(), 2);
    assert_eq!(tempo[1]["id"], id.as_str());
    assert_eq!(
        (
            tempo[1]["bar"].clone(),
            tempo[1]["offset"].clone(),
            tempo[1]["beatsPerMinute"].clone()
        ),
        (json!(3), json!([1, 4]), json!(80.0))
    );
    undo(&mut engine);
    let read: Value = serde_json::from_str(&engine.automation()).unwrap();
    assert_eq!(read["tempo"][1]["bar"], 2);
    // Removed by its ID; a made-up ID is refused.
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target.clone(),
        json!({"tempo": null, "tempoChange": id}),
    )
    .unwrap();
    let read: Value = serde_json::from_str(&engine.automation()).unwrap();
    assert_eq!(read["tempo"].as_array().unwrap().len(), 1);
    assert!(
        set(
            &mut engine,
            target,
            json!({"tempo": null, "tempoChange": id})
        )
        .is_err()
    );
}

#[test]
fn several_tempo_edits_are_one_command_and_one_undo_step() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    for (bar, bpm) in [(2, 100.0), (4, 110.0), (6, 120.0)] {
        let target = cursor_on(&engine, bar);
        set(
            &mut engine,
            target,
            json!({"tempo": {"beatsPerMinute": bpm}}),
        )
        .unwrap();
    }
    let read: Value = serde_json::from_str(&engine.automation()).unwrap();
    let tempo = read["tempo"].as_array().unwrap().clone();
    assert_eq!(tempo.len(), 4);
    let bars = read["barIds"].as_array().unwrap().clone();
    let (a, b, c) = (&tempo[1], &tempo[2], &tempo[3]);
    // Move two of them (a bar later, one at a half bar) and remove the third.
    set(
        &mut engine,
        target.clone(),
        json!({"tempoEdits": [
            {"change": a["id"], "bar": bars[3], "tempo": {"beatsPerMinute": 90.0}},
            {"change": b["id"], "bar": bars[5], "offset": [1, 2], "tempo": {"beatsPerMinute": 95.0, "ramp": true}},
            {"change": c["id"], "bar": bars[0], "tempo": null},
        ]}),
    )
    .unwrap();
    let read: Value = serde_json::from_str(&engine.automation()).unwrap();
    let now = read["tempo"].as_array().unwrap();
    assert_eq!(now.len(), 3);
    assert_eq!(
        (now[1]["id"].clone(), now[1]["bar"].clone()),
        (a["id"].clone(), json!(3))
    );
    assert_eq!(now[1]["beatsPerMinute"], 90.0);
    assert_eq!(
        (
            now[2]["id"].clone(),
            now[2]["bar"].clone(),
            now[2]["offset"].clone(),
            now[2]["ramp"].clone()
        ),
        (b["id"].clone(), json!(5), json!([1, 2]), json!(true))
    );
    // One undo takes all three back.
    undo(&mut engine);
    let read: Value = serde_json::from_str(&engine.automation()).unwrap();
    assert_eq!(read["tempo"], Value::Array(tempo.clone()));
    // A change that doesn't exist refuses the whole command.
    let bad = set(
        &mut engine,
        target,
        json!({"tempoEdits": [
            {"change": a["id"], "bar": bars[3], "tempo": {"beatsPerMinute": 70.0}},
            {"change": "ffffffffffffffff", "bar": bars[3], "tempo": null},
        ]}),
    );
    assert!(bad.is_err());
    let read: Value = serde_json::from_str(&engine.automation()).unwrap();
    assert_eq!(read["tempo"][1]["beatsPerMinute"], 100.0);
}

#[test]
fn sections_list_their_bars() {
    let engine = Engine::demo();
    let sections: Value = serde_json::from_str(&engine.sections()).unwrap();
    for section in sections["sections"].as_array().unwrap() {
        assert!(section["bars"].as_u64().unwrap() >= 1);
    }
}

/// Sets `changes` with the cursor on bar `bar`.
pub(super) fn set_bar(engine: &mut Engine, bar: usize, changes: Value) -> Result<Vec<u8>, Error> {
    let target = cursor_on(engine, bar);
    set(engine, target, changes)
}

/// The master bars in the order they are played.
fn played(engine: &Engine) -> Vec<usize> {
    playback::unroll(&engine.document().score().master_bars)
        .iter()
        .map(|o| o.bar)
        .collect()
}

#[test]
fn navigation_marks_and_jumps_are_set_read_and_played() {
    let mut engine = Engine::demo();
    // Segno on bar 2, "To Coda" after bar 4, "D.S. al Coda" after bar 6, Coda on bar 8.
    set_bar(&mut engine, 1, json!({"bar": {"targets": ["segno"]}})).unwrap();
    set_bar(&mut engine, 3, json!({"bar": {"jumps": ["daCoda"]}})).unwrap();
    set_bar(
        &mut engine,
        5,
        json!({"bar": {"jumps": ["dalSegnoAlCoda"]}}),
    )
    .unwrap();
    set_bar(
        &mut engine,
        7,
        json!({"bar": {"targets": ["coda", "coda"]}}),
    )
    .unwrap();
    let info = inspect(&engine, cursor_on(&engine, 7));
    assert_eq!(
        info["bar"]["targets"],
        json!(["coda"]),
        "duplicates are dropped"
    );
    assert_eq!(info["bar"]["jumps"], json!([]));
    let info = inspect(&engine, cursor_on(&engine, 5));
    assert_eq!(info["bar"]["jumps"], json!(["dalSegnoAlCoda"]));

    let mut expected: Vec<usize> = (0..=5).collect();
    expected.extend(1..=3);
    expected.extend(7..32);
    assert_eq!(played(&engine), expected);

    // Each change is one undo step: without the Coda, "D.S. al Coda" plays on to the end.
    undo(&mut engine);
    assert_eq!(
        inspect(&engine, cursor_on(&engine, 7))["bar"]["targets"],
        json!([])
    );
    let mut expected: Vec<usize> = (0..=5).collect();
    expected.extend(1..32);
    assert_eq!(played(&engine), expected);
}

#[test]
fn a_repeat_count_and_endings_are_set_and_played() {
    let mut engine = Engine::demo();
    // Bars 1–2 repeated, played three times; bar 2 only on passes 1 and 2, bar 3 on pass 3.
    set_bar(&mut engine, 0, json!({"bar": {"repeatStart": true}})).unwrap();
    set_bar(
        &mut engine,
        1,
        json!({"bar": {"repeatEnd": 3, "alternateEndings": 0b011}}),
    )
    .unwrap();
    set_bar(&mut engine, 2, json!({"bar": {"alternateEndings": 0b100}})).unwrap();
    let info = inspect(&engine, cursor_on(&engine, 1));
    assert_eq!(info["bar"]["repeatEnd"], 3);
    assert_eq!(info["bar"]["alternateEndings"], 3);
    assert_eq!(&played(&engine)[..7], &[0, 1, 0, 1, 0, 2, 3]);
}

#[test]
fn bad_marks_jumps_and_counts_are_refused() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    for changes in [
        json!({"bar": {"targets": ["segno", "nowhere"]}}),
        json!({"bar": {"jumps": ["dalSegnoAlMoon"]}}),
        json!({"bar": {"repeatEnd": 33}}),
    ] {
        assert!(set_bar(&mut engine, 1, changes).is_err());
    }
    assert_eq!(score(&engine), before);
}

#[test]
fn the_first_mark_moves_the_staves_and_a_second_one_does_not() {
    let mut engine = Engine::demo();
    let update = set_bar(&mut engine, 1, json!({"bar": {"targets": ["segno"]}})).unwrap();
    assert_ne!(
        flags(&update) & FLAG_RESET,
        0,
        "a new lane above the staves: a new view"
    );
    let update = set_bar(&mut engine, 5, json!({"bar": {"targets": ["coda"]}})).unwrap();
    assert_eq!(flags(&update) & FLAG_RESET, 0, "the lane is there already");
    let update = set_bar(&mut engine, 3, json!({"bar": {"alternateEndings": 1}})).unwrap();
    assert_ne!(flags(&update) & FLAG_RESET, 0, "the endings' lane");
}

#[test]
fn the_first_palm_mute_of_a_staff_moves_the_staves() {
    let mut engine = Engine::demo();
    let update = set_bar(&mut engine, 0, json!({"noteEffects": {"palmMute": true}})).unwrap();
    assert_ne!(
        flags(&update) & FLAG_RESET,
        0,
        "a lane for palm mutes: a new view"
    );
    let update = set_bar(&mut engine, 2, json!({"noteEffects": {"palmMute": true}})).unwrap();
    assert_eq!(flags(&update) & FLAG_RESET, 0, "the lane is there already");
}

#[test]
fn a_sections_groove_is_set_read_changed_cleared_and_undone() {
    let mut engine = Engine::demo();
    // The demo's second section starts at bar 8 (index); bar 10 lies inside it.
    let in_verse = cursor_on(&engine, 10);
    let info = inspect(&engine, in_verse.clone());
    assert_eq!(info["bar"]["groove"], Value::Null);
    assert_eq!(info["bar"]["grooveSection"]["firstBar"], 8);

    let groove =
        json!({"grid": "sixteenth", "swingPermille": 580, "template": "hipHop", "amount": 60});
    set(&mut engine, in_verse.clone(), json!({"groove": groove})).unwrap();
    let section = engine.document().score().section_at(10).unwrap().clone();
    let stored = section.groove.unwrap();
    assert_eq!(stored.swing, Rational::new(29, 50));
    assert_eq!(stored.template, Some(model::GrooveTemplate::HipHop));
    assert_eq!(stored.amount, 60);
    // Every bar of the section reports it, the others don't.
    for (bar, wanted) in [(8, true), (15, true), (7, false), (16, false)] {
        let target = cursor_on(&engine, bar);
        assert_eq!(
            inspect(&engine, target)["bar"]["groove"] == groove,
            wanted,
            "bar {bar}"
        );
    }

    // 667 is the exact triplet.
    set(
        &mut engine,
        in_verse.clone(),
        json!({"groove": {"grid": "eighth", "swingPermille": 667, "template": null, "amount": 100}}),
    )
    .unwrap();
    assert_eq!(
        engine
            .document()
            .score()
            .section_at(10)
            .unwrap()
            .groove
            .unwrap()
            .swing,
        Rational::new(2, 3)
    );
    assert_eq!(
        inspect(&engine, in_verse.clone())["bar"]["groove"]["swingPermille"],
        667
    );

    // One undo step each.
    undo(&mut engine);
    assert_eq!(
        engine.document().score().section_at(10).unwrap().groove,
        Some(stored)
    );
    set(&mut engine, in_verse.clone(), json!({"groove": null})).unwrap();
    assert_eq!(
        engine.document().score().section_at(10).unwrap().groove,
        None
    );
    undo(&mut engine);
    assert_eq!(
        engine.document().score().section_at(10).unwrap().groove,
        Some(stored)
    );

    // Refused: out of range, unknown names.
    for bad in [
        json!({"grid": "eighth", "swingPermille": 800, "template": null, "amount": 100}),
        json!({"grid": "eighth", "swingPermille": 400, "template": null, "amount": 100}),
        json!({"grid": "eighth", "swingPermille": 600, "template": null, "amount": 101}),
        json!({"grid": "third", "swingPermille": 600, "template": null, "amount": 100}),
        json!({"grid": "eighth", "swingPermille": 600, "template": "polka", "amount": 100}),
    ] {
        assert!(set(&mut engine, in_verse.clone(), json!({"groove": bad})).is_err());
    }
    assert_eq!(
        engine.document().score().section_at(10).unwrap().groove,
        Some(stored)
    );
}

#[test]
fn a_bar_outside_every_section_has_no_groove_to_set() {
    let mut engine = Engine::demo();
    // Take the first section away: bar 0 belongs to none.
    set_bar(&mut engine, 0, json!({"section": null})).unwrap();
    assert!(engine.document().score().section_at(0).is_none());
    let info = inspect(&engine, cursor_on(&engine, 0));
    assert_eq!(info["bar"]["grooveSection"], Value::Null);
    let groove = json!({"grid": "eighth", "swingPermille": 600, "template": null, "amount": 100});
    assert!(set_bar(&mut engine, 0, json!({"groove": groove})).is_err());
}

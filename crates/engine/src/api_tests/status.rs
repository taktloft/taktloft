// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of what the status bar shows for the cursor and the selection (#723).

use super::*;

fn status(engine: &Engine, target: Value) -> Value {
    serde_json::from_str(&engine.status(&target.to_string()).unwrap()).unwrap()
}

/// The demo song opens with an E5 chord on the three lowest strings: E2, B2 and E3.
#[test]
fn the_cursor_names_its_place_and_the_note_under_it() {
    let engine = Engine::demo();
    let mut target = cursor_on(&engine, 0);
    target["cursor"]["string"] = json!(0);
    let info = status(&engine, target);
    assert_eq!(info["track"]["index"], 0);
    assert_eq!(info["track"]["kind"], "fretted");
    assert_eq!(info["bar"], 0);
    assert_eq!(info["bars"], score(&engine).master_bars.len());
    assert!(info["selection"].is_null());
    let cursor = &info["cursor"];
    assert_eq!(cursor["beat"], 1);
    assert_eq!(cursor["beats"], 8);
    assert_eq!(cursor["voice"], 0);
    assert_eq!(cursor["duration"]["value"], "eighth");
    // Strings count from the highest: the lowest of six is string 6.
    assert_eq!(cursor["string"], 6);
    assert_eq!(cursor["note"]["fret"], 0);
    assert_eq!(cursor["note"]["pitch"], "E2");
    assert_eq!(cursor["filled"], json!([1, 1]));
    assert_eq!(cursor["signature"], json!([4, 4]));
    assert_eq!(cursor["rest"], false);
}

#[test]
fn an_empty_string_and_the_end_slot_have_no_note() {
    let engine = Engine::demo();
    let mut target = cursor_on(&engine, 0);
    target["cursor"]["string"] = json!(5);
    let info = status(&engine, target.clone());
    assert_eq!(info["cursor"]["string"], 1);
    assert!(info["cursor"]["note"].is_null());

    target["cursor"]["beat"] = Value::Null;
    let info = status(&engine, target);
    assert!(info["cursor"]["beat"].is_null());
    assert_eq!(info["cursor"]["beats"], 8);
    assert!(info["cursor"]["duration"]["value"].as_str().is_some());
    assert!(info["cursor"]["note"].is_null());
}

#[test]
fn a_dead_note_has_no_pitch() {
    let mut engine = Engine::demo();
    let mut target = cursor_on(&engine, 0);
    target["cursor"]["string"] = json!(0);
    set(
        &mut engine,
        target.clone(),
        json!({"noteEffects": {"dead": true}}),
    )
    .unwrap();
    let note = &status(&engine, target)["cursor"]["note"];
    assert_eq!(note["dead"], true);
    assert!(note["pitch"].is_null());
}

#[test]
fn a_drum_note_is_named_by_its_piece() {
    let engine = Engine::demo();
    let score = engine.document().score();
    let track = score
        .tracks
        .iter()
        .find(|t| t.instrument.kind == InstrumentKind::Drums)
        .unwrap();
    let staff = &track.staves[0];
    let beat = &staff.bars[0].voices[0].beats[0];
    let target = json!({"cursor": {
        "staff": staff.id.to_string(),
        "bar": score.master_bars[0].id.to_string(),
        "voice": 0,
        "beat": beat.id.to_string(),
        "string": 0,
    }});
    let info = status(&engine, target);
    assert_eq!(info["track"]["kind"], "drums");
    assert!(info["cursor"]["string"].is_null());
    let note = &info["cursor"]["note"];
    let names: Vec<&str> = track
        .instrument
        .drum_pieces
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    assert!(names.contains(&note["piece"].as_str().unwrap()));
    assert!(note["pitch"].is_null());
}

#[test]
fn a_selection_counts_bars_beats_notes_and_time() {
    let engine = Engine::demo();
    let info = status(&engine, bars_selection(&engine, 1, 2));
    assert!(info["cursor"].is_null());
    let selection = &info["selection"];
    assert_eq!(selection["firstBar"], 1);
    assert_eq!(selection["lastBar"], 2);
    let score = score(&engine);
    let bars = &score.tracks[0].staves[0].bars[1..=2];
    let beats = || bars.iter().flat_map(|b| &b.voices).flat_map(|v| &v.beats);
    assert_eq!(selection["beats"], beats().count());
    assert_eq!(
        selection["notes"],
        beats().map(|b| b.notes.len()).sum::<usize>()
    );
    assert_eq!(selection["tracks"], 1);
    assert_eq!(selection["lowest"], "E2");
    assert_eq!(selection["highest"], "E3");
    // Two 4/4 bars at 112 quarters per minute.
    let expected = 8.0 * 60.0 / 112.0;
    assert!((selection["seconds"].as_f64().unwrap() - expected).abs() < 0.001);
}

#[test]
fn a_selection_over_two_tracks_counts_both() {
    let engine = Engine::demo();
    let mut target = bars_selection(&engine, 0, 0);
    let score = score(&engine);
    target["selection"]["staves"] = json!([
        score.tracks[0].staves[0].id.to_string(),
        score.tracks[1].staves[0].id.to_string(),
    ]);
    assert_eq!(status(&engine, target)["selection"]["tracks"], 2);
}

/// Grace beats don't count: one is named by the beat it belongs to (#797).
#[test]
fn a_grace_beat_belongs_to_the_next_beat() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    let beats = |engine: &Engine| -> Vec<Value> {
        let bar = &score(engine).tracks[0].staves[0].bars[0];
        let beats = bar.voices[0].beats.iter();
        beats.map(|b| json!(b.id.to_string())).collect()
    };
    let at = |engine: &Engine, k: usize| {
        let mut target = target.clone();
        target["cursor"]["beat"] = beats(engine)[k].clone();
        target
    };
    let place = |engine: &Engine, k: usize| {
        let cursor = status(engine, at(engine, k))["cursor"].clone();
        json!([cursor["beat"], cursor["beats"], cursor["grace"]])
    };
    let third = at(&engine, 2);
    set(
        &mut engine,
        third,
        json!({"beatEffects": {"grace": "before"}}),
    )
    .unwrap();
    assert_eq!(place(&engine, 1), json!([2, 7, null]));
    assert_eq!(place(&engine, 2), json!([3, 7, "before"]));
    assert_eq!(place(&engine, 3), json!([3, 7, null]));
    let last = at(&engine, 7);
    set(&mut engine, last, json!({"beatEffects": {"grace": "on"}})).unwrap();
    assert_eq!(place(&engine, 7), json!([7, 6, "on"]));
}

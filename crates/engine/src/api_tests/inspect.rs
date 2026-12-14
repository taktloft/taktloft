// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of what the inspector shows for the cursor and the selection.

use super::*;

#[test]
fn inspecting_the_cursor_names_the_track_bar_and_beat() {
    let engine = Engine::demo();
    let info = inspect(&engine, cursor_on(&engine, 0));
    assert_eq!(
        info["track"]["name"],
        engine.document().score().tracks[0].name
    );
    assert_eq!(info["bar"]["index"], 0);
    assert_eq!(info["bar"]["timeSignature"], json!([4, 4]));
    assert_eq!(info["beats"]["count"], 1);
    assert!(info["entry"]["value"].as_str().is_some());
}

#[test]
fn the_end_slot_shows_a_ghost_rest_of_the_entry_duration() {
    let engine = Engine::demo();
    let mut target = cursor_on(&engine, 0);
    target["cursor"]["beat"] = Value::Null;
    let info = inspect(&engine, target);
    assert_eq!(info["beats"]["count"], 1);
    assert_eq!(info["beats"]["ghost"], true);
    assert_eq!(info["beats"]["rest"], true);
    assert_eq!(info["beats"]["duration"], info["entry"]);
    assert_eq!(info["notes"], Value::Null);
    // On a real beat there is no ghost.
    let on_beat = inspect(&engine, cursor_on(&engine, 0));
    assert_eq!(on_beat["beats"]["ghost"], Value::Null);
}

#[test]
fn a_mixed_selection_says_mixed_where_values_differ() {
    let engine = Engine::demo();
    let score = engine.document().score();
    let beats = &score.tracks[0].staves[0].bars[0].voices[0].beats;
    let all_same = beats.iter().all(|b| b.duration == beats[0].duration);
    let info = inspect(&engine, bars_selection(&engine, 0, 0));
    assert_eq!(info["beats"]["count"], beats.len());
    if all_same {
        assert_ne!(info["beats"]["duration"], "mixed");
    } else {
        assert_eq!(info["beats"]["duration"], "mixed");
    }
    // Each duration once (issue #315): the tiles judge value, dots and tuplets on their own.
    let mut distinct = Vec::new();
    for b in beats {
        if !distinct.contains(&b.duration) {
            distinct.push(b.duration);
        }
    }
    let listed = info["beats"]["durations"].as_array().unwrap();
    assert_eq!(listed.len(), distinct.len());
    assert_eq!(all_same, listed.len() == 1);
    // Every beat is not a rest and not all are rests in the demo's first bar.
    assert_ne!(info["beats"]["rest"], Value::Null);
}

#[test]
fn a_duration_change_on_many_beats_is_one_undo_step() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    let target = bars_selection(&engine, 0, 0);
    set(
        &mut engine,
        target,
        json!({"duration": {"value": "sixteenth", "dots": 0, "tuplet": null}}),
    )
    .unwrap();
    let changed = score(&engine);
    assert!(
        changed.tracks[0].staves[0].bars[0].voices[0]
            .beats
            .iter()
            .all(|b| b.duration.value == model::NoteValue::Sixteenth)
    );
    undo(&mut engine);
    assert_eq!(score(&engine), before);
}

#[test]
fn the_inspector_sets_note_properties_only_on_the_selected_notes() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    let notes: Vec<_> = before.tracks[0].staves[0].bars[0].voices[0]
        .beats
        .iter()
        .flat_map(|b| &b.notes)
        .collect();
    assert!(notes.len() > 1);
    let chosen = notes[0].id;
    let mut target = bars_selection(&engine, 0, 0);
    target["selection"]["notes"] = json!([chosen.to_string()]);
    set(
        &mut engine,
        target.clone(),
        json!({"noteEffects": {"palmMute": true}}),
    )
    .unwrap();
    let after = score(&engine);
    for note in after.tracks[0].staves[0].bars[0].voices[0]
        .beats
        .iter()
        .flat_map(|b| &b.notes)
    {
        assert_eq!(note.effects.palm_mute, note.id == chosen);
    }
}

#[test]
fn the_humanize_amount_of_a_track_is_read_set_and_undone() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    assert_eq!(inspect(&engine, target.clone())["track"]["humanize"], 50);
    set(
        &mut engine,
        target.clone(),
        json!({"track": {"humanize": 35}}),
    )
    .unwrap();
    assert_eq!(engine.document().score().tracks[0].humanize.percent(), 35);
    assert_eq!(inspect(&engine, target.clone())["track"]["humanize"], 35);
    assert!(
        set(
            &mut engine,
            target.clone(),
            json!({"track": {"humanize": 101}})
        )
        .is_err()
    );
    assert_eq!(engine.document().score().tracks[0].humanize.percent(), 35);
    undo(&mut engine);
    assert_eq!(
        engine.document().score().tracks[0].humanize,
        model::Humanize::DEFAULT
    );
}

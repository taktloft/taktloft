// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The inspector, the track operations and the drum grid (the JSON API of [`crate::api`]).

use model::{Clef, InstrumentKind, NotePitch, Score};
use serde_json::{Value, json};
use timing::Rational;

use crate::edit::{EditCode, EditCommand, encode_edit};
use crate::protocol::FLAG_RESET;
use crate::{Engine, Error};

fn score(engine: &Engine) -> Score {
    engine.document().score().clone()
}

/// A cursor target on the first beat of a bar of the first staff.
fn cursor_on(engine: &Engine, bar: usize) -> Value {
    let score = engine.document().score();
    let staff = &score.tracks[0].staves[0];
    let beat = staff.bars[bar].voices[0].beats[0].id;
    json!({"cursor": {
        "staff": staff.id.to_string(),
        "bar": score.master_bars[bar].id.to_string(),
        "voice": 0,
        "beat": beat.to_string(),
        "string": 255,
    }})
}

/// A selection of whole bars `first..=last` on the first staff.
fn bars_selection(engine: &Engine, first: usize, last: usize) -> Value {
    let score = engine.document().score();
    json!({"selection": {
        "startBar": score.master_bars[first].id.to_string(),
        "startBeat": null,
        "endBar": score.master_bars[last].id.to_string(),
        "endBeat": null,
        "staves": [score.tracks[0].staves[0].id.to_string()],
        "voices": 15,
        "pieces": null,
        "wholeBars": true,
    }})
}

fn set(engine: &mut Engine, target: Value, changes: Value) -> Result<Vec<u8>, Error> {
    engine.inspect_set(&json!({"target": target, "set": changes}).to_string())
}

fn inspect(engine: &Engine, target: Value) -> Value {
    serde_json::from_str(&engine.inspect(&target.to_string()).unwrap()).unwrap()
}

fn undo(engine: &mut Engine) {
    let cursor = crate::edit::CursorRef {
        staff: engine.document().score().tracks[0].staves[0].id,
        bar: engine.document().score().master_bars[0].id,
        voice: 0,
        beat: None,
        string: 255,
    };
    let command = EditCommand::new(EditCode::Undo, cursor);
    engine.edit(&encode_edit(&command)).unwrap();
}

fn flags(update: &[u8]) -> u32 {
    u32::from_le_bytes(update[8..12].try_into().unwrap())
}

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

// ---- The drum grid ---------------------------------------------------------------------------

fn drum_track(engine: &Engine) -> (String, usize) {
    let score = engine.document().score();
    let (index, track) = score
        .tracks
        .iter()
        .enumerate()
        .find(|(_, t)| t.instrument.kind == InstrumentKind::Drums)
        .expect("the demo has drums");
    (track.id.to_string(), index)
}

fn fill(engine: &Engine, track: usize, bar: usize) -> Rational {
    engine.document().score().tracks[track].staves[0].bars[bar]
        .voices
        .iter()
        .find(|v| v.slot == 0)
        .map_or(Rational::ZERO, |v| {
            v.beats.iter().map(|b| b.bar_fill()).sum()
        })
}

/// The demo kit's pieces: kick (voice 2 in the demo), snare (voice 1).
const KICK: u16 = 0;
const SNARE: u16 = 1;

fn grid(engine: &Engine, track: &str, step: [u32; 2]) -> Value {
    let request = json!({"track": track, "firstBar": 0, "bars": 1, "step": step});
    serde_json::from_str(&engine.drum_grid(&request.to_string()).unwrap()).unwrap()
}

fn set_hit(engine: &mut Engine, track: &str, step: [u32; 2], index: u32, hit: Value) {
    let bar = engine.document().score().master_bars[0].id.to_string();
    // The snare: a hand sound, written into voice 1 like the demo's other snare hits (#312).
    let request = json!({"track": track, "bar": bar, "step": step, "index": index, "piece": SNARE, "hit": hit});
    engine.drum_grid_set(&request.to_string()).unwrap();
}

#[test]
fn the_grid_reads_the_demo_drums() {
    let engine = Engine::demo();
    let (track, _) = drum_track(&engine);
    let grid = grid(&engine, &track, [1, 16]);
    assert_eq!(grid["bars"][0]["steps"], 16);
    assert!(!grid["pieces"].as_array().unwrap().is_empty());
    assert!(grid["offGrid"].is_number());
}

#[test]
fn a_hit_on_an_empty_step_splits_the_rest_and_clearing_it_joins_the_rests_again() {
    let mut engine = Engine::demo();
    let (track, track_index) = drum_track(&engine);
    // Start from an empty bar of drums: one whole-bar rest.
    let bar = engine.document().score().master_bars[0].id;
    let staff = engine.document().score().tracks[track_index].staves[0].id;
    let doc = &mut engine.document;
    let voice = document::VoiceRef {
        staff,
        bar,
        voice: 0,
    };
    let rest = model::Duration {
        value: model::NoteValue::Quarter,
        dots: 0,
        tuplet: None,
    };
    let beats: Vec<model::Beat> = (0..4)
        .map(|_| {
            model::Beat::rest(
                model::Id {
                    origin: 0,
                    counter: 0,
                },
                model::BeatProperties {
                    duration: rest,
                    grace: None,
                    dynamic: model::Dynamic::MF,
                    stroke: None,
                    marks: model::BeatMarks::default(),
                    chord: None,
                    lyrics: Vec::new(),
                },
            )
        })
        .collect();
    doc.apply(document::Op::SetVoice { voice, beats }).unwrap();
    let _ = engine.relayout();
    let length = Rational::ONE;
    assert_eq!(fill(&engine, track_index, 0), length);

    set_hit(
        &mut engine,
        &track,
        [1, 16],
        1,
        json!({"dynamic": "f", "accent": true}),
    );
    let g = grid(&engine, &track, [1, 16]);
    // The snare's hit, in voice 1 (the kicks in voice 2 are shown too).
    let hits: Vec<_> = g["hits"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|h| h["voice"] == 0)
        .collect();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["step"], 1);
    assert_eq!(hits[0]["dynamic"], "f");
    assert_eq!(hits[0]["accent"], true);
    assert_eq!(fill(&engine, track_index, 0), length);
    // A sixteenth rest, then the hit lasts to the end of its beat (no tie), then rests on the
    // beats (issue #338, point 7).
    assert_eq!(layout(&engine, track_index, 0), "r1/16 h3/16 r1/4 r1/2");

    // A louder hit changes the velocity in place.
    set_hit(
        &mut engine,
        &track,
        [1, 16],
        1,
        json!({"dynamic": "ff", "accent": false}),
    );
    let voice_1 = |engine: &Engine| -> Vec<Value> {
        grid(engine, &track, [1, 16])["hits"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|h| h["voice"] == 0)
            .cloned()
            .collect()
    };
    assert_eq!(voice_1(&engine)[0]["dynamic"], "ff");

    set_hit(&mut engine, &track, [1, 16], 1, Value::Null);
    assert!(voice_1(&engine).is_empty());
    // Nothing left: a whole-bar rest.
    assert_eq!(layout(&engine, track_index, 0), "r1");
}

/// Voice 1 of a bar of the drums as "h1/4 r1/8 …": h a hit, r a rest, then its length.
fn layout(engine: &Engine, track: usize, bar: usize) -> String {
    engine.document().score().tracks[track].staves[0].bars[bar]
        .voices
        .iter()
        .find(|v| v.slot == 0)
        .map_or(Vec::new(), |v| {
            v.beats
                .iter()
                .map(|b| {
                    let kind = if b.is_rest() { "r" } else { "h" };
                    format!("{kind}{}", b.duration.length())
                })
                .collect()
        })
        .join(" ")
}

/// Empties voice 1 of the drums' first bar (one whole-bar rest).
fn empty_first_bar(engine: &mut Engine, track: usize) {
    let bar = engine.document().score().master_bars[0].id;
    let staff = engine.document().score().tracks[track].staves[0].id;
    let voice = document::VoiceRef {
        staff,
        bar,
        voice: 0,
    };
    let rest = model::Beat::rest(
        model::Id {
            origin: 0,
            counter: 0,
        },
        model::BeatProperties {
            duration: model::Duration {
                value: model::NoteValue::Whole,
                dots: 0,
                tuplet: None,
            },
            grace: None,
            dynamic: model::Dynamic::MF,
            stroke: None,
            marks: model::BeatMarks::default(),
            chord: None,
            lyrics: Vec::new(),
        },
    );
    engine
        .document
        .apply(document::Op::SetVoice {
            voice,
            beats: vec![rest],
        })
        .unwrap();
    let _ = engine.relayout();
}

#[test]
fn hits_written_from_the_grid_last_until_the_next_hit() {
    let mut engine = Engine::demo();
    let (track, track_index) = drum_track(&engine);
    empty_first_bar(&mut engine, track_index);
    let mf = || json!({"dynamic": "mf"});
    // Four snare hits on the quarters of a sixteenth grid: four quarter notes, no rests.
    for step in [0, 4, 8, 12] {
        set_hit(&mut engine, &track, [1, 16], step, mf());
    }
    assert_eq!(layout(&engine, track_index, 0), "h1/4 h1/4 h1/4 h1/4");
    // A hit between two shortens the one before; the new one lasts up to the next.
    set_hit(&mut engine, &track, [1, 16], 6, mf());
    assert_eq!(layout(&engine, track_index, 0), "h1/4 h1/8 h1/8 h1/4 h1/4");
    // Clearing it lengthens the one before over the gap again.
    set_hit(&mut engine, &track, [1, 16], 6, Value::Null);
    assert_eq!(layout(&engine, track_index, 0), "h1/4 h1/4 h1/4 h1/4");
    // Clearing beat 3 and 4: beat 2 lasts to the end of the bar, a half note from beat 2 would
    // hide the middle of the bar, so it is a quarter and a half rest.
    set_hit(&mut engine, &track, [1, 16], 8, Value::Null);
    set_hit(&mut engine, &track, [1, 16], 12, Value::Null);
    assert_eq!(layout(&engine, track_index, 0), "h1/4 h1/4 r1/2");
    // From beat 1 to the "e" of 3 can't be one value: a half note to beat 3, then a sixteenth rest.
    set_hit(&mut engine, &track, [1, 16], 4, Value::Null);
    set_hit(&mut engine, &track, [1, 16], 9, mf());
    assert_eq!(layout(&engine, track_index, 0), "h1/2 r1/16 h3/16 r1/4");
    // Clearing the first hit of the bar leaves rests up to the next one.
    set_hit(&mut engine, &track, [1, 16], 0, Value::Null);
    assert_eq!(layout(&engine, track_index, 0), "r1/2 r1/16 h3/16 r1/4");
    // A dotted value where it fits: beat 1 to the "and" of 2.
    set_hit(&mut engine, &track, [1, 16], 0, mf());
    set_hit(&mut engine, &track, [1, 16], 9, Value::Null);
    set_hit(&mut engine, &track, [1, 16], 6, mf());
    assert_eq!(layout(&engine, track_index, 0), "h3/8 h1/8 r1/2");
    // Every edit is one undo step.
    undo(&mut engine);
    assert_eq!(layout(&engine, track_index, 0), "h1");
}

#[test]
fn kicks_in_voice_2_last_until_the_next_kick() {
    let mut engine = Engine::demo();
    let (track, track_index) = drum_track(&engine);
    let bar = engine.document().score().master_bars[0].id.to_string();
    let kick = |engine: &mut Engine, index: u32, hit: Value| {
        let request = json!({"track": track, "bar": bar, "step": [1, 16], "index": index, "piece": KICK, "hit": hit});
        engine.drum_grid_set(&request.to_string()).unwrap();
    };
    let voice_2 = |engine: &Engine| -> Vec<(Rational, bool)> {
        let voice = engine.document().score().tracks[track_index].staves[0].bars[0]
            .voices
            .iter()
            .find(|v| v.slot == 1)
            .expect("the demo's kicks are in voice 2");
        voice
            .beats
            .iter()
            .map(|b| (b.duration.length(), b.is_rest()))
            .collect()
    };
    // Clear every kick of the bar, then set two: the first lasts up to the second.
    let hits: Vec<u32> = grid(&engine, &track, [1, 16])["hits"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|h| h["bar"] == 0 && h["piece"] == KICK)
        .map(|h| u32::try_from(h["step"].as_u64().unwrap()).unwrap())
        .collect();
    assert!(!hits.is_empty(), "the demo has kicks in bar 1");
    for step in hits {
        kick(&mut engine, step, Value::Null);
    }
    kick(&mut engine, 0, json!({"dynamic": "mf"}));
    kick(&mut engine, 8, json!({"dynamic": "mf"}));
    let half = Rational::new(1, 2);
    assert_eq!(voice_2(&engine), [(half, false), (half, false)]);
}

#[test]
fn hits_between_the_steps_are_listed_where_they_are() {
    let mut engine = Engine::demo();
    let (track, _) = drum_track(&engine);
    // A hit on a sixteenth grid, read on a triplet grid: listed with its place in the bar
    // (the grid shows it under the tile it falls in, issue #338), with no step.
    set_hit(
        &mut engine,
        &track,
        [1, 16],
        1,
        json!({"dynamic": "mf", "accent": false}),
    );
    let g = grid(&engine, &track, [1, 12]);
    let hit = g["hits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["piece"] == SNARE && h["at"] == json!([1, 16]))
        .expect("the hit is listed");
    assert!(hit["step"].is_null());
    assert_eq!(g["offGrid"], 0);
}

#[test]
fn the_grid_lists_the_beats_and_the_whole_song() {
    let engine = Engine::demo();
    let (track, _) = drum_track(&engine);
    let bars = engine.document().score().master_bars.len();
    let request = json!({"track": track, "firstBar": 0, "bars": bars, "step": [1, 16]});
    let g: Value = serde_json::from_str(&engine.drum_grid(&request.to_string()).unwrap()).unwrap();
    assert_eq!(g["bars"].as_array().unwrap().len(), bars);
    let beats = g["beats"].as_array().unwrap();
    let first: Vec<_> = beats
        .iter()
        .filter(|b| b["bar"] == 0 && b["voice"] == 0)
        .collect();
    assert_eq!(first[0]["start"], 0.0);
    // The beats of a bar follow each other without gaps.
    for pair in first.windows(2) {
        assert_eq!(pair[0]["end"], pair[1]["start"]);
    }
    // The demo's kit is small: the General MIDI kit offers the rest.
    let more = g["more"].as_array().unwrap();
    assert!(more.iter().any(|p| p["midi"] == 47));
    assert!(!more.iter().any(|p| p["midi"] == 38));
}

#[test]
fn a_hit_on_a_sound_the_kit_lacks_adds_it_to_the_kit_in_one_undo_step() {
    let mut engine = Engine::demo();
    let (track, track_index) = drum_track(&engine);
    let before = engine_kit(&engine, track_index);
    assert!(!before.contains(&47));
    let bar = engine.document().score().master_bars[0].id.to_string();
    let request = json!({"track": track, "bar": bar, "step": [1, 16], "index": 0,
        "piece": 0, "hit": {"dynamic": "mf"}, "addPiece": 47});
    engine.drum_grid_set(&request.to_string()).unwrap();
    let after = engine_kit(&engine, track_index);
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(*after.last().unwrap(), 47);
    let g = grid(&engine, &track, [1, 16]);
    assert!(
        g["hits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h["step"] == 0 && h["piece"] == before.len())
    );
    undo(&mut engine);
    assert_eq!(engine_kit(&engine, track_index), before);
}

#[test]
fn the_drum_lanes_are_saved_with_the_track_and_a_new_sound_keeps_its_lane() {
    let mut engine = Engine::demo();
    let (track, track_index) = drum_track(&engine);
    assert_eq!(grid(&engine, &track, [1, 16])["lanes"], Value::Null);
    let lanes = json!([{"piece": 2}, {"midi": 47}, {"piece": 0}]);
    set_bar(
        &mut engine,
        0,
        json!({"track": {"track": track, "drumLanes": lanes}}),
    )
    .unwrap();
    assert_eq!(grid(&engine, &track, [1, 16])["lanes"], lanes);
    // A piece the kit doesn't have, a sound it has, a lane twice: refused.
    for bad in [
        json!([{"piece": 99}]),
        json!([{"midi": 38}]),
        json!([{"piece": 1}, {"piece": 1}]),
    ] {
        assert!(
            set_bar(
                &mut engine,
                0,
                json!({"track": {"track": track, "drumLanes": bad}})
            )
            .is_err()
        );
    }
    // The first hit on the mid tom adds it to the kit: its lane becomes the piece's.
    let size = engine_kit(&engine, track_index).len();
    let bar = engine.document().score().master_bars[0].id.to_string();
    let request = json!({"track": track, "bar": bar, "step": [1, 16], "index": 0,
        "piece": 0, "hit": {"dynamic": "mf"}, "addPiece": 47});
    engine.drum_grid_set(&request.to_string()).unwrap();
    assert_eq!(
        grid(&engine, &track, [1, 16])["lanes"],
        json!([{"piece": 2}, {"piece": size}, {"piece": 0}])
    );
    undo(&mut engine);
    assert_eq!(grid(&engine, &track, [1, 16])["lanes"], lanes);
    // Back to the default.
    set_bar(
        &mut engine,
        0,
        json!({"track": {"track": track, "drumLanes": null}}),
    )
    .unwrap();
    assert_eq!(grid(&engine, &track, [1, 16])["lanes"], Value::Null);
}

#[test]
fn collapsed_drum_groups_are_saved_with_the_lanes_in_one_step() {
    let mut engine = Engine::demo();
    let (track, _) = drum_track(&engine);
    let g = grid(&engine, &track, [1, 16]);
    assert_eq!(g["collapsed"], json!([]));
    // Every sound comes with its group.
    let group_of = |midi: u64| {
        g["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .chain(g["more"].as_array().unwrap())
            .find(|p| p["midi"] == midi)
            .map(|p| p["group"].clone())
            .unwrap()
    };
    assert_eq!(group_of(36), json!("kick"));
    assert_eq!(group_of(47), json!("toms"));
    assert_eq!(group_of(52), json!("china"));
    assert_eq!(group_of(56), json!("percussion"));
    // Without saved lanes there is nothing to collapse.
    assert!(
        set_bar(
            &mut engine,
            0,
            json!({"track": {"track": track, "drumCollapsed": ["kick"]}})
        )
        .is_err()
    );
    let lanes = json!([{"piece": 2}, {"piece": 0}]);
    set_bar(
        &mut engine,
        0,
        json!({"track": {"track": track, "drumLanes": lanes, "drumCollapsed": ["kick", "snare", "kick"]}}),
    )
    .unwrap();
    let g = grid(&engine, &track, [1, 16]);
    assert_eq!(
        (g["lanes"].clone(), g["collapsed"].clone()),
        (lanes.clone(), json!(["kick", "snare"]))
    );
    // New lanes keep the collapsed groups; collapsing alone keeps the lanes.
    let reordered = json!([{"piece": 0}, {"piece": 2}]);
    set_bar(
        &mut engine,
        0,
        json!({"track": {"track": track, "drumLanes": reordered}}),
    )
    .unwrap();
    assert_eq!(
        grid(&engine, &track, [1, 16])["collapsed"],
        json!(["kick", "snare"])
    );
    set_bar(
        &mut engine,
        0,
        json!({"track": {"track": track, "drumCollapsed": []}}),
    )
    .unwrap();
    let g = grid(&engine, &track, [1, 16]);
    assert_eq!(
        (g["lanes"].clone(), g["collapsed"].clone()),
        (reordered, json!([]))
    );
    // One undo step each.
    undo(&mut engine);
    assert_eq!(
        grid(&engine, &track, [1, 16])["collapsed"],
        json!(["kick", "snare"])
    );
    // An unknown group is refused.
    assert!(
        set_bar(
            &mut engine,
            0,
            json!({"track": {"track": track, "drumCollapsed": ["cowbell"]}})
        )
        .is_err()
    );
    // Back to the default: no collapsed groups either.
    set_bar(
        &mut engine,
        0,
        json!({"track": {"track": track, "drumLanes": null}}),
    )
    .unwrap();
    let g = grid(&engine, &track, [1, 16]);
    assert_eq!(
        (g["lanes"].clone(), g["collapsed"].clone()),
        (Value::Null, json!([]))
    );
}

#[test]
fn several_hits_are_written_as_one_undo_step_and_unwritable_ones_left_out() {
    let mut engine = Engine::demo();
    let (track, track_index) = drum_track(&engine);
    let before = grid(&engine, &track, [1, 16]);
    let kit = engine_kit(&engine, track_index).len();
    let bar = engine.document().score().master_bars[0].id.to_string();
    let request = json!({"track": track, "step": [1, 16], "hits": [
        {"bar": bar, "index": 1, "piece": SNARE, "hit": {"dynamic": "f", "accent": true}},
        {"bar": bar, "index": 3, "piece": SNARE, "hit": {"dynamic": "mf"}},
        // Two hits on a new sound: it joins the kit once.
        {"bar": bar, "index": 5, "piece": SNARE, "hit": {"dynamic": "mf"}, "addPiece": 47},
        {"bar": bar, "index": 7, "piece": SNARE, "hit": {"dynamic": "mf"}, "addPiece": 47},
        // Outside the bar: left out.
        {"bar": bar, "index": 99, "piece": SNARE, "hit": {"dynamic": "mf"}},
    ]});
    engine.drum_grid_write(&request.to_string()).unwrap();
    assert_eq!(engine_kit(&engine, track_index).len(), kit + 1);
    let g = grid(&engine, &track, [1, 16]);
    let at = |step: u64, piece: usize| {
        g["hits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h["step"] == step && h["piece"] == piece)
    };
    assert!(at(1, 1) && at(3, 1) && at(5, kit) && at(7, kit));
    // Clearing in the same way.
    let clear = json!({"track": track, "step": [1, 16], "hits": [
        {"bar": bar, "index": 1, "piece": SNARE, "hit": null},
        {"bar": bar, "index": 3, "piece": SNARE, "hit": null},
    ]});
    engine.drum_grid_write(&clear.to_string()).unwrap();
    let g = grid(&engine, &track, [1, 16]);
    assert!(
        !g["hits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h["piece"] == 1 && (h["step"] == 1 || h["step"] == 3))
    );
    // One undo per write.
    undo(&mut engine);
    undo(&mut engine);
    assert_eq!(grid(&engine, &track, [1, 16])["hits"], before["hits"]);
    assert_eq!(engine_kit(&engine, track_index).len(), kit);
}

#[test]
fn the_grid_shows_and_writes_every_voice() {
    let mut engine = Engine::demo();
    let (track, track_index) = drum_track(&engine);
    let kicks_in = |engine: &Engine, slot: u8| -> usize {
        engine.document().score().tracks[track_index].staves[0].bars[0]
            .voices
            .iter()
            .filter(|v| v.slot == slot)
            .flat_map(|v| &v.beats)
            .flat_map(|b| &b.notes)
            .filter(|n| matches!(n.pitch, NotePitch::Drum { piece } if piece == KICK))
            .count()
    };
    // The demo's kicks are in voice 2: the grid shows them, in voice 2.
    let in_voice_2 = kicks_in(&engine, 1);
    assert!(in_voice_2 > 0 && kicks_in(&engine, 0) == 0);
    let g = grid(&engine, &track, [1, 16]);
    let kicks: Vec<_> = g["hits"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|h| h["bar"] == 0 && h["piece"] == KICK)
        .cloned()
        .collect();
    assert_eq!(kicks.len(), in_voice_2);
    assert!(kicks.iter().all(|h| h["voice"] == 1));
    assert!(
        g["beats"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["voice"] == 1)
    );
    // A new kick goes into voice 2, where the song has its kicks.
    let taken: Vec<u64> = kicks.iter().map(|h| h["step"].as_u64().unwrap()).collect();
    let free = (0..16).find(|s| !taken.contains(s)).unwrap();
    let bar = engine.document().score().master_bars[0].id.to_string();
    let request = |index: u64, hit: Value| {
        json!({"track": track, "bar": bar, "step": [1, 16], "index": index, "piece": KICK, "hit": hit})
            .to_string()
    };
    engine
        .drum_grid_set(&request(free, json!({"dynamic": "mf"})))
        .unwrap();
    assert_eq!(kicks_in(&engine, 1), in_voice_2 + 1);
    assert_eq!(kicks_in(&engine, 0), 0);
    // Clearing finds the kick in voice 2.
    engine
        .drum_grid_set(&request(taken[0], Value::Null))
        .unwrap();
    assert_eq!(kicks_in(&engine, 1), in_voice_2);
    // Several at once, too.
    let write = json!({"track": track, "step": [1, 16], "hits": [
        {"bar": bar, "index": free, "piece": KICK, "hit": null},
    ]});
    engine.drum_grid_write(&write.to_string()).unwrap();
    assert_eq!(kicks_in(&engine, 1), in_voice_2 - 1);
}

#[test]
fn a_sound_new_to_the_track_goes_where_its_kind_is() {
    let mut engine = Engine::demo();
    let (track, track_index) = drum_track(&engine);
    let bar = engine.document().score().master_bars[0].id.to_string();
    // The pedal hi-hat (44) is played with a foot: voice 2, as the demo's kicks; the low tom
    // (45) with a hand: voice 1.
    for (midi, slot) in [(44u8, 1u8), (45, 0)] {
        let request = json!({"track": track, "bar": bar, "step": [1, 16], "index": 3,
            "piece": 0, "hit": {"dynamic": "mf"}, "addPiece": midi});
        engine.drum_grid_set(&request.to_string()).unwrap();
        let score = engine.document().score();
        let kit = &score.tracks[track_index].instrument.drum_pieces;
        let piece = kit.iter().position(|p| p.midi_note == midi).unwrap() as u16;
        let found = score.tracks[track_index].staves[0].bars[0]
            .voices
            .iter()
            .find(|v| {
                v.beats
                    .iter()
                    .flat_map(|b| &b.notes)
                    .any(|n| matches!(n.pitch, NotePitch::Drum { piece: p } if p == piece))
            })
            .map(|v| v.slot);
        assert_eq!(found, Some(slot), "General MIDI {midi}");
    }
}

fn engine_kit(engine: &Engine, track: usize) -> Vec<u8> {
    engine.document().score().tracks[track]
        .instrument
        .drum_pieces
        .iter()
        .map(|p| p.midi_note)
        .collect()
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
fn set_bar(engine: &mut Engine, bar: usize, changes: Value) -> Result<Vec<u8>, Error> {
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
fn bend_presets_are_set_read_and_drawn() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    assert_eq!(
        inspect(&engine, target.clone())["notes"]["bendPreset"],
        Value::Null
    );
    for (kind, amount) in [
        ("bend", 100),
        ("bendRelease", 50),
        ("preBend", 150),
        ("preBendRelease", 200),
        ("release", 25),
        ("bend", 300),
    ] {
        set(
            &mut engine,
            target.clone(),
            json!({"noteEffects": {"bendPreset": {"kind": kind, "amount": amount}}}),
        )
        .unwrap();
        let info = inspect(&engine, target.clone());
        assert_eq!(
            info["notes"]["bendPreset"],
            json!({"kind": kind, "amount": amount})
        );
        assert_eq!(info["notes"]["bend"], true);
    }
    // The curve is what the layout draws: a bend of 3 tones.
    let score = engine.document().score();
    let bent = score.tracks[0].staves[0].bars[0].voices[0]
        .beats
        .iter()
        .flat_map(|b| &b.notes)
        .find_map(|n| n.effects.bend)
        .unwrap();
    assert_eq!(
        layout::notation::bend_shape(&bent).unwrap().steps,
        vec![300]
    );
    // Bad requests are refused, `null` clears, and the B checkbox puts a full bend back.
    assert!(
        set(
            &mut engine,
            target.clone(),
            json!({"noteEffects": {"bendPreset": {"kind": "bend", "amount": 75}}}),
        )
        .is_err()
    );
    set(
        &mut engine,
        target.clone(),
        json!({"noteEffects": {"bendPreset": null}}),
    )
    .unwrap();
    let info = inspect(&engine, target.clone());
    assert_eq!(info["notes"]["bendPreset"], Value::Null);
    set(
        &mut engine,
        target.clone(),
        json!({"noteEffects": {"bend": true}}),
    )
    .unwrap();
    assert_eq!(
        inspect(&engine, target.clone())["notes"]["bendPreset"],
        json!({"kind": "bend", "amount": 100})
    );
    // Undo goes back one step at a time.
    undo(&mut engine);
    assert_eq!(inspect(&engine, target)["notes"]["bendPreset"], Value::Null);
}

#[test]
fn bend_and_whammy_curves_are_set_and_read_as_points() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    assert_eq!(
        inspect(&engine, target.clone())["notes"]["bendPoints"],
        Value::Null
    );
    // Bend, release and bend again: no preset, four points.
    let points = json!([[0.0, 0.0], [25.0, 150.0], [50.0, 0.0], [75.0, 150.0]]);
    set(
        &mut engine,
        target.clone(),
        json!({"noteEffects": {"bendPoints": points}}),
    )
    .unwrap();
    let info = inspect(&engine, target.clone());
    assert_eq!(info["notes"]["bendPoints"], points);
    assert_eq!(info["notes"]["bendPreset"], json!({"kind": "custom"}));
    assert_eq!(info["notes"]["bend"], true);
    // The playback reads the same curve: up 3 semitones at a quarter of the note.
    let score = engine.document().score();
    let bent = score.tracks[0].staves[0].bars[0].voices[0]
        .beats
        .iter()
        .flat_map(|b| &b.notes)
        .find_map(|n| n.effects.bend)
        .unwrap();
    assert_eq!(
        bent.semitone_points(),
        vec![(0.0, 0.0), (0.25, 3.0), (0.5, 0.0), (0.75, 3.0)]
    );
    // Two points are a plain bend preset again.
    set(
        &mut engine,
        target.clone(),
        json!({"noteEffects": {"bendPoints": [[0, 0], [50, 100]]}}),
    )
    .unwrap();
    let info = inspect(&engine, target.clone());
    assert_eq!(
        info["notes"]["bendPoints"],
        json!([[0.0, 0.0], [50.0, 100.0]])
    );
    assert_eq!(
        info["notes"]["bendPreset"],
        json!({"kind": "bend", "amount": 100})
    );
    // Bad curves change nothing.
    for bad in [
        json!([[0, 0]]),
        json!([[0, 0], [50, 400]]),
        json!([[50, 0], [10, 100]]),
    ] {
        assert!(
            set(
                &mut engine,
                target.clone(),
                json!({"noteEffects": {"bendPoints": bad}}),
            )
            .is_err()
        );
    }
    // One undo step per change.
    undo(&mut engine);
    assert_eq!(
        inspect(&engine, target.clone())["notes"]["bendPoints"],
        points
    );
    set(
        &mut engine,
        target.clone(),
        json!({"noteEffects": {"bendPoints": null}}),
    )
    .unwrap();
    assert_eq!(inspect(&engine, target.clone())["notes"]["bend"], false);
    // The whammy bar takes points on the beat, below the pitch too.
    let dive = json!([[0.0, 0.0], [50.0, -250.0], [100.0, -100.0]]);
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"whammyPoints": dive}}),
    )
    .unwrap();
    let info = inspect(&engine, target.clone());
    assert_eq!(info["beats"]["whammyPoints"], dive);
    assert_eq!(info["beats"]["whammy"], json!({"kind": "custom"}));
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"whammyPoints": null}}),
    )
    .unwrap();
    assert_eq!(inspect(&engine, target)["beats"]["whammy"], Value::Null);
}

#[test]
fn whammy_presets_are_set_and_read_on_the_beat() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    assert_eq!(
        inspect(&engine, target.clone())["beats"]["whammy"],
        Value::Null
    );
    for (kind, amount) in [("dive", 100), ("dip", 150), ("hold", 50), ("release", 250)] {
        set(
            &mut engine,
            target.clone(),
            json!({"beatEffects": {"whammy": {"kind": kind, "amount": amount}}}),
        )
        .unwrap();
        assert_eq!(
            inspect(&engine, target.clone())["beats"]["whammy"],
            json!({"kind": kind, "amount": amount})
        );
    }
    // Dives go down.
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"whammy": {"kind": "dive", "amount": 200}}}),
    )
    .unwrap();
    let whammy = engine.document().score().tracks[0].staves[0].bars[0].voices[0].beats[0]
        .marks
        .whammy
        .unwrap();
    assert_eq!(whammy.destination.1, -200.0);
    assert!(
        set(
            &mut engine,
            target.clone(),
            json!({"beatEffects": {"whammy": {"kind": "dive", "amount": 25}}}),
        )
        .is_err()
    );
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"whammy": null}}),
    )
    .unwrap();
    assert_eq!(inspect(&engine, target)["beats"]["whammy"], Value::Null);
}

#[test]
fn pick_strokes_brushes_and_arpeggios_are_set_and_read_apart() {
    use model::StrokeKind;
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    for name in [
        "down",
        "up",
        "brushDown",
        "brushUp",
        "arpeggioDown",
        "arpeggioUp",
    ] {
        set(
            &mut engine,
            target.clone(),
            json!({"beatEffects": {"stroke": name}}),
        )
        .unwrap();
        assert_eq!(
            inspect(&engine, target.clone())["beats"]["stroke"],
            json!(name)
        );
    }
    // A brush set here has no length of its own: it is strummed at the natural speed.
    let first = |engine: &Engine| {
        engine.document().score().tracks[0].staves[0].bars[0].voices[0].beats[0]
            .stroke
            .unwrap()
    };
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"stroke": "brushDown"}}),
    )
    .unwrap();
    assert_eq!(
        first(&engine).kind,
        StrokeKind::Brush {
            length: Rational::ZERO
        }
    );
    assert!(
        set(
            &mut engine,
            target.clone(),
            json!({"beatEffects": {"stroke": "sideways"}}),
        )
        .is_err()
    );
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"stroke": null}}),
    )
    .unwrap();
    assert_eq!(inspect(&engine, target)["beats"]["stroke"], Value::Null);
}

#[test]
fn hairpins_are_set_read_and_taken_away() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    assert_eq!(
        inspect(&engine, target.clone())["beats"]["hairpin"],
        Value::Null
    );
    for name in ["crescendo", "decrescendo"] {
        set(
            &mut engine,
            target.clone(),
            json!({"beatEffects": {"hairpin": name}}),
        )
        .unwrap();
        assert_eq!(
            inspect(&engine, target.clone())["beats"]["hairpin"],
            json!(name)
        );
    }
    let beats = |engine: &Engine| {
        engine.document().score().tracks[0].staves[0].bars[0]
            .beats()
            .map(|b| b.marks.hairpin)
            .collect::<Vec<_>>()
    };
    assert!(
        beats(&engine)
            .iter()
            .all(|&h| h == Some(model::Hairpin::Decrescendo))
    );
    assert!(
        set(
            &mut engine,
            target.clone(),
            json!({"beatEffects": {"hairpin": "louder"}}),
        )
        .is_err()
    );
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"hairpin": null}}),
    )
    .unwrap();
    assert_eq!(inspect(&engine, target)["beats"]["hairpin"], Value::Null);
    assert!(beats(&engine).iter().all(Option::is_none));
}

// ---- Chords ---------------------------------------------------------------------------------

/// A cursor on the beat `index` of voice 0 of bar `bar` of the first staff.
fn cursor_at(engine: &Engine, bar: usize, index: usize) -> Value {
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

// ---- Lyrics ---------------------------------------------------------------------------------

#[test]
fn the_lyrics_text_joins_the_syllables_of_each_bar_into_words() {
    let engine = Engine::demo();
    let lyrics: Value = serde_json::from_str(&engine.lyrics_text()).unwrap();
    let list = lyrics.as_array().unwrap();
    assert!(!list.is_empty());
    let first = &list[0];
    assert_eq!(first["track"], 0);
    assert_eq!(first["line"], 0);
    let text = first["text"].as_str().unwrap();
    assert!(text.starts_with("Up "), "{text}");
    // No hyphen is left between the syllables of a word, and no line is empty.
    assert!(list.iter().all(|e| {
        let t = e["text"].as_str().unwrap();
        !t.is_empty() && !t.contains("- ") && !t.ends_with('-')
    }));
    // A word split over beats is joined: "ev-" "ery" reads "every".
    assert!(
        list.iter()
            .any(|e| e["text"].as_str().unwrap().contains("every")),
        "{lyrics}"
    );
}

#[test]
fn the_inspector_shows_the_lyrics_of_the_beat_and_the_first_syllable_gives_the_staff_a_lane() {
    use crate::edit::{CursorRef, EditCode, EditCommand};
    let mut engine = Engine::demo();
    // The demo's first guitar has lyrics from its third bar on; the second has none.
    let score = engine.document().score().clone();
    let staff = &score.tracks[1].staves[0];
    let beat = staff.bars[0].voices[0].beats[0].id;
    let target = json!({"cursor": {
        "staff": staff.id.to_string(),
        "bar": score.master_bars[0].id.to_string(),
        "voice": 0,
        "beat": beat.to_string(),
        "string": 255,
    }});
    let first = inspect(&engine, cursor_at(&engine, 2, 0));
    assert_eq!(first["beats"]["lyrics"][0], "Up");
    let info = inspect(&engine, target.clone());
    assert_eq!(info["beats"]["lyrics"], json!(["", "", "", "", ""]));
    assert_eq!(info["beats"]["sung"], true);

    let drawn = |engine: &Engine| {
        let model = engine
            .layout()
            .model_staves()
            .iter()
            .find(|s| s.id == staff.id)
            .unwrap();
        model.standard.unwrap()
    };
    assert_eq!(engine.layout().lanes()[drawn(&engine)].lyric_lines, 0);
    let cursor = CursorRef {
        staff: staff.id,
        bar: score.master_bars[0].id,
        voice: 0,
        beat: Some(beat),
        string: 255,
    };
    let mut command = EditCommand::new(EditCode::SetLyric, cursor);
    command.text = Some("Hel-".into());
    command.b = 1;
    engine.edit_v2(&command).unwrap();
    let info = inspect(&engine, target);
    assert_eq!(info["beats"]["lyrics"], json!(["Hel-", "", "", "", ""]));
    // The layout is rebuilt with a lane for the line.
    let lanes = engine.layout().lanes()[drawn(&engine)];
    assert_eq!(lanes.lyric_lines, 1);
    assert!(lanes.lyrics.is_some());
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

// ---- Automation lanes ---------------------------------------------------------------------------

fn lanes(engine: &Engine) -> Value {
    serde_json::from_str(&engine.automation()).unwrap()
}

#[test]
fn automation_lanes_are_read_and_written_as_json_with_one_undo_step_each() {
    let mut engine = Engine::demo();
    assert_eq!(lanes(&engine)["lanes"], json!([]));
    let track = score(&engine).tracks[0].id.to_string();
    let points = json!([
        {"bar": 1, "offset": [0, 1], "value": -12.0, "shape": "step"},
        {"bar": 0, "offset": [1, 4], "value": 0.0},
        {"bar": 0, "offset": [3, 4], "value": -3.0, "shape": "sCurve"},
    ]);
    engine
        .automation_set(
            &json!({"op": "add", "target": "trackVolume", "track": track, "points": points})
                .to_string(),
        )
        .unwrap();
    let read = lanes(&engine);
    let lane = &read["lanes"][0];
    assert_eq!(lane["target"], "trackVolume");
    assert_eq!(lane["track"], track.as_str());
    assert_eq!(lane["trackIndex"], 0);
    assert_eq!(
        (lane["min"].clone(), lane["max"].clone()),
        (json!(-60.0), json!(6.0))
    );
    // Ordered by position; the shape defaults to linear.
    let shapes: Vec<&str> = lane["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["shape"].as_str().unwrap())
        .collect();
    assert_eq!(shapes, ["linear", "sCurve", "step"]);
    assert_eq!(lane["points"][1]["offset"], json!([3, 4]));
    assert_eq!(lane["points"][2]["bar"], 1);
    let id = lane["id"].as_str().unwrap().to_string();
    let first = lane["points"][0]["id"].as_str().unwrap().to_string();

    // Set keeps the identity of a point that is given with its ID.
    engine
        .automation_set(
            &json!({"op": "set", "lane": id, "points": [
                {"id": first, "bar": 2, "offset": [1, 2], "value": 1.5, "shape": "exponential"}
            ]})
            .to_string(),
        )
        .unwrap();
    let read = lanes(&engine);
    assert_eq!(read["lanes"][0]["points"][0]["id"], first.as_str());
    assert_eq!(read["lanes"][0]["points"][0]["bar"], 2);
    // Put changes the lane of a target that has one, and adds one for a target that hasn't.
    engine
        .automation_set(
            &json!({"op": "put", "target": "trackVolume", "track": track, "points": []})
                .to_string(),
        )
        .unwrap();
    engine
        .automation_set(
            &json!({"op": "put", "target": "masterVolume",
                "points": [{"bar": 0, "offset": [0, 1], "value": -1.0}]})
            .to_string(),
        )
        .unwrap();
    let read = lanes(&engine);
    assert_eq!(read["lanes"].as_array().unwrap().len(), 2);
    assert_eq!(read["lanes"][0]["points"], json!([]));
    assert_eq!(read["lanes"][1]["target"], "masterVolume");
    assert_eq!(read["lanes"][1]["track"], Value::Null);

    // Every write is one step: undo takes them back one by one.
    undo(&mut engine);
    assert_eq!(lanes(&engine)["lanes"].as_array().unwrap().len(), 1);
    undo(&mut engine);
    assert_eq!(
        lanes(&engine)["lanes"][0]["points"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    undo(&mut engine);
    assert_eq!(
        lanes(&engine)["lanes"][0]["points"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    engine
        .automation_set(&json!({"op": "remove", "lane": id}).to_string())
        .unwrap();
    assert_eq!(lanes(&engine)["lanes"], json!([]));
    undo(&mut engine);
    assert_eq!(
        lanes(&engine)["lanes"][0]["points"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn bad_automation_requests_are_refused_and_change_nothing() {
    let mut engine = Engine::demo();
    let track = score(&engine).tracks[0].id.to_string();
    let before = engine.automation();
    let point = |value: f64, bar: u32, shape: &str| json!([{"bar": bar, "offset": [0, 1], "value": value, "shape": shape}]);
    let bad = [
        json!({"op": "add", "target": "trackVolume", "track": track, "points": point(9.0, 0, "linear")}),
        json!({"op": "add", "target": "trackPan", "track": track, "points": point(-1.5, 0, "linear")}),
        json!({"op": "add", "target": "trackVolume", "track": track, "points": point(0.0, 999, "linear")}),
        json!({"op": "add", "target": "trackVolume", "track": track, "points": point(0.0, 0, "wobble")}),
        json!({"op": "add", "target": "trackVolume", "points": []}),
        json!({"op": "add", "target": "reverb", "points": []}),
        json!({"op": "add", "target": "trackVolume", "track": "1.1", "points": []}),
        json!({"op": "set", "lane": "1.1", "points": []}),
        json!({"op": "remove", "lane": "1.1"}),
        json!({"op": "dance"}),
    ];
    for request in bad {
        assert!(
            engine.automation_set(&request.to_string()).is_err(),
            "{request}"
        );
        assert_eq!(engine.automation(), before, "{request}");
    }
    // A second lane for one target is refused.
    let add = json!({"op": "add", "target": "trackPan", "track": track, "points": []}).to_string();
    engine.automation_set(&add).unwrap();
    assert!(engine.automation_set(&add).is_err());
    assert_eq!(lanes(&engine)["lanes"].as_array().unwrap().len(), 1);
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
fn the_stylesheet_is_inspected_and_set_in_one_undo_step() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    let style = &inspect(&engine, target.clone())["stylesheet"];
    assert_eq!(style["paper"], "a4");
    assert_eq!(style["barNumbers"], true);
    assert_eq!(style["staffSize"], 7.0);
    assert_eq!(style["footerCenter"], "%PAGE%/%PAGES%");

    let update = set(
        &mut engine,
        target.clone(),
        json!({"stylesheet": {"hideTabRhythm": true, "hideDynamics": true, "hideTempo": true, "paper": "letter", "marginTop": 20}}),
    )
    .unwrap();
    // The switches change every column: a new view.
    assert_ne!(flags(&update) & FLAG_RESET, 0);
    let style = &inspect(&engine, target.clone())["stylesheet"];
    assert_eq!(style["hideTabRhythm"], true);
    assert_eq!(style["hideDynamics"], true);
    assert_eq!(style["hideTempo"], true);
    assert!(engine.layout().system_lanes().tempo.is_none());
    assert_eq!(style["paper"], "letter");
    assert_eq!(style["marginTop"], 20.0);
    undo(&mut engine);
    let style = &inspect(&engine, target.clone())["stylesheet"];
    assert_eq!(style["hideTabRhythm"], false);
    assert_eq!(style["paper"], "a4");

    // Unknown settings and wrong values are refused, and change nothing.
    for bad in [
        json!({"hideEverything": true}),
        json!({"staffSize": 40}),
        json!({"paper": "b9"}),
        json!({"barNumbers": "yes", "paper": "a3"}),
    ] {
        assert!(set(&mut engine, target.clone(), json!({ "stylesheet": bad })).is_err());
    }
    assert_eq!(inspect(&engine, target)["stylesheet"]["paper"], "a4");
}

#[test]
fn a_new_song_gets_the_users_default_stylesheet() {
    // A setting a later version saved, or a value out of range, is skipped.
    let engine = Engine::blank_with_stylesheet(
        "Guitar",
        Some(r#"{"barNumbers": false, "landscape": true, "unknown": 1, "staffSize": 99}"#),
    );
    let style = &engine.document().score().stylesheet;
    assert!(!style.switch(model::Switch::BarNumbers));
    assert!(style.landscape);
    assert_eq!(style.staff_size, 7.0);
    // Not JSON: Taktloft's defaults.
    let engine = Engine::blank_with_stylesheet("Guitar", Some("{"));
    assert!(
        engine
            .document()
            .score()
            .stylesheet
            .switch(model::Switch::BarNumbers)
    );
    // It is part of the song from the start: nothing to undo, nothing unsaved.
    assert!(!engine.is_dirty());
}

/// Quarter beats with one pitched note each (`None`: a rest).
fn quarters(pitches: &[Option<u8>]) -> Vec<model::Beat> {
    let id = model::Id {
        origin: 0,
        counter: 0,
    };
    pitches
        .iter()
        .map(|pitch| {
            let mut beat = model::Beat::rest(
                id,
                model::BeatProperties {
                    duration: model::Duration {
                        value: model::NoteValue::Quarter,
                        dots: 0,
                        tuplet: None,
                    },
                    grace: None,
                    dynamic: model::Dynamic::MF,
                    stroke: None,
                    marks: model::BeatMarks::default(),
                    chord: None,
                    lyrics: Vec::new(),
                },
            );
            if let Some(midi) = pitch {
                beat.notes.push(model::Note {
                    id,
                    pitch: NotePitch::Pitched { midi: *midi },
                    tied: false,
                    effects: model::NoteEffects::default(),
                });
            }
            beat
        })
        .collect()
}

fn fill_voice(
    engine: &mut Engine,
    track: usize,
    staff: usize,
    bar: usize,
    voice: u8,
    pitches: &[Option<u8>],
) {
    let score = engine.document().score();
    let voice = document::VoiceRef {
        staff: score.tracks[track].staves[staff].id,
        bar: score.master_bars[bar].id,
        voice,
    };
    engine
        .document
        .apply(document::Op::SetVoice {
            voice,
            beats: quarters(pitches),
        })
        .unwrap();
    let _ = engine.relayout();
}

/// The pitches of each voice of a bar of a staff: (slot, pitches per beat).
fn voices_of(score: &Score, track: usize, staff: usize, bar: usize) -> Vec<(u8, Vec<Vec<u8>>)> {
    score.tracks[track].staves[staff].bars[bar]
        .voices
        .iter()
        .map(|v| {
            let pitches = v
                .beats
                .iter()
                .map(|b| {
                    b.notes
                        .iter()
                        .map(|n| match n.pitch {
                            NotePitch::Pitched { midi } => midi,
                            _ => 0,
                        })
                        .collect()
                })
                .collect();
            (v.slot, pitches)
        })
        .collect()
}

/// Issue #141: the notation of a track, chosen in the Track tab.
#[test]
fn a_track_shows_the_notation_chosen_for_it() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    let info = inspect(&engine, target.clone());
    assert_eq!(
        info["track"]["notation"],
        json!({"standard": true, "tab": true})
    );
    let staves = engine.layout().staves().len();
    set(
        &mut engine,
        target.clone(),
        json!({"track": {"notation": {"standard": false, "tab": true}}}),
    )
    .unwrap();
    assert_eq!(score(&engine).tracks[0].notation, model::Notation::TAB_ONLY);
    let info = inspect(&engine, target.clone());
    assert_eq!(
        info["track"]["notation"],
        json!({"standard": false, "tab": true})
    );
    // The guitar lost its five-line staff.
    assert_eq!(engine.layout().staves().len(), staves - 1);
    undo(&mut engine);
    assert_eq!(
        score(&engine).tracks[0].notation,
        model::Notation::default()
    );
    assert_eq!(engine.layout().staves().len(), staves);
}

/// Issue #141: a grand staff is split off and merged back.
#[test]
fn a_grand_staff_can_be_merged_into_one_and_split_again() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target.clone(),
        json!({"addTrack": {"preset": "piano", "name": "Keys"}}),
    )
    .unwrap();
    let piano = score(&engine).tracks.len() - 1;
    let id = score(&engine).tracks[piano].id.to_string();
    // Bar 1: the right hand in voice 1, the left hand in voice 1 with the same rhythm.
    fill_voice(
        &mut engine,
        piano,
        0,
        0,
        0,
        &[Some(72), Some(74), None, Some(76)],
    );
    fill_voice(
        &mut engine,
        piano,
        1,
        0,
        0,
        &[Some(48), None, Some(50), Some(76)],
    );
    // Bar 2: the left hand's rhythm differs: it gets a voice of its own.
    fill_voice(
        &mut engine,
        piano,
        0,
        1,
        0,
        &[Some(72), Some(72), Some(72), Some(72)],
    );
    engine
        .document
        .apply(document::Op::SetVoice {
            voice: document::VoiceRef {
                staff: score(&engine).tracks[piano].staves[1].id,
                bar: score(&engine).master_bars[1].id,
                voice: 0,
            },
            beats: {
                let mut beats = quarters(&[Some(36), Some(38)]);
                for beat in &mut beats {
                    beat.duration.value = model::NoteValue::Half;
                }
                beats
            },
        })
        .unwrap();
    let before = score(&engine);

    // Merging bar 1 meets 76 twice: the left hand takes voice 2 there.
    set(
        &mut engine,
        target.clone(),
        json!({"track": {"track": id, "grandStaff": false}}),
    )
    .unwrap();
    let merged = score(&engine);
    assert_eq!(merged.tracks[piano].staves.len(), 1);
    assert_eq!(
        voices_of(&merged, piano, 0, 0),
        [
            (0, vec![vec![72], vec![74], vec![], vec![76]]),
            (1, vec![vec![48], vec![], vec![50], vec![76]]),
        ]
    );
    assert_eq!(
        voices_of(&merged, piano, 0, 1),
        [
            (0, vec![vec![72], vec![72], vec![72], vec![72]]),
            (1, vec![vec![36], vec![38]]),
        ]
    );
    let inspected = inspect(&engine, target.clone());
    assert_eq!(inspected["track"]["staves"].as_array().unwrap().len(), 1);
    // One undo step brings both staves back.
    undo(&mut engine);
    assert_eq!(score(&engine), before);

    // Without the clash the notes join the beats of the first staff.
    fill_voice(
        &mut engine,
        piano,
        1,
        0,
        0,
        &[Some(48), None, Some(50), Some(43)],
    );
    set(
        &mut engine,
        target.clone(),
        json!({"track": {"track": id, "grandStaff": false}}),
    )
    .unwrap();
    assert_eq!(
        voices_of(&score(&engine), piano, 0, 0),
        [(0, vec![vec![72, 48], vec![74], vec![50], vec![76, 43]])]
    );

    // Split: an empty second staff with a bass clef.
    set(
        &mut engine,
        target.clone(),
        json!({"track": {"track": id, "grandStaff": true}}),
    )
    .unwrap();
    let split = score(&engine);
    let staves = &split.tracks[piano].staves;
    assert_eq!(staves.len(), 2);
    assert!(
        staves[1]
            .bars
            .iter()
            .all(|b| b.clef == Clef::Bass && b.voices.is_empty())
    );
    // Splitting again changes nothing; a guitar gets no grand staff.
    set(
        &mut engine,
        target.clone(),
        json!({"track": {"track": id, "grandStaff": true}}),
    )
    .unwrap();
    assert_eq!(score(&engine).tracks[piano].staves.len(), 2);
    assert!(set(&mut engine, target, json!({"track": {"grandStaff": true}})).is_err());
}

/// Issue #141: a merge that doesn't fit into four voices changes nothing.
#[test]
fn staves_that_dont_fit_into_four_voices_are_not_merged() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target.clone(),
        json!({"addTrack": {"preset": "piano", "name": "Keys"}}),
    )
    .unwrap();
    let piano = score(&engine).tracks.len() - 1;
    let id = score(&engine).tracks[piano].id.to_string();
    for voice in 0..3 {
        fill_voice(
            &mut engine,
            piano,
            0,
            2,
            voice,
            &[Some(60 + voice), None, None, None],
        );
    }
    // The same notes as the first staff's: they can't join its beats.
    for voice in 0..2 {
        fill_voice(
            &mut engine,
            piano,
            1,
            2,
            voice,
            &[Some(60 + voice), None, None, None],
        );
    }
    let before = score(&engine);
    let result = set(
        &mut engine,
        target,
        json!({"track": {"track": id, "grandStaff": false}}),
    );
    match result {
        Err(Error::Rejected(crate::edit::Problem::CannotMerge, bar)) => assert_eq!(bar, "3"),
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(score(&engine), before);
}

/// A piano (two staves) added to the demo song; bar 1 of the right hand plays C5 D5 rest E5
/// with a C chord (C5 E5 G5) on the last beat. Returns the engine and the piano's index.
fn grand_staff() -> (Engine, usize) {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target,
        json!({"addTrack": {"preset": "piano", "name": "Keys"}}),
    )
    .unwrap();
    let piano = score(&engine).tracks.len() - 1;
    fill_voice(
        &mut engine,
        piano,
        0,
        0,
        0,
        &[Some(72), Some(74), None, Some(76)],
    );
    let staff = score(&engine).tracks[piano].staves[0].id;
    let bar = score(&engine).master_bars[0].id;
    let last = score(&engine).tracks[piano].staves[0].bars[0].voices[0].beats[3].id;
    for midi in [72, 79] {
        engine
            .document
            .apply(document::Op::AddNote {
                beat: document::BeatRef {
                    voice: document::VoiceRef {
                        staff,
                        bar,
                        voice: 0,
                    },
                    beat: last,
                },
                pitch: NotePitch::Pitched { midi },
            })
            .unwrap();
    }
    (engine, piano)
}

/// A cursor on beat `beat` of voice 1 in bar `bar` of staff `staff` of a track; `note`: the
/// k-th note of the beat (255: the whole beat).
fn staff_cursor(
    engine: &Engine,
    track: usize,
    staff: usize,
    bar: usize,
    beat: usize,
    note: u8,
) -> crate::edit::CursorRef {
    let score = engine.document().score();
    let staff = &score.tracks[track].staves[staff];
    crate::edit::CursorRef {
        staff: staff.id,
        bar: score.master_bars[bar].id,
        voice: 0,
        beat: Some(staff.bars[bar].voices[0].beats[beat].id),
        string: note,
    }
}

fn to_staff(engine: &mut Engine, at: crate::edit::CursorRef, down: bool) -> crate::edit::Outcome {
    let command = EditCommand {
        b: u8::from(down),
        ..EditCommand::new(EditCode::MoveToStaff, at)
    };
    engine.edit_v2_outcome(&command).unwrap().1
}

/// Issue #142: a note moves to the other staff of a grand staff and back, keeping its pitch
/// and ID; the cursor follows it.
#[test]
fn a_note_moves_between_the_staves_of_a_grand_staff() {
    let (mut engine, piano) = grand_staff();
    let before = score(&engine);
    let id = before.tracks[piano].staves[0].bars[0].voices[0].beats[1].notes[0].id;

    // D5 down into the empty left hand: it gets the right hand's rhythm, as rests.
    let outcome = {
        let at = staff_cursor(&engine, piano, 0, 0, 1, 255);
        to_staff(&mut engine, at, true)
    };
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let moved = score(&engine);
    assert_eq!(
        voices_of(&moved, piano, 0, 0),
        [(0, vec![vec![72], vec![], vec![], vec![76, 72, 79]])]
    );
    assert_eq!(
        voices_of(&moved, piano, 1, 0),
        [(0, vec![vec![], vec![74], vec![], vec![]])]
    );
    let lower = &moved.tracks[piano].staves[1];
    assert_eq!(lower.bars[0].voices[0].beats[1].notes[0].id, id);
    let cursor = outcome.cursor.unwrap();
    assert_eq!(cursor.staff, lower.id);
    assert_eq!(cursor.beat, Some(lower.bars[0].voices[0].beats[1].id));

    // One note of the chord (the k-th note under the cursor) joins the rest there.
    let outcome = {
        let at = staff_cursor(&engine, piano, 0, 0, 3, 1);
        to_staff(&mut engine, at, true)
    };
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    assert_eq!(
        voices_of(&score(&engine), piano, 1, 0),
        [(0, vec![vec![], vec![74], vec![], vec![72]])]
    );

    // Back up from the cursor where it went: into the rest the note left.
    to_staff(&mut engine, cursor, false);
    assert_eq!(
        voices_of(&score(&engine), piano, 0, 0),
        [(0, vec![vec![72], vec![74], vec![], vec![76, 79]])]
    );

    // Each move is one undo step.
    undo(&mut engine);
    undo(&mut engine);
    undo(&mut engine);
    assert_eq!(score(&engine), before);
}

/// Issue #142: a selection moves together; where the other staff has no room, or there is
/// no staff in that direction, nothing changes.
#[test]
fn moving_to_the_other_staff_needs_room_and_a_staff_there() {
    let (mut engine, piano) = grand_staff();
    let before = score(&engine);
    // No staff above the right hand, none on a guitar.
    let outcome = {
        let at = staff_cursor(&engine, piano, 0, 0, 0, 255);
        to_staff(&mut engine, at, false)
    };
    assert_eq!(outcome.problems[0].0, crate::edit::Problem::NoOtherStaff);
    let outcome = {
        let at = staff_cursor(&engine, 0, 0, 0, 0, 255);
        to_staff(&mut engine, at, true)
    };
    assert_eq!(outcome.problems[0].0, crate::edit::Problem::NoOtherStaff);
    assert_eq!(score(&engine), before);

    // The left hand's four voices all play halves: no beat at the time of a quarter.
    let lower = score(&engine).tracks[piano].staves[1].id;
    let bar = score(&engine).master_bars[0].id;
    for voice in 0..4 {
        let mut beats = quarters(&[Some(36 + voice), Some(38 + voice)]);
        for beat in &mut beats {
            beat.duration.value = model::NoteValue::Half;
        }
        engine
            .document
            .apply(document::Op::SetVoice {
                voice: document::VoiceRef {
                    staff: lower,
                    bar,
                    voice,
                },
                beats,
            })
            .unwrap();
    }
    let full = score(&engine);
    let outcome = {
        let at = staff_cursor(&engine, piano, 0, 0, 1, 255);
        to_staff(&mut engine, at, true)
    };
    assert_eq!(
        outcome.problems[0],
        (crate::edit::Problem::StaffHasNoRoom, "1".to_string())
    );
    assert_eq!(score(&engine), full);

    // A selection of the right hand's bar 2 moves into the empty bar 2 of the left hand.
    fill_voice(
        &mut engine,
        piano,
        0,
        1,
        0,
        &[Some(60), Some(62), Some(64), Some(65)],
    );
    let staff = score(&engine).tracks[piano].staves[0].id;
    let second = score(&engine).master_bars[1].id;
    let at = staff_cursor(&engine, piano, 0, 1, 0, 255);
    let mut command = EditCommand {
        b: 1,
        ..EditCommand::new(EditCode::MoveToStaff, at)
    };
    command.selection = Some(crate::edit::Selection {
        start_bar: second,
        start_beat: None,
        end_bar: second,
        end_beat: None,
        staves: vec![staff],
        voices: 1,
        pieces: None,
        notes: None,
        whole_bars: true,
    });
    let outcome = engine.edit_v2_outcome(&command).unwrap().1;
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let moved = score(&engine);
    assert_eq!(
        voices_of(&moved, piano, 1, 1),
        [(0, vec![vec![60], vec![62], vec![64], vec![65]])]
    );
    assert_eq!(
        voices_of(&moved, piano, 0, 1),
        [(0, vec![vec![], vec![], vec![], vec![]])]
    );
    // The moved bar is laid out on the lower staff.
    let _ = engine.relayout();
    assert_eq!(
        engine.layout().braces(),
        &[(
            engine.layout().staves().len() - 2,
            engine.layout().staves().len() - 1
        )]
    );
}

#[test]
fn the_move_to_staff_code_round_trips() {
    let code = EditCode::MoveToStaff;
    assert_eq!(EditCode::from_u8(code as u8), Some(code));
    let id = model::Id {
        origin: 1,
        counter: 2,
    };
    let command = EditCommand {
        b: 1,
        ..EditCommand::new(
            code,
            crate::edit::CursorRef {
                staff: id,
                bar: id,
                voice: 0,
                beat: Some(id),
                string: 255,
            },
        )
    };
    assert_eq!(
        crate::edit::decode_edit(&encode_edit(&command)),
        Some(command)
    );
}

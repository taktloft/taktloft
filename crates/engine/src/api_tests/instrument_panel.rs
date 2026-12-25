// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of what the instrument panel reads (#192).

use super::*;

fn notes(engine: &Engine, track: usize, first: usize, bars: usize) -> Value {
    let staff = engine.document().score().tracks[track].staves[0].id;
    let request = json!({"staff": staff.to_string(), "firstBar": first, "bars": bars});
    serde_json::from_str(&engine.instrument_notes(&request.to_string()).unwrap()).unwrap()
}

/// `(midi, string, fret)` of a beat's notes.
fn places(beat: &Value) -> Vec<(u64, u64, u64)> {
    let of = |note: &Value, key: &str| note[key].as_u64().unwrap();
    let notes = beat["notes"].as_array().unwrap().iter();
    let mut places: Vec<_> = notes
        .map(|n| (of(n, "midi"), of(n, "string"), of(n, "fret")))
        .collect();
    places.sort_unstable();
    places
}

#[test]
fn a_guitar_has_strings_and_notes_with_their_times() {
    let engine = Engine::demo();
    let answer = notes(&engine, 0, 4, 2);
    assert_eq!(answer["kind"], "fretted");
    assert_eq!(answer["tuning"], json!([40, 45, 50, 55, 59, 64]));
    assert_eq!(answer["pieces"], json!([]));
    let bars = answer["bars"].as_array().unwrap();
    assert_eq!(bars.len(), 2);
    assert_eq!(bars[0], json!({"index": 4, "start": 4.0, "key": 1}));
    assert_eq!(bars[1]["start"], 5.0);
    let beats = answer["beats"].as_array().unwrap();
    // G5: frets 3, 5 and 5 on the three low strings.
    assert_eq!(places(&beats[0]), [(43, 0, 3), (50, 1, 5), (55, 2, 5)]);
    assert_eq!(
        (&beats[0]["column"], &beats[0]["voice"]),
        (&json!(4), &json!(0))
    );
    assert_eq!(
        (&beats[0]["start"], &beats[0]["end"]),
        (&json!(4.0), &json!(4.125))
    );
    assert_eq!(beats[1]["start"], 4.125);
    let columns: Vec<_> = beats
        .iter()
        .map(|b| b["column"].as_u64().unwrap())
        .collect();
    assert!(columns.iter().all(|c| (4..6).contains(c)) && columns.contains(&5));
}

#[test]
fn bars_past_the_end_are_left_out() {
    let engine = Engine::demo();
    let count = engine.document().score().master_bars.len();
    let answer = notes(&engine, 0, count - 1, usize::MAX);
    assert_eq!(answer["bars"].as_array().unwrap().len(), 1);
    let answer = notes(&engine, 0, count, 4);
    assert_eq!(answer["bars"], json!([]));
    assert_eq!(answer["beats"], json!([]));
}

#[test]
fn a_capo_raises_the_pitch_and_not_the_fret() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    let staff = target["cursor"]["staff"].clone();
    let before = notes(&engine, 0, 4, 1);
    let capo = json!({"staff": staff, "fret": 2, "keep": "frets"});
    set(&mut engine, target, json!({"capo": capo})).unwrap();
    let after = notes(&engine, 0, 4, 1);
    assert_eq!(after["capo"], 2);
    assert_eq!(after["tuning"], before["tuning"]);
    assert_eq!(
        places(&after["beats"][0]),
        [(45, 0, 3), (52, 1, 5), (57, 2, 5)]
    );
}

#[test]
fn a_drum_track_has_its_kit_and_every_voice() {
    let engine = Engine::demo();
    let answer = notes(&engine, 3, 0, 1);
    assert_eq!(answer["kind"], "drums");
    assert_eq!(answer["tuning"], json!([]));
    assert_eq!(
        answer["pieces"][1],
        json!({"index": 1, "name": "Snare", "midi": 38, "line": 3})
    );
    let beats = answer["beats"].as_array().unwrap();
    let first: Vec<u64> = beats
        .iter()
        .filter(|b| b["start"] == 0.0)
        .flat_map(|b| b["notes"].as_array().unwrap())
        .map(|n| n["midi"].as_u64().unwrap())
        .collect();
    assert!(first.contains(&35), "the kick of voice 2: {first:?}");
    assert!(beats[0]["notes"][0]["string"].is_null());
    assert!(beats.iter().any(|b| b["voice"] == 0) && beats.iter().any(|b| b["voice"] == 1));
}

#[test]
fn a_simile_bar_plays_the_notes_of_the_bar_before() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 5);
    set(&mut engine, target, json!({"bar": {"simile": "single"}})).unwrap();
    let answer = notes(&engine, 0, 4, 2);
    let beats = answer["beats"].as_array().unwrap();
    let (written, repeated): (Vec<_>, Vec<_>) = beats.iter().partition(|b| b["column"] == 4);
    assert_eq!(written.len(), repeated.len());
    assert!(written.iter().all(|b| b["repeated"] == false));
    assert!(repeated.iter().all(|b| b["repeated"] == true));
    assert_eq!(repeated[0]["id"], written[0]["id"]);
    assert_ne!(repeated[0]["bar"], written[0]["bar"]);
    assert_eq!(repeated[0]["start"], 5.0);
}

/// Clefs (#177) and octave signs (#178) say how notes are written: the panel shows and enters
/// what sounds.
#[test]
fn clefs_and_octave_signs_change_nothing_in_the_panel() {
    let mut engine = Engine::demo();
    let before = notes(&engine, 0, 0, 2);
    let target = bars_selection(&engine, 0, 1);
    let clef = json!({"value": {"name": "bass", "octaves": 1}, "scope": "bar"});
    let written = json!({"clef": clef, "beatEffects": {"octave": "8va"}});
    set(&mut engine, target, written).unwrap();
    assert_eq!(notes(&engine, 0, 0, 2), before);

    // A key of the keyboard and a place on the fretboard, on a beat under the sign.
    let added = json!({"addTrack": {"instrument": "cello", "name": "Cello", "shortName": "Vc."}});
    let target = cursor_on(&engine, 0);
    set(&mut engine, target, added).unwrap();
    let score = engine.document().score();
    let cello = score
        .tracks
        .iter()
        .position(|t| t.name == "Cello")
        .unwrap();
    for (track, string, typed) in [(cello, 255, 60), (0, 5, 7)] {
        let enter = |engine: &mut Engine, a: u8| {
            let score = engine.document().score();
            let staff = &score.tracks[track].staves[0];
            let cursor = crate::edit::CursorRef {
                staff: staff.id,
                bar: score.master_bars[0].id,
                voice: 0,
                beat: staff.bars[0].beats().next().map(|b| b.id),
                string,
            };
            let command = EditCommand {
                a,
                ..EditCommand::new(EditCode::SetFret, cursor)
            };
            engine.edit(&encode_edit(&command)).unwrap();
            cursor
        };
        enter(&mut engine, typed);
        let staff = &engine.document().score().tracks[track].staves[0];
        let target = json!({"cursor": {
            "staff": staff.id.to_string(),
            "bar": engine.document().score().master_bars[0].id.to_string(),
            "voice": 0,
            "beat": staff.bars[0].beats().next().unwrap().id.to_string(),
            "string": string,
        }});
        let sign = json!({"beatEffects": {"octave": "15ma"}});
        set(&mut engine, target, sign).unwrap();
        enter(&mut engine, typed + 2);
        let shown = notes(&engine, track, 0, 1);
        let shown = shown["beats"][0]["notes"].as_array().unwrap();
        let midi = if track == cello { 62 } else { 64 + 9 };
        assert!(shown.iter().any(|n| n["midi"] == midi), "{shown:?}");
    }
}

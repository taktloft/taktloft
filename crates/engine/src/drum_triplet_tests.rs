// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Triplet beats in the drum grid, the whole grid in triplets, and tiles over several notes
//! (issue #338, points 8 and the owner's comments).

use model::{InstrumentKind, NotePitch};
use serde_json::{Value, json};
use timing::Rational;

use crate::edit::{EditCode, EditCommand, Problem, encode_edit};
use crate::{Engine, Error};

/// The demo kit's pieces: kick (voice 2 in the demo), snare (voice 1).
const KICK: u16 = 0;
const SNARE: u16 = 1;

fn r(n: i64, d: i64) -> Rational {
    Rational::new(n, d)
}

fn drums(engine: &Engine) -> (String, usize) {
    let score = engine.document().score();
    let (index, track) = score
        .tracks
        .iter()
        .enumerate()
        .find(|(_, t)| t.instrument.kind == InstrumentKind::Drums)
        .expect("the demo has drums");
    (track.id.to_string(), index)
}

fn bar_id(engine: &Engine, bar: usize) -> String {
    engine.document().score().master_bars[bar].id.to_string()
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

/// A beat for a voice: a hit of `piece` (or a rest) of `length`, as a triplet (3:2, or 6:4
/// as Guitar Pro writes 16th triplets) or straight.
fn beat(length: Rational, tuplet: Option<(u8, u8)>, piece: Option<u16>) -> model::Beat {
    let tuplet = tuplet.map(|(actual, normal)| model::Tuplet::new(actual, normal));
    let factor = tuplet.map_or(Rational::ONE, |t| {
        Rational::new(i64::from(t.actual), i64::from(t.normal))
    });
    let written = length * factor;
    let mut duration = model::Duration::decompose(written, None).unwrap()[0];
    assert_eq!(duration.length(), written, "one value");
    duration.tuplet = tuplet;
    let id = model::Id {
        origin: 0,
        counter: 0,
    };
    let mut beat = model::Beat::rest(
        id,
        model::BeatProperties {
            duration,
            grace: None,
            dynamic: model::Dynamic::MF,
            stroke: None,
            marks: model::BeatMarks::default(),
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
        },
    );
    if let Some(piece) = piece {
        beat.notes.push(model::Note {
            id,
            pitch: NotePitch::Drum { piece },
            tied: false,
            effects: model::NoteEffects::default(),
        });
    }
    beat
}

fn set_voice(engine: &mut Engine, track: usize, bar: usize, slot: u8, beats: Vec<model::Beat>) {
    let voice = document::VoiceRef {
        staff: engine.document().score().tracks[track].staves[0].id,
        bar: engine.document().score().master_bars[bar].id,
        voice: slot,
    };
    engine
        .document
        .apply(document::Op::SetVoice { voice, beats })
        .unwrap();
    let _ = engine.relayout();
}

/// Empties both voices of a bar of the drums (one whole-bar rest each).
fn empty_bar(engine: &mut Engine, track: usize, bar: usize) {
    for slot in [0, 1] {
        set_voice(engine, track, bar, slot, vec![beat(r(1, 1), None, None)]);
    }
}

/// A voice of a bar as "h1/4 r1/8 …": h a hit, r a rest, then its length.
fn layout(engine: &Engine, track: usize, bar: usize, slot: u8) -> String {
    engine.document().score().tracks[track].staves[0].bars[bar]
        .voices
        .iter()
        .find(|v| v.slot == slot)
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

fn grid(engine: &Engine, track: &str, step: [u32; 2], bars: usize) -> Value {
    let request = json!({"track": track, "firstBar": 0, "bars": bars, "step": step});
    serde_json::from_str(&engine.drum_grid(&request.to_string()).unwrap()).unwrap()
}

/// Sets or clears a hit of `piece` in bar `bar` on cell `index` of `step`.
fn hit(
    engine: &mut Engine,
    track: &str,
    bar: usize,
    piece: u16,
    step: [u32; 2],
    index: u32,
    hit: Value,
) -> Result<Vec<u8>, Error> {
    let request = json!({"track": track, "bar": bar_id(engine, bar), "step": step,
        "index": index, "piece": piece, "hit": hit});
    engine.drum_grid_set(&request.to_string())
}

fn mf() -> Value {
    json!({"dynamic": "mf"})
}

/// Divides beat `beat` of bar `bar` anew: 3, 6 or straight (0) in 16ths.
fn divide(
    engine: &mut Engine,
    track: &str,
    bar: usize,
    beat: u32,
    division: u8,
    straight: [u32; 2],
) -> Result<Vec<u8>, Error> {
    let request = json!({"track": track, "step": [1, 16], "hits": [],
        "beats": [{"bar": bar_id(engine, bar), "beat": beat, "division": division, "straight": straight}]});
    engine.drum_grid_write(&request.to_string())
}

fn is_triplet(engine: &Engine, track: usize, bar: usize, slot: u8) -> bool {
    engine.document().score().tracks[track].staves[0].bars[bar]
        .voices
        .iter()
        .find(|v| v.slot == slot)
        .is_some_and(|v| v.beats.iter().any(|b| b.duration.tuplet.is_some()))
}

#[test]
fn hits_in_a_triplet_beat_are_written_as_a_triplet_group() {
    let mut engine = Engine::demo();
    let (track, t) = drums(&engine);
    empty_bar(&mut engine, t, 0);
    // Beat 3 in eighth triplets (cells 6, 7, 8 of 1/12): its first hit alone is a quarter,
    // no triplet yet.
    hit(&mut engine, &track, 0, SNARE, [1, 12], 6, mf()).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "r1/2 h1/4 r1/4");
    // The second hit makes the group: each hit lasts to the next one in the group (point 7),
    // a triplet eighth and a triplet quarter.
    hit(&mut engine, &track, 0, SNARE, [1, 12], 7, mf()).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "r1/2 h1/12 h1/6 r1/4");
    let g = grid(&engine, &track, [1, 16], 1);
    assert_eq!(g["bars"][0]["division"], json!([0, 0, 3, 0]));
    let ats: Vec<&Value> = g["hits"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|h| h["voice"] == 0)
        .map(|h| &h["at"])
        .collect();
    assert_eq!(ats, [&json!([1, 2]), &json!([7, 12])]);
    // A triplet quarter and a triplet eighth.
    hit(&mut engine, &track, 0, SNARE, [1, 12], 7, Value::Null).unwrap();
    hit(&mut engine, &track, 0, SNARE, [1, 12], 8, mf()).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "r1/2 h1/6 h1/12 r1/4");
    // Clearing the first hit of the group leaves a triplet rest before the others.
    hit(&mut engine, &track, 0, SNARE, [1, 12], 6, Value::Null).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "r1/2 r1/6 h1/12 r1/4");
    // A hit before the group lasts up to it, not into it.
    hit(&mut engine, &track, 0, SNARE, [1, 16], 0, mf()).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "h1/2 r1/6 h1/12 r1/4");
    // And one after it starts after the group.
    hit(&mut engine, &track, 0, SNARE, [1, 16], 13, mf()).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "h1/2 r1/6 h1/12 r1/16 h3/16");
    // Every edit is one undo step.
    undo(&mut engine);
    assert_eq!(layout(&engine, t, 0, 0), "h1/2 r1/6 h1/12 r1/4");
}

#[test]
fn sixteenth_triplets_fill_their_beat_and_kicks_in_voice_2_too() {
    let mut engine = Engine::demo();
    let (track, t) = drums(&engine);
    empty_bar(&mut engine, t, 0);
    for index in [0, 1, 2] {
        hit(&mut engine, &track, 0, SNARE, [1, 24], index, mf()).unwrap();
    }
    assert_eq!(layout(&engine, t, 0, 0), "h1/24 h1/24 h1/6 r1/4 r1/2");
    // Kicks go into voice 2 (#312): a triplet group there, voice 1 stays.
    hit(&mut engine, &track, 0, KICK, [1, 12], 3, mf()).unwrap();
    hit(&mut engine, &track, 0, KICK, [1, 12], 5, mf()).unwrap();
    assert_eq!(layout(&engine, t, 0, 1), "r1/4 h1/6 h1/12 r1/2");
    assert_eq!(layout(&engine, t, 0, 0), "h1/24 h1/24 h1/6 r1/4 r1/2");
    let g = grid(&engine, &track, [1, 16], 1);
    assert_eq!(g["bars"][0]["division"], json!([6, 3, 0, 0]));
    hit(&mut engine, &track, 0, KICK, [1, 12], 5, Value::Null).unwrap();
    assert_eq!(layout(&engine, t, 0, 1), "r1/4 h1/4 r1/2");
}

#[test]
fn the_whole_grid_in_triplets_writes_triplet_groups_without_split_rests() {
    let mut engine = Engine::demo();
    let (track, t) = drums(&engine);
    empty_bar(&mut engine, t, 0);
    // The second 1/12 step of an empty bar: a triplet rest and a hit up to the beat's end
    // (it was `r1/12 h1/12 r2/3 r1/6` with the old split).
    hit(&mut engine, &track, 0, SNARE, [1, 12], 1, mf()).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "r1/12 h1/6 r1/4 r1/2");
    // The next beat's first and last cell.
    hit(&mut engine, &track, 0, SNARE, [1, 12], 3, mf()).unwrap();
    hit(&mut engine, &track, 0, SNARE, [1, 12], 5, mf()).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "r1/12 h1/6 h1/6 h1/12 r1/2");
    let fill: Rational = engine.document().score().tracks[t].staves[0].bars[0].voices[0]
        .beats
        .iter()
        .map(|b| b.bar_fill())
        .sum();
    assert_eq!(fill, Rational::ONE);
}

#[test]
fn switching_back_moves_hits_to_the_nearest_straight_cell_and_undo_restores_the_triplet() {
    let mut engine = Engine::demo();
    let (track, t) = drums(&engine);
    empty_bar(&mut engine, t, 0);
    for index in [6, 7, 8] {
        hit(&mut engine, &track, 0, SNARE, [1, 12], index, mf()).unwrap();
    }
    assert_eq!(layout(&engine, t, 0, 0), "r1/2 h1/12 h1/12 h1/12 r1/4");
    // Back to 16ths: the first stays, the others go to the "e" and the "a".
    divide(&mut engine, &track, 0, 2, 0, [1, 16]).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "r1/2 h1/16 h1/8 h1/16 r1/4");
    assert!(!is_triplet(&engine, t, 0, 0));
    let g = grid(&engine, &track, [1, 16], 1);
    assert_eq!(g["bars"][0]["division"], json!([0, 0, 1, 0]));
    // One undo step brings the triplet back.
    undo(&mut engine);
    assert_eq!(layout(&engine, t, 0, 0), "r1/2 h1/12 h1/12 h1/12 r1/4");
    // In eighths two hits would land on the "and": refused, nothing changes.
    let refused = divide(&mut engine, &track, 0, 2, 0, [1, 8]);
    assert!(matches!(
        refused,
        Err(Error::Rejected(Problem::HitsCollide, _))
    ));
    assert_eq!(layout(&engine, t, 0, 0), "r1/2 h1/12 h1/12 h1/12 r1/4");
    // Eighth triplets to 16th triplets: nothing moves, the group stays.
    divide(&mut engine, &track, 0, 2, 6, [1, 16]).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "r1/2 h1/12 h1/12 h1/12 r1/4");
}

#[test]
fn switching_straight_hits_to_a_triplet_moves_them_or_is_refused() {
    let mut engine = Engine::demo();
    let (track, t) = drums(&engine);
    empty_bar(&mut engine, t, 0);
    for index in [4, 7] {
        hit(&mut engine, &track, 0, SNARE, [1, 16], index, mf()).unwrap();
    }
    assert_eq!(layout(&engine, t, 0, 0), "r1/4 h3/16 h1/16 r1/2");
    // The "a" of 2 goes to the last triplet cell.
    divide(&mut engine, &track, 0, 1, 3, [1, 16]).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "r1/4 h1/6 h1/12 r1/2");
    undo(&mut engine);
    // Four 16ths don't fit three cells.
    for index in [5, 6] {
        hit(&mut engine, &track, 0, SNARE, [1, 16], index, mf()).unwrap();
    }
    let refused = divide(&mut engine, &track, 0, 1, 3, [1, 16]);
    assert!(matches!(
        refused,
        Err(Error::Rejected(Problem::HitsCollide, _))
    ));
    // An empty beat switched to a triplet writes nothing (the grid keeps it for the session).
    let before = layout(&engine, t, 0, 0);
    divide(&mut engine, &track, 0, 3, 3, [1, 16]).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), before);
}

/// A song like the owner's test file (issue #338, 2026-11-29): hi-hat 16ths, with one beat of
/// eighth triplets in the second bar; a quick 16th-triplet fill written by Guitar Pro (6:4)
/// in the third.
#[test]
fn one_triplet_beat_among_sixteenths_shows_as_a_triplet_beat() {
    let mut engine = Engine::demo();
    let (track, t) = drums(&engine);
    let sixteenths = |n| (0..n).map(|_| beat(r(1, 16), None, Some(SNARE)));
    for bar in 0..3 {
        empty_bar(&mut engine, t, bar);
        set_voice(&mut engine, t, bar, 0, sixteenths(16).collect());
    }
    let mut second: Vec<model::Beat> = sixteenths(8).collect();
    second.extend((0..3).map(|_| beat(r(1, 12), Some((3, 2)), Some(SNARE))));
    second.extend(sixteenths(4));
    set_voice(&mut engine, t, 1, 0, second);
    let mut third: Vec<model::Beat> = sixteenths(12).collect();
    third.extend((0..6).map(|_| beat(r(1, 24), Some((6, 4)), Some(SNARE))));
    set_voice(&mut engine, t, 2, 0, third);
    let g = grid(&engine, &track, [1, 16], 3);
    let division = |k: usize| g["bars"][k]["division"].clone();
    assert_eq!(division(0), json!([1, 1, 1, 1]));
    assert_eq!(division(1), json!([1, 1, 3, 1]));
    assert_eq!(division(2), json!([1, 1, 1, 6]));
    // Every hit is listed where it is; none is off the grid.
    assert_eq!(g["offGrid"], 0);
    let in_bar = |k: usize| {
        g["hits"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|h| h["bar"] == k && h["voice"] == 0)
            .count()
    };
    assert_eq!((in_bar(0), in_bar(1), in_bar(2)), (16, 15, 18));
    // A triplet's hits have no 16th step.
    assert!(
        g["hits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h["bar"] == 1 && h["at"] == json!([7, 12]) && h["step"].is_null())
    );
    // Writing into the imported triplet beat keeps it a triplet.
    let bar = 1;
    hit(&mut engine, &track, bar, SNARE, [1, 12], 7, Value::Null).unwrap();
    assert_eq!(
        layout(&engine, t, 1, 0),
        "h1/16 h1/16 h1/16 h1/16 h1/16 h1/16 h1/16 h1/16 h1/6 h1/12 h1/16 h1/16 h1/16 h1/16"
    );
}

#[test]
fn other_tuplets_stay_off_the_grid() {
    let mut engine = Engine::demo();
    let (track, t) = drums(&engine);
    empty_bar(&mut engine, t, 0);
    let mut beats: Vec<model::Beat> = (0..5)
        .map(|_| beat(r(1, 20), Some((5, 4)), Some(SNARE)))
        .collect();
    beats.extend([beat(r(3, 4), None, None)]);
    set_voice(&mut engine, t, 0, 0, beats);
    let g = grid(&engine, &track, [1, 16], 1);
    // Quintuplets aren't drawn on cells: all five are off the grid.
    assert_eq!(g["offGrid"], 5);
    assert_eq!(g["bars"][0]["division"][0], 1);
}

#[test]
fn a_tile_over_several_notes_is_cleared_whole_and_set_again_on_the_grid() {
    let mut engine = Engine::demo();
    let (track, t) = drums(&engine);
    empty_bar(&mut engine, t, 0);
    for index in [0, 1, 2, 3] {
        hit(&mut engine, &track, 0, SNARE, [1, 16], index, mf()).unwrap();
    }
    // Read on a 1/8 grid, nothing is lost: four notes, two under each eighth tile.
    let g = grid(&engine, &track, [1, 8], 1);
    let ats: Vec<Value> = g["hits"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|h| h["voice"] == 0)
        .map(|h| h["at"].clone())
        .collect();
    assert_eq!(
        ats,
        [json!([0, 1]), json!([1, 16]), json!([1, 8]), json!([3, 16])]
    );
    // Clearing the second eighth tile clears both 16ths under it, in one undo step.
    let request = json!({"track": track, "bar": bar_id(&engine, 0), "step": [1, 8], "index": 1,
        "piece": SNARE, "hit": null, "span": [1, 8]});
    engine.drum_grid_set(&request.to_string()).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "h1/16 h3/16 r1/4 r1/2");
    undo(&mut engine);
    assert_eq!(
        layout(&engine, t, 0, 0),
        "h1/16 h1/16 h1/16 h1/16 r1/4 r1/2"
    );
    engine.drum_grid_set(&request.to_string()).unwrap();
    // Setting it again follows the eighth grid.
    hit(&mut engine, &track, 0, SNARE, [1, 8], 1, mf()).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "h1/16 h1/16 h1/8 r1/4 r1/2");
    // A triplet under a straight tile is cleared whole too (a paste's write with a span).
    for index in [6, 7, 8] {
        hit(&mut engine, &track, 0, SNARE, [1, 12], index, mf()).unwrap();
    }
    let clear = json!({"track": track, "step": [1, 8], "hits": [
        {"bar": bar_id(&engine, 0), "index": 4, "piece": SNARE, "hit": null, "span": [1, 4]}]});
    engine.drum_grid_write(&clear.to_string()).unwrap();
    assert_eq!(layout(&engine, t, 0, 0), "h1/16 h1/16 h1/8 r1/4 r1/2");
    assert!(!is_triplet(&engine, t, 0, 0));
}

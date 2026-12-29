// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Polymeter editing through the inspector's API (plan §9): own meter for a track, changing
//! the local time signatures, taking it back, the problem a region can run into and its fix.

use document::{Op, VoiceRef};
use model::{
    Beat, BeatMarks, BeatProperties, Duration, Dynamic, Id, Note, NoteEffects, NotePitch,
    NoteValue, RegionProblem, Score,
};
use serde_json::{Value, json};
use timing::Rational;

use crate::edit::{CursorRef, EditCode, EditCommand, Problem, encode_edit};
use crate::protocol::FLAG_CURSOR;
use crate::{Engine, Error};

fn score(engine: &Engine) -> &Score {
    engine.document().score()
}

fn staff_id(engine: &Engine, track: usize) -> Id {
    score(engine).tracks[track].staves[0].id
}

fn target(engine: &Engine, track: usize, bar: Id) -> Value {
    json!({"cursor": {
        "staff": staff_id(engine, track).to_string(),
        "bar": bar.to_string(),
        "voice": 0,
        "beat": null,
        "string": 255,
    }})
}

fn selection(engine: &Engine, track: usize, first: usize, last: usize) -> Value {
    let score = score(engine);
    json!({"selection": {
        "startBar": score.master_bars[first].id.to_string(),
        "startBeat": null,
        "endBar": score.master_bars[last].id.to_string(),
        "endBeat": null,
        "staves": [staff_id(engine, track).to_string()],
        "voices": 15,
        "pieces": null,
        "wholeBars": true,
    }})
}

fn meter(engine: &mut Engine, target: Value, change: Value) -> Result<Vec<u8>, Error> {
    engine.inspect_set(&json!({"target": target, "set": {"meter": change}}).to_string())
}

fn inspect(engine: &Engine, target: Value) -> Value {
    serde_json::from_str(&engine.inspect(&target.to_string()).unwrap()).unwrap()
}

fn undo(engine: &mut Engine, track: usize, bar: Id) {
    let cursor = CursorRef {
        staff: staff_id(engine, track),
        bar,
        voice: 0,
        beat: None,
        string: 255,
    };
    engine
        .edit(&encode_edit(&EditCommand::new(EditCode::Undo, cursor)))
        .unwrap();
}

/// A change at the cursor in a bar of the first track.
fn meter_at(engine: &mut Engine, bar: Id, change: Value) -> Result<Vec<u8>, Error> {
    let target = target(engine, 0, bar);
    meter(engine, target, change)
}

fn rejected(result: Result<Vec<u8>, Error>) -> Problem {
    match result {
        Err(Error::Rejected(problem, _)) => problem,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn region_signatures(engine: &Engine, track: usize) -> Vec<(u8, u8)> {
    score(engine).tracks[track].staves[0]
        .regions
        .iter()
        .flat_map(|r| &r.bars)
        .map(|b| (b.time_signature.numerator, b.time_signature.denominator))
        .collect()
}

/// Every struck note (not a tie continuation) of the staff's first voice, as (onset from the
/// start of the song, pitch), in the order the staff is laid out.
fn struck_notes(engine: &Engine, track: usize) -> Vec<(Rational, NotePitch)> {
    let score = score(engine);
    let mut out = Vec::new();
    for bar in score.staff_timeline(&score.tracks[track].staves[0]) {
        let mut at = bar.start;
        for voice in bar.bar.voices.iter().filter(|v| v.slot == 0) {
            for beat in &voice.beats {
                out.extend(beat.notes.iter().filter(|n| !n.tied).map(|n| (at, n.pitch)));
                at += beat.bar_fill();
            }
        }
    }
    out
}

fn first_local_bar(engine: &Engine, track: usize) -> Id {
    score(engine).tracks[track].staves[0].regions[0].bars[0].id
}

#[test]
fn an_empty_region_in_7_8_over_two_4_4_bars_ends_with_a_short_bar() {
    let mut engine = Engine::blank("Guitar");
    let target = selection(&engine, 0, 0, 1);
    let update = meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [7, 8]}),
    )
    .unwrap();
    // The cursor goes to the first local bar.
    assert_ne!(
        u32::from_le_bytes(update[8..12].try_into().unwrap()) & FLAG_CURSOR,
        0
    );
    assert_eq!(region_signatures(&engine, 0), [(7, 8), (7, 8), (2, 8)]);
    let staff = &score(&engine).tracks[0].staves[0];
    assert!(score(&engine).region_problems(staff).is_empty());
    let local = first_local_bar(&engine, 0);
    let info = inspect(&engine, target_of(&engine, local));
    assert_eq!(info["meter"]["local"], true);
    assert_eq!(info["meter"]["region"]["firstBar"], 0);
    assert_eq!(info["meter"]["region"]["lastBar"], 1);
    assert_eq!(
        info["meter"]["region"]["signatures"],
        json!([[7, 8], [7, 8], [2, 8]])
    );
    assert_eq!(info["meter"]["region"]["problem"], Value::Null);
    undo(&mut engine, 0, local);
    assert!(score(&engine).tracks[0].staves[0].regions.is_empty());
}

fn target_of(engine: &Engine, bar: Id) -> Value {
    target(engine, 0, bar)
}

#[test]
fn creating_a_region_carries_the_notes_over_and_ties_what_crosses_a_new_bar_line() {
    let mut engine = Engine::demo();
    let before = struck_notes(&engine, 0);
    let original = score(&engine).tracks[0].staves[0].bars.clone();
    let history = score(&engine).clone();
    // Bars 3 and 4 (index 2, 3): 5/4 makes the line fall inside the dotted quarter of bar 4.
    let target = selection(&engine, 0, 2, 3);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [5, 4]}),
    )
    .unwrap();
    assert_eq!(region_signatures(&engine, 0), [(5, 4), (3, 4)]);
    let staff = &score(&engine).tracks[0].staves[0];
    assert!(score(&engine).region_problems(staff).is_empty());
    // The master bars under the region are empty, the notes are in the local bars, at the
    // same times.
    assert!(staff.bars[2].voices.iter().all(|v| v.beats.is_empty()));
    assert!(staff.bars[3].voices.iter().all(|v| v.beats.is_empty()));
    let region = &staff.regions[0];
    let first_notes: Vec<_> = struck_notes(&engine, 0)
        .into_iter()
        .filter(|(at, _)| *at >= Rational::new(2, 1))
        .collect();
    let wanted: Vec<_> = before
        .into_iter()
        .filter(|(at, _)| *at >= Rational::new(2, 1) && *at < Rational::new(4, 1))
        .collect();
    assert_eq!(&first_notes[..wanted.len()], &wanted[..]);
    // The beat across the line is two beats, the second one tied.
    let tied = region.bars[1].bar.voices[0].beats[0]
        .notes
        .iter()
        .all(|n| n.tied);
    assert!(tied, "{:?}", region.bars[1].bar.voices[0].beats[0]);
    // One undo step brings everything back.
    let local = region.bars[0].id;
    undo(&mut engine, 0, local);
    assert_eq!(score(&engine).tracks[0].staves[0].bars, original);
    assert!(score(&engine).tracks[0].staves[0].regions.is_empty());
    assert_eq!(score(&engine).master_bars, history.master_bars);
}

#[test]
fn a_region_can_be_taken_back_and_the_notes_return_to_the_master_bars() {
    let mut engine = Engine::demo();
    let before = struck_notes(&engine, 0);
    let target = selection(&engine, 0, 2, 3);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [5, 4]}),
    )
    .unwrap();
    let local = first_local_bar(&engine, 0);
    let update = meter_at(&mut engine, local, json!({"op": "remove"})).unwrap();
    assert_ne!(
        u32::from_le_bytes(update[8..12].try_into().unwrap()) & FLAG_CURSOR,
        0
    );
    let staff = &score(&engine).tracks[0].staves[0];
    assert!(staff.regions.is_empty());
    assert_eq!(struck_notes(&engine, 0), before);
    // Undo puts the region back with its notes.
    let master = score(&engine).master_bars[2].id;
    undo(&mut engine, 0, master);
    assert_eq!(region_signatures(&engine, 0), [(5, 4), (3, 4)]);
    assert!(
        score(&engine).tracks[0].staves[0].bars[2]
            .voices
            .iter()
            .all(|v| v.beats.is_empty())
    );
    assert_eq!(struck_notes(&engine, 0), before);
}

#[test]
fn the_signature_of_a_local_bar_changes_alone_or_until_the_next_change() {
    let mut engine = Engine::blank("Guitar");
    let target = selection(&engine, 0, 0, 3);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [7, 8]}),
    )
    .unwrap();
    // Four whole notes: four bars of 7/8 and 4/8 more.
    assert_eq!(
        region_signatures(&engine, 0),
        [(7, 8), (7, 8), (7, 8), (7, 8), (4, 8)]
    );
    let second = score(&engine).tracks[0].staves[0].regions[0].bars[1].id;
    meter_at(
        &mut engine,
        second,
        json!({"op": "setSignature", "timeSignature": [3, 4], "scope": "bar"}),
    )
    .unwrap();
    // 7/8 + 3/4 + 7/8 + 7/8 = 3.375 whole notes, and 5/8 is left.
    assert_eq!(
        region_signatures(&engine, 0),
        [(7, 8), (3, 4), (7, 8), (7, 8), (5, 8)]
    );
    let staff = &score(&engine).tracks[0].staves[0];
    assert!(score(&engine).region_problems(staff).is_empty());
    let second = score(&engine).tracks[0].staves[0].regions[0].bars[1].id;
    meter_at(
        &mut engine,
        second,
        json!({"op": "setSignature", "timeSignature": [5, 4], "scope": "untilNextChange"}),
    )
    .unwrap();
    // The bar after the change keeps its 7/8; the rest bar is made again.
    assert_eq!(
        region_signatures(&engine, 0),
        [(7, 8), (5, 4), (7, 8), (7, 8), (1, 8)]
    );
    let staff = &score(&engine).tracks[0].staves[0];
    assert!(score(&engine).region_problems(staff).is_empty());
}

#[test]
fn a_new_region_must_stay_in_one_section_and_clear_of_other_regions() {
    let mut engine = Engine::demo();
    let before = score(&engine).clone();
    // The demo's sections start at bars 9, 17 and 25 (index 8, 16, 24).
    let target = selection(&engine, 0, 6, 9);
    let problem = rejected(meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [7, 8]}),
    ));
    assert_eq!(problem, Problem::RegionSection);
    assert_eq!(score(&engine), &before);
    // Guitar 2 has a region over bars 17 to 23 already.
    let target = selection(&engine, 1, 18, 19);
    let problem = rejected(meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [7, 8]}),
    ));
    assert_eq!(problem, Problem::RegionExists);
    // And the inspector says so beforehand.
    let info = inspect(&engine, selection(&engine, 0, 6, 9));
    assert_eq!(
        info["meter"]["create"]["problem"],
        Problem::RegionSection as u32
    );
    // Nothing to change where there is no region.
    let target = target_of(&engine, score(&engine).master_bars[0].id);
    assert_eq!(
        rejected(meter(&mut engine, target, json!({"op": "remove"}))),
        Problem::NoRegion
    );
    assert_eq!(score(&engine), &before);
}

#[test]
fn totals_that_stop_matching_are_a_problem_with_a_fix() {
    let mut engine = Engine::blank("Guitar");
    let target = selection(&engine, 0, 0, 1);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [7, 8]}),
    )
    .unwrap();
    let local = first_local_bar(&engine, 0);
    // A collaborator makes the first master bar 3/4: 7/4 against 2 whole notes.
    engine
        .inspect_set(
            &json!({"target": target_of(&engine, local), "set": {"timeSignature": {"value": [3, 4], "scope": "bar"}}})
                .to_string(),
        )
        .unwrap();
    let staff = &score(&engine).tracks[0].staves[0];
    let problems = score(&engine).region_problems(staff);
    assert!(matches!(
        problems[0].1,
        RegionProblem::LengthMismatch { .. }
    ));
    let info = inspect(&engine, target_of(&engine, local));
    assert_eq!(info["meter"]["region"]["problem"]["kind"], "lengthMismatch");
    assert_eq!(info["meter"]["region"]["problem"]["master"], json!([7, 4]));
    assert_eq!(info["meter"]["region"]["problem"]["local"], json!([2, 1]));
    assert_eq!(info["meter"]["region"]["fixable"], true);
    // The layout shows it like an overfull bar, and the song still lays out.
    meter_at(&mut engine, local, json!({"op": "fix"})).unwrap();
    assert_eq!(region_signatures(&engine, 0), [(7, 8), (7, 8)]);
    let staff = &score(&engine).tracks[0].staves[0];
    assert!(score(&engine).region_problems(staff).is_empty());
    // Undo brings the problem back.
    let local = first_local_bar(&engine, 0);
    undo(&mut engine, 0, local);
    let staff = &score(&engine).tracks[0].staves[0];
    assert_eq!(score(&engine).region_problems(staff).len(), 1);
}

#[test]
fn bars_can_be_inserted_around_a_region_but_not_inside_it() {
    let mut engine = Engine::demo();
    let staff = staff_id(&engine, 1);
    // Guitar 2's region covers the master bars 17 to 23 (index 16 to 22).
    let bars = score(&engine).master_bars.len();
    let local = score(&engine).tracks[1].staves[0].regions[0].bars[0].id;
    let cursor = CursorRef {
        staff,
        bar: local,
        voice: 0,
        beat: None,
        string: 255,
    };
    // After a local bar means after the whole region.
    let mut command = EditCommand::new(EditCode::InsertBars, cursor);
    command.flags = crate::edit::FLAG_AFTER;
    let (_, outcome) = engine.edit_v2_outcome(&command).unwrap();
    assert!(outcome.problems.is_empty());
    assert_eq!(score(&engine).master_bars.len(), bars + 1);
    let staff = &score(&engine).tracks[1].staves[0];
    assert!(score(&engine).region_problems(staff).is_empty());
    // In front of a bar in the middle of it (from another track's point of view) is refused.
    let middle = CursorRef {
        staff: staff_id(&engine, 0),
        bar: score(&engine).master_bars[18].id,
        ..cursor
    };
    let (_, outcome) = engine
        .edit_v2_outcome(&EditCommand::new(EditCode::InsertBars, middle))
        .unwrap();
    assert_eq!(outcome.problems[0].0, Problem::RegionInside);
    // So is deleting only a part of it; deleting all of it takes the region along.
    let (_, outcome) = engine
        .edit_v2_outcome(&EditCommand::new(EditCode::DeleteBars, middle))
        .unwrap();
    assert_eq!(outcome.problems[0].0, Problem::RegionInside);
}

#[test]
fn the_drum_grid_shows_and_writes_the_local_bars_of_a_drum_track() {
    let mut engine = Engine::demo();
    let track = score(&engine).tracks[3].id.to_string();
    let target = selection(&engine, 3, 0, 1);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [7, 8]}),
    )
    .unwrap();
    let grid = |engine: &Engine| -> Value {
        serde_json::from_str(
            &engine
                .drum_grid(
                    &json!({"track": track, "voice": 0, "firstBar": 0, "bars": 4, "step": [1, 16]})
                        .to_string(),
                )
                .unwrap(),
        )
        .unwrap()
    };
    let before = grid(&engine);
    // Three local bars (7/8, 7/8, 2/8) instead of two master bars, then bars 3 and 4.
    let bars = before["bars"].as_array().unwrap();
    assert_eq!(bars.len(), 5);
    assert_eq!(bars[0]["timeSignature"], json!([7, 8]));
    assert_eq!(bars[0]["steps"], 14);
    assert_eq!(bars[0]["local"], true);
    assert_eq!(bars[2]["steps"], 4);
    assert_eq!(bars[3]["local"], false);
    assert!(!before["hits"].as_array().unwrap().is_empty());
    // A hit in the middle of a local bar.
    let hits_in_second = |grid: &Value| {
        grid["hits"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|h| h["bar"] == 1)
            .count()
    };
    let count = hits_in_second(&before);
    engine
        .drum_grid_set(
            &json!({"track": track, "voice": 0, "bar": bars[1]["id"], "step": [1, 16], "index": 13, "piece": 1,
                "hit": {"dynamic": "mf", "accent": false}})
            .to_string(),
        )
        .unwrap();
    let after = grid(&engine);
    assert_eq!(hits_in_second(&after), count + 1);
}

/// Notes (not tie continuations) in all voices of a staff's timeline.
fn all_struck(engine: &Engine, track: usize) -> usize {
    let score = score(engine);
    score
        .staff_timeline(&score.tracks[track].staves[0])
        .iter()
        .flat_map(|b| b.bar.voices.iter().flat_map(|v| &v.beats))
        .flat_map(|beat| &beat.notes)
        .filter(|n| !n.tied)
        .count()
}

#[test]
fn copy_and_paste_work_in_time_across_regions() {
    let mut engine = Engine::demo();
    let guitar2 = staff_id(&engine, 1);
    let master = |engine: &Engine, i: usize| score(engine).master_bars[i].id;
    // Copy two whole bars of guitar 1 (4/4), paste them over the first local bars of
    // guitar 2's 7/8 region: pasting works by time, so what doesn't fit the bar line is split.
    let selection = crate::edit::Selection {
        start_bar: master(&engine, 0),
        start_beat: None,
        end_bar: master(&engine, 1),
        end_beat: None,
        staves: vec![staff_id(&engine, 0)],
        voices: 15,
        pieces: None,
        notes: None,
        whole_bars: true,
        whole_tracks: false,
    };
    let mut bytes = Vec::new();
    crate::edit::encode_selection(&selection, &mut bytes);
    engine.copy(&bytes).unwrap();
    let local = score(&engine).tracks[1].staves[0].regions[0].bars[0].id;
    let cursor = CursorRef {
        staff: guitar2,
        bar: local,
        voice: 0,
        beat: None,
        string: 255,
    };
    let before = all_struck(&engine, 1);
    let (_, outcome) = engine
        .edit_v2_outcome(&EditCommand::new(EditCode::Paste, cursor))
        .unwrap();
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    assert!(all_struck(&engine, 1) > before);
    let staff = &score(&engine).tracks[1].staves[0];
    assert!(score(&engine).region_problems(staff).is_empty());
    // And a selection that starts inside the region copies out of it.
    let selection = crate::edit::Selection {
        start_bar: local,
        end_bar: score(&engine).tracks[1].staves[0].regions[0].bars[1].id,
        staves: vec![guitar2],
        ..selection
    };
    let mut bytes = Vec::new();
    crate::edit::encode_selection(&selection, &mut bytes);
    engine.copy(&bytes).unwrap();
    let at = CursorRef {
        bar: master(&engine, 4),
        ..cursor
    };
    let (_, outcome) = engine
        .edit_v2_outcome(&EditCommand::new(EditCode::Paste, at))
        .unwrap();
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
}

#[test]
fn notes_are_typed_into_a_local_bar_and_the_cursor_stays_in_it() {
    let mut engine = Engine::blank("Guitar");
    let target = selection(&engine, 0, 0, 1);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [7, 8]}),
    )
    .unwrap();
    let local = first_local_bar(&engine, 0);
    let cursor = CursorRef {
        staff: staff_id(&engine, 0),
        bar: local,
        voice: 0,
        beat: None,
        string: 0,
    };
    let command = EditCommand {
        a: 5,
        ..EditCommand::new(EditCode::SetFret, cursor)
    };
    let (_, outcome) = engine.edit_v2_outcome(&command).unwrap();
    assert!(outcome.problems.is_empty());
    let moved = outcome.cursor.unwrap();
    assert_eq!(moved.bar, local);
    let staff = &score(&engine).tracks[0].staves[0];
    let region = &staff.regions[0];
    assert_eq!(region.bars[0].bar.voices[0].beats.len(), 1);
    assert!(staff.bars[0].voices.iter().all(|v| v.beats.is_empty()));
    // The beat is on the local bar's fret 5.
    assert!(matches!(
        region.bars[0].bar.voices[0].beats[0].notes[0].pitch,
        NotePitch::Fretted { fret: 5, .. }
    ));
}

/// What a beat of a test song is: a rest or a note on fret `.0` (tied or not), with a lyric.
#[derive(Clone, Copy)]
struct Spec {
    value: NoteValue,
    dots: u8,
    note: Option<(u8, bool)>,
    lyric: &'static str,
}

fn plain(value: NoteValue, dots: u8, note: Option<(u8, bool)>) -> Spec {
    Spec {
        value,
        dots,
        note,
        lyric: "",
    }
}

/// Writes the beats of voice 0 of a bar of the first track.
fn put(engine: &mut Engine, bar: usize, specs: &[Spec]) {
    let staff = staff_id(engine, 0);
    let bar = score(engine).master_bars[bar].id;
    let none = Id {
        origin: 0,
        counter: 0,
    };
    let beats = specs
        .iter()
        .map(|s| {
            let mut beat = Beat::rest(
                none,
                BeatProperties {
                    duration: Duration {
                        value: s.value,
                        dots: s.dots,
                        tuplet: None,
                    },
                    grace: None,
                    dynamic: Dynamic::MF,
                    stroke: None,
                    marks: BeatMarks::default(),
                    chord: None,
                    lyrics: if s.lyric.is_empty() {
                        Vec::new()
                    } else {
                        vec![s.lyric.to_string()]
                    },
                    text: String::new(),
                },
            );
            if let Some((fret, tied)) = s.note {
                beat.notes.push(Note {
                    id: none,
                    pitch: NotePitch::Fretted { string: 2, fret },
                    tied,
                    effects: NoteEffects::default(),
                });
            }
            beat
        })
        .collect();
    let voice = VoiceRef {
        staff,
        bar,
        voice: 0,
    };
    engine
        .document
        .apply(Op::SetVoice { voice, beats })
        .unwrap();
}

/// The beats of voice 0 of all bars of the first track, in order, as (length, fret or rest,
/// tied, lyric).
type Shape = Vec<(Rational, Option<u8>, bool, String)>;

fn shape(engine: &Engine) -> Shape {
    let score = score(engine);
    let mut out = Vec::new();
    for bar in score.staff_timeline(&score.tracks[0].staves[0]) {
        for voice in bar.bar.voices.iter().filter(|v| v.slot == 0) {
            for beat in &voice.beats {
                let (fret, tied) = match beat.notes.first() {
                    Some(n) => match n.pitch {
                        NotePitch::Fretted { fret, .. } => (Some(fret), n.tied),
                        _ => unreachable!(),
                    },
                    None => (None, false),
                };
                let lyric = beat.lyrics.first().cloned().unwrap_or_default();
                out.push((beat.duration.length(), fret, tied, lyric));
            }
        }
    }
    out
}

fn song_in_4_4(engine: &mut Engine) {
    use NoteValue::{Half, Quarter};
    put(
        engine,
        0,
        &[
            plain(Quarter, 0, Some((1, false))),
            plain(Half, 0, Some((3, false))),
            plain(Quarter, 0, None),
        ],
    );
    put(
        engine,
        1,
        &[plain(Half, 1, Some((5, false))), plain(Quarter, 0, None)],
    );
}

#[test]
fn a_region_taken_away_again_joins_the_notes_it_split() {
    let mut engine = Engine::blank("Guitar");
    song_in_4_4(&mut engine);
    let original = shape(&engine);
    let target = selection(&engine, 0, 0, 1);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [3, 4]}),
    )
    .unwrap();
    // The half note over the first new bar line and the dotted half over the second are cut.
    let split = shape(&engine);
    assert!(split.len() > original.len());
    assert!(split.iter().any(|b| b.2));
    let local = first_local_bar(&engine, 0);
    meter_at(&mut engine, local, json!({"op": "remove"})).unwrap();
    assert_eq!(shape(&engine), original);
    // Taking it away is one undo step.
    let master = score(&engine).master_bars[0].id;
    undo(&mut engine, 0, master);
    assert_eq!(shape(&engine), split);
}

#[test]
fn changing_the_signature_back_joins_the_notes_too() {
    let mut engine = Engine::blank("Guitar");
    song_in_4_4(&mut engine);
    let original = shape(&engine);
    let target = selection(&engine, 0, 0, 1);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [3, 4]}),
    )
    .unwrap();
    let local = first_local_bar(&engine, 0);
    meter_at(
        &mut engine,
        local,
        json!({"op": "setSignature", "timeSignature": [4, 4], "scope": "untilNextChange"}),
    )
    .unwrap();
    assert_eq!(region_signatures(&engine, 0), [(4, 4), (4, 4)]);
    assert_eq!(shape(&engine), original);
}

#[test]
fn a_whole_note_cut_by_7_8_is_whole_again() {
    use NoteValue::Whole;
    let mut engine = Engine::blank("Guitar");
    put(&mut engine, 0, &[plain(Whole, 0, Some((7, false)))]);
    let original = shape(&engine);
    let target = selection(&engine, 0, 0, 1);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [7, 8]}),
    )
    .unwrap();
    assert!(shape(&engine).len() > 2);
    let local = first_local_bar(&engine, 0);
    meter_at(&mut engine, local, json!({"op": "remove"})).unwrap();
    assert_eq!(shape(&engine), original);
}

#[test]
fn a_lyric_or_a_note_of_its_own_on_the_continuation_stops_the_join() {
    use NoteValue::{Half, Quarter};
    let mut engine = Engine::blank("Guitar");
    // Two tied quarters with a syllable on the second, and a half after a struck quarter
    // that is not tied.
    put(
        &mut engine,
        0,
        &[
            plain(Quarter, 0, Some((2, false))),
            Spec {
                lyric: "la",
                ..plain(Quarter, 0, Some((2, true)))
            },
            plain(Quarter, 0, Some((4, false))),
            plain(Quarter, 0, Some((4, false))),
        ],
    );
    put(
        &mut engine,
        1,
        &[
            plain(Half, 0, Some((6, false))),
            plain(Half, 0, Some((6, false))),
        ],
    );
    let original = shape(&engine);
    let target = selection(&engine, 0, 0, 1);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [3, 4]}),
    )
    .unwrap();
    let local = first_local_bar(&engine, 0);
    meter_at(&mut engine, local, json!({"op": "remove"})).unwrap();
    assert_eq!(shape(&engine), original);
}

#[test]
fn consecutive_rests_are_joined_and_tuplets_stay() {
    use NoteValue::{Eighth, Quarter};
    let mut engine = Engine::blank("Guitar");
    put(
        &mut engine,
        0,
        &[
            plain(Quarter, 0, None),
            plain(Quarter, 0, None),
            plain(Quarter, 0, Some((3, false))),
            plain(Eighth, 0, None),
            plain(Eighth, 0, None),
        ],
    );
    let target = selection(&engine, 0, 0, 1);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [5, 8]}),
    )
    .unwrap();
    let local = first_local_bar(&engine, 0);
    meter_at(&mut engine, local, json!({"op": "remove"})).unwrap();
    let lengths: Vec<_> = shape(&engine).into_iter().map(|b| (b.0, b.1)).collect();
    // The two quarter rests are a half rest; the eighth rests a quarter rest.
    assert_eq!(
        &lengths[..3],
        [
            (Rational::new(1, 2), None),
            (Rational::new(1, 4), Some(3)),
            (Rational::new(1, 4), None)
        ]
    );
}

#[test]
fn rests_join_only_where_they_do_not_hide_the_beat() {
    use NoteValue::Quarter;
    let mut engine = Engine::blank("Guitar");
    // Rests on beats 2-3 stay two quarters; on beats 3-4 they are a half rest.
    put(
        &mut engine,
        0,
        &[
            plain(Quarter, 0, Some((1, false))),
            plain(Quarter, 0, None),
            plain(Quarter, 0, None),
            plain(Quarter, 0, Some((1, false))),
        ],
    );
    put(
        &mut engine,
        1,
        &[
            plain(Quarter, 0, Some((1, false))),
            plain(Quarter, 0, Some((1, false))),
            plain(Quarter, 0, None),
            plain(Quarter, 0, None),
        ],
    );
    let target = selection(&engine, 0, 0, 1);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [4, 4]}),
    )
    .unwrap();
    let lengths: Vec<_> = shape(&engine).into_iter().map(|b| b.0).collect();
    let q = Rational::new(1, 4);
    assert_eq!(&lengths[..4], [q; 4]);
    assert_eq!(&lengths[4..], [q, q, Rational::new(1, 2)]);
}

#[test]
fn a_dotted_half_cut_by_3_4_comes_back_dotted() {
    use NoteValue::{Half, Quarter};
    let mut engine = Engine::blank("Guitar");
    put(
        &mut engine,
        0,
        &[
            plain(Quarter, 0, Some((1, false))),
            plain(Half, 1, Some((4, false))),
        ],
    );
    let original = shape(&engine);
    let target = selection(&engine, 0, 0, 1);
    meter(
        &mut engine,
        target,
        json!({"op": "create", "timeSignature": [3, 4]}),
    )
    .unwrap();
    assert!(shape(&engine).iter().any(|b| b.2));
    let local = first_local_bar(&engine, 0);
    meter_at(&mut engine, local, json!({"op": "remove"})).unwrap();
    assert_eq!(shape(&engine), original);
}

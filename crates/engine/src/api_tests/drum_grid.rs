// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the drum grid.

use super::*;

use super::bars::set_bar;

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

fn empty_hands() -> (Engine, String, usize) {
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
                    text: String::new(),
                },
            )
        })
        .collect();
    doc.apply(document::Op::SetVoice { voice, beats }).unwrap();
    let _ = engine.relayout();
    (engine, track, track_index)
}

#[test]
fn writing_and_clearing_the_extended_resolutions_preserves_the_bar() {
    for d in [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96] {
        let (mut engine, track, idx) = empty_hands();
        let index = u32::from(d > 1);
        set_hit(
            &mut engine,
            &track,
            [1, d],
            index,
            json!({"dynamic":"mf","accent":false}),
        );
        let read = grid(&engine, &track, [1, d]);
        let hit = read["hits"]
            .as_array()
            .unwrap()
            .iter()
            .find(|h| h["voice"] == 0)
            .unwrap();
        assert_eq!(hit["step"], index, "1/{d}");
        assert_eq!(fill(&engine, idx, 0), Rational::ONE, "1/{d}");
        set_hit(&mut engine, &track, [1, d], index, Value::Null);
        let cleared = grid(&engine, &track, [1, d]);
        assert!(
            !cleared["hits"]
                .as_array()
                .unwrap()
                .iter()
                .any(|h| h["voice"] == 0),
            "1/{d}"
        );
        assert_eq!(fill(&engine, idx, 0), Rational::ONE, "1/{d}");
    }
}

#[test]
fn a_hit_on_an_empty_step_splits_the_rest_and_clearing_it_joins_the_rests_again() {
    let (mut engine, track, track_index) = empty_hands();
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
            text: String::new(),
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

/// A hit with a span is for an empty tile (issue #897): what the song has decides, not what the
/// grid still shows.
#[test]
fn a_fill_leaves_the_hits_that_are_there() {
    let mut engine = Engine::demo();
    let (track, _) = drum_track(&engine);
    let bar = engine.document().score().master_bars[0].id.to_string();
    // A sound the kit lacks, so the bar has none of it; it joins with the first hit.
    let item = |step: [u32; 2], index: u32, level: &str, span: Option<[u32; 2]>| {
        json!({"track": track, "bar": bar, "step": step, "index": index, "piece": 0, "midi": 51,
            "hit": {"dynamic": level}, "span": span})
    };
    let rides = |engine: &Engine| -> Vec<(u64, String)> {
        let g = grid(engine, &track, [1, 16]);
        let mut found: Vec<(u64, String)> = g["hits"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|h| {
                let piece = usize::try_from(h["piece"].as_u64().unwrap()).unwrap();
                h["bar"] == 0 && g["pieces"][piece]["midi"] == 51
            })
            .map(|h| {
                let at = h["step"].as_u64().unwrap();
                (at, h["dynamic"].as_str().unwrap().to_owned())
            })
            .collect();
        found.sort();
        found
    };
    let want = |list: &[(u64, &str)]| -> Vec<(u64, String)> {
        list.iter().map(|&(at, l)| (at, l.to_owned())).collect()
    };
    let first = item([1, 16], 3, "p", None);
    engine.drum_grid_set(&first.to_string()).unwrap();
    assert_eq!(rides(&engine), want(&[(3, "p")]));

    // Eighth tiles: the second has the hit, off its start.
    let tile = |index| item([1, 8], index, "f", Some([1, 8]));
    let fill = json!({"track": track, "step": [1, 8], "hits": [tile(0), tile(1), tile(2)]});
    engine.drum_grid_write(&fill.to_string()).unwrap();
    assert_eq!(rides(&engine), want(&[(0, "f"), (3, "p"), (4, "f")]));
    undo(&mut engine);
    assert_eq!(rides(&engine), want(&[(3, "p")]));

    // The same for a single one; without a span the hit is set as ever.
    engine.drum_grid_set(&tile(1).to_string()).unwrap();
    assert_eq!(rides(&engine), want(&[(3, "p")]));
    engine.drum_grid_set(&tile(2).to_string()).unwrap();
    assert_eq!(rides(&engine), want(&[(3, "p"), (4, "f")]));
    let louder = item([1, 16], 3, "ff", None);
    engine.drum_grid_set(&louder.to_string()).unwrap();
    assert_eq!(rides(&engine), want(&[(3, "ff"), (4, "f")]));
}

/// The grid may have been read before the kit changed (issue #890).
#[test]
fn a_hit_goes_to_its_sound_whatever_number_the_kit_gives_it_by_now() {
    let mut engine = Engine::demo();
    let (track, track_index) = drum_track(&engine);
    let kit = engine_kit(&engine, track_index);
    let bar = engine.document().score().master_bars[0].id.to_string();
    let gone = kit.len();
    let one = |index: u32, piece: usize, midi: Option<u8>, hit: Value| {
        json!({"track": track, "bar": bar, "step": [1, 16], "index": index, "piece": piece,
            "midi": midi, "hit": hit})
    };
    let several = |item: &Value, whole: bool| {
        json!({"track": track, "step": [1, 16], "hits": [item], "whole": whole}).to_string()
    };
    let mf = json!({"dynamic": "mf"});
    let sounds = |engine: &Engine, index: u64| -> Vec<u64> {
        let g = grid(engine, &track, [1, 16]);
        let hits = g["hits"].as_array().unwrap();
        let mut midis: Vec<u64> = hits
            .iter()
            .filter(|h| h["bar"] == 0 && h["step"] == index)
            .map(|h| {
                let piece = usize::try_from(h["piece"].as_u64().unwrap()).unwrap();
                g["pieces"][piece]["midi"].as_u64().unwrap()
            })
            .collect();
        midis.sort_unstable();
        midis
    };
    let before = sounds(&engine, 1);
    let with = |midi: u64| {
        let mut all = before.clone();
        all.push(midi);
        all.sort_unstable();
        all
    };

    // A number the kit doesn't have: refused, or left out of several.
    let bad = one(1, gone, None, mf.clone());
    assert!(engine.drum_grid_set(&bad.to_string()).is_err());
    assert!(engine.drum_grid_write(&several(&bad, true)).is_err());
    engine.drum_grid_write(&several(&bad, false)).unwrap();
    assert_eq!(sounds(&engine, 1), before);

    // The sound left the kit: it joins it again. Another one has its number: it isn't hit.
    for (piece, midi) in [(gone, 47), (0, 47), (0, 38)] {
        let item = one(1, piece, Some(midi), mf.clone());
        engine.drum_grid_set(&item.to_string()).unwrap();
        assert_eq!(sounds(&engine, 1), with(u64::from(midi)));
        undo(&mut engine);
        assert_eq!(engine_kit(&engine, track_index), kit);
        engine.drum_grid_write(&several(&item, true)).unwrap();
        assert_eq!(sounds(&engine, 1), with(u64::from(midi)));
        undo(&mut engine);
        assert_eq!(engine_kit(&engine, track_index), kit);
    }
    // Several hits of a sound that has gone: all are written, and it joins the kit once.
    let hits: Vec<Value> = [1, 3, 5, 7]
        .map(|k| one(k, gone, Some(51), mf.clone()))
        .to_vec();
    let write = json!({"track": track, "step": [1, 16], "hits": hits});
    engine.drum_grid_write(&write.to_string()).unwrap();
    assert_eq!(engine_kit(&engine, track_index).len(), kit.len() + 1);
    for index in [1, 3, 5, 7] {
        assert!(sounds(&engine, index).contains(&51), "{index}");
    }
    undo(&mut engine);
    // Clearing a hit of a sound that has gone changes nothing.
    let clear = one(1, gone, Some(47), Value::Null);
    engine.drum_grid_set(&clear.to_string()).unwrap();
    engine.drum_grid_write(&several(&clear, false)).unwrap();
    assert_eq!(sounds(&engine, 1), before);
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
fn a_ghost_note_is_written_read_and_taken_back() {
    // A straight tile, and one in a triplet beat (another way of writing).
    for (step, index) in [([1, 16], 1), ([1, 12], 1)] {
        let (mut engine, track, _) = empty_hands();
        let read = |engine: &Engine| {
            let g = grid(engine, &track, step);
            let hit = g["hits"]
                .as_array()
                .unwrap()
                .iter()
                .find(|h| h["voice"] == 0)
                .unwrap()
                .clone();
            (
                hit["dynamic"].clone(),
                hit["accent"].clone(),
                hit["ghost"].clone(),
            )
        };
        for (dynamic, accent, ghost) in [
            ("p", false, true),
            ("f", true, false),
            ("p", false, true),
            ("mf", false, false),
        ] {
            set_hit(
                &mut engine,
                &track,
                step,
                index,
                json!({"dynamic": dynamic, "accent": accent, "ghost": ghost}),
            );
            assert_eq!(
                read(&engine),
                (json!(dynamic), json!(accent), json!(ghost)),
                "{step:?}"
            );
        }
    }
}

#[test]
fn a_heavy_accent_stays_heavy_when_the_velocity_changes() {
    let (mut engine, track, _) = empty_hands();
    let hit = |accent: bool| json!({"dynamic": "f", "accent": accent});
    set_hit(&mut engine, &track, [1, 4], 0, hit(true));
    let flags = |engine: &Engine| first_note(engine).1.accent_flags;
    let (at, mut effects) = first_note(&engine);
    effects.accent_flags = model::articulation::HEAVY_ACCENT;
    engine
        .document
        .apply(document::Op::SetNoteEffects { note: at, effects })
        .unwrap();
    set_hit(&mut engine, &track, [1, 4], 0, hit(true));
    assert_eq!(flags(&engine), model::articulation::HEAVY_ACCENT);
    set_hit(&mut engine, &track, [1, 4], 0, hit(false));
    assert_eq!(flags(&engine), 0);
}

#[test]
fn a_change_names_the_voice_whose_hit_it_changes() {
    let (mut engine, track, _) = empty_hands();
    // The kick is in voice 2; put the same sound on the same beat of voice 1 too.
    let g = grid(&engine, &track, [1, 4]);
    let foot = g["hits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["voice"] == 1)
        .unwrap()
        .clone();
    let (piece, index) = (
        foot["piece"].as_u64().unwrap(),
        foot["step"].as_u64().unwrap(),
    );
    set_hit(
        &mut engine,
        &track,
        [1, 4],
        index as u32,
        json!({"dynamic": "mf"}),
    );
    let (at, _) = first_note(&engine);
    let beat = at.beat;
    engine
        .document
        .apply(document::Op::AddNote {
            beat,
            pitch: model::NotePitch::Drum {
                piece: piece as u16,
            },
        })
        .unwrap();
    let bar = g["bars"][0]["id"].clone();
    for (voice, dynamic) in [(0, "ppp"), (1, "fff")] {
        let one = json!({"track": track, "bar": bar, "step": [1, 4], "index": index, "piece": piece,
            "voice": voice, "hit": {"dynamic": dynamic}});
        engine.drum_grid_set(&one.to_string()).unwrap();
    }
    let g = grid(&engine, &track, [1, 4]);
    for (voice, dynamic) in [(0, "ppp"), (1, "fff")] {
        assert!(
            g["hits"].as_array().unwrap().iter().any(|h| h["bar"] == 0
                && h["step"] == index
                && h["piece"] == piece
                && h["voice"] == voice
                && h["dynamic"] == dynamic),
            "{voice}"
        );
    }
}

/// The first note of voice 1 in bar 1, and its effects.
fn first_note(engine: &Engine) -> (document::NoteRef, model::NoteEffects) {
    let score = engine.document.score();
    let staff = score
        .tracks
        .iter()
        .find(|t| t.instrument.kind == model::InstrumentKind::Drums)
        .unwrap();
    let staff = &staff.staves[0];
    let entry = &score.staff_timeline(staff)[0];
    let voice = entry.bar.voices.iter().find(|v| v.slot == 0).unwrap();
    let beat = voice.beats.iter().find(|b| !b.notes.is_empty()).unwrap();
    let voice = document::VoiceRef {
        staff: staff.id,
        bar: entry.id,
        voice: 0,
    };
    let note = document::NoteRef {
        beat: document::BeatRef {
            voice,
            beat: beat.id,
        },
        note: beat.notes[0].id,
    };
    (note, beat.notes[0].effects.clone())
}

/// A write of the grid with `whole`, for the first bar.
fn write_whole(engine: &mut Engine, track: &str, hits: &serde_json::Value) -> Result<(), String> {
    let request = json!({"track": track, "step": [1, 16], "hits": hits, "whole": true});
    engine
        .drum_grid_write(&request.to_string())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[test]
fn a_moved_hit_keeps_what_its_note_has() {
    let (mut engine, track, _) = empty_hands();
    set_hit(
        &mut engine,
        &track,
        [1, 4],
        0,
        json!({"dynamic": "f", "accent": true}),
    );
    let (note, mut effects) = first_note(&engine);
    effects.accent_flags = model::articulation::HEAVY_ACCENT;
    effects.let_ring = true;
    engine
        .document
        .apply(document::Op::SetNoteEffects { note, effects })
        .unwrap();
    let g = grid(&engine, &track, [1, 4]);
    let hit = g["hits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["bar"] == 0 && h["voice"] == 0)
        .unwrap()
        .clone();
    let bar = g["bars"][0]["id"].clone();
    let from = json!({"bar": bar, "at": hit["at"], "piece": hit["piece"], "voice": 0});
    let moved = json!([
        {"bar": bar, "step": [1, 1], "index": 0, "piece": hit["piece"], "voice": 0},
        {"bar": bar, "step": [1, 16], "index": 3, "piece": hit["piece"], "from": from,
            "hit": {"dynamic": "f", "accent": true}},
    ]);
    write_whole(&mut engine, &track, &moved).unwrap();
    let (_, effects) = first_note(&engine);
    assert_eq!(effects.accent_flags, model::articulation::HEAVY_ACCENT);
    assert!(effects.let_ring);
    let g = grid(&engine, &track, [1, 16]);
    let hands: Vec<_> = g["hits"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|h| h["bar"] == 0 && h["voice"] == 0)
        .map(|h| h["step"].clone())
        .collect();
    assert_eq!(hands, [json!(3)]);
}

#[test]
fn a_whole_write_that_is_refused_changes_nothing() {
    let (mut engine, track, _) = empty_hands();
    set_hit(&mut engine, &track, [1, 4], 0, json!({"dynamic": "mf"}));
    let before = engine.document().score().clone();
    let g = grid(&engine, &track, [1, 4]);
    let hit = g["hits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["bar"] == 0 && h["voice"] == 0)
        .unwrap()
        .clone();
    let bar = g["bars"][0]["id"].clone();
    // The second one is outside the bar.
    let moved = json!([
        {"bar": bar, "step": [1, 1], "index": 0, "piece": hit["piece"], "voice": 0},
        {"bar": bar, "step": [1, 16], "index": 99, "piece": hit["piece"], "hit": {"dynamic": "mf"}},
    ]);
    assert!(write_whole(&mut engine, &track, &moved).is_err());
    assert_eq!(engine.document().score(), &before);
}

#[test]
fn a_moved_hit_can_keep_its_voice() {
    let (mut engine, track, _) = empty_hands();
    // The snare goes into the hands' voice by itself; here it is written in the feet's.
    set_hit(&mut engine, &track, [1, 4], 0, json!({"dynamic": "mf"}));
    let g = grid(&engine, &track, [1, 16]);
    let hit = g["hits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["bar"] == 0 && h["voice"] == 0)
        .unwrap()
        .clone();
    let bar = g["bars"][0]["id"].clone();
    let from = json!({"bar": bar, "at": hit["at"], "piece": hit["piece"], "voice": 0});
    let copied = json!([{"bar": bar, "step": [1, 16], "index": 6, "piece": hit["piece"], "voice": 1,
        "from": from, "hit": {"dynamic": "mf"}}]);
    write_whole(&mut engine, &track, &copied).unwrap();
    let g = grid(&engine, &track, [1, 16]);
    assert!(
        g["hits"].as_array().unwrap().iter().any(|h| h["bar"] == 0
            && h["step"] == 6
            && h["piece"] == hit["piece"]
            && h["voice"] == 1)
    );
}

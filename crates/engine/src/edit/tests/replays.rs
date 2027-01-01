// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Undo and redo go to what they changed and select it (#863).

use document::{BeatRef, Op, VoiceRef};
use model::NotePitch;

use super::*;
use crate::protocol::FLAG_REPLAY;

/// Undoes or redoes with the cursor in the last bar of the last track, far from everything.
fn far(engine: &mut Engine, code: EditCode) -> (Vec<u8>, Outcome) {
    let last = score(engine).tracks.len() - 1;
    let bars = score(engine).master_bars.len();
    let cursor = cursor(engine, last, bars - 1, 0, None, 0);
    engine
        .edit_v2_outcome(&EditCommand::new(code, cursor))
        .unwrap()
}

/// What the update says about it, as JSON.
fn info(update: &[u8]) -> serde_json::Value {
    let flags = u32::from_le_bytes(update[8..12].try_into().unwrap());
    assert_ne!(flags & FLAG_REPLAY, 0);
    let start = update.windows(8).rposition(|w| w == b"{\"step\":").unwrap();
    let text = String::from_utf8_lossy(&update[start..]);
    let mut values = serde_json::Deserializer::from_str(&text).into_iter();
    values.next().unwrap().unwrap()
}

fn note_ids(engine: &Engine, at: &CursorRef) -> Vec<Id> {
    let here = locate(score(engine), at.staff, at.bar).unwrap();
    let beat = here.index_of(at.voice, at.beat.unwrap()).unwrap();
    here.beats(at.voice)[beat]
        .notes
        .iter()
        .map(|n| n.id)
        .collect()
}

/// A beat of track 0, bar 4, voice 0 with a fretted note, and that note's string and fret.
fn a_note(engine: &Engine) -> (CursorRef, u8, u8) {
    let found = beats(engine, 0, 4, 0)
        .iter()
        .enumerate()
        .find_map(|(i, b)| {
            b.notes.iter().find_map(|n| match n.pitch {
                NotePitch::Fretted { string, fret } => Some((i, string, fret)),
                _ => None,
            })
        });
    let (beat, string, fret) = found.unwrap();
    (cursor(engine, 0, 4, 0, Some(beat), string), string, fret)
}

#[test]
fn a_changed_fret_is_selected_and_named_with_its_values() {
    let mut engine = engine();
    let (at, string, fret) = a_note(&engine);
    run(&mut engine, &fret_command(at, fret + 1));
    let step = engine.document().latest_step();
    for (code, undone, values) in [
        (EditCode::Undo, true, [fret + 1, fret]),
        (EditCode::Redo, false, [fret, fret + 1]),
    ] {
        let (update, outcome) = far(&mut engine, code);
        assert_eq!(outcome.cursor, Some(CursorRef { string, ..at }));
        let selection = outcome.selection.unwrap();
        let notes = selection.notes.clone().unwrap();
        assert_eq!(notes.len(), 1, "only the note that changed");
        assert!(note_ids(&engine, &at).contains(&notes[0]));
        assert_eq!((selection.start_bar, selection.end_bar), (at.bar, at.bar));
        assert_eq!(
            (selection.start_beat, selection.end_beat),
            (at.beat, at.beat)
        );
        assert_eq!((selection.staves, selection.voices), (vec![at.staff], 1));
        let info = info(&update);
        assert_eq!(info["step"], step);
        assert_eq!(
            (&info["kind"], &info["undone"]),
            (&"pitch".into(), &undone.into())
        );
        assert_eq!(info["values"], serde_json::json!(values.map(f64::from)));
        assert_eq!(info["inScore"], true);
        assert_eq!((&info["bar"], &info["track"]), (&4.into(), &0.into()));
        let note = &info["notes"][0];
        assert_eq!(note["id"], notes[0].to_string());
        assert_eq!(note["beat"], at.beat.unwrap().to_string());
        assert_eq!(note["column"], 4);
    }
}

#[test]
fn a_note_that_goes_away_leaves_its_beat_selected() {
    let mut engine = engine();
    let (at, ..) = a_note(&engine);
    let had = note_ids(&engine, &at);
    run(&mut engine, &EditCommand::new(EditCode::RemoveNote, at));
    assert_eq!(note_ids(&engine, &at).len(), had.len() - 1);
    let (_, back) = far(&mut engine, EditCode::Undo);
    let notes = back.selection.unwrap().notes.unwrap();
    assert!(
        notes.len() == 1 && had.contains(&notes[0]),
        "the note that is back"
    );
    let (_, gone) = far(&mut engine, EditCode::Redo);
    let selection = gone.selection.unwrap();
    assert_eq!(selection.notes, None);
    assert_eq!(
        (selection.start_beat, selection.end_beat),
        (at.beat, at.beat)
    );
    assert_eq!(gone.cursor.unwrap().beat, at.beat);
}

#[test]
fn deleted_beats_leave_the_cursor_where_they_were() {
    let mut engine = engine();
    let index = with_empty_bar(&mut engine);
    let end = cursor(&engine, 0, index, 0, None, 2);
    let first = run(&mut engine, &fret_command(end, 5)).cursor.unwrap();
    run(
        &mut engine,
        &fret_command(
            CursorRef {
                beat: None,
                ..first
            },
            7,
        ),
    );
    let count = beats(&engine, 0, index, 0).len();
    assert_eq!(count, 2);
    // The second beat goes: the end of the voice.
    let (_, outcome) = far(&mut engine, EditCode::Undo);
    let at = outcome.cursor.unwrap();
    assert_eq!((at.staff, at.bar, at.beat), (end.staff, end.bar, None));
    assert_eq!(outcome.selection, None);
    let (update, outcome) = far(&mut engine, EditCode::Redo);
    assert_eq!(outcome.selection.unwrap().notes.unwrap().len(), 1);
    assert_eq!(info(&update)["kind"], "addNotes");
    // The first goes: the beat after it.
    let first = CursorRef {
        beat: Some(beat_id(&engine, 0, index, 0, 0)),
        ..end
    };
    let second = beat_id(&engine, 0, index, 0, 1);
    engine
        .document
        .apply(Op::DeleteBeat {
            beat: BeatRef {
                voice: VoiceRef {
                    staff: end.staff,
                    bar: end.bar,
                    voice: 0,
                },
                beat: first.beat.unwrap(),
            },
        })
        .unwrap();
    far(&mut engine, EditCode::Undo);
    let (update, outcome) = far(&mut engine, EditCode::Redo);
    assert_eq!(outcome.cursor.unwrap().beat, Some(second));
    assert_eq!(info(&update)["kind"], "deleteBeats");
}

#[test]
fn several_beats_are_a_range_with_their_notes() {
    let mut engine = engine();
    let chosen = selection(&engine, &[0], 4, 5, 15);
    let at = cursor(&engine, 0, 4, 0, None, 0);
    let command = EditCommand {
        selection: Some(chosen.clone()),
        ..EditCommand::new(EditCode::ClearSelection, at)
    };
    let before: Vec<Beat> = beats(&engine, 0, 4, 0).to_vec();
    run(&mut engine, &command);
    let (_, back) = far(&mut engine, EditCode::Undo);
    assert_eq!(beats(&engine, 0, 4, 0), before);
    let got = back.selection.unwrap();
    assert_eq!(
        (got.start_bar, got.end_bar),
        (chosen.start_bar, chosen.end_bar)
    );
    assert_eq!(got.staves, chosen.staves);
    assert_eq!(back.cursor.unwrap().bar, chosen.start_bar);
}

#[test]
fn bars_that_come_and_go_and_a_track_are_found() {
    let mut engine = engine();
    let index = with_empty_bar(&mut engine);
    let added = bar(&engine, index);
    let after = score(&engine).master_bars.get(index + 1).map(|b| b.id);
    let (_, gone) = far(&mut engine, EditCode::Undo);
    let last = score(&engine).master_bars.last().unwrap().id;
    assert_eq!(gone.cursor.unwrap().bar, after.unwrap_or(last));
    assert_eq!(gone.selection, None);
    let (update, back) = far(&mut engine, EditCode::Redo);
    assert_eq!(info(&update)["kind"], "insertBars");
    let selection = back.selection.unwrap();
    assert!(selection.whole_bars);
    assert_eq!((selection.start_bar, selection.end_bar), (added, added));
    let staves = score(&engine)
        .tracks
        .iter()
        .map(|t| t.staves.len())
        .sum::<usize>();
    assert_eq!(selection.staves.len(), staves);

    // What only stands at a bar: that bar, on the cursor's staff alone.
    engine
        .document
        .apply(Op::SetSection {
            bar: bar(&engine, 3),
            section: Some(document::SectionText {
                letter: "X".into(),
                name: String::new(),
            }),
        })
        .unwrap();
    let (update, outcome) = far(&mut engine, EditCode::Undo);
    let at = outcome.cursor.unwrap();
    assert_eq!(at.bar, bar(&engine, 3));
    let selection = outcome.selection.unwrap();
    assert!(selection.whole_bars);
    assert_eq!((selection.start_bar, selection.end_bar), (at.bar, at.bar));
    assert_eq!(selection.staves, vec![at.staff]);
    assert_eq!(info(&update)["inScore"], true);

    // A setting of a track: its staff, in the bar the cursor was in, nothing selected.
    let staff = staff(&engine, 0);
    engine
        .document
        .apply(Op::SetCapo { staff, fret: 2 })
        .unwrap();
    let (update, outcome) = far(&mut engine, EditCode::Undo);
    assert_eq!(outcome.cursor.unwrap().staff, staff);
    assert_eq!(outcome.selection, None);
    let info = info(&update);
    assert_eq!(
        (&info["kind"], &info["inScore"]),
        (&"capo".into(), &false.into())
    );
    assert_eq!(info["values"], serde_json::json!([2.0, 0.0]));
}

#[test]
fn a_fader_leaves_the_cursor_and_names_its_track() {
    let mut engine = engine();
    let track = score(&engine).tracks[1].id;
    let mix = model::ChannelMix {
        volume_db: -9.0,
        pan: 0.0,
        mute: false,
        solo: false,
    };
    engine
        .document
        .apply_untracked(Op::SetChannel {
            track: Some(track),
            mix,
        })
        .unwrap();
    let step = engine.record_levels(Some(track), Some(0.0), None).unwrap();
    assert_eq!(engine.record_levels(Some(track), Some(-9.0), None), None);
    engine.take_mixer_changed();
    let (at, ..) = a_note(&engine);
    let (update, outcome) = engine
        .edit_v2_outcome(&EditCommand::new(EditCode::Undo, at))
        .unwrap();
    let changes = engine.take_mixer_changed().expect("the player follows");
    assert_eq!(changes.levels, [Some(track)]);
    assert!(changes.chains.is_empty() && changes.sounds.is_empty());
    assert_eq!((outcome.cursor, outcome.selection), (Some(at), None));
    let info = info(&update);
    assert_eq!(
        (&info["step"], &info["kind"]),
        (&step.into(), &"volume".into())
    );
    assert_eq!(
        (&info["track"], &info["master"]),
        (&1.into(), &false.into())
    );
    assert_eq!(info["values"], serde_json::json!([-9.0, 0.0]));
    // Nothing left to undo: nothing to go to.
    let outcome = run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!((outcome.replay, outcome.cursor), (None, Some(at)));
}

#[test]
fn a_change_of_a_staffs_own_bars_has_the_cursor_in_them() {
    let mut engine = engine();
    let staff = &score(&engine).tracks[1].staves[0];
    let (id, region) = (staff.id, staff.regions[0].clone());
    let (local, last) = (region.bars[0].id, region.bars[1].id);
    let remove = Op::RemoveMeterRegion {
        staff: id,
        region: region.id,
    };
    engine.document.apply(remove).unwrap();
    // From elsewhere: the first of the bars that came back, and no selection.
    let (_, outcome) = far(&mut engine, EditCode::Undo);
    let at = outcome.cursor.unwrap();
    assert_eq!((at.staff, at.bar), (id, local));
    assert_eq!(outcome.selection, None);
    // Away again: the shared bars are selected.
    let (_, outcome) = far(&mut engine, EditCode::Redo);
    assert_eq!(outcome.cursor.unwrap().bar, region.first_bar);
    let selection = outcome.selection.unwrap();
    assert_eq!(selection.start_bar, region.first_bar);
    assert_eq!(selection.end_bar, region.last_bar);
    far(&mut engine, EditCode::Undo);
    // From one of them: the cursor stays in it.
    let second = CursorRef {
        staff: id,
        bar: last,
        voice: 0,
        beat: None,
        string: 1,
    };
    far(&mut engine, EditCode::Redo);
    let undo = EditCommand::new(EditCode::Undo, second);
    let (_, outcome) = engine.edit_v2_outcome(&undo).unwrap();
    assert_eq!(outcome.cursor, Some(second));
}

fn history(engine: &Engine) -> serde_json::Value {
    serde_json::from_str(&engine.history()).unwrap()
}

/// The undo button's menu (#865): each step with its place, and any of them undone by its number.
#[test]
fn the_history_lists_the_steps_and_any_of_them_can_be_undone() {
    let mut engine = engine();
    let (at, string, fret) = a_note(&engine);
    run(&mut engine, &fret_command(at, fret + 1));
    run(&mut engine, &fret_command(at, fret + 2));
    let title = Op::SetMeta {
        field: model::MetaField::Title,
        text: "Another".into(),
    };
    engine.document.apply(title).unwrap();
    let now = history(&engine);
    let undo = now["undo"].as_array().unwrap();
    assert_eq!(now["redo"], serde_json::json!([]));
    assert_eq!(undo.len(), 3);
    assert_eq!(undo[0]["kind"], "songInfo");
    assert_eq!(undo[0]["bar"], serde_json::Value::Null);
    for (step, also) in [(&undo[1], 0), (&undo[2], 1)] {
        assert_eq!(step["kind"], "pitch");
        assert_eq!((&step["bar"], &step["track"]), (&4.into(), &0.into()));
        assert_eq!(
            (&step["also"], &step["master"]),
            (&also.into(), &false.into())
        );
    }

    let oldest = undo[2]["step"].clone();
    let mut command = EditCommand::new(EditCode::Undo, at);
    // Not a number: nothing happens.
    command.text = Some("first".into());
    let (_, outcome) = engine.edit_v2_outcome(&command).unwrap();
    assert!(outcome.replay.is_none());
    command.text = Some(oldest.to_string());
    let (update, _) = engine.edit_v2_outcome(&command).unwrap();
    let info = info(&update);
    assert_eq!((&info["step"], &info["also"]), (&oldest, &1.into()));
    assert_eq!(a_note(&engine), (at, string, fret));
    let now = history(&engine);
    assert_eq!(now["undo"].as_array().unwrap().len(), 1);
    assert_eq!(now["redo"][0]["step"], oldest);
    assert_eq!(now["redo"][1]["also"], 1);

    // The later one again, with the one it builds on.
    command.code = EditCode::Redo;
    command.text = Some(now["redo"][1]["step"].to_string());
    engine.edit_v2_outcome(&command).unwrap();
    assert_eq!(a_note(&engine), (at, string, fret + 2));
    assert_eq!(history(&engine)["redo"], serde_json::json!([]));
}

/// A change of the mixer names the channel and the insert it is about, and leaves the cursor
/// (#867).
#[test]
fn a_change_of_the_mixer_is_on_its_channel() {
    let mut engine = engine();
    let track = score(&engine).tracks[1].id;
    let insert = |id: u64, bus: Option<usize>| model::InsertSpec {
        id,
        plugin_key: bus.map_or("clap:x".into(), |bus| {
            format!("{}{}/clap:x", model::BUS_KEY, model::BUS_BASE + bus)
        }),
        name: "X".into(),
        bypass: false,
        state: None,
        amp: None,
    };
    let mut mixer = score(&engine).mixer.clone();
    let mut change = |engine: &mut Engine, change: &dyn Fn(&mut model::Mixer)| {
        change(&mut mixer);
        mixer.routing.sort();
        let step = engine.set_song_state_as_step(&mixer, Vec::new()).unwrap();
        assert_eq!(step, Some(engine.document().latest_step()));
        let mut infos = [EditCode::Undo, EditCode::Redo].map(|code| {
            let (update, outcome) = far(engine, code);
            assert!(outcome.selection.is_none(), "nothing in the score");
            info(&update)
        });
        let [undone, redone] = &mut infos;
        for info in [&undone, &redone] {
            assert_eq!(info["inScore"], false);
        }
        let place = |info: &serde_json::Value| {
            serde_json::json!([
                info["kind"],
                info["track"],
                info["bus"],
                info["master"],
                info["insert"]
            ])
        };
        [place(undone), place(redone)]
    };
    let bus = model::BUS_BASE;
    let route = |key: &'static str, value: &'static str| {
        move |m: &mut model::Mixer| {
            m.routing.retain(|(k, _)| k != key);
            m.routing.push((key.into(), value.into()));
        }
    };
    use serde_json::json;
    assert_eq!(
        change(&mut engine, &|m| m
            .chains
            .push((Some(track), vec![insert(7, None)]))),
        [
            json!(["inserts", 1, null, false, null]),
            json!(["inserts", 1, null, false, 7])
        ]
    );
    assert_eq!(
        change(&mut engine, &route("bus/b:0/name", "\"A\"")),
        [
            json!(["bus", null, bus, false, null]),
            json!(["bus", null, bus, false, null])
        ]
    );
    assert_eq!(
        change(&mut engine, &route("bus/b:0/db", "-3.0"))[0],
        json!(["volume", null, bus, false, null])
    );
    assert_eq!(
        change(&mut engine, &|m| m
            .chains
            .push((None, vec![insert(8, None), insert(9, Some(0))])))[1][0],
        "inserts"
    );
    for (at, place) in [(0, json!([null, true, 8])), (1, json!([bus, false, 9]))] {
        let on = change(&mut engine, &|m| {
            let chain = m.chains.iter_mut().find(|(t, _)| t.is_none()).unwrap();
            chain.1[at].bypass = true;
        });
        for info in on {
            assert_eq!(info[0], "bypass");
            assert_eq!(json!([info[2], info[3], info[4]]), place);
        }
    }
    assert_eq!(
        change(&mut engine, &route("input/master/db", "2.0"))[0],
        json!(["inputGain", null, null, true, null])
    );
}

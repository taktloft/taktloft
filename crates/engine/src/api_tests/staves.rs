// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the notation of a track, grand staves and moving notes between staves.

use super::*;

/// Quarter beats with one pitched note each (`None`: a rest).
pub(super) fn quarters(pitches: &[Option<u8>]) -> Vec<model::Beat> {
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
                    text: String::new(),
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

pub(super) fn fill_voice(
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

/// Makes track `track` one without strings, as a Guitar Pro or MusicXML file can bring a
/// piano (a new one has strings since #553): its notes are pitches.
pub(super) fn without_strings(engine: &mut Engine, track: usize) {
    let current = engine.document().score().tracks[track].clone();
    for staff in &current.staves {
        engine
            .document
            .apply(document::Op::SetTuning {
                staff: staff.id,
                tuning: Vec::new(),
            })
            .unwrap();
    }
    engine
        .document
        .apply(document::Op::SetTrackProperty {
            track: current.id,
            property: document::TrackProperty::Instrument(model::Instrument {
                kind: InstrumentKind::Pitched,
                ..current.instrument
            }),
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
        json!({"standard": true, "tab": true, "slash": false})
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
        json!({"standard": false, "tab": true, "slash": false})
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

/// Issue #487: a track's SoundFont variation (its bank) is set in one undo step.
#[test]
fn a_tracks_soundfont_bank_is_one_undo_step() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    assert_eq!(
        inspect(&engine, target.clone())["track"]["instrument"]["bank"],
        0
    );
    let program = score(&engine).tracks[0].instrument.midi_program;
    set(&mut engine, target.clone(), json!({"track": {"bank": 8}})).unwrap();
    let instrument = &score(&engine).tracks[0].instrument;
    assert_eq!(
        (instrument.midi_program, instrument.midi_bank),
        (program, 8)
    );
    assert_eq!(
        inspect(&engine, target.clone())["track"]["instrument"]["bank"],
        8
    );
    assert!(set(&mut engine, target.clone(), json!({"track": {"bank": 200}})).is_err());
    undo(&mut engine);
    assert_eq!(score(&engine).tracks[0].instrument.midi_bank, 0);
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
    without_strings(&mut engine, piano);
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
    without_strings(&mut engine, piano);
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
pub(super) fn grand_staff() -> (Engine, usize) {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target,
        json!({"addTrack": {"preset": "piano", "name": "Keys"}}),
    )
    .unwrap();
    let piano = score(&engine).tracks.len() - 1;
    without_strings(&mut engine, piano);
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
pub(super) fn staff_cursor(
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

pub(super) fn to_staff(
    engine: &mut Engine,
    at: crate::edit::CursorRef,
    down: bool,
) -> crate::edit::Outcome {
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
        whole_tracks: false,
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

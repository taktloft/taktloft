// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every instrument but the drums has strings and tab, so that its notes can be entered as
//! frets (#553): a piano's grand staff on two tab staves, and the strings a track keeps when
//! it changes its instrument.

use model::Staff;

use super::staves::{quarters, staff_cursor, to_staff};
use super::*;

/// Adds a track of `instrument` to the demo song; returns its index.
fn add(engine: &mut Engine, instrument: &str) -> usize {
    let target = cursor_on(engine, 0);
    set(
        engine,
        target,
        json!({"addTrack": {"instrument": instrument, "name": "New"}}),
    )
    .unwrap();
    engine.document().score().tracks.len() - 1
}

/// Fills voice 1 of a bar of a staff with quarters, each a note on (string, fret) or a rest.
fn fill_frets(
    engine: &mut Engine,
    track: usize,
    staff: usize,
    bar: usize,
    notes: &[Option<(u8, u8)>],
) {
    let mut beats = quarters(&vec![Some(0); notes.len()]);
    for (beat, note) in beats.iter_mut().zip(notes) {
        match note {
            Some((string, fret)) => {
                beat.notes[0].pitch = NotePitch::Fretted {
                    string: *string,
                    fret: *fret,
                };
            }
            None => beat.notes.clear(),
        }
    }
    let score = engine.document().score();
    let voice = document::VoiceRef {
        staff: score.tracks[track].staves[staff].id,
        bar: score.master_bars[bar].id,
        voice: 0,
    };
    engine
        .document
        .apply(document::Op::SetVoice { voice, beats })
        .unwrap();
    let _ = engine.relayout();
}

/// The pitches each beat of voice 1 of a bar sounds, lowest first.
fn sounding(staff: &Staff, bar: usize) -> Vec<Vec<i32>> {
    staff.bars[bar].voices[0]
        .beats
        .iter()
        .map(|beat| {
            let mut pitches: Vec<i32> = beat
                .notes
                .iter()
                .map(|n| match n.pitch {
                    NotePitch::Fretted { string, fret } => {
                        i32::from(staff.tuning[usize::from(string)])
                            + i32::from(staff.capo_fret)
                            + i32::from(fret)
                    }
                    other => panic!("not on a string: {other:?}"),
                })
                .collect();
            pitches.sort_unstable();
            pitches
        })
        .collect()
}

#[test]
fn a_fret_typed_on_a_new_piano_or_violin_is_a_note() {
    for (instrument, strings) in [("acoustic-grand-piano", 6), ("violin", 4), ("trumpet", 6)] {
        let mut engine = Engine::demo();
        let track = add(&mut engine, instrument);
        assert_eq!(score(&engine).tracks[track].staves[0].tuning.len(), strings);
        // At the end slot of the empty first bar, on the highest string: fret 3.
        let song = score(&engine);
        let at = crate::edit::CursorRef {
            staff: song.tracks[track].staves[0].id,
            bar: song.master_bars[0].id,
            voice: 0,
            beat: None,
            string: strings as u8 - 1,
        };
        let command = EditCommand {
            a: 3,
            ..EditCommand::new(EditCode::SetFret, at)
        };
        engine.edit_v2_outcome(&command).unwrap();
        let staff = &score(&engine).tracks[track].staves[0];
        let open = i32::from(staff.tuning[strings - 1]);
        assert_eq!(sounding(staff, 0)[0], vec![open + 3], "{instrument}");
    }
}

#[test]
fn a_pianos_grand_staff_has_guitar_strings_above_and_bass_strings_below() {
    let mut engine = Engine::demo();
    let piano = add(&mut engine, "acoustic-grand-piano");
    let id = score(&engine).tracks[piano].id.to_string();
    // The right hand C5 on the highest string, the left hand C3 on the bass's G string.
    fill_frets(&mut engine, piano, 0, 0, &[Some((5, 8)), None]);
    fill_frets(&mut engine, piano, 1, 0, &[Some((3, 5)), None]);
    let before = score(&engine);
    let target = cursor_on(&engine, 0);

    // Single staff: the left hand's C3 joins the right hand's beat, on a guitar string.
    set(
        &mut engine,
        target.clone(),
        json!({"track": {"track": id, "grandStaff": false}}),
    )
    .unwrap();
    let single = score(&engine);
    let staves = &single.tracks[piano].staves;
    assert_eq!(staves.len(), 1);
    assert_eq!(sounding(&staves[0], 0)[0], vec![48, 72]);

    // Grand staff again: a second staff on bass strings.
    set(
        &mut engine,
        target,
        json!({"track": {"track": id, "grandStaff": true}}),
    )
    .unwrap();
    let split = score(&engine);
    let staves = &split.tracks[piano].staves;
    assert_eq!(staves.len(), 2);
    assert_eq!(staves[1].tuning, vec![28, 33, 38, 43]);
    assert_eq!(staves[1].bars[0].clef, Clef::Bass);
    undo(&mut engine);
    undo(&mut engine);
    assert_eq!(score(&engine), before);
}

#[test]
fn a_note_moves_to_the_other_tab_staff_with_its_pitch_on_a_free_string() {
    let mut engine = Engine::demo();
    let piano = add(&mut engine, "acoustic-grand-piano");
    // C4 on the B string, and an E2 on the bass staff in the same beat (the lowest string).
    fill_frets(&mut engine, piano, 0, 0, &[Some((4, 1)), Some((5, 0))]);
    fill_frets(&mut engine, piano, 1, 0, &[Some((0, 12)), None]);
    let before = score(&engine);

    // The cursor on the C4's string.
    let at = staff_cursor(&engine, piano, 0, 0, 0, 4);
    let moved = to_staff(&mut engine, at, true);
    assert!(moved.problems.is_empty(), "{:?}", moved.problems);
    let after = score(&engine);
    let lower = &after.tracks[piano].staves[1];
    assert_eq!(sounding(lower, 0)[0], vec![40, 60]);
    assert!(sounding(&after.tracks[piano].staves[0], 0)[0].is_empty());
    // On another string than the E2.
    let strings: Vec<u8> = lower.bars[0].voices[0].beats[0]
        .notes
        .iter()
        .map(|n| match n.pitch {
            NotePitch::Fretted { string, .. } => string,
            _ => 255,
        })
        .collect();
    assert_eq!(strings.len(), 2);
    assert_ne!(strings[0], strings[1]);

    // And back up, with the cursor that followed it.
    let back = to_staff(&mut engine, moved.cursor.unwrap(), false);
    assert!(back.problems.is_empty(), "{:?}", back.problems);
    assert_eq!(
        sounding(&score(&engine).tracks[piano].staves[0], 0)[0],
        vec![60]
    );
    undo(&mut engine);
    undo(&mut engine);
    assert_eq!(score(&engine), before);
}

#[test]
fn a_track_keeps_its_strings_only_for_an_instrument_with_the_same_default_strings() {
    let mut engine = Engine::demo();
    let bass = add(&mut engine, "finger-bass");
    let staff = score(&engine).tracks[bass].staves[0].id.to_string();
    // Drop D on the bass.
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target.clone(),
        json!({"tuning": {"staff": staff, "strings": [26, 33, 38, 43], "keep": "pitches"}}),
    )
    .unwrap();
    let id = score(&engine).tracks[bass].id.to_string();
    let change = |engine: &mut Engine, instrument: &str| {
        set(
            engine,
            target.clone(),
            json!({"track": {"track": id, "instrument": instrument}}),
        )
        .unwrap();
        score(engine).tracks[bass].staves[0].tuning.clone()
    };
    // A contrabass has the bass's strings by default: the drop D stays.
    assert_eq!(change(&mut engine, "contrabass"), vec![26, 33, 38, 43]);
    // A violin has four strings too, but its own.
    assert_eq!(change(&mut engine, "violin"), vec![55, 62, 69, 76]);
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adding and removing a string at either end of a staff: every note stays on its own string
//! (#655).

use super::*;

const STANDARD: [u8; 6] = [40, 45, 50, 55, 59, 64];
/// A seventh string, a low B.
const B_STANDARD: [u8; 7] = [35, 40, 45, 50, 55, 59, 64];

/// Where guitar 1's notes are, in order: (string, fret).
fn places(score: &Score) -> Vec<(u8, u8)> {
    score.tracks[0].staves[0]
        .bars
        .iter()
        .flat_map(|b| b.beats())
        .flat_map(|b| &b.notes)
        .filter_map(|n| match n.pitch {
            NotePitch::Fretted { string, fret } => Some((string, fret)),
            _ => None,
        })
        .collect()
}

/// What guitar 1's notes sound, as MIDI pitches.
fn pitches(score: &Score) -> Vec<i32> {
    let staff = &score.tracks[0].staves[0];
    places(score)
        .into_iter()
        .map(|(string, fret)| {
            i32::from(staff.tuning[usize::from(string)])
                + i32::from(staff.capo_fret)
                + i32::from(fret)
        })
        .collect()
}

fn retune(
    engine: &mut Engine,
    strings: &[u8],
    keep: &str,
    shift: Option<i8>,
) -> Result<Vec<u8>, Error> {
    let staff = engine.document().score().tracks[0].staves[0].id;
    let target = cursor_on(engine, 0);
    set(
        engine,
        target,
        json!({"tuning": {"staff": staff.to_string(), "strings": strings, "keep": keep, "shift": shift}}),
    )
}

#[test]
fn a_low_string_moves_every_note_up_one_string_and_keeps_frets_and_pitches() {
    for keep in ["frets", "pitches"] {
        let mut engine = Engine::demo();
        let before = score(&engine);
        retune(&mut engine, &B_STANDARD, keep, Some(1)).unwrap();
        let after = score(&engine);
        assert_eq!(after.tracks[0].staves[0].tuning, B_STANDARD);
        let moved: Vec<(u8, u8)> = places(&before).iter().map(|&(s, f)| (s + 1, f)).collect();
        assert_eq!(places(&after), moved, "keep {keep}");
        assert_eq!(pitches(&after), pitches(&before), "keep {keep}");
        // Other tracks are left alone.
        assert_eq!(after.tracks[1], before.tracks[1]);
    }
}

#[test]
fn chord_diagrams_follow_the_strings_and_the_new_string_is_not_played() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    retune(&mut engine, &B_STANDARD, "frets", Some(1)).unwrap();
    let after = score(&engine);
    let old = &before.tracks[0].staves[0].chords[0].diagram;
    let new = &after.tracks[0].staves[0].chords[0].diagram;
    assert_eq!(new.frets.len(), 7);
    assert_eq!(new.frets[0], None);
    assert_eq!(&new.frets[1..], &old.frets[..]);
}

#[test]
fn a_string_added_above_moves_no_note() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    retune(&mut engine, &[40, 45, 50, 55, 59, 64, 69], "frets", Some(0)).unwrap();
    assert_eq!(places(&score(&engine)), places(&before));
}

#[test]
fn removing_the_low_string_again_restores_the_notes_and_each_step_undoes_in_one() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    retune(&mut engine, &B_STANDARD, "frets", Some(1)).unwrap();
    let with_seven = score(&engine);
    retune(&mut engine, &STANDARD, "frets", Some(-1)).unwrap();
    let after = score(&engine);
    assert_eq!(after.tracks[0].staves[0].tuning, STANDARD);
    assert_eq!(places(&after), places(&before));
    assert_eq!(
        after.tracks[0].staves[0].chords,
        before.tracks[0].staves[0].chords
    );
    undo(&mut engine);
    assert_eq!(score(&engine), with_seven);
    undo(&mut engine);
    assert_eq!(score(&engine), before);
}

#[test]
fn removing_a_string_deletes_only_the_notes_on_it() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    // The lowest string goes: the riff's roots are on it.
    retune(&mut engine, &STANDARD[1..], "frets", Some(-1)).unwrap();
    let after = score(&engine);
    let wanted: Vec<(u8, u8)> = places(&before)
        .into_iter()
        .filter(|&(s, _)| s > 0)
        .map(|(s, f)| (s - 1, f))
        .collect();
    assert!(wanted.len() < places(&before).len() && !wanted.is_empty());
    assert_eq!(places(&after), wanted);
}

#[test]
fn a_changed_pitch_and_a_new_string_in_one_step_follow_the_keep_rule() {
    // Drop A on seven strings: the low B becomes A, the low E stays.
    let drop_a = [33, 40, 45, 50, 55, 59, 64];
    let mut engine = Engine::demo();
    let before = score(&engine);
    retune(&mut engine, &drop_a, "pitches", Some(1)).unwrap();
    assert_eq!(pitches(&score(&engine)), pitches(&before));
    assert_eq!(
        places(&score(&engine)),
        places(&before)
            .iter()
            .map(|&(s, f)| (s + 1, f))
            .collect::<Vec<_>>()
    );

    // Keeping the frets: the same strings and frets, so a retuned string sounds differently.
    let mut engine = Engine::demo();
    retune(&mut engine, &[35, 38, 45, 50, 55, 59, 64], "frets", Some(1)).unwrap();
    let low_e_notes = places(&before).iter().filter(|&&(s, _)| s == 0).count();
    assert!(low_e_notes > 0);
    let after = score(&engine);
    assert_eq!(
        places(&after).iter().filter(|&&(s, _)| s == 1).count(),
        low_e_notes
    );
}

#[test]
fn a_shift_that_cannot_finger_a_note_changes_nothing_and_a_wild_shift_is_a_bad_request() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    // Two strings far above the notes: with "pitches" nothing can be fingered.
    let result = retune(&mut engine, &[120, 121], "pitches", Some(0));
    assert!(matches!(
        result,
        Err(Error::Rejected(crate::edit::Problem::NoString, _))
    ));
    assert_eq!(score(&engine), before);
    let result = retune(&mut engine, &B_STANDARD, "frets", Some(40));
    assert!(matches!(result, Err(Error::Request(_))));
    assert_eq!(score(&engine), before);
}

/// Notes deleted before a tuning or capo that kept the pitches would come back with their old
/// frets: the undo menu takes the two together (#865).
#[test]
fn a_deleted_bar_goes_with_a_tuning_or_capo_that_keeps_the_pitches() {
    for keep in ["pitches", "frets"] {
        for capo in [false, true] {
            let mut engine = Engine::demo();
            let staff = engine.document().score().tracks[0].staves[0].id;
            let fret = 2;
            let with_capo = document::Op::SetCapo { staff, fret };
            engine.document.apply(with_capo).unwrap();
            let before = pitches(&score(&engine));
            let staff = score(&engine).tracks[0].staves[0].clone();
            let bar = score(&engine).master_bars[1].id;
            engine
                .document
                .apply(document::Op::DeleteMasterBar { bar })
                .unwrap();
            let deleted = engine.document().latest_step();
            let id = staff.id.to_string();
            let changes = if capo {
                json!({"capo": {"staff": id, "fret": 0, "keep": keep}})
            } else {
                let lower: Vec<u8> = staff.tuning.iter().map(|p| p - 2).collect();
                json!({"tuning": {"staff": id, "strings": lower, "keep": keep}})
            };
            let target = cursor_on(&engine, 0);
            set(&mut engine, target, changes).unwrap();
            let kept = keep == "pitches";
            let steps = engine.document().steps(true, 2);
            assert_eq!(steps[1].also, usize::from(kept), "{keep}, capo: {capo}");
            engine.document.undo_step(deleted).unwrap();
            if kept {
                assert_eq!(pitches(&score(&engine)), before);
            }
        }
    }
}

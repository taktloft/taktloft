// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of selections of single notes.

use super::*;

use super::copy_paste::copy;

/// The IDs of the notes on one string in bar 0 of track 0 (voice 0).
fn notes_on_string(engine: &Engine, string: u8) -> Vec<Id> {
    beats(engine, 0, 0, 0)
        .iter()
        .flat_map(|b| &b.notes)
        .filter(|n| matches!(n.pitch, NotePitch::Fretted { string: s, .. } if s == string))
        .map(|n| n.id)
        .collect()
}

/// Bar 0 of track 0, beat by beat, with only some notes in it.
fn note_selection(engine: &Engine, notes: Vec<Id>) -> Selection {
    Selection {
        notes: Some(notes),
        ..selection(engine, &[0], 0, 0, 1)
    }
}

#[test]
fn a_selection_of_single_notes_changes_only_those_notes() {
    let mut engine = engine();
    let string = beats(&engine, 0, 0, 0)
        .iter()
        .flat_map(|b| &b.notes)
        .find_map(|n| match n.pitch {
            NotePitch::Fretted { string, .. } => Some(string),
            _ => None,
        })
        .unwrap();
    let chosen = notes_on_string(&engine, string);
    assert!(!chosen.is_empty());
    let all = beats(&engine, 0, 0, 0)
        .iter()
        .map(|b| b.notes.len())
        .sum::<usize>();
    assert!(all > chosen.len(), "the bar has other notes too");
    let on = cursor(&engine, 0, 0, 0, Some(0), 0);
    let mut palm = EditCommand {
        a: 1,
        ..EditCommand::new(EditCode::ToggleNoteEffect, on)
    };
    palm.selection = Some(note_selection(&engine, chosen.clone()));
    run(&mut engine, &palm);
    for note in beats(&engine, 0, 0, 0).iter().flat_map(|b| &b.notes) {
        assert_eq!(
            note.effects.palm_mute,
            chosen.contains(&note.id),
            "palm mute only on the selected notes"
        );
    }
    run(&mut engine, &palm);
    assert!(
        !beats(&engine, 0, 0, 0)
            .iter()
            .flat_map(|b| &b.notes)
            .any(|n| n.effects.palm_mute)
    );

    // Delete removes only the selected notes.
    let mut delete = EditCommand::new(EditCode::RemoveNote, on);
    delete.selection = Some(note_selection(&engine, chosen.clone()));
    run(&mut engine, &delete);
    let left: Vec<Id> = beats(&engine, 0, 0, 0)
        .iter()
        .flat_map(|b| &b.notes)
        .map(|n| n.id)
        .collect();
    assert_eq!(left.len(), all - chosen.len());
    assert!(left.iter().all(|id| !chosen.contains(id)));
}

#[test]
fn beat_commands_on_single_notes_change_the_beats_that_hold_them() {
    let mut engine = engine();
    let list = beats(&engine, 0, 0, 0);
    let first = list.iter().find(|b| !b.notes.is_empty()).unwrap();
    let held = first.id;
    let note = first.notes[0].id;
    let before: Vec<(Id, Duration)> = list.iter().map(|b| (b.id, b.duration)).collect();
    let on = cursor(&engine, 0, 0, 0, Some(0), 0);
    let mut dot = EditCommand::new(EditCode::ToggleDot, on);
    dot.selection = Some(note_selection(&engine, vec![note]));
    run(&mut engine, &dot);
    let after = beats(&engine, 0, 0, 0);
    for (id, duration) in before {
        let Some(now) = after.iter().find(|b| b.id == id) else {
            continue;
        };
        if id == held {
            assert_ne!(
                now.duration.dots, duration.dots,
                "the beat of the note changed"
            );
        } else {
            assert_eq!(now.duration, duration, "the other beats stay");
        }
    }
}

#[test]
fn copying_single_notes_keeps_the_rhythm_and_only_those_notes() {
    let mut engine = engine();
    let list = beats(&engine, 0, 0, 0);
    let note = list.iter().flat_map(|b| &b.notes).next().unwrap().id;
    let count = list.len();
    let wanted = note_selection(&engine, vec![note]);
    copy(&mut engine, &wanted);
    let clip = engine.clipboard.as_ref().unwrap();
    let voice = &clip.staves[0].voices[0];
    assert_eq!(
        voice.len(),
        count,
        "every beat of the window, for the rhythm"
    );
    assert_eq!(voice.iter().map(|(_, b)| b.notes.len()).sum::<usize>(), 1);
}

/// Bar 0 of track 0: the index of the first beat that holds exactly one note, and its string.
fn single_note_beat(engine: &Engine) -> (usize, u8) {
    beats(engine, 0, 0, 0)
        .iter()
        .enumerate()
        .find_map(|(i, b)| match b.notes.as_slice() {
            [n] => match n.pitch {
                NotePitch::Fretted { string, .. } => Some((i, string)),
                _ => None,
            },
            _ => None,
        })
        .expect("a beat with one note")
}

/// Del on a note turns the beat into a rest, a second Del deletes the beat; each is one undo step.
#[test]
fn del_on_a_rest_deletes_the_beat() {
    let mut engine = engine();
    let (index, string) = single_note_beat(&engine);
    let on = cursor(&engine, 0, 0, 0, Some(index), string);
    let del = EditCommand::new(EditCode::RemoveNote, on);
    let count = beats(&engine, 0, 0, 0).len();
    let with_note = score(&engine).clone();

    run(&mut engine, &del);
    assert_eq!(beats(&engine, 0, 0, 0).len(), count, "the beat stays");
    assert!(beats(&engine, 0, 0, 0)[index].is_rest(), "as a rest");
    let as_rest = score(&engine).clone();

    let next = beats(&engine, 0, 0, 0).get(index + 1).map(|b| b.id);
    let outcome = run(&mut engine, &del);
    assert_eq!(beats(&engine, 0, 0, 0).len(), count - 1, "the beat is gone");
    assert!(
        beats(&engine, 0, 0, 0)
            .iter()
            .all(|b| Some(b.id) != on.beat)
    );
    assert_eq!(
        outcome.cursor.unwrap().beat,
        next,
        "the cursor lands on the next beat, as after Shift+Del"
    );

    let undo = EditCommand::new(EditCode::Undo, on);
    run(&mut engine, &undo);
    assert_eq!(score(&engine), &as_rest, "one undo brings the rest back");
    run(&mut engine, &undo);
    assert_eq!(score(&engine), &with_note, "one more brings the note back");
}

/// The last beat of a bar: the cursor lands on the end slot, like after Shift+Del.
#[test]
fn del_on_the_last_rest_of_a_bar_leaves_the_cursor_on_the_end_slot() {
    let mut engine = engine();
    let last = beats(&engine, 0, 0, 0).len() - 1;
    let on = cursor(&engine, 0, 0, 0, Some(last), 0);
    run(&mut engine, &EditCommand::new(EditCode::ToggleRest, on));
    assert!(beats(&engine, 0, 0, 0)[last].is_rest());
    let outcome = run(&mut engine, &EditCommand::new(EditCode::RemoveNote, on));
    assert_eq!(beats(&engine, 0, 0, 0).len(), last);
    assert_eq!(outcome.cursor.unwrap().beat, None);
}

/// On a chord Del removes only the note on the cursor's string; a string without a note, while
/// other strings have one, is still a note beat and nothing happens.
#[test]
fn del_on_a_beat_with_notes_never_deletes_the_beat() {
    let mut engine = engine();
    // The chord of guitar 1, bar 0, beat 0: strings 0, 1 and 2.
    let count = beats(&engine, 0, 0, 0).len();
    for string in [0, 1, 2] {
        let on = cursor(&engine, 0, 0, 0, Some(0), string);
        run(&mut engine, &EditCommand::new(EditCode::RemoveNote, on));
        assert_eq!(beats(&engine, 0, 0, 0).len(), count);
    }
    assert!(beats(&engine, 0, 0, 0)[0].is_rest(), "the last note went");

    let mut engine = self::engine();
    let chord = score(&engine).clone();
    let empty = cursor(&engine, 0, 0, 0, Some(0), 5);
    run(&mut engine, &EditCommand::new(EditCode::RemoveNote, empty));
    assert_eq!(score(&engine), &chord, "no note on that string: nothing");
    assert!(!engine.document().can_undo(), "and no undo step");
}

/// With a selection Del clears the selection's notes and never deletes a beat, rest or not.
#[test]
fn del_on_a_rest_with_a_selection_keeps_the_beat() {
    let mut engine = engine();
    let on = cursor(&engine, 0, 0, 0, Some(0), 0);
    run(&mut engine, &EditCommand::new(EditCode::ToggleRest, on));
    let rest = beats(&engine, 0, 0, 0)[0].id;
    let before = score(&engine).clone();
    let mut del = EditCommand::new(EditCode::RemoveNote, on);
    del.selection = Some(Selection {
        start_beat: Some(rest),
        end_beat: Some(rest),
        whole_bars: false,
        ..selection(&engine, &[0], 0, 0, 1)
    });
    run(&mut engine, &del);
    assert_eq!(score(&engine), &before, "the selected rest stays");
}

/// Drums: Del takes the pieces one by one (the cursor row counts from the top); a beat without
/// pieces is a rest, and the next Del deletes it.
#[test]
fn del_on_a_drum_rest_deletes_the_beat() {
    let mut engine = engine();
    let count = beats(&engine, 3, 0, 0).len();
    let pieces = beats(&engine, 3, 0, 0)[1].notes.len();
    assert!(pieces > 0);
    let on = cursor(&engine, 3, 0, 0, Some(1), 0);
    let del = EditCommand::new(EditCode::RemoveNote, on);
    for left in (0..pieces).rev() {
        run(&mut engine, &del);
        assert_eq!(beats(&engine, 3, 0, 0).len(), count);
        assert_eq!(beats(&engine, 3, 0, 0)[1].notes.len(), left);
    }
    assert!(beats(&engine, 3, 0, 0)[1].is_rest());
    run(&mut engine, &del);
    assert_eq!(beats(&engine, 3, 0, 0).len(), count - 1);
}

#[test]
fn a_typed_fret_with_a_selection_sets_every_selected_note() {
    let mut engine = engine();
    let all: Vec<Id> = beats(&engine, 0, 0, 0)
        .iter()
        .flat_map(|b| &b.notes)
        .map(|n| n.id)
        .collect();
    let strings = |engine: &Engine| -> Vec<(Id, u8)> {
        beats(engine, 0, 0, 0)
            .iter()
            .flat_map(|b| &b.notes)
            .filter_map(|n| match n.pitch {
                NotePitch::Fretted { string, .. } => Some((n.id, string)),
                _ => None,
            })
            .collect()
    };
    let before = strings(&engine);
    let on = cursor(&engine, 0, 0, 0, Some(0), 0);
    // Some notes: only those change, each on its own string.
    let chosen = vec![all[0], all[all.len() - 1]];
    let mut command = fret_command(on, 7);
    command.selection = Some(note_selection(&engine, chosen.clone()));
    run(&mut engine, &command);
    assert_eq!(strings(&engine), before, "the notes stay on their strings");
    for note in beats(&engine, 0, 0, 0).iter().flat_map(|b| &b.notes) {
        let fret = match note.pitch {
            NotePitch::Fretted { fret, .. } => fret,
            _ => continue,
        };
        if chosen.contains(&note.id) {
            assert_eq!(fret, 7);
        }
    }
    // The whole bar: every note.
    let mut bar_wide = fret_command(on, 3);
    bar_wide.selection = Some(selection(&engine, &[0], 0, 0, 15));
    run(&mut engine, &bar_wide);
    for note in beats(&engine, 0, 0, 0).iter().flat_map(|b| &b.notes) {
        if let NotePitch::Fretted { fret, .. } = note.pitch {
            assert_eq!(fret, 3);
        }
    }
    // Too high: nothing changes.
    let mut high = fret_command(on, 200);
    high.selection = Some(selection(&engine, &[0], 0, 0, 15));
    assert!(!run(&mut engine, &high).problems.is_empty());
}

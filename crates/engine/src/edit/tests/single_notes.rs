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

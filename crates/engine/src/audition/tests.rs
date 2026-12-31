// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which edits are heard, on the demo song: its first bar is eighths, the first one a chord
//! on the three low strings.

use model::{BeatPlace, Id};
use timing::Rational;

use crate::Engine;
use crate::edit::{CursorRef, EditCode, EditCommand, FLAG_AFTER, Selection};

fn staff(engine: &Engine) -> Id {
    engine.document().score().tracks[0].staves[0].id
}

fn bar(engine: &Engine, index: usize) -> Id {
    engine.document().score().master_bars[index].id
}

fn beat(engine: &Engine, bar: usize, index: usize) -> Id {
    engine.document().score().tracks[0].staves[0].bars[bar].voices[0].beats[index].id
}

fn at(engine: &Engine, bar_index: usize, index: usize, string: u8) -> CursorRef {
    CursorRef {
        staff: staff(engine),
        bar: bar(engine, bar_index),
        voice: 0,
        beat: Some(beat(engine, bar_index, index)),
        string,
    }
}

fn place(engine: &Engine, bar_index: usize, offset: Rational) -> BeatPlace {
    BeatPlace {
        staff: staff(engine),
        bar: bar(engine, bar_index),
        offset,
    }
}

/// Runs `command` and says where it is heard.
fn heard(engine: &mut Engine, command: &EditCommand) -> Option<BeatPlace> {
    engine.edit_v2_outcome(command).unwrap();
    let heard = engine.take_audition();
    assert_eq!(engine.take_audition(), None, "told once");
    heard
}

fn command(engine: &Engine, code: EditCode, index: usize, string: u8, a: u8) -> EditCommand {
    EditCommand {
        a,
        ..EditCommand::new(code, at(engine, 0, index, string))
    }
}

#[test]
fn a_fret_is_heard_where_it_is_typed_and_only_when_it_changes_the_sound() {
    let mut engine = Engine::demo();
    let second = command(&engine, EditCode::SetFret, 1, 3, 5);
    let expected = place(&engine, 0, Rational::new(1, 8));
    assert_eq!(heard(&mut engine, &second), Some(expected));
    // The same fret again changes nothing.
    assert_eq!(heard(&mut engine, &second), None);
    // Neither undo nor redo is heard.
    for code in [EditCode::Undo, EditCode::Redo] {
        let back = command(&engine, code, 1, 3, 0);
        assert_eq!(heard(&mut engine, &back), None);
    }
}

#[test]
fn removing_a_note_is_heard_while_the_beat_still_sounds() {
    let mut engine = Engine::demo();
    let expected = place(&engine, 0, Rational::ZERO);
    for string in [0, 1] {
        let remove = command(&engine, EditCode::RemoveNote, 0, string, 0);
        assert_eq!(heard(&mut engine, &remove), Some(expected));
    }
    // The last note goes: there is nothing to hear.
    let remove = command(&engine, EditCode::RemoveNote, 0, 2, 0);
    assert_eq!(heard(&mut engine, &remove), None);
}

#[test]
fn a_dynamic_is_heard_for_one_beat_but_not_for_a_selection() {
    let mut engine = Engine::demo();
    let one = command(&engine, EditCode::SetDynamic, 0, 0, 7);
    let expected = place(&engine, 0, Rational::ZERO);
    assert_eq!(heard(&mut engine, &one), Some(expected));
    let selection = Selection {
        start_bar: bar(&engine, 1),
        start_beat: None,
        end_bar: bar(&engine, 1),
        end_beat: None,
        staves: vec![staff(&engine)],
        voices: 15,
        pieces: None,
        notes: None,
        whole_bars: false,
        whole_tracks: false,
    };
    let many = EditCommand {
        a: 7,
        selection: Some(selection),
        ..EditCommand::new(EditCode::SetDynamic, at(&engine, 1, 0, 0))
    };
    assert_eq!(heard(&mut engine, &many), None);
}

#[test]
fn what_only_moves_beats_is_not_heard() {
    let mut engine = Engine::demo();
    for code in [EditCode::Longer, EditCode::InsertBeat, EditCode::DeleteBeat] {
        let edit = command(&engine, code, 0, 0, 0);
        assert_eq!(heard(&mut engine, &edit), None, "{code:?}");
    }
}

#[test]
fn the_first_note_of_a_new_bar_is_heard() {
    let mut engine = Engine::demo();
    let last = CursorRef {
        staff: staff(&engine),
        bar: bar(&engine, 31),
        voice: 0,
        beat: None,
        string: 0,
    };
    let insert = EditCommand {
        flags: FLAG_AFTER,
        ..EditCommand::new(EditCode::InsertBars, last)
    };
    assert_eq!(heard(&mut engine, &insert), None);
    let end = CursorRef {
        bar: bar(&engine, 32),
        ..last
    };
    let typed = EditCommand {
        a: 3,
        ..EditCommand::new(EditCode::SetFret, end)
    };
    let expected = place(&engine, 32, Rational::ZERO);
    assert_eq!(heard(&mut engine, &typed), Some(expected));
}

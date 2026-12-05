// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of shifting and transposing notes.

use super::*;

/// A blank guitar (standard tuning, 40 45 50 55 59 64) with one beat in bar 1 holding these
/// (string, fret) notes; the cursor on that beat, on the first note's string.
fn guitar_with(notes: &[(u8, u8)]) -> (Engine, CursorRef) {
    let mut engine = Engine::blank("Guitar");
    let mut at = cursor(&engine, 0, 0, 0, None, notes[0].0);
    for &(string, fret) in notes {
        let outcome = run(&mut engine, &fret_command(CursorRef { string, ..at }, fret));
        at.beat = outcome.cursor.unwrap().beat;
    }
    at.string = notes[0].0;
    (engine, at)
}

fn pitches(engine: &Engine) -> Vec<NotePitch> {
    let mut list: Vec<NotePitch> = beats(engine, 0, 0, 0)[0]
        .notes
        .iter()
        .map(|n| n.pitch)
        .collect();
    list.sort_by_key(|p| match *p {
        NotePitch::Fretted { string, .. } => string,
        _ => 0,
    });
    list
}

fn shift(at: CursorRef, down: bool) -> EditCommand {
    EditCommand {
        b: u8::from(down),
        ..EditCommand::new(EditCode::ShiftString, at)
    }
}

fn transpose(at: CursorRef, semitones: u8, down: bool) -> EditCommand {
    EditCommand {
        a: semitones,
        b: u8::from(down),
        ..EditCommand::new(EditCode::Transpose, at)
    }
}

const fn on(string: u8, fret: u8) -> NotePitch {
    NotePitch::Fretted { string, fret }
}

fn beats_of(score: &Score, track: usize, bar: usize, voice: u8) -> &[Beat] {
    score.tracks[track].staves[0].bars[bar]
        .voices
        .iter()
        .find(|v| v.slot == voice)
        .map_or(&[][..], |v| &v.beats)
}

#[test]
fn shifting_a_note_keeps_its_pitch_and_the_cursor_follows() {
    // A string, fret 5 (D3 = 50) up to the D string: fret 0; the cursor goes with it.
    let (mut engine, at) = guitar_with(&[(1, 5)]);
    let outcome = run(&mut engine, &shift(at, false));
    assert_eq!(pitches(&engine), vec![on(2, 0)]);
    assert_eq!(outcome.cursor.unwrap().string, 2);
    assert!(outcome.problems.is_empty());
    // Back down: fret 5 on the A string again.
    let moved = outcome.cursor.unwrap();
    run(&mut engine, &shift(moved, true));
    assert_eq!(pitches(&engine), vec![on(1, 5)]);
    // G to B string: a major third apart (55 to 59), not a fourth.
    let (mut engine, at) = guitar_with(&[(3, 4)]);
    run(&mut engine, &shift(at, false));
    assert_eq!(pitches(&engine), vec![on(4, 0)]);
    // One undo step takes it back.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(pitches(&engine), vec![on(3, 4)]);
}

#[test]
fn shifting_refuses_a_missing_string_a_negative_fret_and_a_taken_string() {
    // Fret 2 on the A string is below the open D string.
    let (mut engine, at) = guitar_with(&[(1, 2)]);
    let before = score(&engine).clone();
    let outcome = run(&mut engine, &shift(at, false));
    assert_eq!(outcome.problems[0].0, Problem::NoStringThere);
    assert_eq!(score(&engine), &before);
    // No string above the high E.
    let (mut engine, at) = guitar_with(&[(5, 3)]);
    let outcome = run(&mut engine, &shift(at, false));
    assert_eq!(outcome.problems[0].0, Problem::NoStringThere);
    // The note above is in the way (it stays: only the cursor's note moves).
    let (mut engine, at) = guitar_with(&[(1, 7), (2, 7)]);
    let before = score(&engine).clone();
    let outcome = run(&mut engine, &shift(at, false));
    assert_eq!(outcome.problems[0].0, Problem::Occupied);
    assert_eq!(score(&engine), &before);
    // Selected, the whole chord moves together.
    let mut command = shift(at, false);
    command.selection = Some(selection(&engine, &[0], 0, 0, 1));
    let outcome = run(&mut engine, &command);
    assert!(outcome.problems.is_empty());
    assert_eq!(pitches(&engine), vec![on(2, 2), on(3, 2)]);
}

#[test]
fn transposing_keeps_the_string_while_the_fret_fits() {
    let (mut engine, at) = guitar_with(&[(0, 3), (1, 5)]);
    let mut command = transpose(at, 1, false);
    command.selection = Some(selection(&engine, &[0], 0, 0, 1));
    run(&mut engine, &command);
    assert_eq!(pitches(&engine), vec![on(0, 4), on(1, 6)]);
    // An octave down from fret 4 on the low E has no place on the guitar: nothing changes.
    command.a = 12;
    command.b = 1;
    let before = score(&engine).clone();
    let outcome = run(&mut engine, &command);
    assert_eq!(outcome.problems[0].0, Problem::NoString);
    assert_eq!(score(&engine), &before);
    // An octave up fits on the same strings.
    command.b = 0;
    run(&mut engine, &command);
    assert_eq!(pitches(&engine), vec![on(0, 16), on(1, 18)]);
    // Undo is one step for the whole selection.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(pitches(&engine), vec![on(0, 4), on(1, 6)]);
}

#[test]
fn transposing_out_of_a_string_moves_to_the_nearest_free_string() {
    // Open A (45) a semitone down: 44 is fret 4 on the low E; the cursor follows.
    let (mut engine, at) = guitar_with(&[(1, 0)]);
    let outcome = run(&mut engine, &transpose(at, 1, true));
    assert_eq!(pitches(&engine), vec![on(0, 4)]);
    assert_eq!(outcome.cursor.unwrap().string, 0);
    // With the low E taken, there is no other place: refused.
    let (mut engine, at) = guitar_with(&[(1, 0), (0, 3)]);
    let before = score(&engine).clone();
    let outcome = run(&mut engine, &transpose(at, 1, true));
    assert_eq!(outcome.problems[0].0, Problem::NoString);
    assert_eq!(score(&engine), &before);
    // The highest fret of the high E a semitone up: above the guitar.
    let (mut engine, at) = guitar_with(&[(5, MAX_FRET)]);
    let outcome = run(&mut engine, &transpose(at, 1, false));
    assert_eq!(outcome.problems[0].0, Problem::NoString);
    // The highest fret of the B string a semitone up: fret 26 on the high E.
    let (mut engine, at) = guitar_with(&[(4, MAX_FRET)]);
    run(&mut engine, &transpose(at, 1, false));
    assert_eq!(pitches(&engine), vec![on(5, 26)]);
}

#[test]
fn drums_have_no_pitch_to_transpose() {
    let mut engine = engine();
    let drums = cursor(&engine, 3, 0, 0, Some(0), 0);
    let before = score(&engine).clone();
    for command in [transpose(drums, 1, false), shift(drums, true)] {
        let outcome = run(&mut engine, &command);
        assert_eq!(outcome.problems[0].0, Problem::NoPitch);
    }
    assert_eq!(score(&engine), &before);
    // A selection over guitar and drums transposes the guitar and leaves the drums.
    let mut command = transpose(cursor(&engine, 0, 0, 0, Some(0), 0), 2, false);
    command.selection = Some(selection(&engine, &[0, 3], 0, 0, 1));
    let outcome = run(&mut engine, &command);
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    assert_eq!(beats(&engine, 3, 0, 0), beats_of(&before, 3, 0, 0));
    assert_ne!(beats(&engine, 0, 0, 0), beats_of(&before, 0, 0, 0));
}

#[test]
fn the_string_and_transpose_codes_round_trip() {
    for code in [EditCode::ShiftString, EditCode::Transpose] {
        assert_eq!(EditCode::from_u8(code as u8), Some(code));
        let at = CursorRef {
            staff: sample_id(1),
            bar: sample_id(2),
            voice: 0,
            beat: Some(sample_id(3)),
            string: 4,
        };
        let command = EditCommand {
            a: 12,
            b: 1,
            ..EditCommand::new(code, at)
        };
        assert_eq!(decode_edit(&encode_edit(&command)), Some(command));
    }
}

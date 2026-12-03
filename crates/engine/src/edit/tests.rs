// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the editing commands, on the demo song.

use model::{Beat, Duration, Id, NotePitch, NoteValue, Score, Voice};
use timing::Rational;

use super::*;
use crate::protocol::{FLAG_CURSOR, FLAG_DIRTY, FLAG_PROBLEM, FLAG_SELECTION};
use crate::{Engine, Error};

fn engine() -> Engine {
    Engine::demo()
}

fn score(engine: &Engine) -> &Score {
    engine.document().score()
}

fn staff(engine: &Engine, track: usize) -> Id {
    score(engine).tracks[track].staves[0].id
}

fn bar(engine: &Engine, index: usize) -> Id {
    score(engine).master_bars[index].id
}

fn beat_id(engine: &Engine, track: usize, bar: usize, voice: u8, index: usize) -> Id {
    score(engine).tracks[track].staves[0].bars[bar]
        .voices
        .iter()
        .find(|v| v.slot == voice)
        .unwrap()
        .beats[index]
        .id
}

fn beats(engine: &Engine, track: usize, bar: usize, voice: u8) -> &[Beat] {
    score(engine).tracks[track].staves[0].bars[bar]
        .voices
        .iter()
        .find(|v| v.slot == voice)
        .map_or(&[][..], |v| &v.beats)
}

/// A cursor on a beat (by index) of a track's bar, or at the end slot.
fn cursor(
    engine: &Engine,
    track: usize,
    bar_index: usize,
    voice: u8,
    beat: Option<usize>,
    string: u8,
) -> CursorRef {
    CursorRef {
        staff: staff(engine, track),
        bar: bar(engine, bar_index),
        voice,
        beat: beat.map(|i| beat_id(engine, track, bar_index, voice, i)),
        string,
    }
}

fn run(engine: &mut Engine, command: &EditCommand) -> Outcome {
    engine.edit_v2_outcome(command).unwrap().1
}

fn fret_command(cursor: CursorRef, fret: u8) -> EditCommand {
    EditCommand {
        a: fret,
        ..EditCommand::new(EditCode::SetFret, cursor)
    }
}

/// A bar for every staff with nothing in it, after bar 31: the end slot of all voices.
fn with_empty_bar(engine: &mut Engine) -> usize {
    let last = bar(engine, 31);
    let command = EditCommand {
        flags: FLAG_AFTER,
        ..EditCommand::new(
            EditCode::InsertBars,
            CursorRef {
                staff: staff(engine, 0),
                bar: last,
                voice: 0,
                beat: None,
                string: 0,
            },
        )
    };
    run(engine, &command);
    32
}

/// The content of a score without the IDs of beats and notes, for comparing copies.
fn strip(beats: &[Beat]) -> Vec<Beat> {
    beats
        .iter()
        .map(|b| {
            let mut b = b.clone();
            b.id = Id {
                origin: 0,
                counter: 0,
            };
            for note in &mut b.notes {
                note.id = b.id;
            }
            b
        })
        .collect()
}

fn selection(
    engine: &Engine,
    tracks: &[usize],
    first: usize,
    last: usize,
    voices: u8,
) -> Selection {
    Selection {
        start_bar: bar(engine, first),
        start_beat: None,
        end_bar: bar(engine, last),
        end_beat: None,
        staves: tracks.iter().map(|&t| staff(engine, t)).collect(),
        voices,
        pieces: None,
        notes: None,
        whole_bars: true,
    }
}

// ---- The binary form ------------------------------------------------------------------------

fn sample_id(n: u32) -> Id {
    Id {
        origin: 0x1234_5678_9abc_def0,
        counter: n,
    }
}

fn sample_selection() -> Selection {
    Selection {
        start_bar: sample_id(1),
        start_beat: None,
        end_bar: sample_id(2),
        end_beat: Some(sample_id(3)),
        staves: vec![sample_id(4), sample_id(5), sample_id(6)],
        voices: 0b0101,
        pieces: Some(vec![1, 3, 7]),
        notes: Some(vec![sample_id(8), sample_id(9)]),
        whole_bars: true,
    }
}

#[test]
fn every_command_round_trips_with_and_without_its_tails() {
    let cursor = CursorRef {
        staff: sample_id(10),
        bar: sample_id(11),
        voice: 2,
        beat: Some(sample_id(12)),
        string: 5,
    };
    for code in 1..=27u8 {
        let code = EditCode::from_u8(code).unwrap();
        let mut command = EditCommand {
            a: 3,
            b: 2,
            c: 7,
            flags: FLAG_KEEP_FRET | FLAG_AFTER,
            ..EditCommand::new(code, cursor)
        };
        // These codes always carry their tail.
        if code == EditCode::MoveNote {
            command.target = Some(MoveTarget {
                bar: sample_id(21),
                beat: Some(sample_id(22)),
                voice: 0,
                string: 1,
                fret: 3,
            });
        }
        if code.has_section() {
            command.section = Some(SectionTail {
                section: sample_id(32),
                before: None,
            });
        }
        let bytes = encode_edit(&command);
        let plain_length = HEADER_BYTES
            + match code {
                EditCode::MoveNote => 28,
                c if c.has_section() => 24,
                _ => 0,
            };
        assert_eq!(bytes.len(), plain_length, "{code:?}");
        assert_eq!(decode_edit(&bytes).as_ref(), Some(&command), "{code:?}");

        command.cursor.beat = None;
        command.selection = Some(sample_selection());
        command.text = Some("taktloft ♯ text".to_string());
        if code == EditCode::MoveNote {
            command.target = Some(MoveTarget {
                bar: sample_id(20),
                beat: None,
                voice: 1,
                string: 2,
                fret: 9,
            });
        }
        if code.has_section() {
            command.section = Some(SectionTail {
                section: sample_id(30),
                before: Some(sample_id(31)),
            });
        }
        let bytes = encode_edit(&command);
        assert_eq!(decode_edit(&bytes).as_ref(), Some(&command), "{code:?}");
        // Cut short anywhere, or with something appended: refused (a text tail takes
        // everything that is left).
        for length in [0, 1, 20, HEADER_BYTES - 1, bytes.len() - 1] {
            assert!(
                decode_edit(&bytes[..length]).is_none()
                    || command.text.is_some() && length >= HEADER_BYTES,
                "{code:?} {length}"
            );
        }
    }
    let selection = sample_selection();
    let mut bytes = Vec::new();
    encode_selection(&selection, &mut bytes);
    assert_eq!(bytes.len() % 4, 0);
    assert_eq!(decode_selection(&bytes), Some(selection));
}

#[test]
fn garbage_is_an_invalid_command_and_the_legacy_command_still_works() {
    let mut engine = engine();
    assert!(matches!(
        engine.edit(&[MARKER, 99, 0, 0]),
        Err(Error::InvalidCommand(4))
    ));
    let mut bytes = vec![0u8; HEADER_BYTES];
    bytes[0] = MARKER;
    bytes[1] = 0; // no such code
    assert!(matches!(
        engine.edit(&bytes),
        Err(Error::InvalidCommand(52))
    ));
    // A v2 command with a wrong tail length.
    let command = fret_command(cursor(&engine, 0, 0, 0, Some(0), 0), 5);
    let mut good = encode_edit(&command);
    good.push(0);
    assert!(decode_edit(&good).is_none());

    // The legacy command (the 52-byte one) is untouched.
    let score = score(&engine);
    let staff = &score.tracks[0].staves[0];
    let beat = &staff.bars[0].voices[0].beats[0];
    let legacy = crate::protocol::Command {
        kind: crate::protocol::CommandKind::SetFret,
        voice: 0,
        string: 0,
        fret: 9,
        staff: staff.id,
        bar: score.master_bars[0].id,
        beat: beat.id,
        note: Some(beat.notes[0].id),
    };
    engine
        .edit(&crate::protocol::encode_command(&legacy))
        .unwrap();
    assert_eq!(
        score_pitch(&engine, 0, 0, 0, 0, 0),
        NotePitch::Fretted { string: 0, fret: 9 }
    );
}

fn score_pitch(
    engine: &Engine,
    track: usize,
    bar: usize,
    voice: u8,
    beat: usize,
    note: usize,
) -> NotePitch {
    beats(engine, track, bar, voice)[beat].notes[note].pitch
}

#[test]
fn a_v2_update_carries_the_cursor_and_the_dirty_mark() {
    let mut engine = engine();
    let at = cursor(&engine, 0, 3, 0, Some(1), 0);
    let (message, outcome) = engine.edit_v2_outcome(&fret_command(at, 7)).unwrap();
    let flags = u32::from_le_bytes(message[8..12].try_into().unwrap());
    assert_eq!(u32::from_le_bytes(message[4..8].try_into().unwrap()), 4);
    assert_eq!(flags & FLAG_CURSOR, FLAG_CURSOR);
    assert_eq!(flags & FLAG_DIRTY, FLAG_DIRTY);
    assert_eq!(flags & (FLAG_PROBLEM | FLAG_SELECTION), 0);
    assert_eq!(outcome.cursor, Some(at));
    // Only the cursor follows the columns: its last 44 bytes.
    let tail = &message[message.len() - 44..];
    let word = |k: usize| u32::from_le_bytes(tail[4 * k..4 * k + 4].try_into().unwrap());
    assert_eq!(word(0), at.staff.origin as u32);
    assert_eq!(word(2), at.staff.counter);
    assert_eq!(word(8), at.beat.unwrap().counter);
    assert_eq!(tail[36], 0, "voice");
    assert_eq!(word(10), 3, "the column of the cursor's bar");
}

// ---- Entering notes -------------------------------------------------------------------------

#[test]
fn typing_frets_at_the_end_slot_appends_beats_with_the_previous_duration() {
    let mut engine = engine();
    let new_bar = with_empty_bar(&mut engine);
    let mut at = cursor(&engine, 0, new_bar, 0, None, 2);
    // Nothing before in this bar, the bar before ends with an eighth.
    let first = run(&mut engine, &fret_command(at, 5));
    at = first.cursor.unwrap();
    assert!(at.beat.is_some());
    let second = run(
        &mut engine,
        &fret_command(CursorRef { beat: None, ..at }, 7),
    );
    let list = beats(&engine, 0, new_bar, 0);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].duration.value, NoteValue::Eighth);
    assert_eq!(list[1].duration, list[0].duration);
    assert_eq!(second.cursor.unwrap().beat, Some(list[1].id));
    assert_eq!(
        list[1].notes[0].pitch,
        NotePitch::Fretted { string: 2, fret: 7 }
    );
    // Typing on the cursor's beat changes the fret instead of adding a beat.
    run(&mut engine, &fret_command(second.cursor.unwrap(), 9));
    let list = beats(&engine, 0, new_bar, 0);
    assert_eq!(list.len(), 2);
    assert_eq!(list[1].notes.len(), 1);
    assert_eq!(
        list[1].notes[0].pitch,
        NotePitch::Fretted { string: 2, fret: 9 }
    );
}

#[test]
fn a_note_value_at_the_end_slot_is_used_by_the_next_beat() {
    let mut engine = engine();
    let new_bar = with_empty_bar(&mut engine);
    let at = cursor(&engine, 0, new_bar, 0, None, 0);
    let half = EditCommand {
        c: NoteValue::Half as u8,
        ..EditCommand::new(EditCode::SetNoteValue, at)
    };
    let outcome = run(&mut engine, &half);
    assert_eq!(outcome.cursor, Some(at));
    assert!(
        beats(&engine, 0, new_bar, 0).is_empty(),
        "nothing is written yet"
    );
    run(&mut engine, &fret_command(at, 3));
    assert_eq!(
        beats(&engine, 0, new_bar, 0)[0].duration.value,
        NoteValue::Half
    );
    // The value stays for the beats after it, through the voice's last beat.
    run(&mut engine, &fret_command(at, 4));
    assert_eq!(
        beats(&engine, 0, new_bar, 0)[1].duration.value,
        NoteValue::Half
    );
    // Dots and tuplets toggle.
    let on_beat = cursor(&engine, 0, new_bar, 0, Some(0), 0);
    run(&mut engine, &EditCommand::new(EditCode::ToggleDot, on_beat));
    assert_eq!(beats(&engine, 0, new_bar, 0)[0].duration.dots, 1);
    run(&mut engine, &EditCommand::new(EditCode::ToggleDot, on_beat));
    assert_eq!(beats(&engine, 0, new_bar, 0)[0].duration.dots, 0);
    run(
        &mut engine,
        &EditCommand::new(EditCode::ToggleTuplet, on_beat),
    );
    assert_eq!(
        beats(&engine, 0, new_bar, 0)[0].duration.tuplet,
        Some(model::Tuplet {
            actual: 3,
            normal: 2
        })
    );
    run(&mut engine, &EditCommand::new(EditCode::Shorter, on_beat));
    assert_eq!(
        beats(&engine, 0, new_bar, 0)[0].duration.value,
        NoteValue::Quarter
    );
    run(&mut engine, &EditCommand::new(EditCode::Longer, on_beat));
    assert_eq!(
        beats(&engine, 0, new_bar, 0)[0].duration.value,
        NoteValue::Half
    );
}

#[test]
fn rests_append_at_the_end_slot_and_notes_become_rests() {
    let mut engine = engine();
    let new_bar = with_empty_bar(&mut engine);
    let at = cursor(&engine, 0, new_bar, 0, None, 0);
    for _ in 0..3 {
        let outcome = run(&mut engine, &EditCommand::new(EditCode::ToggleRest, at));
        assert_eq!(outcome.cursor, Some(at), "the cursor stays at the end slot");
    }
    let list = beats(&engine, 0, new_bar, 0);
    assert_eq!(list.len(), 3);
    assert!(list.iter().all(|b| b.is_rest()));
    // A beat with notes becomes a rest.
    let on = cursor(&engine, 0, 0, 0, Some(0), 0);
    assert!(!beats(&engine, 0, 0, 0)[0].is_rest());
    run(&mut engine, &EditCommand::new(EditCode::ToggleRest, on));
    assert!(beats(&engine, 0, 0, 0)[0].is_rest());
}

#[test]
fn a_tie_on_an_empty_string_copies_the_previous_fret_tied() {
    let mut engine = engine();
    let new_bar = with_empty_bar(&mut engine);
    let at = cursor(&engine, 0, new_bar, 0, None, 4);
    let typed = run(&mut engine, &fret_command(at, 6));
    // The next beat at the end slot, tied: a new beat with the same fret, tied.
    let tie_at = CursorRef {
        beat: None,
        ..typed.cursor.unwrap()
    };
    let outcome = run(&mut engine, &EditCommand::new(EditCode::ToggleTie, tie_at));
    let list = beats(&engine, 0, new_bar, 0);
    assert_eq!(list.len(), 2);
    assert_eq!(
        list[1].notes[0].pitch,
        NotePitch::Fretted { string: 4, fret: 6 }
    );
    assert!(list[1].notes[0].tied);
    assert_eq!(outcome.cursor.unwrap().beat, Some(list[1].id));
    // On an existing beat without a note on that string: the previous fret is added, tied.
    let on_second = cursor(&engine, 0, new_bar, 0, Some(1), 3);
    run(&mut engine, &fret_command(on_second, 2));
    let third_at = cursor(&engine, 0, new_bar, 0, Some(1), 4);
    // Toggling a note that is there flips its tie.
    run(
        &mut engine,
        &EditCommand::new(EditCode::ToggleTie, third_at),
    );
    assert!(
        !beats(&engine, 0, new_bar, 0)[1]
            .notes
            .iter()
            .find(|n| matches!(n.pitch, NotePitch::Fretted { string: 4, .. }))
            .unwrap()
            .tied
    );
}

#[test]
fn a_fret_out_of_range_changes_nothing() {
    let mut engine = engine();
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 1, 0, Some(0), 0);
    let outcome = run(&mut engine, &fret_command(at, 31));
    assert_eq!(outcome.problems[0].0, Problem::NoteOutOfRange);
    assert_eq!(outcome.cursor, Some(at));
    assert_eq!(score(&engine), &before);
    assert!(!engine.document().can_undo());
    // A string the instrument doesn't have.
    let outcome = run(&mut engine, &fret_command(CursorRef { string: 9, ..at }, 3));
    assert_eq!(outcome.problems[0].0, Problem::NoteOutOfRange);
    // A drum that is not in the kit.
    let drums = cursor(&engine, 3, 0, 0, Some(0), 0);
    let outcome = run(&mut engine, &fret_command(drums, 99));
    assert_eq!(outcome.problems[0].0, Problem::NotInKit);
    assert_eq!(score(&engine), &before);
}

#[test]
fn drums_are_typed_by_midi_number_and_toggle() {
    let mut engine = engine();
    let on = cursor(&engine, 3, 0, 0, Some(1), 0);
    let before = beats(&engine, 3, 0, 0)[1].notes.len();
    // 35 = kick: not on the second hand beat; typing adds it, typing again takes it away.
    run(&mut engine, &fret_command(on, 35));
    assert_eq!(beats(&engine, 3, 0, 0)[1].notes.len(), before + 1);
    run(&mut engine, &fret_command(on, 35));
    assert_eq!(beats(&engine, 3, 0, 0)[1].notes.len(), before);
}

#[test]
fn removing_a_note_and_deleting_beats() {
    let mut engine = engine();
    // The chord of guitar 1, bar 0, beat 0: strings 0, 1 and 2.
    let on = cursor(&engine, 0, 0, 0, Some(0), 1);
    run(&mut engine, &EditCommand::new(EditCode::RemoveNote, on));
    let notes = &beats(&engine, 0, 0, 0)[0].notes;
    assert_eq!(notes.len(), 2);
    assert!(
        !notes
            .iter()
            .any(|n| matches!(n.pitch, NotePitch::Fretted { string: 1, .. }))
    );

    let count = beats(&engine, 0, 0, 0).len();
    let outcome = run(&mut engine, &EditCommand::new(EditCode::DeleteBeat, on));
    assert_eq!(beats(&engine, 0, 0, 0).len(), count - 1);
    // The cursor moves to the beat that followed.
    assert_eq!(
        outcome.cursor.unwrap().beat,
        Some(beats(&engine, 0, 0, 0)[0].id)
    );
    // Deleting at the end slot does nothing.
    let end = cursor(&engine, 0, 0, 0, None, 0);
    run(&mut engine, &EditCommand::new(EditCode::DeleteBeat, end));
    assert_eq!(beats(&engine, 0, 0, 0).len(), count - 1);

    // A rest in front of a beat takes the beat's duration.
    let first = cursor(&engine, 0, 0, 0, Some(0), 0);
    let outcome = run(&mut engine, &EditCommand::new(EditCode::InsertBeat, first));
    let list = beats(&engine, 0, 0, 0);
    assert!(list[0].is_rest());
    assert_eq!(list[0].duration, list[1].duration);
    assert_eq!(outcome.cursor.unwrap().beat, Some(list[0].id));
}

#[test]
fn effects_toggle_on_the_cursor_note_or_the_selection() {
    let mut engine = engine();
    let on = cursor(&engine, 0, 0, 0, Some(0), 1);
    let palm = EditCommand {
        a: 1,
        ..EditCommand::new(EditCode::ToggleNoteEffect, on)
    };
    run(&mut engine, &palm);
    let notes = &beats(&engine, 0, 0, 0)[0].notes;
    assert!(
        notes
            .iter()
            .find(|n| matches!(n.pitch, NotePitch::Fretted { string: 1, .. }))
            .unwrap()
            .effects
            .palm_mute
    );
    assert!(!notes[0].effects.palm_mute, "the other notes are untouched");
    run(&mut engine, &palm);
    assert!(
        !beats(&engine, 0, 0, 0)[0]
            .notes
            .iter()
            .any(|n| n.effects.palm_mute)
    );

    // On a selection: set on all, then off for all.
    let mut command = EditCommand {
        a: 1,
        ..EditCommand::new(EditCode::ToggleNoteEffect, on)
    };
    command.selection = Some(selection(&engine, &[0], 0, 0, 1));
    run(&mut engine, &command);
    assert!(
        beats(&engine, 0, 0, 0)
            .iter()
            .flat_map(|b| &b.notes)
            .all(|n| n.effects.palm_mute)
    );
    run(&mut engine, &command);
    assert!(
        !beats(&engine, 0, 0, 0)
            .iter()
            .flat_map(|b| &b.notes)
            .any(|n| n.effects.palm_mute)
    );

    // Accents cycle: accent, heavy accent, none.
    let accent = EditCommand {
        a: 9,
        ..EditCommand::new(EditCode::ToggleNoteEffect, on)
    };
    let flags = |engine: &Engine| {
        beats(engine, 0, 0, 0)[0]
            .notes
            .iter()
            .find(|n| matches!(n.pitch, NotePitch::Fretted { string: 1, .. }))
            .unwrap()
            .effects
            .accent_flags
    };
    run(&mut engine, &accent);
    assert_eq!(flags(&engine), model::articulation::ACCENT);
    run(&mut engine, &accent);
    assert_eq!(flags(&engine), model::articulation::HEAVY_ACCENT);
    run(&mut engine, &accent);
    assert_eq!(flags(&engine), 0);

    // Beat effects and dynamics.
    let stroke = EditCommand {
        a: 5,
        ..EditCommand::new(EditCode::ToggleBeatEffect, on)
    };
    run(&mut engine, &stroke);
    assert!(beats(&engine, 0, 0, 0)[0].stroke.is_some());
    run(&mut engine, &stroke);
    assert!(beats(&engine, 0, 0, 0)[0].stroke.is_none());
    let loud = EditCommand {
        a: 5,
        ..EditCommand::new(EditCode::SetDynamic, on)
    };
    run(&mut engine, &loud);
    assert_eq!(beats(&engine, 0, 0, 0)[0].dynamic, model::Dynamic::F);
    // One step louder or softer, from each beat's own dynamic, stopping at fff and ppp.
    let step = |b: u8| EditCommand {
        b,
        ..EditCommand::new(EditCode::SetDynamic, on)
    };
    run(&mut engine, &step(1));
    assert_eq!(beats(&engine, 0, 0, 0)[0].dynamic, model::Dynamic::FF);
    for _ in 0..3 {
        run(&mut engine, &step(1));
    }
    assert_eq!(beats(&engine, 0, 0, 0)[0].dynamic, model::Dynamic::FFF);
    run(&mut engine, &step(2));
    assert_eq!(beats(&engine, 0, 0, 0)[0].dynamic, model::Dynamic::FF);
    for _ in 0..9 {
        run(&mut engine, &step(2));
    }
    assert_eq!(beats(&engine, 0, 0, 0)[0].dynamic, model::Dynamic::PPP);
}

#[test]
fn bars_are_inserted_and_deleted_for_all_tracks() {
    let mut engine = engine();
    let tracks = score(&engine).tracks.len();
    let at = cursor(&engine, 0, 2, 0, Some(0), 0);
    let before_bar = bar(&engine, 2);
    let insert = EditCommand {
        a: 2,
        ..EditCommand::new(EditCode::InsertBars, at)
    };
    let outcome = run(&mut engine, &insert);
    assert_eq!(score(&engine).master_bars.len(), 34);
    assert_eq!(score(&engine).master_bars[4].id, before_bar);
    let new_first = outcome.cursor.unwrap();
    assert_eq!(new_first.bar, bar(&engine, 2));
    assert_eq!(new_first.beat, None);
    for track in &score(&engine).tracks {
        assert_eq!(track.staves[0].bars.len(), 34);
    }
    assert_eq!(score(&engine).tracks.len(), tracks);

    // Delete them again: the selection's bars, rounded outwards.
    let mut delete = EditCommand::new(EditCode::DeleteBars, new_first);
    delete.selection = Some(selection(&engine, &[0], 2, 3, 15));
    let outcome = run(&mut engine, &delete);
    assert_eq!(score(&engine).master_bars.len(), 32);
    assert_eq!(outcome.cursor.unwrap().bar, before_bar);

    // The last bar can't go.
    let mut all = EditCommand::new(EditCode::DeleteBars, new_first);
    all.selection = Some(selection(&engine, &[0], 0, 31, 15));
    let before = score(&engine).clone();
    let outcome = run(&mut engine, &all);
    assert_eq!(outcome.problems[0].0, Problem::LastBar);
    assert_eq!(score(&engine), &before);
}

#[test]
fn a_click_on_the_staff_adds_a_note_on_the_best_string() {
    let mut engine = engine();
    // Guitar 1 is in the treble clef, key F# minor (one sharp). The top line is the written
    // F5, here F#: sounding F#4 = 66, the lowest fret on the highest free string.
    let on = cursor(&engine, 0, 0, 0, Some(0), 5);
    let command = EditCommand {
        a: 64,
        ..EditCommand::new(EditCode::AddStaffPosition, on)
    };
    run(&mut engine, &command);
    let notes = &beats(&engine, 0, 0, 0)[0].notes;
    assert!(
        notes
            .iter()
            .any(|n| n.pitch == NotePitch::Fretted { string: 5, fret: 2 })
    );
    // A drum staff takes the piece on that line: the snare is on line 3.
    let drums = cursor(&engine, 3, 0, 0, Some(1), 0);
    let command = EditCommand {
        a: 64 + 8,
        ..EditCommand::new(EditCode::AddStaffPosition, drums)
    };
    let before = beats(&engine, 3, 0, 0)[1].notes.len();
    run(&mut engine, &command);
    assert_eq!(beats(&engine, 3, 0, 0)[1].notes.len(), before + 1);
    // A line nothing sits on: not in the kit.
    let command = EditCommand {
        a: 64 + 30,
        ..EditCommand::new(EditCode::AddStaffPosition, drums)
    };
    let outcome = run(&mut engine, &command);
    assert_eq!(outcome.problems[0].0, Problem::NotInKit);
}

#[test]
fn dragging_a_note_moves_it_and_refuses_a_taken_string() {
    let mut engine = engine();
    // Guitar 2, bar 8, first beat: string 1, fret 2 (pitch 47). Dragged to string 0 it keeps
    // its pitch: fret 7.
    let on = cursor(&engine, 1, 8, 0, Some(0), 1);
    let mut command = EditCommand::new(EditCode::MoveNote, on);
    command.target = Some(MoveTarget {
        bar: on.bar,
        beat: on.beat,
        voice: 0,
        string: 0,
        fret: 0,
    });
    run(&mut engine, &command);
    assert_eq!(
        score_pitch(&engine, 1, 8, 0, 0, 0),
        NotePitch::Fretted { string: 0, fret: 7 }
    );
    // To a string where that pitch is below the open string: out of range, nothing changes.
    let before = score(&engine).clone();
    command.target = Some(MoveTarget {
        string: 5,
        ..command.target.unwrap()
    });
    let outcome = run(
        &mut engine,
        &EditCommand {
            cursor: CursorRef { string: 0, ..on },
            ..command.clone()
        },
    );
    assert_eq!(outcome.problems[0].0, Problem::NoteOutOfRange);
    assert_eq!(score(&engine), &before);

    // To another beat: the note keeps its ID, and a taken string is refused.
    let chord = cursor(&engine, 0, 0, 0, Some(0), 1);
    let note_id = beats(&engine, 0, 0, 0)[0]
        .notes
        .iter()
        .find(|n| matches!(n.pitch, NotePitch::Fretted { string: 1, .. }))
        .unwrap()
        .id;
    let mut command = EditCommand::new(EditCode::MoveNote, chord);
    command.target = Some(MoveTarget {
        bar: chord.bar,
        beat: Some(beat_id(&engine, 0, 0, 0, 1)),
        voice: 0,
        string: 1,
        fret: 4,
    });
    let before = score(&engine).clone();
    let outcome = run(&mut engine, &command);
    assert_eq!(outcome.problems[0].0, Problem::Occupied);
    assert_eq!(score(&engine), &before);
    // The last beat of the bar has a note on string 0 only.
    command.target = Some(MoveTarget {
        beat: Some(beat_id(&engine, 0, 0, 0, 3)),
        string: 3,
        fret: 4,
        ..command.target.unwrap()
    });
    let outcome = run(&mut engine, &command);
    assert!(outcome.problems.is_empty());
    assert!(
        beats(&engine, 0, 0, 0)[3]
            .notes
            .iter()
            .any(|n| n.id == note_id)
    );
    assert_eq!(
        outcome.cursor.unwrap().beat,
        Some(beats(&engine, 0, 0, 0)[3].id)
    );
}

#[test]
fn every_command_undoes_in_one_step() {
    let mut engine = engine();
    let on = cursor(&engine, 0, 0, 0, Some(0), 1);
    let end = cursor(&engine, 0, 31, 0, None, 3);
    let selected = |code| {
        let mut c = EditCommand::new(code, on);
        c.selection = Some(selection(&engine, &[0, 1], 0, 1, 1));
        c
    };
    let mut commands = vec![
        fret_command(on, 12),
        fret_command(end, 2),
        EditCommand::new(EditCode::RemoveNote, on),
        EditCommand::new(EditCode::ToggleRest, on),
        EditCommand::new(EditCode::ToggleRest, end),
        EditCommand::new(EditCode::ToggleTie, CursorRef { string: 0, ..end }),
        EditCommand::new(EditCode::InsertBeat, on),
        EditCommand::new(EditCode::DeleteBeat, on),
        EditCommand {
            a: 4,
            ..EditCommand::new(EditCode::ToggleNoteEffect, on)
        },
        EditCommand {
            a: 12,
            ..EditCommand::new(EditCode::ToggleBeatEffect, on)
        },
        EditCommand {
            a: 2,
            ..EditCommand::new(EditCode::SetDynamic, on)
        },
        EditCommand {
            a: 3,
            ..EditCommand::new(EditCode::InsertBars, on)
        },
        EditCommand::new(EditCode::DeleteBars, on),
        EditCommand::new(EditCode::ToggleDot, on),
        selected(EditCode::ClearSelection),
        selected(EditCode::Duplicate),
        selected(EditCode::DeleteBeat),
        selected(EditCode::SetDynamic),
        EditCommand {
            a: 64 + 2,
            ..EditCommand::new(EditCode::AddStaffPosition, on)
        },
    ];
    let mut section = EditCommand::new(EditCode::SectionDuplicate, on);
    section.section = Some(SectionTail {
        section: score(&engine).sections[1].id,
        before: None,
    });
    commands.push(section.clone());
    section.code = EditCode::SectionDelete;
    commands.push(section.clone());
    section.code = EditCode::SectionMove;
    section.section = Some(SectionTail {
        section: score(&engine).sections[1].id,
        before: Some(bar(&engine, 24)),
    });
    commands.push(section);
    for command in commands {
        let before = score(&engine).clone();
        let outcome = run(&mut engine, &command);
        assert!(
            outcome.problems.is_empty(),
            "{:?}: {:?}",
            command.code,
            outcome.problems
        );
        assert_ne!(
            score(&engine),
            &before,
            "{:?} changed nothing",
            command.code
        );
        let undo = EditCommand::new(EditCode::Undo, on);
        run(&mut engine, &undo);
        assert_eq!(score(&engine), &before, "undo of {:?}", command.code);
        assert_eq!(
            engine.document().score(),
            &engine.document().read_from_store().unwrap()
        );
        let redo = EditCommand::new(EditCode::Redo, on);
        run(&mut engine, &redo);
        assert_ne!(score(&engine), &before, "redo of {:?}", command.code);
        run(&mut engine, &undo);
        assert_eq!(score(&engine), &before);
    }
}

// ---- A selection of single notes (issue #104) -------------------------------------------------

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

// ---- Clipboard ------------------------------------------------------------------------------

fn copy(engine: &mut Engine, selection: &Selection) -> String {
    let mut bytes = Vec::new();
    encode_selection(selection, &mut bytes);
    engine.copy(&bytes).unwrap()
}

#[test]
fn copy_answers_with_ascii_tab_and_pasting_without_a_clip_says_so() {
    let mut engine = engine();
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    let paste = EditCommand::new(EditCode::Paste, at);
    let outcome = run(&mut engine, &paste);
    assert_eq!(outcome.problems[0].0, Problem::ClipboardEmpty);

    let wanted = selection(&engine, &[2], 0, 0, 1);
    let json = copy(&mut engine, &wanted);
    assert!(json.starts_with("{\"text\":\""), "{json}");
    assert!(json.contains("\"bars\":1,\"staves\":1"), "{json}");
    // Four strings of the bass, the highest first, with the open strings' names.
    let text = engine.clipboard.as_ref().unwrap().text.clone();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert!(
        lines[0].starts_with("G|") && lines[3].starts_with("E|"),
        "{text}"
    );
    assert!(lines[3].matches('0').count() >= 7, "{text}");
    assert!(lines.iter().all(|l| l.ends_with('|')));

    // Another window's text: the header with a clip, or something else.
    let own = engine.clipboard_text().unwrap();
    assert!(own.starts_with("taktloft-clip 1\n"));
    let clip = Clip::from_text(&own).unwrap();
    assert_eq!(clip.staves, engine.clipboard.as_ref().unwrap().staves);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.text = Some("not a clip".to_string());
    assert_eq!(
        run(&mut engine, &paste).problems[0].0,
        Problem::ClipboardEmpty
    );
    // Our own ASCII tab, as a clipboard may hand it back (CR LF, a line break at the end),
    // pastes our clip.
    paste.text = Some(text.replace('\n', "\r\n") + "\r\n");
    assert!(run(&mut engine, &paste).problems.is_empty());
}

#[test]
fn pasting_over_two_bars_copies_the_content() {
    let mut engine = engine();
    let wanted = selection(&engine, &[0, 2], 0, 1, 15);
    copy(&mut engine, &wanted);
    // Paste over bars 4 and 5 of guitar 1 and the bass below it? Staves follow the order the
    // UI shows: guitar 1, guitar 2. So guitar 1's clip goes to guitar 1, the bass's to
    // guitar 2, which is the second staff after the cursor's.
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 0;
    let order = engine
        .layout()
        .model_staves()
        .iter()
        .map(|s| s.id)
        .collect::<Vec<_>>();
    assert_eq!(order[0], at.staff);
    let (_, outcome) = engine.edit_v2_outcome(&paste).unwrap();
    for offset in 0..2 {
        assert_eq!(
            strip(beats(&engine, 0, 4 + offset, 0)),
            strip(beats(&engine, 0, offset, 0)),
            "bar {offset}"
        );
    }
    // Fresh IDs: a copy is never the same objects twice.
    assert_ne!(beats(&engine, 0, 4, 0)[0].id, beats(&engine, 0, 0, 0)[0].id);
    // The cursor is at the start of the pasted range, which is selected.
    let selection = outcome.selection.unwrap();
    assert_eq!(selection.start_bar, bar(&engine, 4));
    assert_eq!(selection.end_bar, bar(&engine, 5));
    assert_eq!(outcome.cursor.unwrap().bar, bar(&engine, 4));
    // One undo step.
    let before_paste = {
        run(&mut engine, &EditCommand::new(EditCode::Undo, at));
        score(&engine).clone()
    };
    assert_ne!(
        strip(beats(&engine, 0, 4, 0)),
        strip(beats(&engine, 0, 0, 0)),
        "undone"
    );
    run(&mut engine, &EditCommand::new(EditCode::Redo, at));
    assert_ne!(score(&engine), &before_paste);
}

#[test]
fn pasting_part_of_a_bar_overwrites_from_the_cursor() {
    let mut engine = engine();
    // Two eighths of the bass (bar 0, beats 0 and 1) go over beats 4 and 5 of bar 1.
    let mut sel = selection(&engine, &[2], 0, 0, 1);
    sel.whole_bars = false;
    sel.start_beat = Some(beat_id(&engine, 2, 0, 0, 0));
    sel.end_beat = Some(beat_id(&engine, 2, 0, 0, 1));
    copy(&mut engine, &sel);
    let before = beats(&engine, 2, 1, 0).to_vec();
    let at = cursor(&engine, 2, 1, 0, Some(4), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 0;
    // Bass is the third staff; the order starts at the cursor's staff, which is the first
    // clip staff's target.
    run(&mut engine, &paste);
    let after = beats(&engine, 2, 1, 0);
    assert_eq!(after.len(), before.len());
    assert_eq!(strip(&after[..4]), strip(&before[..4]));
    assert_eq!(strip(&after[6..]), strip(&before[6..]));
    assert_eq!(strip(&after[4..6]), strip(&beats(&engine, 2, 0, 0)[..2]));
}

#[test]
fn inserting_whole_bars_makes_bars_for_all_tracks() {
    let mut engine = engine();
    let wanted = selection(&engine, &[0, 1, 2, 3], 8, 10, 15);
    copy(&mut engine, &wanted);
    let clip = engine.clipboard.as_ref().unwrap();
    assert_eq!(clip.master.len(), 3);
    assert_eq!(clip.staves.len(), 4);
    let at = cursor(&engine, 0, 2, 0, Some(0), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 1;
    run(&mut engine, &paste);
    assert_eq!(score(&engine).master_bars.len(), 35);
    for track in &score(&engine).tracks {
        assert_eq!(track.staves[0].bars.len(), 35);
    }
    assert_eq!(
        strip(beats(&engine, 0, 2, 0)),
        strip(beats(&engine, 0, 8 + 3, 0))
    );
    assert_eq!(
        strip(beats(&engine, 3, 4, 1)),
        strip(beats(&engine, 3, 10 + 3, 1))
    );
    assert_eq!(
        score(&engine).master_bars[2].properties(),
        score(&engine).master_bars[8 + 3].properties()
    );
    assert_eq!(
        engine.document().score(),
        &engine.document().read_from_store().unwrap()
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine).master_bars.len(), 32);
}

/// A drum staff with a kick and snare groove in quarters in bar 0 and hi-hat eighths in bar 1.
fn merge_engine() -> Engine {
    let mut score = crate::demo::score();
    let drums = &mut score.tracks[3].staves[0];
    let hit = |score: &mut Score, pieces: &[u16], value: NoteValue| -> Beat {
        let _ = score;
        Beat {
            id: Id {
                origin: 99,
                counter: 0,
            },
            duration: Duration {
                value,
                dots: 0,
                tuplet: None,
            },
            grace: None,
            dynamic: model::Dynamic::MF,
            stroke: None,
            marks: Default::default(),
            chord: None,
            lyrics: Vec::new(),
            notes: pieces
                .iter()
                .map(|&piece| model::Note {
                    id: Id {
                        origin: 99,
                        counter: 1,
                    },
                    pitch: NotePitch::Drum { piece },
                    tied: false,
                    effects: Default::default(),
                })
                .collect(),
        }
    };
    let mut dummy = Score::default();
    let quarters: Vec<Beat> = [0u16, 1, 0, 1]
        .iter()
        .map(|&p| hit(&mut dummy, &[p], NoteValue::Quarter))
        .collect();
    let eighths: Vec<Beat> = (0..8)
        .map(|_| hit(&mut dummy, &[2], NoteValue::Eighth))
        .collect();
    drums.bars[0].voices = vec![Voice {
        slot: 0,
        beats: quarters,
    }];
    drums.bars[1].voices = vec![Voice {
        slot: 0,
        beats: eighths,
    }];
    // Unique IDs for the hand-made beats.
    let mut counter = 1_000_000;
    for bar in &mut drums.bars[..2] {
        for beat in bar.voices.iter_mut().flat_map(|v| &mut v.beats) {
            beat.id = Id { origin: 0, counter };
            counter += 1;
            for note in &mut beat.notes {
                note.id = Id { origin: 0, counter };
                counter += 1;
            }
        }
    }
    Engine::from_score(score).unwrap()
}

#[test]
fn merging_hi_hat_eighths_onto_a_groove_keeps_the_hits_in_place() {
    let mut engine = merge_engine();
    let mut sel = selection(&engine, &[3], 1, 1, 1);
    sel.whole_bars = false;
    copy(&mut engine, &sel);
    let at = cursor(&engine, 3, 0, 0, Some(0), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 2;
    let outcome = run(&mut engine, &paste);
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let merged = beats(&engine, 3, 0, 0);
    assert_eq!(merged.len(), 8);
    let pieces = |b: &Beat| -> Vec<u16> {
        let mut p: Vec<u16> = b
            .notes
            .iter()
            .filter_map(|n| match n.pitch {
                NotePitch::Drum { piece } => Some(piece),
                _ => None,
            })
            .collect();
        p.sort();
        p
    };
    // Beats 0, 2, 4, 6 (the old quarters) have the hi-hat as well; the others only the hi-hat.
    assert_eq!(pieces(&merged[0]), vec![0, 2]);
    assert_eq!(pieces(&merged[2]), vec![1, 2]);
    assert_eq!(pieces(&merged[4]), vec![0, 2]);
    assert_eq!(pieces(&merged[6]), vec![1, 2]);
    for odd in [1, 3, 5, 7] {
        assert_eq!(pieces(&merged[odd]), vec![2]);
    }
    // The first half of each old quarter is the hit, the second half a rest of the kick.
    assert!(merged.iter().all(|b| b.duration.value == NoteValue::Eighth));
    let total: Rational = merged.iter().map(Beat::bar_fill).sum();
    assert_eq!(total, Rational::ONE);
    assert_eq!(
        engine.document().score(),
        &engine.document().read_from_store().unwrap()
    );
}

#[test]
fn a_merge_that_cannot_be_written_as_durations_goes_into_another_voice() {
    let engine = merge_engine();
    // Bar 1 becomes five quarter-quintuplet beats (1/5 each).
    let quintuplet = Duration {
        value: NoteValue::Quarter,
        dots: 0,
        tuplet: Some(model::Tuplet {
            actual: 5,
            normal: 4,
        }),
    };
    let mut score = score(&engine).clone();
    let template = score.tracks[3].staves[0].bars[1].voices[0].beats[0].clone();
    let mut beats_list = Vec::new();
    for k in 0..5u32 {
        let mut beat = template.clone();
        beat.id = Id {
            origin: 0,
            counter: 2_000_000 + k,
        };
        for note in &mut beat.notes {
            note.id = Id {
                origin: 0,
                counter: 3_000_000 + k,
            };
        }
        beat.duration = quintuplet;
        beats_list.push(beat);
    }
    score.tracks[3].staves[0].bars[1].voices[0].beats = beats_list;
    let mut engine = Engine::from_score(score).unwrap();
    let mut sel = selection(&engine, &[3], 1, 1, 1);
    sel.whole_bars = false;
    copy(&mut engine, &sel);
    let at = cursor(&engine, 3, 0, 0, Some(0), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 2;
    let before_voice0 = strip(beats(&engine, 3, 0, 0));
    let outcome = run(&mut engine, &paste);
    assert!(
        outcome.problems.iter().any(|p| p.0 == Problem::Layered),
        "{:?}",
        outcome.problems
    );
    // Voice 0 is as it was; the clip's five beats are in voice 2 (voice 1 is the kick).
    assert_eq!(strip(beats(&engine, 3, 0, 0)), before_voice0);
    let layered = (1..4u8)
        .map(|v| beats(&engine, 3, 0, v))
        .find(|b| b.len() == 5 && b[0].duration == quintuplet)
        .expect("the clip is layered into a free voice");
    assert_eq!(layered.len(), 5);
}

// ---- Arranger -------------------------------------------------------------------------------

#[test]
fn duplicating_a_section_copies_bars_tempo_regions_and_the_section() {
    let mut engine = engine();
    // A tempo change in the section "Odd part" (bars 16 to 23).
    let tempo = model::Tempo {
        quarters_per_minute: 150.0,
        beats_per_minute: 150.0,
        beat_unit: Rational::new(1, 4),
        ramp_to_next: false,
        text: "Più mosso".into(),
    };
    let third = bar(&engine, 18);
    {
        // Through the document, the way a later tempo command will.
        let mut doc = document::Document::from_score(score(&engine).clone()).unwrap();
        doc.apply(document::Op::AddTempoChange {
            bar: third,
            offset: Rational::new(1, 4),
            tempo,
        })
        .unwrap();
        engine = Engine::from_score(doc.score().clone()).unwrap();
    }
    let section = score(&engine)
        .sections
        .iter()
        .find(|s| s.name == "Odd part")
        .unwrap()
        .id;
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let mut command = EditCommand::new(EditCode::SectionDuplicate, at);
    command.section = Some(SectionTail {
        section,
        before: None,
    });
    let outcome = run(&mut engine, &command);
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let s = score(&engine);
    assert_eq!(s.master_bars.len(), 40);
    assert_eq!(outcome.cursor.unwrap().bar, s.master_bars[32].id);
    // The tempo change came along, at the same place of the copy.
    let copied: Vec<_> = s.tempo_changes.iter().filter(|c| c.bar >= 32).collect();
    assert_eq!(copied.len(), 1);
    assert_eq!((copied[0].bar, copied[0].offset), (34, Rational::new(1, 4)));
    assert_eq!(copied[0].text, "Più mosso");

    // Whole bars copied as text keep the tempo change and its text.
    let wanted = selection(&engine, &[0], 18, 18, 1);
    copy(&mut engine, &wanted);
    let clip = Clip::from_text(&engine.clipboard_text().unwrap()).unwrap();
    assert_eq!(clip.tempo.len(), 1);
    assert_eq!(clip.tempo[0].1.text, "Più mosso");
    let s = score(&engine);
    // The section, with a new ID.
    let last = s.sections.last().unwrap();
    assert_eq!((last.first_bar, last.name.as_str()), (32, "Odd part"));
    assert_ne!(last.id, section);
    // The 7/8 region of guitar 2, and the content of its bars.
    let guitar2 = &s.tracks[1].staves[0];
    assert_eq!(guitar2.regions.len(), 2);
    let (old, new) = (&guitar2.regions[0], &guitar2.regions[1]);
    let (old, new) = if old.first_bar == bar(&engine, 16) {
        (old, new)
    } else {
        (new, old)
    };
    assert_eq!(new.first_bar, s.master_bars[32].id);
    assert_eq!(new.bars.len(), old.bars.len());
    assert_eq!(
        strip(&new.bars[3].bar.voices[0].beats),
        strip(&old.bars[3].bar.voices[0].beats)
    );
    // Ordinary bars too.
    assert_eq!(
        strip(&s.tracks[0].staves[0].bars[35].voices[0].beats),
        strip(&s.tracks[0].staves[0].bars[19].voices[0].beats)
    );
    assert_eq!(
        engine.document().score(),
        &engine.document().read_from_store().unwrap()
    );
    // One undo step takes all of it back.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine).master_bars.len(), 32);
    assert_eq!(score(&engine).tracks[1].staves[0].regions.len(), 1);
}

#[test]
fn a_region_across_the_edge_stops_a_duplicate() {
    let mut engine = engine();
    // Bars 14 to 17 cut the region of bars 16 to 22.
    let mut command = EditCommand::new(EditCode::Duplicate, cursor(&engine, 0, 0, 0, Some(0), 0));
    command.selection = Some(selection(&engine, &[0], 14, 17, 15));
    let before = score(&engine).clone();
    let outcome = run(&mut engine, &command);
    assert_eq!(outcome.problems[0].0, Problem::RegionCrossesSection);
    assert_eq!(score(&engine), &before);
}

#[test]
fn moving_a_section_keeps_its_notes_and_deleting_refuses_at_the_last_bar() {
    let mut engine = engine();
    let verse = score(&engine).sections[1].id;
    let first_ids: Vec<Id> = score(&engine).master_bars[8..16]
        .iter()
        .map(|b| b.id)
        .collect();
    let notes: Vec<Id> = beats(&engine, 0, 8, 0).iter().map(|b| b.id).collect();
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let mut command = EditCommand::new(EditCode::SectionMove, at);
    command.section = Some(SectionTail {
        section: verse,
        before: Some(bar(&engine, 24)),
    });
    run(&mut engine, &command);
    let s = score(&engine);
    assert_eq!(s.master_bars.len(), 32);
    assert_eq!(
        s.master_bars[16..24]
            .iter()
            .map(|b| b.id)
            .collect::<Vec<_>>(),
        first_ids
    );
    // The notes went with the bars.
    let moved: Vec<Id> = s.tracks[0].staves[0].bars[16].voices[0]
        .beats
        .iter()
        .map(|b| b.id)
        .collect();
    assert_eq!(moved, notes);
    assert_eq!(
        s.sections
            .iter()
            .map(|x| x.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Intro", "Odd part", "Verse", "Chorus"]
    );
    // Moving into itself changes nothing.
    command.section = Some(SectionTail {
        section: verse,
        before: Some(s.master_bars[18].id),
    });
    let before = score(&engine).clone();
    run(&mut engine, &command);
    assert_eq!(score(&engine), &before);

    // Deleting a section removes its bars; deleting everything is refused.
    let mut delete = EditCommand::new(EditCode::SectionDelete, at);
    delete.section = Some(SectionTail {
        section: verse,
        before: None,
    });
    run(&mut engine, &delete);
    assert_eq!(score(&engine).master_bars.len(), 24);
    // One section covering the whole song: removing the others first.
    let mut all = EditCommand::new(EditCode::DeleteBars, at);
    all.selection = Some(selection(&engine, &[0], 0, 23, 15));
    let outcome = run(&mut engine, &all);
    assert_eq!(outcome.problems[0].0, Problem::LastBar);
}

#[test]
fn a_cursor_beat_that_undo_removed_falls_back_to_the_end_slot() {
    let mut engine = engine();
    let new_bar = with_empty_bar(&mut engine);
    let at = cursor(&engine, 0, new_bar, 0, None, 0);
    let typed = run(&mut engine, &fret_command(at, 4)).cursor.unwrap();
    assert!(typed.beat.is_some());
    let outcome = run(&mut engine, &EditCommand::new(EditCode::Undo, typed));
    assert_eq!(outcome.cursor.unwrap().beat, None);
}

#[test]
fn a_blank_song_takes_typing_in_its_first_bar() {
    let mut engine = Engine::blank("Guitar");
    assert_eq!(score(&engine).tracks.len(), 1);
    assert_eq!(score(&engine).tracks[0].name, "Guitar");
    assert!(score(&engine).meta.title.is_empty());
    assert!(!engine.is_dirty());
    let at = cursor(&engine, 0, 0, 0, None, 0);
    let outcome = run(&mut engine, &fret_command(at, 3));
    assert!(outcome.cursor.unwrap().beat.is_some());
    assert_eq!(
        beats(&engine, 0, 0, 0)[0].notes[0].pitch,
        NotePitch::Fretted { string: 0, fret: 3 }
    );
    assert!(engine.is_dirty());
}

#[test]
fn a_clip_goes_with_the_user_to_another_song() {
    let mut demo = engine();
    let mut blank = Engine::blank("Guitar");
    // Guitar 1's first bar, whole, voice 1.
    let wanted = selection(&demo, &[0], 0, 0, 1);
    copy(&mut demo, &wanted);
    blank.take_over_from(&mut demo);
    assert!(demo.clipboard.is_none());
    let paste = EditCommand::new(EditCode::Paste, cursor(&blank, 0, 0, 0, None, 0));
    run(&mut blank, &paste);
    // The beats are the same; the chord of the first one came along into the new song.
    let unchorded = |beats: &[Beat]| -> Vec<Beat> {
        strip(beats)
            .into_iter()
            .map(|mut b| {
                b.chord = None;
                b
            })
            .collect()
    };
    assert_eq!(
        unchorded(beats(&blank, 0, 0, 0)),
        unchorded(beats(&demo, 0, 0, 0))
    );
    let chords = &score(&blank).tracks[0].staves[0].chords;
    assert_eq!(chords.len(), 1);
    assert_eq!(beats(&blank, 0, 0, 0)[0].chord, Some(chords[0].id));
    assert_eq!(chords[0].name, "E5");
}

#[test]
fn a_pasted_beat_brings_its_chord_into_the_other_staff() {
    let mut engine = engine();
    // Guitar 1's first beat shows E5; guitar 2 has no chords.
    assert!(beats(&engine, 0, 0, 0)[0].chord.is_some());
    assert!(score(&engine).tracks[1].staves[0].chords.is_empty());
    let before = score(&engine).clone();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 1, 4, 0, Some(0), 0);
    run(&mut engine, &EditCommand::new(EditCode::Paste, at));

    let guitar2 = &score(&engine).tracks[1].staves[0];
    assert_eq!(guitar2.chords.len(), 1);
    let source = &score(&engine).tracks[0].staves[0];
    let original = &source.chords[source
        .chords
        .iter()
        .position(|c| Some(c.id) == beats(&engine, 0, 0, 0)[0].chord)
        .unwrap()];
    assert_eq!(guitar2.chords[0].name, original.name);
    assert_eq!(guitar2.chords[0].diagram, original.diagram);
    // The pasted beat refers to guitar 2's own chord, not to guitar 1's.
    let pasted = beats(&engine, 1, 4, 0)[0].chord;
    assert_eq!(pasted, Some(guitar2.chords[0].id));
    assert_ne!(pasted, beats(&engine, 0, 0, 0)[0].chord);

    // Pasting again finds the chord there: no second copy of it.
    let at = cursor(&engine, 1, 5, 0, Some(0), 0);
    run(&mut engine, &EditCommand::new(EditCode::Paste, at));
    assert_eq!(score(&engine).tracks[1].staves[0].chords.len(), 1);
    assert_eq!(beats(&engine, 1, 5, 0)[0].chord, pasted);

    // Both pastes are taken back, chord and all, one step each.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);

    // Within one staff the chord stays the same entry.
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 9, 0, Some(0), 0);
    run(&mut engine, &EditCommand::new(EditCode::Paste, at));
    assert_eq!(score(&engine).tracks[0].staves[0].chords.len(), 3);
    assert_eq!(
        beats(&engine, 0, 9, 0)[0].chord,
        beats(&engine, 0, 0, 0)[0].chord
    );
}

#[test]
fn a_clip_as_text_carries_its_chords() {
    let mut engine = engine();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let text = engine.clipboard_text().unwrap();
    let clip = Clip::from_text(&text).unwrap();
    assert_eq!(clip.staves[0].chords.len(), 1);
    assert_eq!(clip.staves, engine.clipboard.as_ref().unwrap().staves);
}

fn lyric_command(
    cursor: CursorRef,
    code: EditCode,
    line: u8,
    text: Option<&str>,
    b: u8,
) -> EditCommand {
    EditCommand {
        a: line,
        b,
        text: text.map(str::to_string),
        ..EditCommand::new(code, cursor)
    }
}

/// The lyrics of the first voice of a track, one entry per beat of the first `bars` bars:
/// `None` for a beat that can't carry any (rest, grace, tied note).
fn track_lyrics(engine: &Engine, track: usize, bars: usize) -> Vec<Option<Vec<String>>> {
    (0..bars)
        .flat_map(|b| beats(engine, track, b, 0))
        .map(|beat| beat.is_sung().then(|| beat.lyrics.clone()))
        .collect()
}

#[test]
fn a_syllable_goes_on_the_beat_and_the_cursor_moves_to_the_next_sung_beat() {
    let mut e = engine();
    let first = cursor(&e, 0, 0, 0, Some(0), 255);
    let out = run(
        &mut e,
        &lyric_command(first, EditCode::SetLyric, 0, Some("Hel-"), 1),
    );
    assert_eq!(beats(&e, 0, 0, 0)[0].lyrics, ["Hel-"]);
    let next = out.cursor.unwrap();
    assert_ne!(next.beat, first.beat, "moved on");
    // Typing there (line 2) and going back with no text only moves.
    let out2 = run(
        &mut e,
        &lyric_command(next, EditCode::SetLyric, 1, Some("lo"), 2),
    );
    assert_eq!(out2.cursor.unwrap().beat, first.beat);
    let moved = run(&mut e, &lyric_command(next, EditCode::SetLyric, 0, None, 2));
    assert_eq!(moved.cursor.unwrap().beat, first.beat);
    let at_next = score(&e).tracks[0].staves[0].bars[0].voices[0]
        .beats
        .iter()
        .find(|b| Some(b.id) == next.beat)
        .unwrap();
    assert_eq!(at_next.lyrics, ["", "lo"]);

    // Empty text clears the syllable; each command is one undo step.
    run(
        &mut e,
        &lyric_command(first, EditCode::SetLyric, 0, Some(""), 0),
    );
    assert!(beats(&e, 0, 0, 0)[0].lyrics.is_empty());
    run(&mut e, &EditCommand::new(EditCode::Undo, first));
    assert_eq!(beats(&e, 0, 0, 0)[0].lyrics, ["Hel-"]);
}

#[test]
fn pasted_lyrics_skip_rests_and_ties_and_are_one_undo_step() {
    let mut e = engine();
    let before = score(&e).clone();
    let first = cursor(&e, 0, 0, 0, Some(0), 255);
    let out = run(
        &mut e,
        &lyric_command(
            first,
            EditCode::PasteLyrics,
            2,
            Some("[Verse]\nOne two-three four_ five"),
            0,
        ),
    );
    assert!(out.problems.is_empty());
    let lyrics = track_lyrics(&e, 0, score(&e).master_bars.len());
    let sung: Vec<_> = lyrics.iter().flatten().collect();
    let words = ["One", "two-", "three", "four", "five"];
    for (got, word) in sung.iter().zip(words) {
        assert_eq!(**got, ["", "", word]);
    }
    assert!(sung[words.len()..].iter().all(|l| l.get(2).is_none()));
    // Rests got nothing.
    for beat in (0..score(&e).master_bars.len()).flat_map(|b| beats(&e, 0, b, 0)) {
        if !beat.is_sung() {
            assert!(beat.lyrics.is_empty());
        }
    }
    // The cursor ends on the last syllable's beat.
    let last = out.cursor.unwrap();
    let on_last = (0..score(&e).master_bars.len())
        .flat_map(|b| beats(&e, 0, b, 0))
        .find(|b| Some(b.id) == last.beat)
        .unwrap();
    assert_eq!(on_last.lyrics[2], "five");

    run(&mut e, &EditCommand::new(EditCode::Undo, first));
    assert_eq!(score(&e), &before);

    // A text without syllables is refused; too long a text reports what was left over.
    let none = run(
        &mut e,
        &lyric_command(first, EditCode::PasteLyrics, 0, Some("[only a comment]"), 0),
    );
    assert_eq!(none.problems[0].0, Problem::NoLyrics);
    let long = "la ".repeat(5000);
    let cut = run(
        &mut e,
        &lyric_command(first, EditCode::PasteLyrics, 0, Some(&long), 0),
    );
    assert_eq!(cut.problems[0].0, Problem::LyricsCut);
}

#[test]
fn copied_lyrics_travel_with_the_beats_and_a_merge_keeps_both_sets() {
    let mut e = engine();
    let from = cursor(&e, 0, 0, 0, Some(0), 255);
    run(
        &mut e,
        &lyric_command(from, EditCode::SetLyric, 0, Some("la-"), 0),
    );
    let wanted = selection(&e, &[0], 0, 0, 1);
    copy(&mut e, &wanted);
    // The clip text carries them, too.
    let text = e.clipboard_text().unwrap();
    let clip = Clip::from_text(&text).unwrap();
    assert!(clip.staves[0].voices[0][0].1.lyrics == ["la-"]);

    // A plain paste overwrites the beats with their lyrics.
    let at = cursor(&e, 1, 4, 0, Some(0), 0);
    run(&mut e, &EditCommand::new(EditCode::Paste, at));
    assert_eq!(beats(&e, 1, 4, 0)[0].lyrics, ["la-"]);
    run(&mut e, &EditCommand::new(EditCode::Undo, at));
    assert!(beats(&e, 1, 4, 0)[0].lyrics.is_empty());

    // A merge onto a beat that has a syllable on another line keeps both.
    let there = cursor(&e, 1, 4, 0, Some(0), 255);
    run(
        &mut e,
        &lyric_command(there, EditCode::SetLyric, 1, Some("x"), 0),
    );
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 2;
    run(&mut e, &paste);
    assert_eq!(beats(&e, 1, 4, 0)[0].lyrics, ["la-", "x"]);
    // And onto a beat with a syllable on the same line, the target's stays.
    run(&mut e, &EditCommand::new(EditCode::Undo, at));
    run(
        &mut e,
        &lyric_command(there, EditCode::SetLyric, 0, Some("mine"), 0),
    );
    run(&mut e, &paste);
    assert_eq!(beats(&e, 1, 4, 0)[0].lyrics, ["mine", "x"]);
}

#[test]
fn duplicating_and_moving_a_section_carry_its_groove() {
    use model::{Groove, GrooveTemplate, SwingGrid};

    let mut engine = engine();
    let groove = Groove {
        grid: SwingGrid::Sixteenth,
        swing: Rational::new(7, 12),
        template: Some(GrooveTemplate::Funk16ths),
        amount: 80,
    };
    let verse = score(&engine).sections[1].id;
    {
        let mut doc = document::Document::from_score(score(&engine).clone()).unwrap();
        doc.apply(document::Op::SetSectionGroove {
            bar: bar(&engine, 8),
            groove: Some(groove),
        })
        .unwrap();
        engine = Engine::from_score(doc.score().clone()).unwrap();
    }
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let groove_of = |engine: &Engine, name: &str| {
        score(engine)
            .sections
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.groove)
    };

    // A copy at the end of the song has the groove too, and so does the original.
    let mut command = EditCommand::new(EditCode::SectionDuplicate, at);
    command.section = Some(SectionTail {
        section: verse,
        before: None,
    });
    let outcome = run(&mut engine, &command);
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let s = score(&engine);
    let copy = s.sections.last().unwrap();
    assert_eq!((copy.first_bar, copy.name.as_str()), (32, "Verse"));
    assert_eq!(copy.groove, Some(groove));
    assert_eq!(s.sections[1].groove, Some(groove));
    assert_eq!(groove_of(&engine, "Chorus"), Some(None));
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine).sections.len(), 4);

    // Moving the verse behind the odd part takes its groove along and leaves the others alone.
    let mut command = EditCommand::new(EditCode::SectionMove, at);
    command.section = Some(SectionTail {
        section: verse,
        before: Some(bar(&engine, 24)),
    });
    run(&mut engine, &command);
    let s = score(&engine);
    let names: Vec<_> = s.sections.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(names, vec!["Intro", "Odd part", "Verse", "Chorus"]);
    assert_eq!(s.sections[2].groove, Some(groove));
    assert_eq!(s.sections[1].groove, None);
    assert_eq!(s.sections[3].groove, None);
}

// ---- Paste special, filters, fill, fan-out, other instruments ---------------------------------

fn fretted(string: u8, fret: u8) -> NotePitch {
    NotePitch::Fretted { string, fret }
}

/// A beat with hand-made IDs (the document gives fresh ones when it stores them).
fn hand(counter: &mut u32, value: NoteValue, pitches: &[NotePitch]) -> Beat {
    let mut next = || {
        *counter += 1;
        Id {
            origin: 0,
            counter: 4_000_000 + *counter,
        }
    };
    Beat {
        id: next(),
        duration: Duration {
            value,
            dots: 0,
            tuplet: None,
        },
        grace: None,
        dynamic: model::Dynamic::MF,
        stroke: None,
        marks: Default::default(),
        chord: None,
        lyrics: Vec::new(),
        notes: pitches
            .iter()
            .map(|&pitch| model::Note {
                id: next(),
                pitch,
                tied: false,
                effects: Default::default(),
            })
            .collect(),
    }
}

fn put(score: &mut Score, track: usize, bar: usize, beats: Vec<Beat>) {
    score.tracks[track].staves[0].bars[bar].voices = vec![Voice { slot: 0, beats }];
}

fn options() -> PasteOptions {
    PasteOptions::default()
}

fn paste_with(engine: &mut Engine, at: CursorRef, mode: u8, options: PasteOptions) -> Outcome {
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = mode;
    paste.paste = Some(options);
    run(engine, &paste)
}

/// The fretted notes of every beat of a voice, (string, fret), lowest string first.
fn frets(beats: &[Beat]) -> Vec<Vec<(u8, u8)>> {
    beats
        .iter()
        .map(|b| {
            let mut notes: Vec<(u8, u8)> = b
                .notes
                .iter()
                .filter_map(|n| match n.pitch {
                    NotePitch::Fretted { string, fret } => Some((string, fret)),
                    _ => None,
                })
                .collect();
            notes.sort();
            notes
        })
        .collect()
}

fn pieces_of(beats: &[Beat]) -> Vec<Vec<u16>> {
    beats
        .iter()
        .map(|b| {
            let mut p: Vec<u16> = b
                .notes
                .iter()
                .filter_map(|n| match n.pitch {
                    NotePitch::Drum { piece } => Some(piece),
                    _ => None,
                })
                .collect();
            p.sort();
            p
        })
        .collect()
}

fn lengths(beats: &[Beat]) -> Vec<Rational> {
    beats.iter().map(Beat::bar_fill).collect()
}

/// Guitar 1: bar 0 four quarters on string 2 (frets 3, 5, 7, 8), the second with a palm mute
/// and the third forte; bar 1 eight eighths (frets 0 to 7 on string 0), the first with
/// vibrato, a down-stroke and piano.
fn special_engine() -> Engine {
    let mut score = crate::demo::score();
    let mut n = 0;
    let quarters: Vec<Beat> = [3u8, 5, 7, 8]
        .iter()
        .map(|&f| hand(&mut n, NoteValue::Quarter, &[fretted(2, f)]))
        .collect();
    let mut quarters = quarters;
    quarters[1].notes[0].effects.palm_mute = true;
    quarters[2].dynamic = model::Dynamic::F;
    let mut eighths: Vec<Beat> = (0..8u8)
        .map(|f| hand(&mut n, NoteValue::Eighth, &[fretted(0, f)]))
        .collect();
    eighths[0].notes[0].effects.vibrato = true;
    eighths[0].stroke = Some(model::Stroke {
        direction: model::StrokeDirection::Down,
        kind: model::StrokeKind::Pick,
    });
    eighths[0].dynamic = model::Dynamic::P;
    put(&mut score, 0, 0, quarters);
    put(&mut score, 0, 1, eighths);
    Engine::from_score(score).unwrap()
}

#[test]
fn paste_options_travel_in_the_command_and_garbage_in_them_is_refused() {
    let at = CursorRef {
        staff: sample_id(10),
        bar: sample_id(11),
        voice: 1,
        beat: None,
        string: 3,
    };
    let mut command = EditCommand::new(EditCode::Paste, at);
    command.a = 2;
    command.paste = Some(PasteOptions {
        what: PasteWhat::Effects,
        repeat: 4,
        fill_bars: 12,
        keep_pitch: true,
        octaves: -1,
        pieces: vec![0, 1, 9],
        remap: vec![(2, 3), (5, 6)],
        staves: vec![sample_id(1), sample_id(2)],
    });
    for text in [None, Some("clip".to_string())] {
        for selection in [None, Some(sample_selection())] {
            command.text = text.clone();
            command.selection = selection;
            let bytes = encode_edit(&command);
            assert_eq!(decode_edit(&bytes).as_ref(), Some(&command));
        }
    }
    // Without options the command is what it always was (the flag is off).
    command.paste = None;
    command.text = None;
    command.selection = None;
    let bytes = encode_edit(&command);
    assert_eq!(bytes.len(), HEADER_BYTES);
    assert_eq!(bytes[2] & FLAG_OPTIONS, 0);
    assert_eq!(decode_edit(&bytes), Some(command.clone()));
    // An unknown "what", and options that are cut short.
    command.paste = Some(options());
    let mut bytes = encode_edit(&command);
    bytes[HEADER_BYTES] = 9;
    assert!(decode_edit(&bytes).is_none());
    let bytes = encode_edit(&command);
    assert!(decode_edit(&bytes[..bytes.len() - 4]).is_none());
}

#[test]
fn rhythm_only_puts_the_targets_notes_on_the_clips_durations() {
    let mut engine = special_engine();
    let wanted = selection(&engine, &[0], 1, 1, 1);
    copy(&mut engine, &wanted);
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let outcome = paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            what: PasteWhat::Rhythm,
            ..options()
        },
    );
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let after = beats(&engine, 0, 0, 0);
    // Eight eighths; the four notes come round twice, with their own effects and dynamics.
    assert_eq!(after.len(), 8);
    assert!(after.iter().all(|b| b.duration.value == NoteValue::Eighth));
    assert_eq!(
        frets(after),
        [3u8, 5, 7, 8, 3, 5, 7, 8].map(|f| vec![(2, f)]).to_vec()
    );
    assert!(after[1].notes[0].effects.palm_mute && after[5].notes[0].effects.palm_mute);
    assert_eq!(after[2].dynamic, model::Dynamic::F);
    // The clip's own notes, effects and dynamics are not pasted.
    assert!(!after[0].notes[0].effects.vibrato && after[0].stroke.is_none());
    assert_eq!(after[0].dynamic, model::Dynamic::MF);
    // Another bar is untouched, and the whole thing is one undo step.
    assert_eq!(
        beats(&engine, 0, 1, 0),
        &before.tracks[0].staves[0].bars[1].voices[0].beats
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn rhythm_only_without_notes_in_the_target_writes_rests_and_rests_stay_rests() {
    let mut score = crate::demo::score();
    let mut n = 0;
    let mut clip = vec![
        hand(&mut n, NoteValue::Quarter, &[fretted(0, 1)]),
        hand(&mut n, NoteValue::Quarter, &[]),
        hand(&mut n, NoteValue::Half, &[fretted(0, 2)]),
    ];
    clip[0].notes[0].tied = false;
    put(&mut score, 0, 0, clip);
    put(
        &mut score,
        0,
        1,
        vec![hand(&mut n, NoteValue::Whole, &[fretted(3, 9)])],
    );
    put(&mut score, 0, 2, Vec::new());
    let mut engine = Engine::from_score(score).unwrap();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let rhythm = PasteOptions {
        what: PasteWhat::Rhythm,
        ..options()
    };
    // The whole note's note goes onto the first and the third beat (it comes round); the rest
    // stays a rest.
    let at = cursor(&engine, 0, 1, 0, Some(0), 0);
    paste_with(&mut engine, at, 0, rhythm.clone());
    let after = beats(&engine, 0, 1, 0);
    assert_eq!(
        frets(after),
        vec![vec![(3, 9)], vec![], vec![(3, 9)]],
        "{after:?}"
    );
    assert_eq!(lengths(after), lengths(beats(&engine, 0, 0, 0)));
    // Into an empty bar: nothing to take notes from, so nothing is written.
    let at = cursor(&engine, 0, 2, 0, None, 0);
    paste_with(&mut engine, at, 0, rhythm);
    assert!(beats(&engine, 0, 2, 0).iter().all(|b| b.notes.is_empty()));
}

#[test]
fn pitches_only_puts_the_clips_notes_on_the_targets_rhythm() {
    let mut engine = special_engine();
    let wanted = selection(&engine, &[0], 1, 1, 1);
    copy(&mut engine, &wanted);
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            what: PasteWhat::Pitches,
            ..options()
        },
    );
    let after = beats(&engine, 0, 0, 0);
    assert_eq!(frets(after), [0u8, 1, 2, 3].map(|f| vec![(0, f)]).to_vec());
    // Durations, effects and dynamics are the target's; the clip's vibrato isn't pasted.
    assert!(after.iter().all(|b| b.duration.value == NoteValue::Quarter));
    assert!(after[1].notes[0].effects.palm_mute);
    assert!(!after[0].notes[0].effects.vibrato);
    assert_eq!(after[2].dynamic, model::Dynamic::F);
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
    // Reversed: four notes onto eight beats go round twice.
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 1, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            what: PasteWhat::Pitches,
            ..options()
        },
    );
    assert_eq!(
        frets(beats(&engine, 0, 1, 0)),
        [3u8, 5, 7, 8, 3, 5, 7, 8].map(|f| vec![(2, f)]).to_vec()
    );
    // Vibrato stays on the first target beat; the stroke too.
    assert!(beats(&engine, 0, 1, 0)[0].notes[0].effects.vibrato);
    assert!(beats(&engine, 0, 1, 0)[0].stroke.is_some());
}

#[test]
fn effects_only_and_dynamics_only_land_on_notes_at_the_same_onsets() {
    let mut engine = special_engine();
    // The clip: bar 1 (eighths). Bar 0 is quarters: the onsets 0, 1/4, 1/2, 3/4 of bar 0 are
    // the clip's eighths 0, 2, 4, 6.
    let wanted = selection(&engine, &[0], 1, 1, 1);
    copy(&mut engine, &wanted);
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            what: PasteWhat::Effects,
            ..options()
        },
    );
    let after = beats(&engine, 0, 0, 0);
    // The first quarter gets the vibrato and the stroke of the first eighth; the palm mute
    // of the second quarter goes (the clip's eighth there has none). Frets, durations and
    // dynamics stay.
    assert!(after[0].notes[0].effects.vibrato && after[0].stroke.is_some());
    assert!(!after[1].notes[0].effects.palm_mute);
    assert_eq!(
        frets(after),
        frets(&before.tracks[0].staves[0].bars[0].voices[0].beats)
    );
    assert_eq!(after[0].dynamic, model::Dynamic::MF);
    assert_eq!(after[2].dynamic, model::Dynamic::F);
    assert_eq!(
        lengths(after),
        lengths(&before.tracks[0].staves[0].bars[0].voices[0].beats)
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);

    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            what: PasteWhat::Dynamics,
            ..options()
        },
    );
    let after = beats(&engine, 0, 0, 0);
    // Piano on the first quarter; the other onsets of the clip are mezzo-forte.
    assert_eq!(after[0].dynamic, model::Dynamic::P);
    assert_eq!(after[2].dynamic, model::Dynamic::MF);
    // No effects came along.
    assert!(!after[0].notes[0].effects.vibrato && after[0].stroke.is_none());
    assert!(after[1].notes[0].effects.palm_mute);
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn special_pastes_ignore_the_mode_and_leave_the_bars_alone() {
    let mut engine = special_engine();
    let wanted = selection(&engine, &[0], 1, 1, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        1, // insert
        PasteOptions {
            what: PasteWhat::Pitches,
            ..options()
        },
    );
    assert_eq!(score(&engine).master_bars.len(), 32);
}

/// The drum staff (track 3): bar 0 kick, snare, kick, snare quarters; bar 1 hi-hat eighths with
/// a kick on the first two eighths too.
fn drum_engine() -> Engine {
    let mut score = crate::demo::score();
    let mut n = 0;
    let drum = |piece: u16| NotePitch::Drum { piece };
    let groove: Vec<Beat> = [0u16, 1, 0, 1]
        .iter()
        .map(|&p| hand(&mut n, NoteValue::Quarter, &[drum(p)]))
        .collect();
    let hats: Vec<Beat> = (0..8)
        .map(|i| {
            let mut pieces = vec![drum(2)];
            if i < 2 {
                pieces.push(drum(0));
            }
            hand(&mut n, NoteValue::Eighth, &pieces)
        })
        .collect();
    put(&mut score, 3, 0, groove);
    put(&mut score, 3, 1, hats);
    put(&mut score, 3, 2, Vec::new());
    Engine::from_score(score).unwrap()
}

#[test]
fn a_piece_filter_copies_only_those_pieces_and_merging_keeps_both_grooves() {
    let mut engine = drum_engine();
    // The hi-hat eighths onto the groove, merged, only the hi-hat (the kick of bar 1 stays out).
    let wanted = selection(&engine, &[3], 1, 1, 1);
    let json = copy(&mut engine, &wanted);
    // The answer says what the clip holds, for the paste dialog.
    assert!(json.contains("\"kinds\":[1]"), "{json}");
    assert!(
        json.contains("\"pieces\":[{\"piece\":0,\"name\":\"Kick\"},{\"piece\":2,\"name\":\"Hi-hat (closed)\"}]"),
        "{json}"
    );
    let at = cursor(&engine, 3, 0, 0, Some(0), 0);
    let before = score(&engine).clone();
    paste_with(
        &mut engine,
        at,
        2,
        PasteOptions {
            pieces: vec![2],
            ..options()
        },
    );
    let merged = beats(&engine, 3, 0, 0);
    assert_eq!(merged.len(), 8);
    assert_eq!(
        pieces_of(merged),
        vec![
            vec![0, 2],
            vec![2],
            vec![1, 2],
            vec![2],
            vec![0, 2],
            vec![2],
            vec![1, 2],
            vec![2]
        ]
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn overwriting_with_a_piece_filter_clears_only_those_pieces() {
    let mut engine = drum_engine();
    // The clip: the groove of bar 0 (kick, snare, kick, snare). Onto bar 1 (hi-hat eighths with
    // two kicks) with the kick only: the kicks of bar 1 are replaced by the clip's, the snare
    // isn't pasted, the hi-hat stays.
    let wanted = selection(&engine, &[3], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 3, 1, 0, Some(0), 0);
    let before = score(&engine).clone();
    let outcome = paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            pieces: vec![0],
            ..options()
        },
    );
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let after = beats(&engine, 3, 1, 0);
    assert_eq!(
        pieces_of(after),
        vec![
            vec![0, 2],
            vec![2],
            vec![2],
            vec![2],
            vec![0, 2],
            vec![2],
            vec![2],
            vec![2]
        ]
    );
    assert_eq!(after.len(), 8);
    let total: Rational = after.iter().map(Beat::bar_fill).sum();
    assert_eq!(total, Rational::ONE);
    // Without the filter, overwrite replaces everything.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
    paste_with(&mut engine, at, 0, options());
    assert_eq!(
        pieces_of(beats(&engine, 3, 1, 0)),
        vec![vec![0], vec![1], vec![0], vec![1]]
    );
}

#[test]
fn drum_pieces_are_remapped_on_paste() {
    let mut engine = drum_engine();
    // The hi-hat (2) becomes the crash (3); the kick stays. A beat that would get a piece
    // twice keeps one.
    let wanted = selection(&engine, &[3], 1, 1, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 3, 2, 0, None, 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            remap: vec![(2, 3), (0, 3)],
            ..options()
        },
    );
    assert_eq!(
        pieces_of(beats(&engine, 3, 2, 0)),
        vec![
            vec![3],
            vec![3],
            vec![3],
            vec![3],
            vec![3],
            vec![3],
            vec![3],
            vec![3]
        ]
    );
    // Remapping with a merge: the ride-like crash goes onto the groove next to the snare.
    let at = cursor(&engine, 3, 0, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        2,
        PasteOptions {
            remap: vec![(2, 3)],
            pieces: vec![2],
            ..options()
        },
    );
    assert_eq!(pieces_of(beats(&engine, 3, 0, 0))[2], vec![1, 3]);
}

#[test]
fn fill_n_bars_repeats_the_clip_and_is_one_undo_step() {
    let mut engine = special_engine();
    let wanted = selection(&engine, &[0], 0, 1, 1);
    copy(&mut engine, &wanted);
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    // Five bars from a two-bar clip: it comes round two and a half times.
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            fill_bars: 5,
            ..options()
        },
    );
    for (offset, source) in [(0, 0), (1, 1), (2, 0), (3, 1), (4, 0)] {
        assert_eq!(
            strip(beats(&engine, 0, 4 + offset, 0)),
            strip(beats(&engine, 0, source, 0)),
            "bar {}",
            4 + offset
        );
    }
    assert_eq!(
        strip(beats(&engine, 0, 9, 0)),
        strip(&before.tracks[0].staves[0].bars[9].voices[0].beats)
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
    // A repeat count is the same thing without the cut; insert makes the bars.
    paste_with(
        &mut engine,
        at,
        1,
        PasteOptions {
            repeat: 3,
            ..options()
        },
    );
    assert_eq!(score(&engine).master_bars.len(), 38);
    assert_eq!(
        strip(beats(&engine, 0, 4 + 4, 0)),
        strip(beats(&engine, 0, 0, 0))
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
    // Insert and fill 3 bars makes exactly three.
    paste_with(
        &mut engine,
        at,
        1,
        PasteOptions {
            fill_bars: 3,
            ..options()
        },
    );
    assert_eq!(score(&engine).master_bars.len(), 35);
}

#[test]
fn filling_with_part_of_a_bar_repeats_it_and_stops_at_the_last_bar_asked_for() {
    let mut engine = special_engine();
    // Two quarters (3, 5) repeated over two bars: four copies per bar.
    let mut wanted = selection(&engine, &[0], 0, 0, 1);
    wanted.whole_bars = false;
    wanted.start_beat = Some(beat_id(&engine, 0, 0, 0, 0));
    wanted.end_beat = Some(beat_id(&engine, 0, 0, 0, 1));
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            fill_bars: 2,
            ..options()
        },
    );
    for bar in [4, 5] {
        assert_eq!(
            frets(beats(&engine, 0, bar, 0)),
            [3u8, 5, 3, 5, 3, 5, 3, 5].map(|f| vec![(2, f)])[..]
                .iter()
                .take(4)
                .cloned()
                .collect::<Vec<_>>()
        );
    }
    assert!(beats(&engine, 0, 6, 0).len() > 2);
}

#[test]
fn fan_out_pastes_the_clip_into_every_chosen_staff() {
    let engine = special_engine();
    // Guitar 1's bar 0 (strings 2) plus a note on string 5, to see what the bass gets.
    let mut song = score(&engine).clone();
    let mut n = 100;
    let mut with_high = song.tracks[0].staves[0].bars[0].voices[0].beats.clone();
    with_high[3] = hand(&mut n, NoteValue::Quarter, &[fretted(2, 8), fretted(5, 3)]);
    song.tracks[0].staves[0].bars[0].voices[0].beats = with_high;
    let mut engine = Engine::from_score(song).unwrap();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let before = engine.document().score().clone();
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    let chosen = vec![staff(&engine, 1), staff(&engine, 2)];
    let outcome = paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            staves: chosen,
            ..options()
        },
    );
    // Guitar 2 gets the bar as it is; the bass has no string 5: one note is left out. The
    // cursor's own staff (guitar 1) is not a target.
    assert_eq!(
        frets(beats(&engine, 1, 4, 0)),
        frets(beats(&engine, 0, 0, 0))
    );
    let bass = frets(beats(&engine, 2, 4, 0));
    assert_eq!(bass[3], vec![(2, 8)]);
    assert_eq!(bass[0], vec![(2, 3)]);
    assert_eq!(
        strip(beats(&engine, 0, 4, 0)),
        strip(&before.tracks[0].staves[0].bars[4].voices[0].beats)
    );
    assert_eq!(
        outcome.problems[0],
        (Problem::NotesDropped, "1".to_string())
    );
    let selection = outcome.selection.unwrap();
    assert_eq!(selection.staves, vec![staff(&engine, 1), staff(&engine, 2)]);
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn fan_out_gives_the_nth_clip_staff_to_the_nth_target() {
    let mut engine = special_engine();
    let wanted = selection(&engine, &[0, 2], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 6, 0, Some(0), 0);
    let chosen = vec![staff(&engine, 2), staff(&engine, 0), staff(&engine, 1)];
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            staves: chosen,
            ..options()
        },
    );
    // The first clip staff (guitar 1) goes to the bass, the second (the bass) to guitar 1; a
    // third target gets nothing.
    assert_eq!(
        frets(beats(&engine, 2, 6, 0)),
        frets(beats(&engine, 0, 0, 0))
    );
    assert_eq!(
        strip(beats(&engine, 0, 6, 0)),
        strip(beats(&engine, 2, 0, 0))
    );
    assert_ne!(
        strip(beats(&engine, 1, 6, 0)),
        strip(beats(&engine, 0, 0, 0))
    );
}

#[test]
fn keeping_the_pitch_finds_strings_on_the_other_tuning() {
    let mut score = crate::demo::score();
    let mut n = 0;
    // Guitar: A (string 1, fret 2) = 47, a low E (string 0, open) = 40, an octave-high note
    // (string 5, fret 24) = 88 that a bass can't play.
    put(
        &mut score,
        0,
        0,
        vec![
            hand(&mut n, NoteValue::Quarter, &[fretted(1, 2)]),
            hand(&mut n, NoteValue::Quarter, &[fretted(0, 0)]),
            hand(&mut n, NoteValue::Quarter, &[fretted(5, 24)]),
            hand(&mut n, NoteValue::Quarter, &[fretted(1, 2), fretted(2, 2)]),
        ],
    );
    let mut engine = Engine::from_score(score).unwrap();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 2, 4, 0, Some(0), 0);
    // Bass tuning 28, 33, 38, 43: 47 is fret 4 on the G string, 40 is fret 2 on the D string
    // (lowest fret), 88 is out of reach: moved down two octaves to 64 (fret 21 on the G string).
    let outcome = paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            keep_pitch: true,
            ..options()
        },
    );
    let bass = frets(beats(&engine, 2, 4, 0));
    assert_eq!(bass[0], vec![(3, 4)]);
    assert_eq!(bass[1], vec![(2, 2)]);
    assert_eq!(bass[2], vec![(3, 21)]);
    // 47 and 50: both can't be on the G string; the chord stays within reach of each other.
    assert_eq!(bass[3].len(), 2);
    assert_eq!(
        outcome.problems[0],
        (Problem::NotesShifted, "1".to_string())
    );
    // An octave down first: 47 - 12 = 35 is fret 2 on the A string.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            keep_pitch: true,
            octaves: -1,
            ..options()
        },
    );
    let bass = frets(beats(&engine, 2, 4, 0));
    assert_eq!(bass[0], vec![(1, 2)]);
    assert_eq!(bass[1], vec![(0, 0)]);
    // Without the option the fret shape stays: the same frets on the same strings.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    paste_with(&mut engine, at, 0, options());
    let bass = frets(beats(&engine, 2, 4, 0));
    assert_eq!(bass[0], vec![(1, 2)]);
    assert_eq!(bass[1], vec![(0, 0)]);
    assert_eq!(bass[2], vec![]);
}

#[test]
fn a_tuning_change_keeps_pitches_and_a_tied_note_stays_on_its_string() {
    let mut score = crate::demo::score();
    let mut n = 0;
    // Drop D on guitar 2: the low string is a whole tone lower.
    score.tracks[1].staves[0].tuning = vec![38, 45, 50, 55, 59, 64];
    let mut second = hand(&mut n, NoteValue::Quarter, &[fretted(0, 2)]);
    second.notes[0].tied = true;
    put(
        &mut score,
        0,
        0,
        vec![
            hand(&mut n, NoteValue::Quarter, &[fretted(0, 2)]),
            second,
            hand(&mut n, NoteValue::Half, &[fretted(0, 0)]),
        ],
    );
    let mut engine = Engine::from_score(score).unwrap();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 1, 4, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            keep_pitch: true,
            ..options()
        },
    );
    // 42 (F#) is fret 4 on the dropped string, but fret 2 on... no: the A string (45) can't
    // reach it; the low string it is, fret 4. The tied note stays there; E (40) is fret 2.
    let pasted = beats(&engine, 1, 4, 0);
    assert_eq!(
        frets(pasted),
        vec![vec![(0, 4)], vec![(0, 4)], vec![(0, 2)]]
    );
    assert!(pasted[1].notes[0].tied);
}

#[test]
fn fretted_and_pitched_staves_convert_and_drums_refuse() {
    let mut score = crate::demo::score();
    let mut n = 0;
    // Guitar 2 becomes a keyboard.
    score.tracks[1].instrument.kind = model::InstrumentKind::Pitched;
    score.tracks[1].staves[0].tuning = Vec::new();
    put(
        &mut score,
        0,
        0,
        vec![
            hand(&mut n, NoteValue::Half, &[fretted(1, 2), fretted(0, 0)]),
            hand(&mut n, NoteValue::Half, &[fretted(5, 1)]),
        ],
    );
    put(
        &mut score,
        1,
        1,
        vec![hand(
            &mut n,
            NoteValue::Whole,
            &[
                NotePitch::Pitched { midi: 47 },
                NotePitch::Pitched { midi: 64 },
            ],
        )],
    );
    let mut engine = Engine::from_score(score).unwrap();
    let before = score_of(&engine);
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 1, 4, 0, Some(0), 0);
    let order: Vec<Id> = engine
        .layout()
        .model_staves()
        .iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(order[1], staff(&engine, 1));
    let chosen = vec![staff(&engine, 1)];
    let outcome = paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            staves: chosen,
            ..options()
        },
    );
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let pitched: Vec<Vec<u8>> = beats(&engine, 1, 4, 0)
        .iter()
        .map(|b| {
            let mut v: Vec<u8> = b
                .notes
                .iter()
                .map(|n| match n.pitch {
                    NotePitch::Pitched { midi } => midi,
                    _ => 0,
                })
                .collect();
            v.sort();
            v
        })
        .collect();
    assert_eq!(pitched, vec![vec![40, 47], vec![65]]);
    // And back: the keyboard's bar onto the guitar, re-fingered (47 = A string fret 2; 64 is
    // the open high E string, which sounds the lowest fret).
    let wanted = selection(&engine, &[1], 1, 1, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 5, 0, Some(0), 0);
    paste_with(&mut engine, at, 0, options());
    let frets_back = frets(beats(&engine, 0, 5, 0));
    assert_eq!(frets_back.len(), 1);
    assert!(frets_back[0].contains(&(5, 0)), "{frets_back:?}");
    // Drums and melodic staves don't mix, either way: nothing changes.
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let drums = cursor(&engine, 3, 0, 0, Some(0), 0);
    let before_drums = score_of(&engine);
    let outcome = run(&mut engine, &EditCommand::new(EditCode::Paste, drums));
    assert_eq!(outcome.problems[0].0, Problem::Incompatible);
    assert_eq!(score_of(&engine), before_drums);
    let wanted = selection(&engine, &[3], 0, 0, 1);
    copy(&mut engine, &wanted);
    let outcome = run(&mut engine, &EditCommand::new(EditCode::Paste, at));
    assert_eq!(outcome.problems[0].0, Problem::Incompatible);
    assert_ne!(before, score_of(&engine));
}

fn score_of(engine: &Engine) -> Score {
    engine.document().score().clone()
}

#[test]
fn pasting_32_bars_into_7_tracks_is_fast() {
    let mut score = crate::demo::score();
    // Three more guitars, with IDs of their own.
    let mut next = 8_000_000u32;
    for source in 0..3 {
        let mut track = score.tracks[source].clone();
        let mut fresh = || {
            next += 1;
            Id {
                origin: 0,
                counter: next,
            }
        };
        track.id = fresh();
        for staff in &mut track.staves {
            staff.id = fresh();
            for chord in &mut staff.chords {
                chord.id = fresh();
            }
            for bar in &mut staff.bars {
                for beat in bar.voices.iter_mut().flat_map(|v| &mut v.beats) {
                    beat.id = fresh();
                    beat.chord = None;
                    for note in &mut beat.notes {
                        note.id = fresh();
                    }
                }
            }
            staff.regions.clear();
        }
        score.tracks.push(track);
    }
    let mut engine = Engine::from_score(score).unwrap();
    assert_eq!(score_of(&engine).tracks.len(), 7);
    let all: Vec<usize> = (0..7).collect();
    let wanted = selection(&engine, &all, 0, 31, 15);
    copy(&mut engine, &wanted);
    // 32 bars of 7 tracks onto the last 32 of a song that is made longer first.
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 1;
    paste.paste = Some(options());
    let started = std::time::Instant::now();
    let outcome = run(&mut engine, &paste);
    let took = started.elapsed();
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    assert_eq!(score_of(&engine).master_bars.len(), 64);
    println!("pasting 32 bars x 7 tracks (insert, with layout): {took:?}");
    if !cfg!(debug_assertions) {
        assert!(took.as_millis() < 100, "{took:?}");
    }
}

// ---- Automation travels with the music (ADR 0008) --------------------------------------------

/// `(bar, offset numerator, offset denominator, value, shape)`.
type Pt = (usize, i64, i64, f32, model::CurveShape);

/// Puts the points of a lane through the engine API: a track's volume or pan, or the master.
fn lane(engine: &mut Engine, target: &str, track: Option<usize>, points: &[Pt]) {
    let points: Vec<_> = points
        .iter()
        .map(|&(bar, n, d, value, shape)| {
            serde_json::json!({"bar": bar, "offset": [n, d], "value": value, "shape": shape.name()})
        })
        .collect();
    let mut request = serde_json::json!({"op": "put", "target": target, "points": points});
    if let Some(track) = track {
        request["track"] = serde_json::json!(score(engine).tracks[track].id.to_string());
    }
    engine.automation_set(&request.to_string()).unwrap();
}

/// The points of a target's lane as `(bar, offset, value, shape)`, in order.
fn points_of(
    engine: &Engine,
    target: model::AutomationTarget,
) -> Vec<(usize, Rational, f32, model::CurveShape)> {
    score(engine)
        .automation
        .iter()
        .find(|l| l.target == target)
        .map(|l| {
            l.points
                .iter()
                .map(|p| (p.bar, p.offset, p.value, p.shape))
                .collect()
        })
        .unwrap_or_default()
}

fn volume(engine: &Engine, track: usize) -> model::AutomationTarget {
    model::AutomationTarget::TrackVolume(score(engine).tracks[track].id)
}

fn pan(engine: &Engine, track: usize) -> model::AutomationTarget {
    model::AutomationTarget::TrackPan(score(engine).tracks[track].id)
}

use model::CurveShape::{Linear, SCurve, Step};

fn q(n: i64, d: i64) -> Rational {
    Rational::new(n, d)
}

/// The demo song with points in bars 8 to 11 on guitar 1's volume, guitar 2's pan and the
/// master volume, and one on bass (track 2) that a copy of tracks 0 and 1 must not take.
fn automated() -> Engine {
    let mut engine = engine();
    lane(
        &mut engine,
        "trackVolume",
        Some(0),
        &[
            (2, 0, 1, 0.0, Step),
            (8, 0, 1, -6.0, Linear),
            (9, 1, 4, -12.0, SCurve),
            (12, 0, 1, 0.0, Linear),
        ],
    );
    lane(
        &mut engine,
        "trackPan",
        Some(1),
        &[(8, 0, 1, -1.0, Linear), (10, 0, 1, 1.0, Step)],
    );
    lane(
        &mut engine,
        "masterVolume",
        None,
        &[(9, 0, 1, -3.0, Linear)],
    );
    lane(
        &mut engine,
        "trackVolume",
        Some(2),
        &[(8, 0, 1, -9.0, Linear)],
    );
    engine
}

fn insert_at(engine: &mut Engine, bar_index: usize, options: PasteOptions) -> Outcome {
    let at = cursor(engine, 0, bar_index, 0, Some(0), 0);
    paste_with(engine, at, 1, options)
}

#[test]
fn a_whole_bar_clip_carries_the_points_of_its_tracks_and_the_master() {
    let mut engine = automated();
    let wanted = selection(&engine, &[0, 1], 8, 9, 15);
    copy(&mut engine, &wanted);
    let clip = engine.clipboard.as_ref().unwrap();
    assert_eq!(clip.automation.len(), 3, "{:?}", clip.automation);
    let find = |target| clip.automation.iter().find(|l| l.target == target).unwrap();
    use super::clipboard::ClipTarget::*;
    assert_eq!(
        find(TrackVolume).points,
        vec![(q(0, 1), -6.0, Linear), (q(1, 1) + q(1, 4), -12.0, SCurve)]
    );
    assert_eq!(find(TrackPan).staff, 1);
    assert_eq!(find(MasterVolume).points, vec![(q(1, 1), -3.0, Linear)]);
    // The text form carries them to another window.
    let text = clip.to_text();
    assert_eq!(
        super::clipboard::Clip::from_text(&text).unwrap().automation,
        clip.automation
    );
    // Part of a bar carries none.
    let mut part = selection(&engine, &[0], 8, 8, 15);
    part.whole_bars = false;
    part.start_beat = Some(beat_id(&engine, 0, 8, 0, 0));
    part.end_beat = Some(beat_id(&engine, 0, 8, 0, 1));
    copy(&mut engine, &part);
    assert!(engine.clipboard.as_ref().unwrap().automation.is_empty());
}

#[test]
fn inserting_whole_bars_pastes_the_points_and_pushes_the_rest_along_in_one_undo_step() {
    let mut engine = automated();
    let wanted = selection(&engine, &[0, 1], 8, 9, 15);
    copy(&mut engine, &wanted);
    let before = score(&engine).clone();
    let outcome = insert_at(&mut engine, 4, options());
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    // Guitar 1's volume: the old points moved by two bars, the new ones sit in bars 4 and 5.
    assert_eq!(
        points_of(&engine, volume(&engine, 0)),
        vec![
            (2, q(0, 1), 0.0, Step),
            (4, q(0, 1), -6.0, Linear),
            (5, q(1, 4), -12.0, SCurve),
            (10, q(0, 1), -6.0, Linear),
            (11, q(1, 4), -12.0, SCurve),
            (14, q(0, 1), 0.0, Linear),
        ]
    );
    assert_eq!(
        points_of(&engine, pan(&engine, 1)),
        vec![
            (4, q(0, 1), -1.0, Linear),
            (10, q(0, 1), -1.0, Linear),
            (12, q(0, 1), 1.0, Step)
        ]
    );
    assert_eq!(
        points_of(&engine, model::AutomationTarget::MasterVolume),
        vec![(5, q(0, 1), -3.0, Linear), (11, q(0, 1), -3.0, Linear)]
    );
    // The bass wasn't copied: only its point moved.
    assert_eq!(
        points_of(&engine, volume(&engine, 2)),
        vec![(10, q(0, 1), -9.0, Linear)]
    );
    assert_eq!(
        engine.document().score(),
        &engine.document().read_from_store().unwrap()
    );
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn overwriting_replaces_the_points_in_the_range_and_merging_keeps_them() {
    let mut engine = automated();
    let wanted = selection(&engine, &[0], 8, 9, 15);
    copy(&mut engine, &wanted);
    // Guitar 1's volume has points in bars 2, 8, 9, 12; paste over bars 9 and 10 of track 0.
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 9, 0, Some(0), 0);
    paste_with(&mut engine, at, 0, options());
    assert_eq!(
        points_of(&engine, volume(&engine, 0)),
        vec![
            (2, q(0, 1), 0.0, Step),
            (8, q(0, 1), -6.0, Linear),
            (9, q(0, 1), -6.0, Linear),
            (10, q(1, 4), -12.0, SCurve),
            (12, q(0, 1), 0.0, Linear),
        ]
    );
    // Lanes the clip doesn't carry (the pan of guitar 2, the master) stay.
    assert_eq!(
        points_of(&engine, model::AutomationTarget::MasterVolume).len(),
        1
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);

    // Merge keeps the point of bar 9 and adds the new ones.
    paste_with(&mut engine, at, 2, options());
    let merged = points_of(&engine, volume(&engine, 0));
    assert_eq!(merged.len(), 6, "{merged:?}");
    assert!(merged.contains(&(9, q(1, 4), -12.0, SCurve)));
    assert!(merged.contains(&(9, q(0, 1), -6.0, Linear)));
    assert!(merged.contains(&(10, q(1, 4), -12.0, SCurve)));
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn a_paste_into_other_tracks_maps_the_lanes_to_them() {
    let mut engine = automated();
    let wanted = selection(&engine, &[0], 8, 8, 15);
    copy(&mut engine, &wanted);
    // Fan out into guitar 2 and the bass: each gets its own volume lane.
    let chosen = vec![staff(&engine, 1), staff(&engine, 2)];
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            staves: chosen,
            ..options()
        },
    );
    assert_eq!(
        points_of(&engine, volume(&engine, 1)),
        vec![(4, q(0, 1), -6.0, Linear)]
    );
    // The bass had a lane: its point in bar 8 stays, the pasted one is added.
    assert_eq!(
        points_of(&engine, volume(&engine, 2)),
        vec![(4, q(0, 1), -6.0, Linear), (8, q(0, 1), -9.0, Linear)]
    );
    // Guitar 1 itself isn't a target: its lane is as before.
    assert_eq!(points_of(&engine, volume(&engine, 0)).len(), 4);
    // The clip's master lane is not part of this clip (the master point is in bar 9).
    assert_eq!(
        points_of(&engine, model::AutomationTarget::MasterVolume).len(),
        1
    );
    // A repeat lays the points out once per copy.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    let at = cursor(&engine, 1, 4, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            repeat: 3,
            ..options()
        },
    );
    assert_eq!(
        points_of(&engine, volume(&engine, 1))
            .iter()
            .map(|p| p.0)
            .collect::<Vec<_>>(),
        vec![4, 5, 6]
    );
}

#[test]
fn paste_special_leaves_the_automation_alone() {
    let mut engine = automated();
    let wanted = selection(&engine, &[0], 8, 9, 15);
    copy(&mut engine, &wanted);
    let before = engine.automation();
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            what: PasteWhat::Rhythm,
            ..options()
        },
    );
    assert_eq!(engine.automation(), before);
}

#[test]
fn duplicating_a_section_copies_its_points_and_deleting_hides_them_until_undo() {
    let mut engine = automated();
    // Section "Verse" is bars 8 to 15 (the second section after "Intro" and "Odd part"?):
    // find it by its first bar.
    let verse = score(&engine)
        .sections
        .iter()
        .find(|s| s.first_bar == 8)
        .unwrap()
        .id;
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let mut duplicate = EditCommand::new(EditCode::SectionDuplicate, at);
    duplicate.section = Some(SectionTail {
        section: verse,
        before: None,
    });
    run(&mut engine, &duplicate);
    let bars = score(&engine).master_bars.len();
    let first = bars - 8;
    // The copy's points sit in the same bars of the copy; the originals are untouched.
    assert_eq!(
        points_of(&engine, volume(&engine, 0)),
        vec![
            (2, q(0, 1), 0.0, Step),
            (8, q(0, 1), -6.0, Linear),
            (9, q(1, 4), -12.0, SCurve),
            (12, q(0, 1), 0.0, Linear),
            (first, q(0, 1), -6.0, Linear),
            (first + 1, q(1, 4), -12.0, SCurve),
            (first + 4, q(0, 1), 0.0, Linear),
        ]
    );
    assert_eq!(
        points_of(&engine, model::AutomationTarget::MasterVolume),
        vec![
            (9, q(0, 1), -3.0, Linear),
            (first + 1, q(0, 1), -3.0, Linear)
        ]
    );
    assert_eq!(
        engine.document().score(),
        &engine.document().read_from_store().unwrap()
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);

    // Moving the section moves its points with its bars.
    let mut moved = EditCommand::new(EditCode::SectionMove, at);
    moved.section = Some(SectionTail {
        section: verse,
        before: Some(bar(&engine, 24)),
    });
    run(&mut engine, &moved);
    let at_bars: Vec<usize> = points_of(&engine, volume(&engine, 0))
        .iter()
        .map(|p| p.0)
        .collect();
    assert_eq!(at_bars, vec![2, 16, 17, 20]);
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);

    // Deleting the section hides its points (ADR 0008): the lane keeps only the others, and
    // undo brings them back.
    let mut delete = EditCommand::new(EditCode::SectionDelete, at);
    delete.section = Some(SectionTail {
        section: verse,
        before: None,
    });
    run(&mut engine, &delete);
    assert_eq!(
        points_of(&engine, volume(&engine, 0)),
        vec![(2, q(0, 1), 0.0, Step)]
    );
    assert!(points_of(&engine, model::AutomationTarget::MasterVolume).is_empty());
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

// ---- Moving notes between strings and transposing (#115) -------------------------------------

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

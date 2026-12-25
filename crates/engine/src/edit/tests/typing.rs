// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of typing: frets, note values, rests, ties, effects, bars, the mouse and undo.

use super::*;

use super::codec::score_pitch;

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
        Some(model::Tuplet::new(3, 2))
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

/// Any ratio, and one inside the tuplet that a beat is in (#181).
#[test]
fn tuplets_of_any_ratio_and_inside_others() {
    use model::{Ratio, Tuplet};
    let mut engine = engine();
    let new_bar = with_empty_bar(&mut engine);
    let at = cursor(&engine, 0, new_bar, 0, None, 2);
    let first = run(&mut engine, &fret_command(at, 5)).cursor.unwrap();
    let mut step = |a: u8, b: u8, c: u8| {
        let command = EditCommand {
            a,
            b,
            c,
            ..EditCommand::new(EditCode::ToggleTuplet, first)
        };
        run(&mut engine, &command);
        beats(&engine, 0, new_bar, 0)[0].duration.tuplet
    };
    let (three, five, seven) = (Tuplet::new(3, 2), Tuplet::new(5, 4), Tuplet::new(7, 5));
    let (toggle, inside, set) = (0, 1, 2);
    // Without one around it, `inside` makes a tuplet like any other; again takes it off.
    assert_eq!(step(5, 4, inside), Some(five));
    assert_eq!(step(5, 4, inside), Some(five.inside(Ratio::new(5, 4))));
    assert_eq!(step(5, 4, toggle), Some(five));
    let nested = three.inside(Ratio::new(5, 4));
    assert_eq!(step(3, 2, inside), Some(nested));
    // The outer one stays when the inner one changes, is set again or goes.
    assert_eq!(step(7, 5, inside), Some(seven.inside(Ratio::new(5, 4))));
    assert_eq!(step(3, 2, inside | set), Some(nested));
    assert_eq!(step(3, 2, inside | set), Some(nested));
    assert_eq!(step(3, 2, inside), Some(five));
    assert_eq!(step(5, 4, set), Some(five));
    assert_eq!(step(7, 5, set), Some(seven));
    assert_eq!(step(7, 5, toggle), None);
    // 1:1 takes everything off.
    step(5, 4, toggle);
    step(3, 2, inside);
    assert_eq!(step(1, 1, toggle), None);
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
fn the_kit_view_adds_a_sound_the_kit_lacks() {
    let mut engine = engine();
    let before = score(&engine).clone();
    let kit = |engine: &Engine| score(engine).tracks[3].instrument.drum_pieces.clone();
    let at = cursor(&engine, 3, 0, 0, Some(1), 0);
    let hit = |midi| EditCommand {
        b: 1,
        ..fret_command(at, midi)
    };
    // Typed, the ride is refused; the view adds it, with its hit in one step.
    assert_eq!(run(&mut engine, &fret_command(at, 51)).problems.len(), 1);
    let had = beats(&engine, 3, 0, 0)[1].notes.len();
    assert!(run(&mut engine, &hit(51)).problems.is_empty());
    let added = kit(&engine);
    assert_eq!(added.len(), 5);
    assert_eq!(
        (added[4].midi_note, added[4].name.as_str()),
        (51, "Ride (middle)")
    );
    let notes = &beats(&engine, 3, 0, 0)[1].notes;
    assert_eq!(notes.len(), had + 1);
    assert!(
        notes
            .iter()
            .any(|n| n.pitch == NotePitch::Drum { piece: 4 })
    );
    // Again: the hit goes, the kit stays as it is.
    run(&mut engine, &hit(51));
    assert_eq!(beats(&engine, 3, 0, 0)[1].notes.len(), had);
    assert_eq!(kit(&engine), added);
    // A sound the kit has is not added again, one that isn't General MIDI not at all.
    run(&mut engine, &hit(49));
    let outcome = run(&mut engine, &hit(99));
    assert_eq!(outcome.problems[0].0, Problem::NotInKit);
    assert_eq!(kit(&engine), added);
    for _ in 0..3 {
        run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    }
    assert_eq!(score(&engine), &before);
    // On a guitar it is a fret like any other.
    let string = cursor(&engine, 0, 0, 0, Some(0), 5);
    let fret = EditCommand {
        b: 1,
        ..fret_command(string, 7)
    };
    assert!(run(&mut engine, &fret).problems.is_empty());
    assert!(score(&engine).tracks[0].instrument.drum_pieces.is_empty());
}

#[test]
fn a_selected_hit_changes_to_a_sound_the_kit_lacks() {
    let mut engine = engine();
    let at = cursor(&engine, 3, 0, 0, Some(0), 0);
    let note = beats(&engine, 3, 0, 0)[0].notes[0].id;
    let command = EditCommand {
        b: 1,
        selection: Some(Selection {
            start_bar: at.bar,
            start_beat: at.beat,
            end_bar: at.bar,
            end_beat: at.beat,
            staves: vec![at.staff],
            voices: 1,
            pieces: None,
            notes: Some(vec![note]),
            whole_bars: false,
            whole_tracks: false,
        }),
        ..fret_command(at, 46)
    };
    assert!(run(&mut engine, &command).problems.is_empty());
    let changed = &beats(&engine, 3, 0, 0)[0].notes;
    let changed = changed.iter().find(|n| n.id == note).unwrap();
    assert_eq!(changed.pitch, NotePitch::Drum { piece: 4 });
    let kit = &score(&engine).tracks[3].instrument.drum_pieces;
    assert_eq!(kit[4].midi_note, 46);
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

/// A ring break (#697) toggles on the cursor beat, and a selection of beats gets one, on its
/// first beat.
#[test]
fn a_ring_break_toggles_on_the_cursor_beat_and_once_on_a_selection() {
    let mut engine = engine();
    let on = cursor(&engine, 0, 0, 0, Some(0), 1);
    let toggle = EditCommand {
        a: 14,
        ..EditCommand::new(EditCode::ToggleBeatEffect, on)
    };
    run(&mut engine, &toggle);
    assert!(beats(&engine, 0, 0, 0)[0].marks.ring_break);
    assert!(!beats(&engine, 0, 0, 0)[1].marks.ring_break);
    run(&mut engine, &toggle);
    assert!(!beats(&engine, 0, 0, 0)[0].marks.ring_break);

    let mut command = toggle.clone();
    command.selection = Some(selection(&engine, &[0], 0, 0, 1));
    run(&mut engine, &command);
    let marked = beats(&engine, 0, 0, 0)
        .iter()
        .filter(|b| b.marks.ring_break)
        .count();
    assert_eq!(marked, 1, "one break for the whole selection");
    run(&mut engine, &command);
    assert!(beats(&engine, 0, 0, 0).iter().all(|b| !b.marks.ring_break));
}

#[test]
fn a_rest_goes_before_or_after_the_cursor_beat() {
    let mut engine = engine();
    let count = beats(&engine, 0, 0, 0).len();
    assert!(count >= 2, "the test song's first bar has several beats");
    let first_id = beats(&engine, 0, 0, 0)[0].id;
    let second_id = beats(&engine, 0, 0, 0)[1].id;
    let after = |code, at| EditCommand {
        flags: FLAG_AFTER,
        ..EditCommand::new(code, at)
    };

    // After the first beat: between it and the second, with the first beat's duration; the
    // cursor is on the new rest.
    let first = cursor(&engine, 0, 0, 0, Some(0), 0);
    let outcome = run(&mut engine, &after(EditCode::InsertBeat, first));
    let list = beats(&engine, 0, 0, 0);
    assert_eq!(list.len(), count + 1);
    assert_eq!((list[0].id, list[2].id), (first_id, second_id));
    assert!(list[1].is_rest());
    assert_eq!(list[1].duration, list[0].duration);
    assert_eq!(outcome.cursor.unwrap().beat, Some(list[1].id));

    // After the last beat: the voice grows at its end.
    let last = cursor(&engine, 0, 0, 0, Some(count), 0);
    let last_id = beats(&engine, 0, 0, 0)[count].id;
    let outcome = run(&mut engine, &after(EditCode::InsertBeat, last));
    let list = beats(&engine, 0, 0, 0);
    assert_eq!(list.len(), count + 2);
    assert_eq!(list[count].id, last_id);
    assert!(list[count + 1].is_rest());
    assert_eq!(outcome.cursor.unwrap().beat, Some(list[count + 1].id));

    // At the end slot "before" and "after" are the same place.
    let end = cursor(&engine, 0, 0, 0, None, 0);
    run(&mut engine, &after(EditCode::InsertBeat, end));
    assert_eq!(beats(&engine, 0, 0, 0).len(), count + 3);
    assert!(beats(&engine, 0, 0, 0)[count + 2].is_rest());
}

#[test]
fn a_bar_goes_before_or_after_the_cursor_bar() {
    let mut engine = engine();
    let at = cursor(&engine, 0, 2, 0, Some(0), 0);
    let (second, third, fourth) = (bar(&engine, 1), bar(&engine, 2), bar(&engine, 3));
    let after = EditCommand {
        flags: FLAG_AFTER,
        ..EditCommand::new(EditCode::InsertBars, at)
    };
    let outcome = run(&mut engine, &after);
    let ids: Vec<_> = score(&engine).master_bars.iter().map(|b| b.id).collect();
    assert_eq!(ids.len(), 33);
    // Bar 2 stays where it is; the new bar follows it, then the old bar 3.
    assert_eq!((ids[1], ids[2]), (second, third));
    assert_ne!(ids[3], fourth);
    assert_eq!(ids[4], fourth);
    assert_eq!(outcome.cursor.unwrap().bar, ids[3]);

    // Without the flag it goes before.
    let before = EditCommand::new(EditCode::InsertBars, at);
    run(&mut engine, &before);
    let ids: Vec<_> = score(&engine).master_bars.iter().map(|b| b.id).collect();
    assert_eq!(ids.len(), 34);
    assert_eq!(ids[3], third);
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
            a: 14,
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
fn a_new_tied_note_takes_the_effects_of_the_note_before() {
    let mut engine = engine();
    let new_bar = with_empty_bar(&mut engine);
    let at = cursor(&engine, 0, new_bar, 0, None, 4);
    let typed = run(&mut engine, &fret_command(at, 6));
    let first = typed.cursor.unwrap();
    // Palm mute (1) and vibrato (5) on the first note.
    for effect in [1, 5] {
        run(
            &mut engine,
            &EditCommand {
                a: effect,
                ..EditCommand::new(EditCode::ToggleNoteEffect, first)
            },
        );
    }
    let tie_at = CursorRef {
        beat: None,
        ..first
    };
    run(&mut engine, &EditCommand::new(EditCode::ToggleTie, tie_at));
    let list = beats(&engine, 0, new_bar, 0);
    assert_eq!(list.len(), 2);
    let (before, tied) = (&list[0].notes[0], &list[1].notes[0]);
    assert!(before.effects.palm_mute && before.effects.vibrato.is_some());
    assert!(tied.tied);
    assert_eq!(tied.effects, before.effects);
}

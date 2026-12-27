// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Grace notes as a technique of a beat (#797).

use model::{Duration, Grace, NoteValue};

use super::*;

const VALUE: Duration = Duration {
    value: NoteValue::Sixteenth,
    dots: 0,
    tuplet: None,
};

fn toggle(on: CursorRef) -> EditCommand {
    EditCommand {
        a: 12,
        ..EditCommand::new(EditCode::ToggleBeatEffect, on)
    }
}

/// Inserts a beat before the first one of the bar, makes it a grace beat and types a fret on
/// another string: how the handbook describes it.
fn with_grace(engine: &mut Engine) -> CursorRef {
    let first = cursor(engine, 0, 0, 0, Some(0), 1);
    let on = run(engine, &EditCommand::new(EditCode::InsertBeat, first));
    let on = on.cursor.unwrap();
    let after = run(engine, &toggle(on)).cursor;
    assert_eq!(after, Some(on), "the cursor stays");
    let on = CursorRef { string: 2, ..on };
    run(engine, &fret_command(on, 5));
    on
}

#[test]
fn a_grace_note_is_a_beat_with_a_technique() {
    let mut engine = engine();
    let before = beats(&engine, 0, 0, 0).to_vec();
    let on = with_grace(&mut engine);
    let now = beats(&engine, 0, 0, 0).to_vec();
    assert_eq!(now[1..], before[..], "the bar keeps its beats");
    assert_eq!(now[0].grace, Some(Grace::BeforeBeat));
    assert_eq!(now[0].duration, VALUE);
    assert!(now[0].marks.grace_by_value);
    assert_eq!(now[0].bar_fill(), timing::Rational::ZERO);
    assert_eq!(now[0].notes.len(), 1);

    // Its note value and effects are set as on any note.
    run(&mut engine, &EditCommand::new(EditCode::Longer, on));
    let ghost = EditCommand {
        a: 4,
        ..EditCommand::new(EditCode::ToggleNoteEffect, on)
    };
    run(&mut engine, &ghost);
    let beat = &beats(&engine, 0, 0, 0)[0];
    assert_eq!(beat.duration.value, NoteValue::Eighth);
    assert!(beat.notes[0].effects.ghost);

    // And it becomes a normal note again.
    run(&mut engine, &toggle(on));
    let beat = &beats(&engine, 0, 0, 0)[0];
    assert_eq!(beat.grace, None);
    assert!(!beat.marks.grace_by_value);
    assert_eq!(beat.duration.value, NoteValue::Eighth);
}

#[test]
fn a_grace_note_keeps_a_value_that_is_short_enough() {
    let mut engine = engine();
    let on = cursor(&engine, 0, 0, 0, Some(0), 1);
    let value = |c: u8| EditCommand {
        c,
        ..EditCommand::new(EditCode::SetNoteValue, on)
    };
    for (short, kept) in [
        (NoteValue::ThirtySecond, NoteValue::ThirtySecond),
        (NoteValue::Sixteenth, NoteValue::Sixteenth),
        (NoteValue::Eighth, NoteValue::Sixteenth),
    ] {
        run(&mut engine, &value(short as u8));
        run(&mut engine, &toggle(on));
        assert_eq!(beats(&engine, 0, 0, 0)[0].duration.value, kept);
        run(&mut engine, &toggle(on));
        assert_eq!(beats(&engine, 0, 0, 0)[0].grace, None);
    }
}

/// An imported grace note is a short one until its value is changed.
#[test]
fn an_imported_grace_note_is_heard_for_its_value_once_that_is_changed() {
    let mut engine = engine();
    let on = with_grace(&mut engine);
    let mut p = beats(&engine, 0, 0, 0)[0].properties();
    p.marks.grace_by_value = false;
    super::super::grace::set_duration(&mut p, VALUE);
    assert!(!p.marks.grace_by_value, "the value it had");
    super::super::grace::set(&mut p, Some(Grace::OnBeat));
    assert!(!p.marks.grace_by_value, "when it plays isn't how long");
    let longer = Duration {
        value: NoteValue::Eighth,
        ..VALUE
    };
    super::super::grace::set_duration(&mut p, longer);
    assert!(p.marks.grace_by_value);
    // One that plays on the beat is made normal by the same key.
    p.grace = Some(Grace::OnBeat);
    engine
        .document
        .apply(document::Op::SetBeatProperties {
            beat: document::BeatRef {
                voice: document::VoiceRef {
                    staff: on.staff,
                    bar: on.bar,
                    voice: on.voice,
                },
                beat: on.beat.unwrap(),
            },
            properties: p,
        })
        .unwrap();
    run(&mut engine, &toggle(on));
    assert_eq!(beats(&engine, 0, 0, 0)[0].grace, None);
}

/// A selection takes the grace beats it reaches over, and only those.
#[test]
fn grace_notes_are_selected_apart_from_the_note_they_are_at() {
    let mut engine = engine();
    with_grace(&mut engine);
    // One before the bar line, too.
    let last = beats(&engine, 0, 0, 0).len() - 1;
    let after = EditCommand {
        flags: crate::edit::FLAG_AFTER,
        ..EditCommand::new(
            EditCode::InsertBeat,
            cursor(&engine, 0, 0, 0, Some(last), 1),
        )
    };
    let end = run(&mut engine, &after).cursor.unwrap();
    run(&mut engine, &toggle(end));
    run(&mut engine, &fret_command(end, 3));
    let count = beats(&engine, 0, 0, 0).len();
    let taken = |bars: (usize, usize), from: Option<usize>, to: Option<usize>| {
        let mut s = selection(&engine, &[0], bars.0, bars.1, 1);
        s.whole_bars = from.is_none() && to.is_none();
        s.start_beat = from.map(|k| beat_id(&engine, 0, bars.0, 0, k));
        s.end_beat = to.map(|k| beat_id(&engine, 0, bars.1, 0, k));
        let resolved = crate::edit::selection::resolve(score(&engine), &s).unwrap();
        crate::edit::selection::beats_in(score(&engine), &resolved)
            .iter()
            .map(|hit| hit.beat.id)
            .collect::<Vec<_>>()
    };
    let here: Vec<Id> = beats(&engine, 0, 0, 0).iter().map(|b| b.id).collect();
    let next: Vec<Id> = beats(&engine, 0, 1, 0).iter().map(|b| b.id).collect();
    assert_eq!(taken((0, 0), Some(0), Some(0)), here[..1]);
    assert_eq!(taken((0, 0), Some(1), Some(1)), here[1..2]);
    assert_eq!(taken((0, 0), Some(0), Some(1)), here[..2]);
    let trailing = count - 1;
    assert_eq!(
        taken((0, 0), Some(trailing), Some(trailing)),
        here[trailing..]
    );
    assert_eq!(taken((0, 0), None, Some(trailing - 1)), here[..trailing]);
    assert_eq!(taken((0, 0), None, None), here);
    assert_eq!(taken((1, 1), None, None), next);
    let both = [&here[trailing..], &next[..1]].concat();
    assert_eq!(taken((0, 1), Some(trailing), Some(0)), both);
}

/// A grace note alone is copied like a note: pasted, it is in front of the beat it is pasted on,
/// which stays as it is, and it keeps how it is heard.
#[test]
fn a_grace_note_is_copied_on_its_own() {
    let mut engine = engine();
    with_grace(&mut engine);
    let grace = beats(&engine, 0, 0, 0)[0].clone();
    let mut wanted = selection(&engine, &[0], 0, 0, 1);
    wanted.whole_bars = false;
    wanted.start_beat = Some(grace.id);
    wanted.end_beat = Some(grace.id);
    super::copy_paste::copy(&mut engine, &wanted);
    let before = beats(&engine, 0, 1, 0).to_vec();
    let on = cursor(&engine, 0, 1, 0, Some(1), 1);
    let outcome = run(&mut engine, &EditCommand::new(EditCode::Paste, on));
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let now = beats(&engine, 0, 1, 0).to_vec();
    assert_eq!(now.len(), before.len() + 1);
    // Written anew, so with new ids.
    assert_eq!(strip(&now[..1]), strip(&before[..1]));
    assert_eq!(now[1].grace, Some(Grace::BeforeBeat));
    assert_eq!(now[1].duration, grace.duration);
    assert!(now[1].marks.grace_by_value);
    assert_eq!(now[1].notes[0].pitch, grace.notes[0].pitch);
    assert_eq!(strip(&now[2..]), strip(&before[1..]));
}

/// Copied bars keep the grace note before their last bar line, repeated and merged too.
#[test]
fn copied_bars_keep_the_grace_note_before_the_bar_line() {
    let mut engine = engine();
    let last = beats(&engine, 0, 0, 0).len() - 1;
    let after = EditCommand {
        flags: crate::edit::FLAG_AFTER,
        ..EditCommand::new(
            EditCode::InsertBeat,
            cursor(&engine, 0, 0, 0, Some(last), 1),
        )
    };
    let end = run(&mut engine, &after).cursor.unwrap();
    run(&mut engine, &toggle(end));
    run(&mut engine, &fret_command(end, 3));
    let copied = strip(beats(&engine, 0, 0, 0));
    let wanted = selection(&engine, &[0], 0, 0, 1);
    super::copy_paste::copy(&mut engine, &wanted);
    for mode in 0..2 {
        let on = cursor(&engine, 0, 2, 0, None, 1);
        let paste = EditCommand {
            a: mode,
            ..EditCommand::new(EditCode::Paste, on)
        };
        run(&mut engine, &paste);
        assert_eq!(strip(beats(&engine, 0, 2, 0)), copied, "mode {mode}");
    }
    // Merged into a bar that has none there, and into the bar itself.
    for bar in [4, 0] {
        let count = beats(&engine, 0, bar, 0).len();
        let on = cursor(&engine, 0, bar, 0, Some(0), 1);
        let merge = EditCommand {
            a: 2,
            ..EditCommand::new(EditCode::Paste, on)
        };
        run(&mut engine, &merge);
        let now = beats(&engine, 0, bar, 0);
        let graces = now.iter().filter(|b| b.grace.is_some()).count();
        assert_eq!(graces, 1, "bar {bar} of {count} beats");
        assert!(now.last().unwrap().grace.is_some());
    }
}

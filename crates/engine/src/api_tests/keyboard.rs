// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sustain pedal and the fingers of a piano (#238): their keys and their tiles.

use model::Pedal::{self, Change, Down, Up};

use super::staves::{fill_voice, grand_staff, staff_cursor};
use super::*;
use crate::edit::{CursorRef, Problem, Selection};

const PEDAL: u8 = 18;
/// The code of finger 1; the others follow.
const FINGER: u8 = 19;

/// The piano of [`grand_staff`] with four quarters in both hands of the first three bars.
fn piano() -> (Engine, usize) {
    let (mut engine, piano) = grand_staff();
    for bar in 0..3 {
        for staff in 0..2 {
            fill_voice(&mut engine, piano, staff, bar, 0, &[Some(60); 4]);
        }
    }
    (engine, piano)
}

/// The marks of the piano: staff, bar, beat and mark.
fn marks(engine: &Engine, piano: usize) -> Vec<(usize, usize, usize, Pedal)> {
    let mut marks = Vec::new();
    for (s, staff) in engine.document().score().tracks[piano]
        .staves
        .iter()
        .enumerate()
    {
        for (b, bar) in staff.bars.iter().enumerate() {
            for (k, beat) in bar.beats().enumerate() {
                marks.extend(beat.marks.pedal.map(|mark| (s, b, k, mark)));
            }
        }
    }
    marks
}

fn press(engine: &mut Engine, code: EditCode, a: u8, cursor: CursorRef) -> Vec<Problem> {
    let command = EditCommand {
        a,
        ..EditCommand::new(code, cursor)
    };
    let outcome = engine.edit_v2_outcome(&command).unwrap().1;
    outcome.problems.iter().map(|p| p.0).collect()
}

fn pedal(engine: &mut Engine, cursor: CursorRef) {
    let problems = press(engine, EditCode::ToggleBeatEffect, PEDAL, cursor);
    assert_eq!(problems, []);
}

/// The beats from `first` to `last` (bar and beat) on these staves of the piano.
fn range(
    engine: &Engine,
    piano: usize,
    staves: &[usize],
    first: (usize, usize),
    last: (usize, usize),
) -> Selection {
    let at = |(bar, beat): (usize, usize)| staff_cursor(engine, piano, staves[0], bar, beat, 255);
    let own = &engine.document().score().tracks[piano].staves;
    Selection {
        start_bar: at(first).bar,
        start_beat: at(first).beat,
        end_bar: at(last).bar,
        end_beat: at(last).beat,
        staves: staves.iter().map(|&s| own[s].id).collect(),
        voices: 15,
        pieces: None,
        notes: None,
        whole_bars: false,
        whole_tracks: false,
    }
}

fn press_on(engine: &mut Engine, code: EditCode, a: u8, selection: &Selection) {
    let cursor = CursorRef {
        staff: selection.staves[0],
        bar: selection.start_bar,
        voice: 0,
        beat: selection.start_beat,
        string: 255,
    };
    let command = EditCommand {
        a,
        selection: Some(selection.clone()),
        ..EditCommand::new(code, cursor)
    };
    assert_eq!(engine.edit_v2_outcome(&command).unwrap().1.problems, []);
}

/// The cursor as the inspector's target.
fn target(at: CursorRef) -> Value {
    json!({"cursor": {
        "staff": at.staff.to_string(),
        "bar": at.bar.to_string(),
        "voice": at.voice,
        "beat": at.beat.map(|beat| beat.to_string()),
        "string": at.string,
    }})
}

#[test]
fn the_pedal_key_presses_renews_and_lifts() {
    let (mut engine, piano) = piano();
    let first = staff_cursor(&engine, piano, 0, 0, 0, 255);
    let third = staff_cursor(&engine, piano, 1, 0, 2, 255);
    pedal(&mut engine, first);
    assert_eq!(marks(&engine, piano), [(0, 0, 0, Down)]);
    // Where it is down already, the key goes on: renewed, lifted, nothing.
    pedal(&mut engine, third);
    assert_eq!(marks(&engine, piano), [(0, 0, 0, Down), (1, 0, 2, Change)]);
    // The other hand's beat at the same time: the same mark, which moves to it.
    let other = staff_cursor(&engine, piano, 0, 0, 2, 255);
    pedal(&mut engine, other);
    assert_eq!(marks(&engine, piano), [(0, 0, 0, Down), (0, 0, 2, Up)]);
    pedal(&mut engine, third);
    assert_eq!(marks(&engine, piano), [(0, 0, 0, Down)]);
    pedal(&mut engine, first);
    assert_eq!(marks(&engine, piano), []);
}

#[test]
fn a_selection_is_held_and_renewed_at_every_bar() {
    let (mut engine, piano) = piano();
    let code = EditCode::ToggleBeatEffect;
    let both = range(&engine, piano, &[0, 1], (0, 1), (1, 2));
    press_on(&mut engine, code, PEDAL, &both);
    let held = [(0, 0, 1, Down), (0, 1, 0, Change), (0, 1, 3, Up)];
    assert_eq!(marks(&engine, piano), held);
    undo(&mut engine);
    assert_eq!(marks(&engine, piano), [], "one step");
    redo(&mut engine);
    // Right after it, where it was lifted: it is down until then, so it is renewed.
    let next = range(&engine, piano, &[1], (1, 3), (2, 1));
    press_on(&mut engine, code, PEDAL, &next);
    let mut now = marks(&engine, piano);
    now.sort_by_key(|mark| (mark.1, mark.2));
    let (first, second, lift) = ((1, 1, 3, Change), (1, 2, 0, Change), (0, 2, 2, Up));
    assert_eq!(now, [held[0], held[1], first, second, lift]);
    // The second time it goes: what was held before stays held up to where it was lifted.
    press_on(&mut engine, code, PEDAL, &next);
    let mut now = marks(&engine, piano);
    now.sort_by_key(|mark| (mark.1, mark.2));
    assert_eq!(now, [held[0], held[1], lift]);
    // All of it, from where it is pressed.
    let all = range(&engine, piano, &[0, 1], (0, 1), (2, 1));
    press_on(&mut engine, code, PEDAL, &all);
    assert_eq!(marks(&engine, piano), []);
}

#[test]
fn a_selection_inside_a_longer_pedal_leaves_what_follows_down() {
    let (mut engine, piano) = piano();
    let code = EditCode::ToggleBeatEffect;
    let long = range(&engine, piano, &[1], (0, 0), (2, 1));
    press_on(&mut engine, code, PEDAL, &long);
    let before = marks(&engine, piano);
    let inside = range(&engine, piano, &[1], (1, 1), (1, 2));
    press_on(&mut engine, code, PEDAL, &inside);
    let mut expected = before.clone();
    expected.push((1, 1, 1, Change));
    expected.sort_by_key(|mark| (mark.1, mark.2));
    let mut now = marks(&engine, piano);
    now.sort_by_key(|mark| (mark.1, mark.2));
    assert_eq!(now, expected);
    press_on(&mut engine, code, PEDAL, &inside);
    assert_eq!(marks(&engine, piano), before);
}

#[test]
fn a_pedal_to_the_end_of_the_song_has_no_lift() {
    let (mut engine, piano) = piano();
    let last = engine.document().score().master_bars.len() - 1;
    for staff in 0..2 {
        fill_voice(&mut engine, piano, staff, last, 0, &[Some(60); 4]);
    }
    let selection = range(&engine, piano, &[1], (last, 0), (last, 3));
    press_on(&mut engine, EditCode::ToggleBeatEffect, PEDAL, &selection);
    assert_eq!(marks(&engine, piano), [(1, last, 0, Down)]);
}

#[test]
fn the_tiles_set_what_the_pedal_does() {
    let (mut engine, piano) = piano();
    let right = target(staff_cursor(&engine, piano, 0, 0, 1, 255));
    let left = target(staff_cursor(&engine, piano, 1, 0, 1, 255));
    let shown = |engine: &Engine, at: &Value| inspect(engine, at.clone())["beats"]["pedal"].clone();
    assert_eq!(shown(&engine, &left), Value::Null);
    let change = |mark: Value| json!({"beatEffects": {"pedal": mark}});
    set(&mut engine, right.clone(), change(json!("down"))).unwrap();
    // Either hand shows it, and a mark of the other takes its place.
    assert_eq!(shown(&engine, &right), "down");
    assert_eq!(shown(&engine, &left), "down");
    let with_more = json!({"beatEffects": {"pedal": "down", "ringBreak": true}});
    set(&mut engine, left.clone(), with_more).unwrap();
    assert_eq!(marks(&engine, piano), [(1, 0, 1, Down)]);
    assert_eq!(inspect(&engine, left.clone())["beats"]["ringBreak"], true);
    // Renewing and lifting mean nothing while it is up.
    set(&mut engine, right.clone(), change(json!("up"))).unwrap();
    assert_eq!(marks(&engine, piano), [(0, 0, 1, Up)]);
    assert_eq!(shown(&engine, &right), Value::Null);
    let first = target(staff_cursor(&engine, piano, 1, 0, 0, 255));
    set(&mut engine, first, change(json!("down"))).unwrap();
    assert_eq!(shown(&engine, &right), "up");
    set(&mut engine, right.clone(), change(Value::Null)).unwrap();
    assert_eq!(marks(&engine, piano), [(1, 0, 0, Down)]);
    assert!(set(&mut engine, right, change(json!("half"))).is_err());
}

/// The fingers of a beat of the right hand, in the order of its notes.
fn fingers(engine: &Engine, piano: usize, beat: usize) -> Vec<Option<u8>> {
    let bar = &engine.document().score().tracks[piano].staves[0].bars[0];
    let notes = bar.voices[0].beats[beat].notes.iter();
    notes.map(|note| note.effects.finger).collect()
}

#[test]
fn fingers_are_typed_from_the_lowest_note_up() {
    // The last beat of the grand staff's first bar: E5, C5 and G5.
    let (mut engine, piano) = grand_staff();
    let chord = staff_cursor(&engine, piano, 0, 0, 3, 255);
    let mut typed = |finger: u8| {
        let code = EditCode::ToggleNoteEffect;
        assert_eq!(press(&mut engine, code, FINGER + finger - 1, chord), []);
        fingers(&engine, piano, 3)
    };
    let first = typed(1);
    let lowest = first.iter().position(|f| *f == Some(1)).unwrap();
    assert_eq!(first.iter().flatten().count(), 1);
    typed(3);
    let all = typed(5);
    assert!(all.iter().all(Option::is_some));
    // The same finger again takes it off that note alone.
    let without = typed(3);
    assert_eq!(without.iter().flatten().count(), 2);
    typed(2);
    // Another one on a full chord starts anew.
    let anew = typed(4);
    assert_eq!(anew[lowest], Some(4));
    assert_eq!(anew.iter().flatten().count(), 1);
    let notes = &engine.document().score().tracks[piano].staves[0].bars[0].voices[0].beats[3].notes;
    assert_eq!(notes[lowest].pitch, NotePitch::Pitched { midi: 72 });
}

#[test]
fn a_finger_on_one_note_and_on_a_selection() {
    let (mut engine, piano) = grand_staff();
    let code = EditCode::ToggleNoteEffect;
    let one = staff_cursor(&engine, piano, 0, 0, 3, 2);
    press(&mut engine, code, FINGER + 4, one);
    assert_eq!(fingers(&engine, piano, 3), [None, None, Some(5)]);
    press(&mut engine, code, FINGER, one);
    assert_eq!(fingers(&engine, piano, 3), [None, None, Some(1)]);
    // The selected beats all get it, also when one has it already; then all lose it.
    let selection = range(&engine, piano, &[0], (0, 0), (0, 3));
    press_on(&mut engine, code, FINGER, &selection);
    let all = [0, 1, 3].map(|beat| fingers(&engine, piano, beat));
    assert_eq!(
        all,
        [vec![Some(1)], vec![Some(1)], vec![None, None, Some(1)]]
    );
    press_on(&mut engine, code, FINGER, &selection);
    let all = [0, 1, 3].map(|beat| fingers(&engine, piano, beat));
    assert_eq!(all, [vec![None], vec![None], vec![None; 3]]);
}

#[test]
fn the_finger_tiles_set_every_selected_note() {
    let (mut engine, piano) = grand_staff();
    let chord = target(staff_cursor(&engine, piano, 0, 0, 3, 255));
    let one = target(staff_cursor(&engine, piano, 0, 0, 3, 1));
    let change = |finger: Value| json!({"noteEffects": {"finger": finger}});
    set(&mut engine, one.clone(), change(json!(2))).unwrap();
    assert_eq!(fingers(&engine, piano, 3), [None, Some(2), None]);
    assert_eq!(inspect(&engine, one)["notes"]["finger"], 2);
    assert_eq!(inspect(&engine, chord.clone())["notes"]["finger"], "mixed");
    for wrong in [0, 6] {
        assert!(set(&mut engine, chord.clone(), change(json!(wrong))).is_err());
    }
    set(&mut engine, chord, change(Value::Null)).unwrap();
    assert_eq!(fingers(&engine, piano, 3), [None; 3]);
}

/// A new piano has strings and tab (#553); a guitar has no pedal.
#[test]
fn a_piano_with_tab_has_them_and_a_guitar_does_not() {
    let mut engine = Engine::demo();
    let at = cursor_on(&engine, 0);
    let changes = json!({"beatEffects": {"pedal": "down"}});
    let refused = set(&mut engine, at.clone(), changes);
    assert!(matches!(
        refused,
        Err(Error::Rejected(Problem::KeyboardOnly, _))
    ));
    let guitar = staff_cursor(&engine, 0, 0, 0, 0, 255);
    for (code, a) in [
        (EditCode::ToggleBeatEffect, PEDAL),
        (EditCode::ToggleNoteEffect, FINGER),
    ] {
        assert_eq!(press(&mut engine, code, a, guitar), [Problem::KeyboardOnly]);
    }
    set(
        &mut engine,
        at.clone(),
        json!({"noteEffects": {"finger": 1}}),
    )
    .unwrap();
    assert_eq!(inspect(&engine, at.clone())["notes"]["finger"], Value::Null);

    let new = json!({"addTrack": {"instrument": "acoustic-grand-piano", "name": "Keys"}});
    set(&mut engine, at, new).unwrap();
    let piano = engine.document().score().tracks.len() - 1;
    fill_voice(&mut engine, piano, 1, 0, 0, &[None; 4]);
    let bass = staff_cursor(&engine, piano, 1, 0, 0, 1);
    let mut fret = EditCommand::new(EditCode::SetFret, bass);
    fret.a = 3;
    engine.edit(&encode_edit(&fret)).unwrap();
    pedal(&mut engine, bass);
    press(&mut engine, EditCode::ToggleNoteEffect, FINGER + 4, bass);
    let shown = inspect(&engine, target(bass));
    assert_eq!(shown["beats"]["pedal"], "down");
    assert_eq!(shown["notes"]["finger"], 5);
}

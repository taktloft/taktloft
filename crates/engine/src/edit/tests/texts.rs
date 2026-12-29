// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Free text typed on the score (#138), and texts and strums in a copy (#367).

use super::copy_paste::copy;
use super::*;

fn typed_at(engine: &mut Engine, at: CursorRef, text: Option<&str>, then: u8) -> Outcome {
    let command = EditCommand {
        text: text.map(String::from),
        b: then,
        ..EditCommand::new(EditCode::SetText, at)
    };
    run(engine, &command)
}

#[test]
fn the_code_of_set_text_can_be_read() {
    assert_eq!(EditCode::from_u8(33), Some(EditCode::SetText));
}

#[test]
fn a_text_is_typed_kept_and_removed_in_one_undo_step_each() {
    let mut engine = engine();
    let on = cursor(&engine, 0, 0, 0, Some(0), 1);
    let next = cursor(&engine, 0, 0, 0, Some(1), 1);
    // Enter stays; line breaks and outer spaces go.
    let to = typed_at(&mut engine, on, Some("  let\nring "), 0).cursor;
    assert_eq!(to, Some(on));
    assert_eq!(beats(&engine, 0, 0, 0)[0].text, "let ring");
    // Tab goes on, without a text it changes nothing.
    assert_eq!(
        typed_at(&mut engine, on, Some("clean"), 1).cursor,
        Some(next)
    );
    assert_eq!(beats(&engine, 0, 0, 0)[0].text, "clean");
    assert_eq!(typed_at(&mut engine, next, None, 2).cursor, Some(on));
    assert_eq!(beats(&engine, 0, 0, 0)[0].text, "clean");
    assert_eq!(typed_at(&mut engine, on, None, 2).cursor, Some(on));
    // The same text again isn't a step to undo.
    typed_at(&mut engine, on, Some("clean"), 0);
    run(&mut engine, &EditCommand::new(EditCode::Undo, on));
    assert_eq!(beats(&engine, 0, 0, 0)[0].text, "let ring");
    typed_at(&mut engine, on, Some(""), 0);
    assert_eq!(beats(&engine, 0, 0, 0)[0].text, "");
    run(&mut engine, &EditCommand::new(EditCode::Undo, on));
    assert_eq!(beats(&engine, 0, 0, 0)[0].text, "let ring");
}

#[test]
fn a_text_stops_at_its_longest() {
    let mut engine = engine();
    let on = cursor(&engine, 0, 0, 0, Some(0), 1);
    typed_at(&mut engine, on, Some(&"ä".repeat(300)), 0);
    assert_eq!(beats(&engine, 0, 0, 0)[0].text, "ä".repeat(200));
}

#[test]
fn tab_goes_over_the_bar_line() {
    let mut engine = engine();
    let last = beats(&engine, 0, 0, 0).len() - 1;
    let on = cursor(&engine, 0, 0, 0, Some(last), 1);
    let next = cursor(&engine, 0, 1, 0, Some(0), 1);
    assert_eq!(typed_at(&mut engine, on, Some("x"), 1).cursor, Some(next));
    assert_eq!(typed_at(&mut engine, next, None, 2).cursor, Some(on));
}

#[test]
fn a_bar_without_beats_takes_no_text() {
    let mut engine = engine();
    let bar = with_empty_bar(&mut engine);
    let at = cursor(&engine, 0, bar, 0, None, 1);
    let outcome = typed_at(&mut engine, at, Some("x"), 0);
    assert_eq!(outcome.cursor, Some(at));
    assert_eq!(outcome.problems[0].0, Problem::NoBeat);
}

#[test]
fn a_text_and_a_strum_are_copied_with_their_beat() {
    let mut engine = engine();
    let on = cursor(&engine, 0, 0, 0, Some(0), 1);
    typed_at(&mut engine, on, Some("clean"), 0);
    let stroke = model::Stroke {
        direction: model::StrokeDirection::Up,
        kind: model::StrokeKind::Brush {
            length: timing::Rational::new(1, 10),
            early: 400,
        },
    };
    let beat = &beats(&engine, 0, 0, 0)[0];
    let mut properties = beat.properties();
    properties.stroke = Some(stroke);
    let target = document::BeatRef {
        voice: document::VoiceRef {
            staff: on.staff,
            bar: on.bar,
            voice: 0,
        },
        beat: beat.id,
    };
    let op = document::Op::SetBeatProperties {
        beat: target,
        properties,
    };
    engine.document.apply(op).unwrap();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    run(&mut engine, &EditCommand::new(EditCode::Paste, at));
    let pasted = &beats(&engine, 0, 4, 0)[0];
    assert_eq!(pasted.text, "clean");
    assert_eq!(pasted.stroke, Some(stroke));
}

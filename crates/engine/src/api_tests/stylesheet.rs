// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the stylesheet.

use super::*;

#[test]
fn the_stylesheet_is_inspected_and_set_in_one_undo_step() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    let style = &inspect(&engine, target.clone())["stylesheet"];
    assert_eq!(style["paper"], "a4");
    assert_eq!(style["barNumbers"], true);
    assert_eq!(style["staffSize"], 7.0);
    assert_eq!(style["footerCenter"], "%PAGE%/%PAGES%");

    let update = set(
        &mut engine,
        target.clone(),
        json!({"stylesheet": {"hideTabRhythm": true, "hideDynamics": true, "hideTempo": true, "paper": "letter", "marginTop": 20}}),
    )
    .unwrap();
    // The switches change every column: a new view.
    assert_ne!(flags(&update) & FLAG_RESET, 0);
    let style = &inspect(&engine, target.clone())["stylesheet"];
    assert_eq!(style["hideTabRhythm"], true);
    assert_eq!(style["hideDynamics"], true);
    assert_eq!(style["hideTempo"], true);
    assert!(engine.layout().system_lanes().tempo.is_none());
    assert_eq!(style["paper"], "letter");
    assert_eq!(style["marginTop"], 20.0);
    undo(&mut engine);
    let style = &inspect(&engine, target.clone())["stylesheet"];
    assert_eq!(style["hideTabRhythm"], false);
    assert_eq!(style["paper"], "a4");

    // Unknown settings and wrong values are refused, and change nothing.
    for bad in [
        json!({"hideEverything": true}),
        json!({"staffSize": 40}),
        json!({"paper": "b9"}),
        json!({"barNumbers": "yes", "paper": "a3"}),
    ] {
        assert!(set(&mut engine, target.clone(), json!({ "stylesheet": bad })).is_err());
    }
    assert_eq!(inspect(&engine, target)["stylesheet"]["paper"], "a4");
}

#[test]
fn a_new_song_gets_the_users_default_stylesheet() {
    // A setting a later version saved, or a value out of range, is skipped.
    let engine = Engine::blank_with_stylesheet(
        "Guitar",
        Some(r#"{"barNumbers": false, "landscape": true, "unknown": 1, "staffSize": 99}"#),
    );
    let style = &engine.document().score().stylesheet;
    assert!(!style.switch(model::Switch::BarNumbers));
    assert!(style.landscape);
    assert_eq!(style.staff_size, 7.0);
    // Not JSON: Taktloft's defaults.
    let engine = Engine::blank_with_stylesheet("Guitar", Some("{"));
    assert!(
        engine
            .document()
            .score()
            .stylesheet
            .switch(model::Switch::BarNumbers)
    );
    // It is part of the song from the start: nothing to undo, nothing unsaved.
    assert!(!engine.is_dirty());
}

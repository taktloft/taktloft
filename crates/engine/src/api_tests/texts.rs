// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Free text (#138), free time (#139) and the length and place of strums (#367) in the
//! inspector.

use super::*;

fn beats(engine: &Engine, bar: usize) -> Vec<model::Beat> {
    score(engine).tracks[0].staves[0].bars[bar].voices[0]
        .beats
        .clone()
}

fn fx(engine: &mut Engine, target: &Value, fx: Value) {
    set(engine, target.clone(), json!({ "beatEffects": fx })).unwrap();
}

#[test]
fn the_length_and_place_of_all_selected_strums_are_set_together() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    assert_eq!(
        inspect(&engine, target.clone())["beats"]["strum"],
        json!(null)
    );
    // Without a strum there is nothing to set.
    fx(
        &mut engine,
        &target,
        json!({"strumLength": 120, "strumEarly": 500}),
    );
    assert!(beats(&engine, 0).iter().all(|b| b.stroke.is_none()));

    fx(&mut engine, &target, json!({"stroke": "brushDown"}));
    let strum = |engine: &Engine| inspect(engine, target.clone())["beats"]["strum"].clone();
    assert_eq!(strum(&engine), json!({"length": null, "early": 0}));
    fx(&mut engine, &target, json!({"strumLength": 120}));
    fx(&mut engine, &target, json!({"strumEarly": 500}));
    assert_eq!(strum(&engine), json!({"length": 120, "early": 500}));
    // One of them differs.
    let first = cursor_on(&engine, 0);
    fx(&mut engine, &first, json!({"strumEarly": 1000}));
    assert_eq!(strum(&engine), json!({"length": 120, "early": "mixed"}));
    // A quarter note is the longest, 1 tick the shortest, 1000 the earliest; `null` is
    // natural again and leaves the place.
    fx(
        &mut engine,
        &target,
        json!({"strumLength": 5000, "strumEarly": 2000}),
    );
    assert_eq!(strum(&engine), json!({"length": 960, "early": 1000}));
    fx(&mut engine, &target, json!({"strumLength": 0}));
    assert_eq!(strum(&engine)["length"], 1);
    fx(&mut engine, &target, json!({"strumLength": null}));
    assert_eq!(strum(&engine), json!({"length": null, "early": 1000}));
    // Each change is one step to undo.
    undo(&mut engine);
    assert_eq!(strum(&engine)["length"], 1);
    // The other direction keeps both.
    fx(&mut engine, &target, json!({"stroke": "brushUp"}));
    assert_eq!(strum(&engine), json!({"length": 1, "early": 1000}));
}

#[test]
fn a_text_goes_on_the_first_selected_beat_and_an_empty_one_clears_all() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 1);
    fx(&mut engine, &target, json!({"text": "clean"}));
    let texts = |engine: &Engine, bar| -> Vec<String> {
        beats(engine, bar).into_iter().map(|b| b.text).collect()
    };
    let first = texts(&engine, 0);
    assert_eq!(first[0], "clean");
    assert!(first[1..].iter().all(String::is_empty));
    assert!(texts(&engine, 1).iter().all(String::is_empty));
    let on = cursor_on(&engine, 0);
    assert_eq!(inspect(&engine, on)["beats"]["text"], "clean");
    fx(&mut engine, &target, json!({"text": ""}));
    assert!(texts(&engine, 0).iter().all(String::is_empty));
}

#[test]
fn a_bar_has_free_time_and_the_text_of_its_first_beat() {
    let mut engine = Engine::demo();
    let on = cursor_on(&engine, 1);
    let bar = |engine: &Engine| inspect(engine, on.clone())["bar"].clone();
    assert_eq!(bar(&engine)["freeTime"], false);
    assert_eq!(bar(&engine)["text"], "");
    set(&mut engine, on.clone(), json!({"bar": {"freeTime": true}})).unwrap();
    set(&mut engine, on.clone(), json!({"bar": {"text": " Solo "}})).unwrap();
    assert_eq!(bar(&engine)["freeTime"], true);
    assert_eq!(bar(&engine)["text"], "Solo");
    assert_eq!(beats(&engine, 1)[0].text, "Solo");
    let free: Vec<bool> = score(&engine)
        .master_bars
        .iter()
        .map(|b| b.free_time)
        .collect();
    assert_eq!(free.iter().filter(|f| **f).count(), 1);
    assert!(free[1]);
}

#[test]
fn the_texts_of_the_song_come_with_the_most_used_first() {
    let mut engine = Engine::demo();
    assert_eq!(engine.beat_texts(), "[]");
    for (bar, text) in [(0, "clean"), (1, "let ring"), (2, "let ring")] {
        let on = cursor_on(&engine, bar);
        fx(&mut engine, &on, json!({ "text": text }));
    }
    let texts: Value = serde_json::from_str(&engine.beat_texts()).unwrap();
    assert_eq!(
        texts,
        json!([{"text": "let ring", "count": 2}, {"text": "clean", "count": 1}])
    );
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of bends, whammy bars, strokes and hairpins.

use super::*;

#[test]
fn bend_presets_are_set_read_and_drawn() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    assert_eq!(
        inspect(&engine, target.clone())["notes"]["bendPreset"],
        Value::Null
    );
    for (kind, amount) in [
        ("bend", 100),
        ("bendRelease", 50),
        ("preBend", 150),
        ("preBendRelease", 200),
        ("release", 25),
        ("bend", 300),
    ] {
        set(
            &mut engine,
            target.clone(),
            json!({"noteEffects": {"bendPreset": {"kind": kind, "amount": amount}}}),
        )
        .unwrap();
        let info = inspect(&engine, target.clone());
        assert_eq!(
            info["notes"]["bendPreset"],
            json!({"kind": kind, "amount": amount})
        );
        assert_eq!(info["notes"]["bend"], true);
    }
    // The curve is what the layout draws: a bend of 3 tones.
    let score = engine.document().score();
    let bent = score.tracks[0].staves[0].bars[0].voices[0]
        .beats
        .iter()
        .flat_map(|b| &b.notes)
        .find_map(|n| n.effects.bend)
        .unwrap();
    assert_eq!(
        layout::notation::bend_shape(&bent).unwrap().steps,
        vec![300]
    );
    // Bad requests are refused, `null` clears, and the B checkbox puts a full bend back.
    assert!(
        set(
            &mut engine,
            target.clone(),
            json!({"noteEffects": {"bendPreset": {"kind": "bend", "amount": 75}}}),
        )
        .is_err()
    );
    set(
        &mut engine,
        target.clone(),
        json!({"noteEffects": {"bendPreset": null}}),
    )
    .unwrap();
    let info = inspect(&engine, target.clone());
    assert_eq!(info["notes"]["bendPreset"], Value::Null);
    set(
        &mut engine,
        target.clone(),
        json!({"noteEffects": {"bend": true}}),
    )
    .unwrap();
    assert_eq!(
        inspect(&engine, target.clone())["notes"]["bendPreset"],
        json!({"kind": "bend", "amount": 100})
    );
    // Undo goes back one step at a time.
    undo(&mut engine);
    assert_eq!(inspect(&engine, target)["notes"]["bendPreset"], Value::Null);
}

#[test]
fn bend_and_whammy_curves_are_set_and_read_as_points() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    assert_eq!(
        inspect(&engine, target.clone())["notes"]["bendPoints"],
        Value::Null
    );
    // Bend, release and bend again: no preset, four points.
    let points = json!([[0.0, 0.0], [25.0, 150.0], [50.0, 0.0], [75.0, 150.0]]);
    set(
        &mut engine,
        target.clone(),
        json!({"noteEffects": {"bendPoints": points}}),
    )
    .unwrap();
    let info = inspect(&engine, target.clone());
    assert_eq!(info["notes"]["bendPoints"], points);
    assert_eq!(info["notes"]["bendPreset"], json!({"kind": "custom"}));
    assert_eq!(info["notes"]["bend"], true);
    // The playback reads the same curve: up 3 semitones at a quarter of the note.
    let score = engine.document().score();
    let bent = score.tracks[0].staves[0].bars[0].voices[0]
        .beats
        .iter()
        .flat_map(|b| &b.notes)
        .find_map(|n| n.effects.bend)
        .unwrap();
    assert_eq!(
        bent.semitone_points(),
        vec![(0.0, 0.0), (0.25, 3.0), (0.5, 0.0), (0.75, 3.0)]
    );
    // Two points are a plain bend preset again.
    set(
        &mut engine,
        target.clone(),
        json!({"noteEffects": {"bendPoints": [[0, 0], [50, 100]]}}),
    )
    .unwrap();
    let info = inspect(&engine, target.clone());
    assert_eq!(
        info["notes"]["bendPoints"],
        json!([[0.0, 0.0], [50.0, 100.0]])
    );
    assert_eq!(
        info["notes"]["bendPreset"],
        json!({"kind": "bend", "amount": 100})
    );
    // Bad curves change nothing.
    for bad in [
        json!([[0, 0]]),
        json!([[0, 0], [50, 400]]),
        json!([[50, 0], [10, 100]]),
    ] {
        assert!(
            set(
                &mut engine,
                target.clone(),
                json!({"noteEffects": {"bendPoints": bad}}),
            )
            .is_err()
        );
    }
    // One undo step per change.
    undo(&mut engine);
    assert_eq!(
        inspect(&engine, target.clone())["notes"]["bendPoints"],
        points
    );
    set(
        &mut engine,
        target.clone(),
        json!({"noteEffects": {"bendPoints": null}}),
    )
    .unwrap();
    assert_eq!(inspect(&engine, target.clone())["notes"]["bend"], false);
    // The whammy bar takes points on the beat, below the pitch too.
    let dive = json!([[0.0, 0.0], [50.0, -250.0], [100.0, -100.0]]);
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"whammyPoints": dive}}),
    )
    .unwrap();
    let info = inspect(&engine, target.clone());
    assert_eq!(info["beats"]["whammyPoints"], dive);
    assert_eq!(info["beats"]["whammy"], json!({"kind": "custom"}));
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"whammyPoints": null}}),
    )
    .unwrap();
    assert_eq!(inspect(&engine, target)["beats"]["whammy"], Value::Null);
}

#[test]
fn whammy_presets_are_set_and_read_on_the_beat() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    assert_eq!(
        inspect(&engine, target.clone())["beats"]["whammy"],
        Value::Null
    );
    for (kind, amount) in [("dive", 100), ("dip", 150), ("hold", 50), ("release", 250)] {
        set(
            &mut engine,
            target.clone(),
            json!({"beatEffects": {"whammy": {"kind": kind, "amount": amount}}}),
        )
        .unwrap();
        assert_eq!(
            inspect(&engine, target.clone())["beats"]["whammy"],
            json!({"kind": kind, "amount": amount})
        );
    }
    // Dives go down.
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"whammy": {"kind": "dive", "amount": 200}}}),
    )
    .unwrap();
    let whammy = engine.document().score().tracks[0].staves[0].bars[0].voices[0].beats[0]
        .marks
        .whammy
        .unwrap();
    assert_eq!(whammy.destination.1, -200.0);
    assert!(
        set(
            &mut engine,
            target.clone(),
            json!({"beatEffects": {"whammy": {"kind": "dive", "amount": 25}}}),
        )
        .is_err()
    );
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"whammy": null}}),
    )
    .unwrap();
    assert_eq!(inspect(&engine, target)["beats"]["whammy"], Value::Null);
}

#[test]
fn pick_strokes_brushes_and_arpeggios_are_set_and_read_apart() {
    use model::StrokeKind;
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    for name in [
        "down",
        "up",
        "brushDown",
        "brushUp",
        "arpeggioDown",
        "arpeggioUp",
    ] {
        set(
            &mut engine,
            target.clone(),
            json!({"beatEffects": {"stroke": name}}),
        )
        .unwrap();
        assert_eq!(
            inspect(&engine, target.clone())["beats"]["stroke"],
            json!(name)
        );
    }
    // A brush set here has no length of its own: it is strummed at the natural speed.
    let first = |engine: &Engine| {
        engine.document().score().tracks[0].staves[0].bars[0].voices[0].beats[0]
            .stroke
            .unwrap()
    };
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"stroke": "brushDown"}}),
    )
    .unwrap();
    assert_eq!(
        first(&engine).kind,
        StrokeKind::Brush {
            length: Rational::ZERO,
            early: 0,
        }
    );
    assert!(
        set(
            &mut engine,
            target.clone(),
            json!({"beatEffects": {"stroke": "sideways"}}),
        )
        .is_err()
    );
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"stroke": null}}),
    )
    .unwrap();
    assert_eq!(inspect(&engine, target)["beats"]["stroke"], Value::Null);
}

#[test]
fn hairpins_are_set_read_and_taken_away() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    assert_eq!(
        inspect(&engine, target.clone())["beats"]["hairpin"],
        Value::Null
    );
    for name in ["crescendo", "decrescendo"] {
        set(
            &mut engine,
            target.clone(),
            json!({"beatEffects": {"hairpin": name}}),
        )
        .unwrap();
        assert_eq!(
            inspect(&engine, target.clone())["beats"]["hairpin"],
            json!(name)
        );
    }
    let beats = |engine: &Engine| {
        engine.document().score().tracks[0].staves[0].bars[0]
            .beats()
            .map(|b| b.marks.hairpin)
            .collect::<Vec<_>>()
    };
    assert!(
        beats(&engine)
            .iter()
            .all(|&h| h == Some(model::Hairpin::Decrescendo))
    );
    assert!(
        set(
            &mut engine,
            target.clone(),
            json!({"beatEffects": {"hairpin": "louder"}}),
        )
        .is_err()
    );
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"hairpin": null}}),
    )
    .unwrap();
    assert_eq!(inspect(&engine, target)["beats"]["hairpin"], Value::Null);
    assert!(beats(&engine).iter().all(Option::is_none));
}

#[test]
fn a_ring_break_is_set_and_read_on_the_beat() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    assert_eq!(
        inspect(&engine, target.clone())["beats"]["ringBreak"],
        false
    );
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"ringBreak": true}}),
    )
    .unwrap();
    // A selection of beats gets one break, on its first beat.
    let marked = |engine: &Engine| {
        engine.document().score().tracks[0].staves[0].bars[0].voices[0]
            .beats
            .iter()
            .map(|b| b.marks.ring_break)
            .collect::<Vec<_>>()
    };
    let flags = marked(&engine);
    assert!(flags.len() > 1 && flags[0] && flags[1..].iter().all(|&f| !f));
    assert_eq!(
        inspect(&engine, target.clone())["beats"]["ringBreak"],
        "mixed"
    );
    set(
        &mut engine,
        target.clone(),
        json!({"beatEffects": {"ringBreak": false}}),
    )
    .unwrap();
    assert_eq!(inspect(&engine, target)["beats"]["ringBreak"], false);
}

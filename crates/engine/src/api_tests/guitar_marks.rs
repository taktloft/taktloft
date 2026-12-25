// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Slash notation (#176) and guitar techniques (#185), set in the Edit panel.

use model::{Golpe, Notation, Rasgueado, Vibrato, slide};

use super::*;

fn beats(engine: &Engine, bar: usize) -> &[model::Beat] {
    let staff = &engine.document().score().tracks[0].staves[0];
    &staff.bars[bar].voices[0].beats
}

/// Sets a mark on a bar's beats, reads it back, and undoes it.
#[test]
fn marks_are_set_read_and_undone() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    let before = beats(&engine, 0).to_vec();
    for (group, read, name, value, none) in [
        ("beatEffects", "beats", "slashed", json!(true), json!(false)),
        (
            "beatEffects",
            "beats",
            "barVibrato",
            json!("wide"),
            json!(null),
        ),
        (
            "beatEffects",
            "beats",
            "rasgueado",
            json!("ami_2"),
            json!(null),
        ),
        ("beatEffects", "beats", "golpe", json!("thumb"), json!(null)),
        (
            "noteEffects",
            "notes",
            "vibrato",
            json!("wide"),
            json!(null),
        ),
        (
            "noteEffects",
            "notes",
            "pickScrape",
            json!("up"),
            json!(null),
        ),
    ] {
        let seen = |engine: &Engine| inspect(engine, target.clone())[read][name].clone();
        assert_eq!(seen(&engine), none, "{name}");
        set(&mut engine, target.clone(), json!({group: {name: value}})).unwrap();
        assert_eq!(seen(&engine), value, "{name}");
        undo(&mut engine);
        assert_eq!(beats(&engine, 0), before, "{name}");
        let one = cursor_on(&engine, 0);
        set(&mut engine, one.clone(), json!({group: {name: value}})).unwrap();
        assert_eq!(seen(&engine), "mixed", "{name}");
        set(&mut engine, one, json!({group: {name: none}})).unwrap();
        assert_eq!(beats(&engine, 0), before, "{name}");
        if value.is_string() {
            let wrong = json!({group: {name: "wobble"}});
            assert!(set(&mut engine, target.clone(), wrong).is_err(), "{name}");
        }
    }
}

#[test]
fn marks_reach_the_song_as_what_they_are_called() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    let changes = json!({
        "beatEffects": {"barVibrato": "slight", "rasgueado": "ii_1", "golpe": "finger"},
        "noteEffects": {"vibrato": "slight", "pickScrape": "down"},
    });
    set(&mut engine, target.clone(), changes).unwrap();
    let beat = &beats(&engine, 0)[0];
    assert_eq!(beat.marks.bar_vibrato, Some(Vibrato::Slight));
    assert_eq!(beat.marks.rasgueado, Some(Rasgueado::Ii));
    assert_eq!(beat.marks.golpe, Some(Golpe::Finger));
    let effects = &beat.notes[0].effects;
    assert_eq!(effects.vibrato, Some(Vibrato::Slight));
    assert_eq!(effects.slide_flags & slide::SCRAPE, slide::SCRAPE_DOWN);
    // The other way replaces it, and slides stay.
    let slides = json!({"noteEffects": {"slide": "shift"}});
    set(&mut engine, target.clone(), slides).unwrap();
    let up = json!({"noteEffects": {"pickScrape": "up"}});
    set(&mut engine, target.clone(), up).unwrap();
    let effects = &beats(&engine, 0)[0].notes[0].effects;
    assert_eq!(effects.slide_flags, slide::SCRAPE_UP | slide::SHIFT);
    let dip = json!({"beatEffects": {"whammy": {"kind": "dip", "amount": 25}}});
    set(&mut engine, target.clone(), dip).unwrap();
    assert_eq!(
        inspect(&engine, target)["beats"]["whammy"],
        json!({"kind": "dip", "amount": 25})
    );
}

/// Over a selection a slur ends at its last beat; on one beat it goes to the next.
#[test]
fn a_legato_slur_covers_the_selection() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 1);
    let marked = |engine: &Engine| -> Vec<bool> {
        let bars = (0..3).flat_map(|bar| beats(engine, bar));
        bars.map(|b| b.marks.legato).collect()
    };
    let inside = beats(&engine, 0).len() + beats(&engine, 1).len();
    let slur = |on: bool| json!({"beatEffects": {"legato": on}});
    set(&mut engine, target.clone(), slur(true)).unwrap();
    let all = marked(&engine);
    assert!(all[..inside - 1].iter().all(|&on| on));
    assert!(all[inside - 1..].iter().all(|&on| !on));
    assert_eq!(inspect(&engine, target.clone())["beats"]["legato"], true);
    set(&mut engine, target, slur(false)).unwrap();
    assert!(marked(&engine).iter().all(|&on| !on));

    let one = cursor_on(&engine, 0);
    set(&mut engine, one.clone(), slur(true)).unwrap();
    assert_eq!(marked(&engine).iter().position(|&on| on), Some(0));
    assert_eq!(inspect(&engine, one)["beats"]["legato"], true);
}

#[test]
fn a_track_can_have_a_staff_of_slashes() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    let staves = engine.layout().staves().len();
    let notation = json!({"standard": false, "tab": true, "slash": true});
    let changes = json!({"track": {"notation": notation}});
    set(&mut engine, target.clone(), changes).unwrap();
    let chosen = Notation {
        slash: true,
        ..Notation::TAB_ONLY
    };
    assert_eq!(engine.document().score().tracks[0].notation, chosen);
    assert_eq!(
        inspect(&engine, target.clone())["track"]["notation"],
        notation
    );
    // One more and one less.
    assert_eq!(engine.layout().staves().len(), staves);
    assert_eq!(engine.layout().staves()[0].kind, layout::StaffKind::Slash);
    // Slashes alone have no clef to change.
    assert_eq!(inspect(&engine, target.clone())["bar"]["clef"], Value::Null);
    // What isn't named stays; nothing at all is standard notation.
    let notation = |engine: &Engine| engine.document().score().tracks[0].notation;
    let change = |notation: Value| json!({"track": {"notation": notation}});
    set(&mut engine, target.clone(), change(json!({"tab": false}))).unwrap();
    let slashes = Notation {
        standard: false,
        tab: false,
        slash: true,
    };
    assert_eq!(notation(&engine), slashes);
    set(&mut engine, target.clone(), change(json!({"slash": false}))).unwrap();
    set(&mut engine, target, change(json!({"tab": true}))).unwrap();
    assert_eq!(notation(&engine), Notation::default());
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Clefs of single bars (#177) and octave signs over beats (#178), set in the Edit panel.

use model::OctaveSign::{self, Down8, Up8};
use model::{BarClef, Clef, NotePitch};

use super::*;

const fn with(clef: Clef, octave: Option<OctaveSign>) -> BarClef {
    BarClef { clef, octave }
}

/// The clefs of the first bars of a track.
fn clefs(engine: &Engine, track: usize, bars: usize) -> Vec<BarClef> {
    let staff = &engine.document().score().tracks[track].staves[0];
    let bars = staff.bars[..bars].iter();
    bars.map(model::Bar::bar_clef).collect()
}

fn clef(name: &str, octaves: i32, scope: &str) -> Value {
    json!({"clef": {"value": {"name": name, "octaves": octaves}, "scope": scope}})
}

/// Guitars and basses show the 8 below their clef, so that a clef says how its notes sound.
fn eight(engine: &mut Engine) {
    let target = on(engine, 0, 0);
    set(
        engine,
        target,
        json!({"stylesheet": {"guitarClefEight": true}}),
    )
    .unwrap();
}

/// The cursor on a bar of a track.
fn on(engine: &Engine, track: usize, bar: usize) -> Value {
    let score = engine.document().score();
    json!({"cursor": {
        "staff": score.tracks[track].staves[0].id.to_string(),
        "bar": score.master_bars[bar].id.to_string(),
        "voice": 0,
        "string": 255,
    }})
}

#[test]
fn a_clef_goes_up_to_the_next_change_or_on_one_bar() {
    let mut engine = Engine::blank("Guitar");
    let plain = with(Clef::Treble, None);
    let shown = |engine: &Engine, bar| inspect(engine, on(engine, 0, bar))["bar"]["clef"].clone();
    // A guitar's clef has an 8 below it only if the page says so (#823).
    assert_eq!(shown(&engine, 0), json!({"name": "treble", "octaves": 0}));
    let target = on(&engine, 0, 2);
    set(&mut engine, target, clef("bass", 0, "bar")).unwrap();
    assert_eq!(clefs(&engine, 0, 3)[2], with(Clef::Bass, None));
    undo(&mut engine);
    eight(&mut engine);
    assert_eq!(shown(&engine, 0), json!({"name": "treble", "octaves": -1}));

    let target = on(&engine, 0, 2);
    let bass = with(Clef::Bass, Some(Up8));
    set(&mut engine, target, clef("bass", 0, "bar")).unwrap();
    assert_eq!(clefs(&engine, 0, 4), [plain, plain, bass, plain]);
    assert_eq!(shown(&engine, 2), json!({"name": "bass", "octaves": 0}));

    let target = on(&engine, 0, 0);
    let above = with(Clef::Treble, Some(Up8));
    set(&mut engine, target, clef("treble", 0, "untilNextChange")).unwrap();
    assert_eq!(clefs(&engine, 0, 4), [above, above, bass, plain]);
    undo(&mut engine);
    assert_eq!(clefs(&engine, 0, 4), [plain, plain, bass, plain]);

    let wrong = on(&engine, 0, 0);
    assert!(set(&mut engine, wrong, clef("soprano", 0, "bar")).is_err());
}

#[test]
fn a_clef_goes_on_the_selected_bars_of_the_selected_staves() {
    let mut engine = Engine::demo();
    let mut target = bars_selection(&engine, 1, 2);
    let score = engine.document().score().clone();
    let ids = score.tracks.iter().map(|t| t.staves[0].id.to_string());
    target["selection"]["staves"] = ids.collect();
    let drums = score
        .tracks
        .iter()
        .position(|t| t.instrument.kind == model::InstrumentKind::Drums)
        .unwrap();
    let before = clefs(&engine, 0, 4);
    set(&mut engine, target, clef("tenor", 0, "untilNextChange")).unwrap();
    let tenor = with(Clef::Tenor, None);
    assert_eq!(clefs(&engine, 0, 4), [before[0], tenor, tenor, before[3]]);
    assert_eq!(clefs(&engine, drums, 4), [with(Clef::Neutral, None); 4]);
    let on_drums = on(&engine, drums, 1);
    assert_eq!(
        inspect(&engine, on_drums.clone())["bar"]["clef"],
        Value::Null
    );
    set(&mut engine, on_drums, clef("bass", 0, "bar")).unwrap();
    assert_eq!(clefs(&engine, drums, 4), [with(Clef::Neutral, None); 4]);
}

#[test]
fn a_tab_alone_has_no_clef() {
    let mut engine = Engine::blank("Guitar");
    let target = on(&engine, 0, 0);
    let notation = json!({"notation": {"standard": false, "tab": true}});
    set(&mut engine, target.clone(), json!({"track": notation})).unwrap();
    assert_eq!(inspect(&engine, target)["bar"]["clef"], Value::Null);
}

#[test]
fn an_octave_sign_moves_no_note() {
    let mut engine = Engine::demo();
    let target = bars_selection(&engine, 0, 0);
    let pitches = |engine: &Engine| -> Vec<NotePitch> {
        let score = engine.document().score();
        let beats = score.tracks[0].staves[0].bars[0].beats();
        beats.flat_map(|b| &b.notes).map(|n| n.pitch).collect()
    };
    let before = pitches(&engine);
    for name in ["8va", "8vb", "15ma", "15mb"] {
        let changes = json!({"beatEffects": {"octave": name}});
        set(&mut engine, target.clone(), changes).unwrap();
        assert_eq!(inspect(&engine, target.clone())["beats"]["octave"], name);
    }
    assert_eq!(pitches(&engine), before);
    let one = cursor_on(&engine, 0);
    set(&mut engine, one, json!({"beatEffects": {"octave": null}})).unwrap();
    assert_eq!(inspect(&engine, target.clone())["beats"]["octave"], "mixed");
    let wrong = json!({"beatEffects": {"octave": "22ma"}});
    assert!(set(&mut engine, target, wrong).is_err());
}

/// A click on a line of the staff means the note that stands there.
#[test]
fn a_note_typed_on_the_staff_is_the_one_that_is_written_there() {
    let line = |octave: Option<OctaveSign>, clef: Option<(&str, i32)>| {
        let mut engine = Engine::blank("Guitar");
        eight(&mut engine);
        let target = on(&engine, 0, 0);
        if let Some((name, octaves)) = clef {
            set(&mut engine, target, self::clef(name, octaves, "bar")).unwrap();
        }
        let score = engine.document().score();
        let mut cursor = crate::edit::CursorRef {
            staff: score.tracks[0].staves[0].id,
            bar: score.master_bars[0].id,
            voice: 0,
            beat: None,
            string: 5,
        };
        // On the bottom line, then with a sign again.
        let click = |engine: &mut Engine, cursor| {
            let command = EditCommand {
                a: 64 + 8,
                ..EditCommand::new(EditCode::AddStaffPosition, cursor)
            };
            engine.edit(&encode_edit(&command)).unwrap();
        };
        let notes = |engine: &Engine| -> Vec<i32> {
            let staff = &engine.document().score().tracks[0].staves[0];
            let beat = staff.bars[0].beats().next().unwrap();
            let pitch = |n: &model::Note| {
                fingering::midi_of(&staff.tuning, staff.capo_fret, n.pitch).unwrap()
            };
            beat.notes.iter().map(pitch).collect()
        };
        click(&mut engine, cursor);
        if let Some(octave) = octave {
            let beat = engine.document().score().tracks[0].staves[0].bars[0].beats();
            cursor.beat = beat.map(|b| b.id).next();
            let one = cursor_on(&engine, 0);
            let sign = json!({"beatEffects": {"octave": octave.name()}});
            set(&mut engine, one, sign).unwrap();
            click(&mut engine, cursor);
        }
        notes(&engine).last().copied().unwrap()
    };
    // E4 with an 8 below the clef: E3.
    assert_eq!(line(None, None), 52);
    assert_eq!(line(Some(Up8), None), 64);
    assert_eq!(line(None, Some(("treble", 0))), 64);
    assert_eq!(line(Some(Down8), Some(("treble", 0))), 52);
    // G2 in the bass clef.
    assert_eq!(line(None, Some(("bass", 0))), 43);
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every change of the mixer is one undo step, and the player follows an undo of it (#867).

use engine::edit::EditCode::{Redo, Undo};
use serde_json::{Value, json};

use super::sound_tests::{app_with_sounds, edit};
use super::tests::{json as value, run};
use super::*;

fn ask(app: &Arc<App>, name: &str, args: Value) -> Value {
    value(run(app, name, args).unwrap())
}

/// The inserts and the routing as the UI lists them, without the number of the step.
fn mixer(app: &Arc<App>) -> Value {
    let mut inserts = ask(app, "inserts", json!({}));
    assert!(inserts.get("step").is_none(), "reading is no step");
    inserts.as_object_mut().unwrap().remove("scanning");
    inserts["routing"] = serde_json::from_str(inserts["routing"].as_str().unwrap()).unwrap();
    // An input that changes nothing is as good as none.
    let inputs = inserts["routing"].get_mut("inputs");
    if let Some(inputs) = inputs.and_then(Value::as_array_mut) {
        inputs.retain(|i| i["db"] != 0.0 || i["invert"] != false);
        if inputs.is_empty() {
            inserts["routing"].as_object_mut().unwrap().remove("inputs");
        }
    }
    inserts
}

/// The kinds of the steps that can be undone, the latest first.
fn kinds(app: &Arc<App>) -> Vec<String> {
    let history = ask(app, "history", json!({}));
    let steps = history["undo"].as_array().unwrap().iter();
    steps.map(|s| s["kind"].as_str().unwrap().into()).collect()
}

fn insert(app: &Arc<App>, track: usize, place: usize) -> Value {
    mixer(app)["tracks"][track][place]["id"].clone()
}

/// Runs the command, which has to be one step of `kind`, and checks that an undo takes it back
/// in the player and a redo makes it again.
fn one_step(app: &Arc<App>, kind: &str, name: &str, args: Value) -> Value {
    let (steps, before) = (kinds(app), mixer(app));
    let answer = ask(app, name, args);
    assert!(answer["step"].is_u64(), "{kind}: {answer}");
    let after = mixer(app);
    assert_ne!(before, after, "{kind}");
    let mut with = vec![kind.to_string()];
    with.extend(steps.iter().cloned());
    with.truncate(kinds(app).len());
    assert_eq!(kinds(app), with);
    edit(app, Undo);
    assert_eq!(mixer(app), before, "{kind} undone");
    edit(app, Redo);
    assert_eq!(mixer(app), after, "{kind} redone");
    after
}

fn route(mixer: &Value, change: impl FnOnce(&mut Value)) -> Value {
    let mut routing = mixer["routing"].clone();
    change(&mut routing);
    json!({"id": 0, "action": "route", "routing": routing})
}

fn add_bus(routing: &mut Value, id: u64) {
    let bus = json!({"id": id, "name": "Hall", "db": 0.0, "pan": 0.0, "mute": false, "solo": false, "output": null});
    routing["buses"].as_array_mut().unwrap().push(bus);
}

#[test]
fn inserts_are_undone_with_their_settings_and_at_their_place() {
    let app = app_with_sounds("undo-inserts");
    let amp = |preset: &str| json!({"track": 1, "plugin": "builtin:amp", "preset": preset});
    one_step(&app, "inserts", "insert_add", amp("clean"));
    one_step(&app, "inserts", "insert_add", amp("crunch"));
    let (first, second) = (insert(&app, 1, 0), insert(&app, 1, 1));
    let change = |id: &Value, action: &str, more: Value| {
        let mut args = json!({"id": id, "action": action});
        args.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        args
    };
    let set = change(&first, "amp", json!({"gain": 9.5}));
    one_step(&app, "amp", "insert_change", set);
    let off = change(&first, "bypass", json!({"on": true}));
    one_step(&app, "bypass", "insert_change", off);
    let moved = change(&first, "move", json!({"to": 1}));
    one_step(&app, "moveInsert", "insert_change", moved);
    let copy = change(&second, "copy", json!({"track": 0, "to": 0}));
    one_step(&app, "inserts", "insert_change", copy);
    // Back as it was: first in its chain, with its knobs, bypassed or not.
    one_step(
        &app,
        "inserts",
        "insert_change",
        change(&second, "remove", json!({})),
    );
    let chain = ask(
        &app,
        "insert_change",
        change(
            &Value::Null,
            "saveChain",
            json!({"track": 1, "download": true}),
        ),
    );
    let load = json!({"id": 0, "action": "loadChain", "track": 0, "chain": chain});
    one_step(&app, "inserts", "insert_change", load);
    // What changes nothing is no step, and neither is a preview.
    let steps = kinds(&app);
    let same = ask(
        &app,
        "insert_change",
        change(&first, "bypass", json!({"on": true})),
    );
    assert!(same.get("step").is_none());
    let preview = change(&first, "amp", json!({"gain": 1.5, "commit": false}));
    assert!(ask(&app, "insert_change", preview).get("step").is_none());
    assert_eq!(kinds(&app), steps);
}

#[test]
fn a_bus_goes_and_comes_back_with_its_sends_and_effects() {
    let app = app_with_sounds("undo-buses");
    let bus = audio_bus(&app);
    let send = json!({"from": 0, "to": bus, "db": -6.0, "pre": false, "group": false});
    let with_send = route(&mixer(&app), |r| {
        r["sends"].as_array_mut().unwrap().push(send.clone());
    });
    one_step(&app, "send", "insert_change", with_send);
    let amp = json!({"track": bus, "plugin": "builtin:amp", "preset": "clean"});
    one_step(&app, "inserts", "insert_add", amp);
    let trim = route(&mixer(&app), |r| {
        r["inputs"] = json!([{"id": bus, "db": 3.0, "invert": false}]);
    });
    one_step(&app, "inputGain", "insert_change", trim);
    let turned = route(&mixer(&app), |r| r["inputs"][0]["invert"] = json!(true));
    one_step(&app, "polarity", "insert_change", turned);
    let gone = route(&mixer(&app), |r| {
        r["buses"] = json!([]);
        r["sends"] = json!([]);
        r["inputs"] = json!([]);
    });
    one_step(&app, "bus", "insert_change", gone);
    edit(&app, Undo);
    assert_eq!(mixer(&app)["routing"]["sends"].as_array().unwrap().len(), 1);
    // And when the song is read again, as the song has it all.
    let held = app.score().unwrap().mixer;
    assert!(held.chain(None).iter().any(|i| i.bus().is_some()));
}

/// A new bus, as a step; its number.
fn audio_bus(app: &Arc<App>) -> u64 {
    let id = model::BUS_BASE as u64;
    let args = route(&mixer(app), |r| add_bus(r, id));
    one_step(app, "bus", "insert_change", args);
    id
}

/// A fader in the routing that is dragged tells the player all the way and is one step when it
/// is let go; mute is none, and stays when the fader goes back.
#[test]
fn a_dragged_bus_fader_is_one_step() {
    let app = app_with_sounds("undo-held");
    audio_bus(&app);
    let before = mixer(&app);
    let steps = kinds(&app);
    let at = |db: f64| {
        let mut args = route(&mixer(&app), |r| r["buses"][0]["db"] = json!(db));
        args["hold"] = json!(true);
        args
    };
    for db in [-1.0, -2.0, -3.0] {
        assert!(ask(&app, "insert_change", at(db)).get("step").is_none());
    }
    assert_eq!(kinds(&app), steps);
    let rest = json!({"routing": true});
    let step = || ask(&app, "mixer_step", rest.clone())["step"].clone();
    assert!(step().is_u64());
    assert!(step().is_null(), "once");
    assert_eq!(kinds(&app)[0], "volume");
    let mute = route(&mixer(&app), |r| r["buses"][0]["mute"] = json!(true));
    assert!(ask(&app, "insert_change", mute).get("step").is_none());
    edit(&app, Undo);
    let after = mixer(&app);
    assert_eq!(after["routing"]["buses"][0]["db"], 0.0);
    assert_eq!(after["routing"]["buses"][0]["mute"], true);
    assert_eq!(before["routing"]["buses"][0]["mute"], false);
    assert_eq!(kinds(&app), steps);
}

#[test]
fn the_sound_of_a_track_is_one_step_and_the_amps_it_came_with_are_not_part_of_it() {
    let app = app_with_sounds("undo-sound");
    let choice = |app: &Arc<App>| {
        let sounds = ask(app, "sounds", json!({}));
        sounds["tracks"][0]["choice"].clone()
    };
    let (before, chains) = (choice(&app), mixer(&app)["tracks"].clone());
    let steps = kinds(&app);
    let other = if before == "guitar" {
        "soundfont"
    } else {
        "guitar"
    };
    let answer = ask(&app, "set_sound", json!({"track": 0, "kind": other}));
    assert!(answer["step"].is_u64());
    assert_eq!(kinds(&app).len(), steps.len() + 1);
    assert_eq!(kinds(&app)[0], "sound");
    let same = ask(&app, "set_sound", json!({"track": 0, "kind": other}));
    assert!(same.get("step").is_none());
    edit(&app, Undo);
    assert_eq!(choice(&app), before);
    assert_eq!(mixer(&app)["tracks"], chains);
    edit(&app, Redo);
    assert_eq!(choice(&app), other);
}

/// Knobs that the user turned in a plugin's own window, as the plugin tells the player.
fn turned(app: &Arc<App>, insert: &Value, turns: &[(u32, f64, f64)]) {
    let track = app.score().unwrap().tracks[1].id;
    let turns = turns.iter().map(|&(param, from, to)| player::Turn {
        param,
        name: format!("Knob {param}"),
        from,
        to,
    });
    let all = player::Turned {
        track: Some(track),
        insert: Some(insert.as_u64().unwrap()),
        turns: turns.collect(),
    };
    lock(&app.player).untaken(vec![all]);
}

/// #923: whoever asks next hears of the step, and an edit comes after it in the history.
#[test]
fn knobs_of_a_plugins_window_are_steps() {
    let app = app_with_sounds("undo-knobs");
    let amp = json!({"track": 1, "plugin": "builtin:amp", "preset": "clean"});
    ask(&app, "insert_add", amp);
    let id = insert(&app, 1, 0);
    let steps = kinds(&app);
    turned(&app, &id, &[(3, 0.0, 0.5)]);
    for panel in ["inserts", "sounds"] {
        let answer = ask(&app, panel, json!({}));
        let step = (panel == "inserts")
            .then(|| ask(&app, "history", json!({}))["undo"][0]["step"].clone());
        assert_eq!(answer.get("step"), step.as_ref(), "{panel}");
    }
    let history = ask(&app, "history", json!({}));
    let latest = &history["undo"][0];
    assert_eq!(latest["kind"], "knobs");
    assert_eq!(latest["knobs"], json!(["Knob 3"]));
    assert_eq!(latest["track"], 1);
    assert_eq!(kinds(&app)[1..], steps);

    // Turned, and an undo before anyone asked: it takes the knob back, not what was before.
    turned(&app, &id, &[(3, 0.5, 1.0), (4, 0.0, 1.0)]);
    edit(&app, Undo);
    let history = ask(&app, "history", json!({}));
    assert_eq!(history["redo"][0]["kind"], "knobs");
    assert_eq!(history["redo"][0]["knobs"].as_array().unwrap().len(), 2);
    assert_eq!(history["undo"][0]["knobs"], json!(["Knob 3"]));
    assert!(app.with_engine(|engine| engine.is_dirty()).unwrap());

    // Those of an insert that is gone are no step.
    let count = kinds(&app);
    turned(&app, &json!(999), &[(3, 0.0, 0.5)]);
    assert!(ask(&app, "inserts", json!({})).get("step").is_none());
    assert_eq!(kinds(&app), count);
}

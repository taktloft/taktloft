// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The settings' commands (#203): the output device and what the score marks.

use player::{FakeDevice, FakeInput, FakeInputs, FakeOutputs};
use serde_json::{Value, json};

use super::tests::{json as value, run};
use std::time::Duration;

use super::*;

struct Quiet;

impl Host for Quiet {
    fn print(&self, _: &str) {}
    fn save_path(&self, _: &SaveAsk<'_>) -> Result<Option<PathBuf>, Failure> {
        Ok(None)
    }
    fn export_folder(&self, _: Option<&Path>) -> Result<Option<PathBuf>, Failure> {
        Ok(None)
    }

    fn open_export(&self, _: &Path, _: OpenExport) -> Result<(), Failure> {
        Ok(())
    }
}

fn app(demo: bool) -> Arc<App> {
    let none = std::env::temp_dir().join("taktloft-no-such-folder");
    let options = Options {
        soundfont: Some(none.join("no-soundfont.sf2")),
        kit: Some(none.join("no-kit.zip")),
        fake_outputs: Some(FakeOutputs::new(vec![
            FakeDevice::new("a", "Speakers", 48_000),
            FakeDevice::new("b", "Headphones", 44_100),
        ])),
        fake_inputs: Some(FakeInputs::new(vec![FakeInput::new("m", "Mic", 48_000, 2)])),
        test_song: true,
        ..Options::default()
    };
    let app = Arc::new(App::new(options, Box::new(Quiet)));
    assert_eq!(app.start(None, demo), None);
    app
}

#[test]
fn the_outputs_are_listed_and_chosen_also_on_the_start_page() {
    for demo in [true, false] {
        let app = app(demo);
        let state = value(run(&app, "audio_output", json!({})).unwrap());
        assert_eq!(
            state,
            json!({
                "devices": [{"id": "a", "name": "Speakers"}, {"id": "b", "name": "Headphones"}],
                "default": "Speakers",
                "canBeExclusive": true,
                "sampleRate": null,
                "problem": null,
            })
        );
        let choice = json!({"id": "b", "name": "Headphones", "exclusive": true, "buffer": 256});
        assert_eq!(value(run(&app, "set_audio_output", choice).unwrap()), state);
        // Without a SoundFont nothing plays, and the answer says why.
        assert!(matches!(
            run(&app, "test_sound", json!({})),
            Err(Failure::Internal(_))
        ));
    }
}

#[test]
fn the_marks_can_be_switched_off_for_every_view() {
    let app = app(true);
    let view = |args: Value| {
        let mut request = json!({"width": 200.0});
        let more = args.as_object().unwrap().clone();
        request.as_object_mut().unwrap().extend(more);
        match run(&app, "view", request).unwrap() {
            Reply::Bytes(bytes) => bytes,
            other => panic!("{other:?}"),
        }
    };
    let checks = || app.with_engine(|e| e.checks()).unwrap();
    view(json!({}));
    assert_eq!(checks(), engine::Checks::default());
    assert_eq!(
        run(&app, "set_checks", json!({"bars": false, "notes": true})),
        Ok(Reply::Empty)
    );
    view(json!({}));
    let bars_off = engine::Checks {
        bars: false,
        notes: true,
    };
    assert_eq!(checks(), bars_off);
    run(&app, "tracks", json!({"width": 200.0, "tracks": [0]})).unwrap();
    assert_eq!(checks(), bars_off);
}

#[test]
fn the_tuner_listens_while_it_is_asked_also_on_the_start_page() {
    let app = app(false);
    let mic = app
        .options
        .fake_inputs
        .as_ref()
        .unwrap()
        .device("m")
        .unwrap();
    let inputs = value(run(&app, "audio_inputs", json!({})).unwrap());
    assert_eq!(
        inputs,
        json!({"devices": [{"id": "m", "name": "Mic", "channels": 2}], "default": "Mic"})
    );
    assert!(!mic.is_open());
    let ask = json!({"id": "m", "name": "Mic", "channel": 1, "strings": [40, 300, 45], "a4": 442});
    let mut state = Value::Null;
    for _ in 0..200 {
        state = value(run(&app, "tuner", ask.clone()).unwrap());
        if state["device"] == "Mic" {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        state,
        json!({"device": "Mic", "problem": null, "level": 0.0, "strings": [null, null]})
    );
    assert!(mic.is_open());
    run(&app, "tuner_stop", json!({})).unwrap();
    assert!(!mic.is_open());
}

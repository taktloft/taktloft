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

/// #848: an edit lets the song go before the player follows its tracks. What asks for or
/// changes the mixer in between must not reset it, nor write it into the song in the old order.
#[test]
fn the_mixer_between_an_edit_and_the_player_following_it_stays_with_its_tracks() {
    let app = app(true);
    let volumes = || -> Vec<f64> {
        let mixer = value(run(&app, "mixer", json!({})).unwrap());
        let tracks = mixer["tracks"].as_array().unwrap().iter();
        tracks.map(|t| t["volume"].as_f64().unwrap()).collect()
    };
    let held = || {
        let score = app.score().unwrap();
        let channel = |t: &model::Track| score.mixer.channel(Some(t.id)).unwrap().volume_db;
        score.tracks.iter().map(channel).collect::<Vec<_>>()
    };
    let set = |track: usize, volume: f64| {
        run(&app, "set_mixer", json!({"track": track, "volume": volume})).unwrap();
    };
    let count = volumes().len();
    assert!(count > 2);
    for track in 0..count {
        set(track, -2.0 * (track as f64 + 1.0));
    }
    let score = app.score().unwrap();
    let (first, second) = (score.tracks[0].id, score.tracks[1].id);
    let staff = score.tracks[0].staves[0].id;
    let bar = score.master_bars[0].id;
    let beat = score.tracks[0].staves[0].bars[0].voices[0].beats[0].id;
    let ask = json!({
        "target": {"cursor": {"staff": staff.to_string(), "bar": bar.to_string(), "voice": 0, "beat": beat.to_string(), "string": 1}},
        "set": {"moveTrack": {"track": second.to_string(), "before": first.to_string()}},
    });
    app.with_engine(|e| e.inspect_set(&ask.to_string()))
        .unwrap()
        .unwrap();
    // The second track is the first one now; the player doesn't know it yet.
    assert_eq!(volumes()[..3], [-4.0, -2.0, -6.0]);
    set(0, -20.0);
    assert_eq!(volumes()[..3], [-20.0, -2.0, -6.0]);
    assert_eq!(held()[..3], [-4.0, -2.0, -6.0], "not written by position");
    // A step that is to hold the sound too writes everything: also by track.
    run(&app, "join_mixer", json!({"on": true})).unwrap();
    assert_eq!(volumes()[..3], [-20.0, -2.0, -6.0]);
    assert_eq!(held()[..3], [-20.0, -2.0, -6.0]);
    run(&app, "join_mixer", json!({"on": false})).unwrap();
    app.follow_tracks();
    assert_eq!(volumes()[..3], [-20.0, -2.0, -6.0]);
    assert_eq!(held()[..3], [-20.0, -2.0, -6.0]);
}

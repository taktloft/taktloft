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
    move_second_track_up(&app);
    // The second track is the first one now; the player doesn't know it yet.
    assert_eq!(volumes()[..3], [-4.0, -2.0, -6.0]);
    let louder = player::MixUpdate {
        volume_db: Some(-20.0),
        ..Default::default()
    };
    lock(&app.player).set_mixer(&app.score().unwrap(), Some(0), &louder);
    app.sync_song();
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

/// Writes to the song as the editor panels do, but without what comes after it: the player
/// doesn't know the tracks yet.
fn write_only(app: &App, set: impl FnOnce(&model::Score) -> Value) {
    app.with_engine(|engine| {
        let score = engine.document().score();
        let staff = &score.tracks[0].staves[0];
        let beat = staff.bars[0].voices[0].beats[0].id;
        let ask = json!({
            "target": {"cursor": {"staff": staff.id.to_string(), "bar": score.master_bars[0].id.to_string(),
                "voice": 0, "beat": beat.to_string(), "string": 1}},
            "set": set(score),
        });
        engine.inspect_set(&ask.to_string()).unwrap();
    })
    .unwrap();
}

fn move_second_track_up(app: &App) {
    write_only(app, |score| {
        let (first, second) = (
            score.tracks[0].id.to_string(),
            score.tracks[1].id.to_string(),
        );
        json!({"moveTrack": {"track": second, "before": first}})
    });
}

/// Whether the player holds the settings of the song's tracks, in their order.
fn in_step(app: &App) -> bool {
    let ids: Vec<_> = app.score().unwrap().tracks.iter().map(|t| t.id).collect();
    lock(&app.player).known_tracks() == ids
}

/// The demo song with a SoundFont, which the effects and the routing need.
fn app_with_sounds(name: &str) -> Arc<App> {
    let file = format!("taktloft-{name}-{}.sf2", std::process::id());
    let font = std::env::temp_dir().join(file);
    std::fs::write(&font, testgen::sine_soundfont()).unwrap();
    let options = Options {
        soundfont: Some(font.clone()),
        kit: Some(font.with_file_name("taktloft-no-such-kit.zip")),
        fake_outputs: Some(FakeOutputs::new(vec![FakeDevice::new(
            "a", "Speakers", 48_000,
        )])),
        test_song: true,
        ..Options::default()
    };
    let app = Arc::new(App::new(options, Box::new(Quiet)));
    assert_eq!(app.start(None, true), None);
    lock(&app.player).wait_for_font().unwrap();
    std::fs::remove_file(font).unwrap();
    app
}

/// #856: a track's position in a command is the one in the song, also when an edit has just
/// changed the tracks and the player hasn't followed yet.
#[test]
fn a_sound_chosen_right_after_a_track_moved_reaches_that_track() {
    let app = app(true);
    let choices = || -> Vec<String> {
        let sounds = value(run(&app, "sounds", json!({})).unwrap());
        let tracks = sounds["tracks"].as_array().unwrap().iter();
        tracks
            .map(|t| t["choice"].as_str().unwrap().into())
            .collect()
    };
    let set = |track: usize, kind: &str| {
        run(&app, "set_sound", json!({"track": track, "kind": kind})).unwrap();
    };
    set(0, "guitar");
    set(1, "guitar");
    move_second_track_up(&app);
    set(0, "soundfont");
    assert_eq!(choices()[..2], ["soundfont", "guitar"]);
    move_second_track_up(&app);
    assert_eq!(
        choices()[..2],
        ["guitar", "soundfont"],
        "also when only asked"
    );
}

/// The window can't be opened here (no plugin), but the command must look at the right track.
#[test]
fn a_plugin_window_asked_for_right_after_a_track_moved_is_that_tracks() {
    let app = app(true);
    move_second_track_up(&app);
    assert!(!in_step(&app));
    assert!(run(&app, "sound_editor", json!({"track": 0, "open": true})).is_err());
    assert!(in_step(&app));
}

#[test]
fn an_effect_right_after_the_tracks_changed_reaches_that_track() {
    let app = app_with_sounds("effects");
    let ask = |name: &str, args: Value| value(run(&app, name, args).unwrap());
    // How many effects each track has.
    let counts = |inserts: &Value| -> Vec<usize> {
        let tracks = inserts["tracks"].as_array().unwrap().iter();
        tracks.map(|t| t.as_array().unwrap().len()).collect()
    };
    let add = |track: usize| {
        ask(
            "insert_add",
            json!({"track": track, "plugin": "builtin:amp", "preset": "clean"}),
        )
    };
    let before = counts(&ask("inserts", json!({})));
    let expect = |now: &Value, want: &[usize]| assert_eq!(counts(now), want);

    // Moved: the effect goes to the track that is first now.
    move_second_track_up(&app);
    let mut want = before.clone();
    want.swap(0, 1);
    want[0] += 1;
    let now = add(0);
    expect(&now, &want);

    // The amp's settings are written to its own track.
    let id = now["tracks"][0].as_array().unwrap().last().unwrap()["id"].clone();
    let amps = |app: &App| -> Vec<(String, Vec<f32>)> {
        let score = app.score().unwrap();
        let gains = |t: &model::Track| {
            let chain = score.mixer.chain(Some(t.id)).iter();
            chain
                .filter_map(|i| i.amp.as_ref().map(|a| a.gain))
                .collect()
        };
        let mut all: Vec<_> = (score.tracks.iter().map(|t| (t.id.to_string(), gains(t)))).collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        all
    };
    let owner = app.score().unwrap().tracks[0].id.to_string();
    let held = amps(&app);
    move_second_track_up(&app);
    want.swap(0, 1);
    let now = ask(
        "insert_change",
        json!({"id": id, "action": "amp", "gain": 1.0}),
    );
    expect(&now, &want);
    for ((track, old), (_, new)) in held.iter().zip(amps(&app)) {
        assert_eq!(
            *old != new,
            *track == owner,
            "only the amp's track changed: {track}"
        );
    }

    // A chain is read from the track asked for, and an effect copied to it.
    move_second_track_up(&app);
    want.swap(0, 1);
    let chain = ask(
        "insert_change",
        json!({"action": "saveChain", "track": 0, "download": true}),
    );
    assert_eq!(chain["inserts"].as_array().unwrap().len(), want[0]);
    move_second_track_up(&app);
    want.swap(0, 1);
    want[0] += 1;
    expect(
        &ask(
            "insert_change",
            json!({"id": id, "action": "copy", "track": 0, "to": 0}),
        ),
        &want,
    );

    // Removed: the tracks below move up.
    write_only(
        &app,
        |score| json!({"removeTrack": score.tracks[0].id.to_string()}),
    );
    want.remove(0);
    want[1] += 1;
    expect(&add(1), &want);
}

#[test]
fn a_send_right_after_a_track_moved_comes_from_that_track() {
    let app = app_with_sounds("sends");
    let route = |from: usize| {
        let routing = json!({
            "buses": [{"id": 1_000_000, "name": "Bus", "pan": 0.0, "db": 0.0, "mute": false}],
            "sends": [{"from": from, "to": 1_000_000, "key": null, "db": 0.0, "group": false}],
        });
        let args = json!({"action": "route", "routing": routing.to_string()});
        run(&app, "insert_change", args).unwrap();
    };
    let from = || {
        let inserts = value(run(&app, "inserts", json!({})).unwrap());
        let routing: Value = serde_json::from_str(inserts["routing"].as_str().unwrap()).unwrap();
        routing["sends"][0]["from"].as_u64().unwrap()
    };
    move_second_track_up(&app);
    route(0);
    app.follow_tracks();
    assert_eq!(from(), 0);
    // The send stays with its track.
    move_second_track_up(&app);
    assert_eq!(from(), 1);
}

/// While songs change places the player holds another one than is in front: its master and
/// buses must not get into the song in front, nor into one with the same tracks (a copy).
#[test]
fn the_player_doesnt_follow_or_write_into_a_song_it_doesnt_hold() {
    let app = app(true);
    let master = |app: &App| {
        app.score()
            .unwrap()
            .mixer
            .channel(None)
            .map(|c| c.volume_db)
    };
    for front in [app.demo(), Workspace::blank("Guitar", None)] {
        run(&app, "set_mixer", json!({"master": -7.0})).unwrap();
        app.with_song(|song| *song = front).unwrap();
        let before = master(&app);
        let quieter = player::MixUpdate {
            master_db: Some(-5.0),
            ..Default::default()
        };
        let score = app.score().unwrap();
        lock(&app.player).set_mixer(&score, None, &quieter);
        app.sync_song();
        assert_eq!(master(&app), before);
        // A command puts the song in front into the player first.
        run(&app, "inserts", json!({})).unwrap();
        assert_eq!(master(&app), before);
        assert!(in_step(&app));
        let mixer = value(run(&app, "mixer", json!({})).unwrap());
        assert_ne!(mixer["master"], json!(-5.0), "the other song's");
    }
}

/// A command that comes while the tabs change waits for the next song and is for that one.
#[test]
fn a_command_during_a_change_of_songs_is_not_lost() {
    let app = app(true);
    run(&app, "demo_song", json!({})).unwrap();
    let (asked, wait) = std::sync::mpsc::channel();
    let set = {
        let app = Arc::clone(&app);
        let mut tabs = lock(&app.tabs);
        app.leave_song();
        let other = Arc::clone(&app);
        let set = std::thread::spawn(move || {
            asked.send(()).unwrap();
            run(&other, "set_mixer", json!({"master": -11.0})).unwrap();
        });
        wait.recv().unwrap();
        std::thread::sleep(Duration::from_millis(50));
        assert!(!set.is_finished(), "it waits");
        let song = app.demo();
        app.with_song(|front| tabs.as_mut().unwrap().add(front, song))
            .unwrap();
        app.enter_song();
        set
    };
    set.join().unwrap();
    let master = app.score().unwrap().mixer.channel(None).unwrap().volume_db;
    assert_eq!(master, -11.0);
}

/// Edits, sounds, reads and changes of the song at once: nobody waits forever, no song's
/// settings get into the other one, and the player ends up with the tracks of the song in front.
#[test]
fn everything_at_once_neither_hangs_nor_mixes_the_songs() {
    let app = app(true);
    let song = |app: &App| app.with_song(|front| front.id().to_string()).unwrap();
    let master = |app: &App| {
        app.score()
            .unwrap()
            .mixer
            .channel(None)
            .map(|c| c.volume_db)
    };
    let first = song(&app);
    run(&app, "set_mixer", json!({"master": -7.0})).unwrap();
    run(&app, "demo_song", json!({})).unwrap();
    let second = song(&app);
    run(&app, "set_mixer", json!({"master": -9.0})).unwrap();
    let songs = [first, second];

    let (done, finished) = std::sync::mpsc::channel();
    type Work = fn(&Arc<App>, usize, &[String; 2]);
    let work: [Work; 5] = [
        |app, _, _| {
            move_second_track_up(app);
            app.follow_tracks();
            app.sync_amps();
        },
        |app, i, _| {
            let kind = ["soundfont", "guitar"][i % 2];
            let _ = run(app, "set_sound", json!({"track": 0, "kind": kind}));
        },
        |app, i, _| {
            let _ = run(app, "set_mixer", json!({"track": 0, "volume": -(i as f64)}));
        },
        |app, _, _| {
            run(app, "inserts", json!({})).unwrap();
            run(app, "sounds", json!({})).unwrap();
        },
        |app, i, songs| {
            run(app, "switch_song", json!({"id": songs[i % 2]})).unwrap();
        },
    ];
    let threads = work.len();
    for step in work {
        let (app, songs, done) = (Arc::clone(&app), songs.clone(), done.clone());
        std::thread::spawn(move || {
            for i in 0..100 {
                step(&app, i, &songs);
            }
            done.send(()).unwrap();
        });
    }
    drop(done);
    for _ in 0..threads {
        let waited = finished.recv_timeout(Duration::from_secs(60));
        assert_eq!(waited, Ok(()), "a thread hangs or failed");
    }
    for (id, want) in songs.iter().zip([-7.0, -9.0]) {
        run(&app, "switch_song", json!({"id": id})).unwrap();
        assert_eq!(master(&app), Some(want));
        assert!(in_step(&app));
    }
}

/// A fader let go is an undo step, and undoing it moves the player's fader too, but not its
/// mute (#863).
#[test]
fn a_fader_step_is_undone_in_the_song_and_the_player() {
    let app = app(true);
    let mixer = |app: &Arc<App>| value(run(app, "mixer", json!({})).unwrap());
    let step = |args: Value| value(run(&app, "mixer_step", args).unwrap())["step"].clone();
    let before = mixer(&app);
    let (volume, master) = (&before["tracks"][1]["volume"], &before["master"]);
    assert_eq!(step(json!({"track": 1, "volume": volume})), Value::Null);
    run(&app, "set_mixer", json!({"track": 1, "volume": -20.0})).unwrap();
    run(&app, "set_mixer", json!({"track": 1, "volume": -21.0})).unwrap();
    assert!(step(json!({"track": 1, "volume": volume})).is_u64());
    run(&app, "set_mixer", json!({"track": 1, "mute": true})).unwrap();
    run(&app, "set_mixer", json!({"master": -5.0})).unwrap();
    assert!(step(json!({"master": master})).is_u64());
    assert_eq!(step(json!({"track": 99, "volume": 1.0})), Value::Null);

    let replay = |undo: bool| {
        app.with_song(|song| {
            let document = song.engine.document();
            let score = document.score();
            let cursor = engine::edit::CursorRef {
                staff: score.tracks[0].staves[0].id,
                bar: score.master_bars[0].id,
                voice: 0,
                beat: None,
                string: 0,
            };
            let code = match undo {
                true => engine::edit::EditCode::Undo,
                false => engine::edit::EditCode::Redo,
            };
            song.engine
                .edit_v2(&engine::edit::EditCommand::new(code, cursor))
                .unwrap();
        })
        .unwrap();
        app.sync_amps();
    };
    replay(true);
    assert_eq!(mixer(&app)["master"], *master);
    assert_eq!(mixer(&app)["tracks"][1]["volume"], -21.0);
    replay(true);
    let after = mixer(&app);
    assert_eq!(after["tracks"][1]["volume"], *volume);
    assert_eq!(after["tracks"][1]["mute"], true);
    replay(false);
    assert_eq!(mixer(&app)["tracks"][1]["volume"], -21.0);
    let song = app.score().unwrap();
    let channel = song.mixer.channel(Some(song.tracks[1].id)).unwrap();
    assert_eq!((channel.volume_db, channel.mute), (-21.0, true));
}

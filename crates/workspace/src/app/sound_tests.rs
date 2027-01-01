// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The settings' commands (#203): the output device and what the score marks.

use player::{FakeDevice, FakeInput, FakeInputs, FakeOutputs};
use serde_json::{Value, json};

use super::tests::{json as value, run};
use std::time::Duration;

use super::*;

pub(super) struct Quiet;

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
    let louder = player::MixUpdate {
        volume_db: Some(-20.0),
        ..Default::default()
    };
    lock(&app.player).set_mixer(&app.score().unwrap(), Some(0), &louder);
    app.sync_song();
    assert_eq!(held()[..3], [-4.0, -2.0, -6.0], "not written by position");
    assert_eq!(volumes()[..3], [-20.0, -2.0, -6.0]);
    // Also what only asks sees the tracks as they are.
    move_second_track_up(&app);
    assert_eq!(volumes()[..3], [-2.0, -20.0, -6.0]);
    move_second_track_up(&app);
    // A step that is to hold the sound too writes everything: also by track.
    run(&app, "join_mixer", json!({"on": true})).unwrap();
    assert_eq!(volumes()[..3], [-20.0, -2.0, -6.0]);
    assert_eq!(held()[..3], [-20.0, -2.0, -6.0]);
    run(&app, "join_mixer", json!({"on": false})).unwrap();
    app.follow();
    assert_eq!(volumes()[..3], [-20.0, -2.0, -6.0]);
    assert_eq!(held()[..3], [-20.0, -2.0, -6.0]);
}

/// Writes to the song as the editor panels do, but without what comes after it: the player
/// doesn't know the tracks yet.
pub(super) fn write_only(app: &App, set: impl FnOnce(&model::Score) -> Value) {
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

pub(super) fn move_second_track_up(app: &App) {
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
pub(super) fn app_with_sounds(name: &str) -> Arc<App> {
    app_with_sounds_and(name, Box::new(Quiet))
}

pub(super) fn app_with_sounds_and(name: &str, host: Box<dyn Host>) -> Arc<App> {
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
    let app = Arc::new(App::new(options, host));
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

/// Playing uses the tracks' settings by their positions, too (#858).
#[test]
fn what_plays_right_after_a_track_moved_has_its_own_sounds() {
    let app = app_with_sounds("play");
    move_second_track_up(&app);
    assert!(!in_step(&app));
    run(&app, "play", json!({"bar": 0})).unwrap();
    assert!(in_step(&app));
    let status = value(run(&app, "playback", json!({})).unwrap());
    assert_ne!(status["state"], "stopped", "{status}");
    run(&app, "pause", json!({})).unwrap();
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
    app.follow();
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
            app.follow_soon();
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
        app.follow();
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

/// Edits the song with a command of the UI's binary form.
pub(super) fn edit(app: &Arc<App>, code: engine::edit::EditCode) {
    let cursor = app
        .with_engine(|engine| {
            let score = engine.document().score();
            let staff = &score.tracks[0].staves[0];
            engine::edit::CursorRef {
                staff: staff.id,
                bar: score.master_bars[0].id,
                beat: Some(staff.bars[0].voices[0].beats[0].id),
                voice: 0,
                string: 1,
            }
        })
        .unwrap();
    let body = engine::edit::encode_edit(&engine::edit::EditCommand::new(code, cursor));
    call(app, "edit", &Request::new(&Map::new(), &body)).unwrap();
}

/// The desktop app runs the quick commands on its main thread, which a plugin that opens or
/// closes its window needs while the player (and, as a tab closes, the tabs) is held: none of
/// them may wait for either (#336, #859).
#[test]
fn no_quick_command_waits_for_the_player_or_the_tabs() {
    let app = app(true);
    let (staff, bar, beat, second, first) = app
        .with_engine(|engine| {
            let score = engine.document().score();
            let staff = &score.tracks[0].staves[0];
            (
                staff.id.to_string(),
                score.master_bars[0].id.to_string(),
                staff.bars[0].voices[0].beats[0].id.to_string(),
                score.tracks[1].id.to_string(),
                score.tracks[0].id.to_string(),
            )
        })
        .unwrap();
    let move_track = json!({"request": {
        "target": {"cursor": {"staff": staff, "bar": bar, "voice": 0, "beat": beat, "string": 1}},
        "set": {"moveTrack": {"track": second, "before": first}},
    }});
    app.playing.store(true, Ordering::Relaxed);
    let player = lock(&app.player);
    let tabs = lock(&app.tabs);
    let (done, answered) = std::sync::mpsc::channel();
    let commands = {
        let app = Arc::clone(&app);
        std::thread::spawn(move || {
            run(&app, "inspect_set", move_track).unwrap();
            edit(&app, engine::edit::EditCode::Undo);
            edit(&app, engine::edit::EditCode::Redo);
            done.send("the edits").unwrap();
            for command in COMMANDS.iter().filter(|c| c.quick) {
                // Most need more than this; what they wait for they mostly wait for first.
                let _ = run(&app, command.name, json!({}));
                done.send(command.name).unwrap();
            }
        })
    };
    let mut last = "nothing";
    for _ in 0..=COMMANDS.iter().filter(|c| c.quick).count() {
        last = answered
            .recv_timeout(Duration::from_secs(20))
            .unwrap_or_else(|_| panic!("the command after {last} waits"));
    }
    commands.join().unwrap();
    drop(tabs);
    drop(player);
    // The player follows by itself, without another command.
    let start = Instant::now();
    while !in_step(&app) {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// An undo that the player hasn't taken over yet: what comes right after it sees the song's
/// settings, and a change of the mixer doesn't bring the undone ones back.
#[test]
fn what_comes_right_after_an_undo_of_an_amp_keeps_it_undone() {
    let app = app_with_sounds("undo");
    let ask = |name: &str, args: Value| value(run(&app, name, args).unwrap());
    let added = json!({"track": 0, "plugin": "builtin:amp", "preset": "clean"});
    let inserts = ask("insert_add", added);
    let id = inserts["tracks"][0].as_array().unwrap().last().unwrap()["id"].clone();
    let gain = |inserts: Value| {
        let last = inserts["tracks"][0].as_array().unwrap().last().cloned();
        last.unwrap()["amp"].clone()
    };
    let before = gain(ask("inserts", json!({})));
    let set = |gain: f64| json!({"id": id, "action": "amp", "gain": gain});
    let first = gain(ask("insert_change", set(9.5)));
    assert_ne!(before, first);
    for round in 0..20 {
        // Held, so that the player can't follow by itself before the next command.
        let player = lock(&app.player);
        edit(&app, engine::edit::EditCode::Undo);
        drop(player);
        ask(
            "set_mixer",
            json!({"track": 0, "volume": -f64::from(round)}),
        );
        assert_eq!(gain(ask("inserts", json!({}))), before);
        edit(&app, engine::edit::EditCode::Redo);
        assert_eq!(gain(ask("inserts", json!({}))), first);
    }
}

/// The amps' settings in the song's chain of `track`, and the track's sound.
fn held_sound(app: &App, track: usize) -> (Vec<Option<model::AmpSpec>>, Option<String>) {
    let score = app.score().unwrap();
    let id = score.tracks[track].id;
    let amps = score.mixer.chain(Some(id)).iter().map(|i| i.amp.clone());
    (
        amps.collect(),
        score.mixer.sound(id).map(|s| s.kind.clone()),
    )
}

/// An undo of an amp on one track while a command changes another: neither is lost, whether
/// the command has told the song yet or another song comes to the front.
#[test]
fn an_undo_and_a_change_of_another_track_at_once_both_stay() {
    for leave in [false, true] {
        let app = app_with_sounds("both");
        let ask = |name: &str, args: Value| value(run(&app, name, args).unwrap());
        let amp =
            |track: usize| json!({"track": track, "plugin": "builtin:amp", "preset": "clean"});
        ask("set_sound", json!({"track": 1, "kind": "guitar"}));
        let inserts = ask("insert_add", amp(0));
        let id = inserts["tracks"][0].as_array().unwrap().last().unwrap()["id"].clone();
        let before = held_sound(&app, 0);
        ask(
            "insert_change",
            json!({"id": id, "action": "amp", "gain": 9.5}),
        );
        assert_ne!(held_sound(&app, 0), before);
        let amps = held_sound(&app, 1).0.len();

        // What a command does while it holds the player, and an undo in the middle of it.
        let mut player = lock(&app.player);
        let score = app.score().unwrap();
        let soundfont = player::SoundChoice::parse("soundfont", None).unwrap();
        player.set_track_sound(&score, 1, soundfont).unwrap();
        player
            .add_insert(&score, Some(1), None, "builtin:amp", Some("clean"))
            .unwrap();
        edit(&app, engine::edit::EditCode::Undo);
        assert!(!app.tell_song(&mut player), "not written over the undo");
        assert_eq!(held_sound(&app, 0), before);
        if leave {
            app.save_player(&mut player);
            drop(player);
        } else {
            drop(player);
            app.follow();
        }
        assert_eq!(held_sound(&app, 0), before, "undone");
        let (now, sound) = held_sound(&app, 1);
        assert_eq!((now.len(), sound.as_deref()), (amps + 1, Some("soundfont")));
    }
}

/// Closing the window or saving before the song has loaded waits for it, without the player,
/// which loading needs.
#[test]
fn closing_or_saving_before_the_song_has_loaded_doesnt_hang() {
    let early: [fn(&Arc<App>); 2] = [
        |app| {
            app.closing();
        },
        |app| {
            run(app, "save", json!({})).unwrap();
        },
    ];
    for early in early {
        let options = Options {
            soundfont: Some("no-soundfont.sf2".into()),
            kit: Some("no-kit.zip".into()),
            test_song: true,
            ..Options::default()
        };
        let app = Arc::new(App::new(options, Box::new(Quiet)));
        let (done, finished) = std::sync::mpsc::channel();
        for start in [false, true] {
            let (app, done) = (Arc::clone(&app), done.clone());
            std::thread::spawn(move || {
                if start {
                    app.start(None, true);
                } else {
                    early(&app);
                }
                done.send(()).unwrap();
            });
            std::thread::sleep(Duration::from_millis(100));
        }
        for _ in 0..2 {
            let waited = finished.recv_timeout(Duration::from_secs(20));
            assert_eq!(waited, Ok(()), "hangs");
        }
    }
}

/// Everything else that uses the song and the player together lets it follow first.
#[test]
fn the_mixer_the_output_and_preparing_follow_the_tracks_first() {
    let app = app_with_sounds("first");
    let after_a_move = |what: &str, run: &dyn Fn()| {
        move_second_track_up(&app);
        assert!(!in_step(&app));
        run();
        assert!(in_step(&app), "{what}");
    };
    after_a_move("mixer", &|| {
        run(&app, "mixer", json!({})).unwrap();
    });
    after_a_move("set_audio_output", &|| {
        run(&app, "set_audio_output", json!({})).unwrap();
    });
    after_a_move("prepare_playback", &|| {
        app.prepare_now(app.latest_open.load(Ordering::SeqCst));
    });
    // The device is gone while the music plays.
    run(&app, "play", json!({"bar": 0})).unwrap();
    let outputs = app.options.fake_outputs.as_ref().unwrap();
    outputs.plug(FakeDevice::new("b", "Headphones", 48_000));
    assert!(outputs.unplug("a"));
    after_a_move("the lost output", &|| {
        let start = Instant::now();
        while !in_step(&app) && start.elapsed() < Duration::from_secs(10) {
            let _ = run(&app, "playback", json!({}));
            std::thread::sleep(Duration::from_millis(5));
        }
    });
}

/// An edit while music plays is cued into it.
#[test]
fn an_edit_is_cued_into_the_music() {
    static CUED: AtomicBool = AtomicBool::new(false);
    struct Listens;
    impl Host for Listens {
        fn print(&self, line: &str) {
            if line.starts_with("edit cued into the music") {
                CUED.store(true, Ordering::SeqCst);
            }
        }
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
    let app = app_with_sounds_and("cue", Box::new(Listens));
    edit(&app, engine::edit::EditCode::Undo);
    run(&app, "play", json!({"bar": 0})).unwrap();
    CUED.store(false, Ordering::SeqCst);
    edit(&app, engine::edit::EditCode::Undo);
    let start = Instant::now();
    while !CUED.load(Ordering::SeqCst) {
        assert!(start.elapsed() < Duration::from_secs(20), "not cued");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A song from before #922 holds its routing as one value in the master's chain and inserts
/// without an ID. Opening it stores both in the new way, and that is no change to save.
#[test]
fn an_older_songs_routing_is_stored_anew_when_it_opens() {
    let app = app_with_sounds("old-routing");
    let bus = 1_000_000;
    let old = json!({"buses": [{"id": bus, "name": "FX", "db": -2.0, "pan": 0.0, "mute": false}],
        "sends": [{"from": 0, "to": bus, "key": null, "db": -6.0, "group": false}]});
    let state = old.to_string().into_bytes();
    let hash = player::saved::hash_state(&state);
    let insert = model::InsertSpec {
        id: 0,
        plugin_key: "builtin:routing-v1".into(),
        name: "Mixer routing".into(),
        bypass: false,
        state: Some(hash),
        amp: None,
    };
    let track = app.score().unwrap().tracks[0].id;
    let mixer = model::Mixer {
        chains: vec![(None, vec![insert])],
        ..Default::default()
    };
    app.with_engine(|e| e.set_song_state(&mixer, vec![(hash, state)], true).unwrap())
        .unwrap();
    let mut player = lock(&app.player);
    app.put_in_player(&mut player).unwrap();
    assert!(player.take_changed().is_none());
    drop(player);
    let now = app.score().unwrap().mixer;
    assert_eq!(now.route("bus/b:0/db"), Some("-2.0"));
    assert_eq!(now.route(&format!("send/t:{track}/b:0/-/db")), Some("-6.0"));
    assert!(now.chain(None).is_empty());
    assert!(!app.with_engine(|e| e.is_dirty()).unwrap());
}

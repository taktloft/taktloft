// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::*;

/// A host without a dialog: songs are saved under the name the request gives, into `dir`.
struct TestHost {
    dir: PathBuf,
}

impl Host for TestHost {
    fn print(&self, _: &str) {}

    fn save_path(&self, ask: &SaveAsk<'_>) -> Result<Option<PathBuf>, Failure> {
        match ask.chosen {
            Some(name) => Ok(Some(self.dir.join(format!("{name}.{}", ask.extension)))),
            None => Err(Failure::NeedsName(ask.suggested.to_string())),
        }
    }
}

fn app(name: &str, demo: bool) -> Arc<App> {
    let dir = std::env::temp_dir().join(format!("taktloft-app-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let options = Options {
        soundfont: Some(dir.join("no-soundfont.sf2")),
        kit: Some(dir.join("no-kit.zip")),
        ..Options::default()
    };
    let app = Arc::new(App::new(options, Box::new(TestHost { dir: dir.clone() })));
    app.set_session_dir(SessionDir::new(dir.join("session")));
    assert_eq!(app.start(None, demo), None);
    app
}

fn run(app: &Arc<App>, name: &str, args: Value) -> Result<Reply, Failure> {
    let args: Map<String, Value> = args.as_object().cloned().unwrap_or_default();
    call(app, name, &Request::new(&args, &[]))
}

fn json(reply: Reply) -> Value {
    match reply {
        Reply::JsonText(text) => serde_json::from_str(&text).unwrap(),
        Reply::Value(value) => value,
        other => panic!("not JSON: {other:?}"),
    }
}

#[test]
fn every_command_has_one_name() {
    let mut names: Vec<_> = COMMANDS.iter().map(|c| c.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), COMMANDS.len());
    assert!(command("edit").is_some_and(|c| c.quick));
    assert!(command("play").is_some_and(|c| !c.quick));
    assert_eq!(
        run(&app("unknown", false), "no_such_command", json!({})),
        Err(Failure::NotFound(
            "unknown command \"no_such_command\"".into()
        ))
    );
}

/// The UI reads the answer as it comes, so over IPC it must be the value, not its text: as
/// text, the desktop app knew no highest fret and two digits never made one fret (#431).
#[test]
fn editor_info_answers_with_a_value() {
    let Ok(Reply::Value(info)) = run(&app("editor-info", false), "editor_info", json!({})) else {
        panic!("editor_info is a value");
    };
    assert!(info["maxFret"].as_u64().is_some_and(|fret| fret >= 12));
    assert!(info["ghostRest"]["rests"].is_array());
}

/// The Add Track dialog's list (#483): a value like `editor_info`, needing no song, with every
/// program, the drum kit and what the sound crates make of each.
#[test]
fn instruments_lists_the_general_midi_catalogue_as_a_value() {
    let Ok(Reply::Value(list)) = run(&app("instruments", false), "instruments", json!({})) else {
        panic!("instruments is a value");
    };
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 129);
    assert_eq!(
        list[29],
        json!({"id": "overdriven-guitar", "family": "guitar", "program": 29, "di": true, "amp": "crunch"})
    );
    assert_eq!(
        list[0],
        json!({"id": "acoustic-grand-piano", "family": "piano", "program": 0, "di": false, "amp": null})
    );
    assert_eq!(list[128]["id"], "drum-kit");
    assert!(command("instruments").is_some_and(|c| c.quick));
}

#[test]
fn arguments_come_as_ipc_values_or_as_query_text() {
    let app = app("args", true);
    let as_ipc = run(&app, "view", json!({ "width": 120.0, "page": false })).unwrap();
    let as_query = run(&app, "view", json!({ "width": "120", "page": "0" })).unwrap();
    let (Reply::Bytes(ipc), Reply::Bytes(query)) = (as_ipc, as_query) else {
        panic!("a view is bytes");
    };
    assert_eq!(&ipc[..4], b"TKLU");
    assert_eq!(&query[..4], b"TKLU");
    // The same columns, whichever way the arguments come (the timings at 16..32 differ).
    let columns =
        |from: Value, to: Value| match run(&app, "columns", json!({ "from": from, "to": to })) {
            Ok(Reply::Bytes(bytes)) => [&bytes[..16], &bytes[32..]].concat(),
            other => panic!("columns are bytes: {other:?}"),
        };
    assert_eq!(columns(json!(0), json!(2)), columns(json!("0"), json!("2")));
}

#[test]
fn tabs_open_switch_and_refuse_to_close_unsaved_songs() {
    let app = app("tabs", false);
    let tabs = json(run(&app, "songs", json!({})).unwrap());
    assert_eq!(tabs["songs"].as_array().map(Vec::len), Some(0));
    run(&app, "demo_song", json!({})).unwrap();
    let tabs = json(run(&app, "new_song", json!({ "track": "Gitarre" })).unwrap());
    let songs = tabs["songs"].as_array().unwrap();
    assert_eq!(songs.len(), 2);
    let demo = songs[0]["id"].as_str().unwrap().to_string();
    let tabs = json(run(&app, "switch_song", json!({ "id": demo })).unwrap());
    assert_eq!(tabs["active"], demo.as_str());
    // Opening a song and switching between tabs change nothing (#462).
    let info = json(run(&app, "song_info", json!({})).unwrap());
    assert_eq!(info["dirty"], false);
    // A track's mixer value is the song's: closing the song then needs `discard`.
    run(&app, "set_mixer", json!({ "track": 0, "volume": -3.0 })).unwrap();
    let info = json(run(&app, "song_info", json!({})).unwrap());
    assert_eq!(info["dirty"], true);
    let close = |discard: Value| {
        run(
            &app,
            "close_song",
            json!({ "id": demo, "discard": discard, "track": "Guitar" }),
        )
    };
    assert_eq!(close(json!("0")), Err(Failure::Unsaved));
    let tabs = json(close(json!(true)).unwrap());
    assert_eq!(tabs["songs"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        run(&app, "switch_song", json!({ "id": "nope" })),
        Err(Failure::NotFound("no such song".into()))
    );
}

#[test]
fn saving_asks_the_host_where_and_answers_with_the_file() {
    let app = app("save", true);
    let Err(Failure::NeedsName(suggest)) = run(&app, "save", json!({ "asNew": false })) else {
        panic!("a new song needs a name");
    };
    assert!(!suggest.is_empty());
    let saved = json(run(&app, "save", json!({ "name": "my song" })).unwrap());
    assert_eq!(saved["status"], "saved");
    assert_eq!(saved["name"], format!("my song.{NATIVE_EXTENSION}"));
    assert!(PathBuf::from(saved["path"].as_str().unwrap()).exists());
    let recent = json(run(&app, "recent_files", json!({})).unwrap());
    assert_eq!(recent, json!([]), "no recent list was set");
}

#[test]
fn a_refusal_of_the_panels_api_keeps_its_problem_code() {
    let app = app("refusal", true);
    let bad = run(&app, "inspect_set", json!({ "request": "{\"target\":{}}" }));
    match bad {
        Err(Failure::Refused { .. }) | Err(Failure::Invalid(_)) => {}
        other => panic!("not refused: {other:?}"),
    }
    let Err(failure) = run(&app, "inspect", json!({ "request": "not json" })) else {
        panic!("not JSON is refused");
    };
    let (status, _, _) = failure.http();
    assert!(status == 400 || status == 422);
}

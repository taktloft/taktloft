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

    fn export_folder(&self, _: Option<&Path>) -> Result<Option<PathBuf>, Failure> {
        Ok(Some(self.dir.clone()))
    }

    /// Notes in `opened.txt` what it was asked to open.
    fn open_export(&self, file: &Path, how: OpenExport) -> Result<(), Failure> {
        let line = format!("{how:?} {}", file_name(file));
        std::fs::write(self.dir.join("opened.txt"), line)
            .map_err(|e| Failure::Internal(e.to_string()))
    }
}

pub(super) fn app(name: &str, demo: bool) -> Arc<App> {
    let dir = std::env::temp_dir().join(format!("taktloft-app-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let options = Options {
        soundfont: Some(dir.join("no-soundfont.sf2")),
        kit: Some(dir.join("no-kit.zip")),
        test_song: true,
        ..Options::default()
    };
    let app = Arc::new(App::new(options, Box::new(TestHost { dir: dir.clone() })));
    app.set_session_dir(SessionDir::new(dir.join("session")));
    assert_eq!(app.start(None, demo), None);
    app
}

pub(super) fn run(app: &Arc<App>, name: &str, args: Value) -> Result<Reply, Failure> {
    let args: Map<String, Value> = args.as_object().cloned().unwrap_or_default();
    call(app, name, &Request::new(&args, &[]))
}

pub(super) fn json(reply: Reply) -> Value {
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

/// An app on a session folder that stays (the others start from an empty one), like the
/// next start of the desktop app.
fn app_on(dir: &std::path::Path) -> Arc<App> {
    app_with(dir, true)
}

fn app_with(dir: &std::path::Path, test_song: bool) -> Arc<App> {
    let options = Options {
        soundfont: Some(dir.join("no-soundfont.sf2")),
        kit: Some(dir.join("no-kit.zip")),
        test_song,
        ..Options::default()
    };
    let app = Arc::new(App::new(
        options,
        Box::new(TestHost {
            dir: dir.to_path_buf(),
        }),
    ));
    app.set_session_dir(SessionDir::new(dir.join("session")));
    assert_eq!(app.start(None, false), None);
    app
}

/// Without the tests' option, "the demo song" is the finished song, also after a restart that
/// restores it without changes; the test song comes back as itself (#849).
#[test]
fn the_demo_song_is_the_showcase_and_comes_back_as_it_was() {
    for (test_song, title) in [(false, "Burn the Quiet"), (true, engine::demo::TITLE)] {
        let dir = std::env::temp_dir().join(format!("taktloft-app-{title}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let shown = |app: &Arc<App>| {
            let score = app.score().unwrap();
            (score.meta.title.clone(), score.tracks.len())
        };

        let app = app_with(&dir, test_song);
        run(&app, "demo_song", json!({})).unwrap();
        let before = shown(&app);
        assert_eq!(before.0, title);
        app.close_all();
        drop(app);

        // Restored by what the session says, not by the option.
        let app = app_with(&dir, false);
        run(&app, "restore_session", json!({})).unwrap();
        assert_eq!(shown(&app), before);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// An update restarts the app while songs have unsaved changes (#661): nothing is asked, the
/// next start brings every song back by itself, in its tab and with its changes, while a
/// normal quit starts with the start page's offer and no changes.
#[test]
fn an_update_restart_brings_the_songs_back_with_their_unsaved_changes() {
    let dir = std::env::temp_dir().join(format!("taktloft-app-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Three songs, all with unsaved changes: a saved one that was changed after the save, a
    // new one (it has no file, the journal is all there is of it) and the demo in front.
    let app = app_on(&dir);
    run(&app, "new_song", json!({ "track": "Gitarre" })).unwrap();
    run(&app, "set_mixer", json!({ "track": 0, "volume": -3.0 })).unwrap();
    let saved = json(run(&app, "save", json!({ "name": "first" })).unwrap());
    assert_eq!(saved["status"], "saved");
    run(&app, "set_mixer", json!({ "track": 0, "volume": -6.0 })).unwrap();
    run(&app, "new_song", json!({ "track": "Bass" })).unwrap();
    run(&app, "set_mixer", json!({ "track": 0, "volume": -9.0 })).unwrap();
    run(&app, "demo_song", json!({})).unwrap();
    run(&app, "set_mixer", json!({ "track": 0, "volume": -12.0 })).unwrap();
    let before = json(run(&app, "songs", json!({})).unwrap());
    let ids: Vec<_> = before["songs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["id"].clone(), s["dirty"].clone()))
        .collect();
    assert_eq!(ids.len(), 3);
    assert!(ids.iter().all(|(_, dirty)| dirty == true));

    app.close_for_update();
    drop(app);

    // The next start.
    let app = app_on(&dir);
    // The start used the mark up: it is read once, here.
    assert!(!app.session_dir().unwrap().restart_marked());
    let last = json(run(&app, "last_session", json!({})).unwrap());
    assert_eq!(last["afterUpdate"], true);
    let listed: Vec<_> = last["songs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["unsaved"].clone())
        .collect();
    assert_eq!(listed, vec![json!(true); 3]);
    assert_eq!(
        json(run(&app, "songs", json!({})).unwrap())["songs"]
            .as_array()
            .map(Vec::len),
        Some(0)
    );

    let tabs = json(run(&app, "restore_session", json!({})).unwrap());
    assert_eq!(tabs["missing"], json!([]));
    let songs = tabs["songs"].as_array().unwrap();
    assert_eq!(songs.len(), 3);
    // Same order, same song in front, same changes; the saved song is still its file.
    let after: Vec<_> = songs
        .iter()
        .map(|s| (s["id"].clone(), s["dirty"].clone()))
        .collect();
    assert_eq!(after, ids);
    assert_eq!(tabs["active"], before["active"]);
    assert_eq!(
        songs[0]["file"]
            .as_str()
            .map(|f| f.ends_with(&format!("first.{NATIVE_EXTENSION}"))),
        Some(true)
    );
    for (index, volume) in [(0, -6.0), (1, -9.0), (2, -12.0)] {
        let id = songs[index]["id"].as_str().unwrap().to_string();
        run(&app, "switch_song", json!({ "id": id })).unwrap();
        let mixer = json(run(&app, "mixer", json!({})).unwrap());
        assert_eq!(
            mixer["tracks"][0]["volume"],
            json!(volume),
            "song {index}: {mixer}"
        );
    }
    // The songs are back: no second automatic restore, and the mark is gone.
    assert_eq!(
        json(run(&app, "last_session", json!({})).unwrap())["afterUpdate"],
        false
    );
    assert!(!app.session_dir().unwrap().restart_marked());
    app.close_all();
    drop(app);

    // A normal quit: the changes were decided about, so the start page offers the songs, the
    // changes aren't there and nothing is restored by itself.
    let app = app_on(&dir);
    let last = json(run(&app, "last_session", json!({})).unwrap());
    assert_eq!(last["afterUpdate"], false);
    assert!(
        last["songs"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["unsaved"] == false)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The volume of the first track of the song in front.
fn front_volume(app: &Arc<App>) -> Value {
    json(run(app, "mixer", json!({})).unwrap())["tracks"][0]["volume"].clone()
}

/// The names the start page offers (`unsaved` per song) at the start of `app`.
fn offered(app: &Arc<App>) -> Vec<(String, bool)> {
    json(run(app, "last_session", json!({})).unwrap())["songs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["name"].as_str().unwrap().to_string(),
                s["unsaved"].as_bool().unwrap(),
            )
        })
        .collect()
}

/// The program crashes with several songs open and unsaved changes in some or all of them
/// (#667, the one thing a session restore must always do): the next start offers exactly those
/// songs, and restoring brings every tab back in its order, the same song in front, each with
/// its changes. A song without changes comes back as its file.
#[test]
fn a_crash_with_several_tabs_and_changes_restores_every_tab_with_its_changes() {
    let dir = std::env::temp_dir().join(format!("taktloft-app-crash-tabs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Four songs: a saved one that stays clean, a saved one changed after the save, a new one
    // (the journal is all there is of it) and the demo in front, both changed.
    let app = app_on(&dir);
    run(&app, "new_song", json!({ "track": "Gitarre" })).unwrap();
    run(&app, "set_mixer", json!({ "track": 0, "volume": -3.0 })).unwrap();
    run(&app, "save", json!({ "name": "clean" })).unwrap();
    run(&app, "new_song", json!({ "track": "Gitarre" })).unwrap();
    run(&app, "set_mixer", json!({ "track": 0, "volume": -4.0 })).unwrap();
    run(&app, "save", json!({ "name": "changed" })).unwrap();
    run(&app, "set_mixer", json!({ "track": 0, "volume": -6.0 })).unwrap();
    run(&app, "new_song", json!({ "track": "Bass" })).unwrap();
    run(&app, "set_mixer", json!({ "track": 0, "volume": -9.0 })).unwrap();
    run(&app, "demo_song", json!({})).unwrap();
    run(&app, "set_mixer", json!({ "track": 0, "volume": -12.0 })).unwrap();
    let before = json(run(&app, "songs", json!({})).unwrap());
    let dirty_before: Vec<Value> = before["songs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["dirty"].clone())
        .collect();
    assert_eq!(dirty_before, [false, true, true, true]);
    // The crash: nothing is closed, nothing is saved.
    drop(app);

    // The next start offers exactly these songs and restores nothing by itself.
    let app = app_on(&dir);
    let names = offered(&app);
    assert_eq!(names.len(), 4);
    assert_eq!(
        names
            .iter()
            .map(|(_, unsaved)| *unsaved)
            .collect::<Vec<_>>(),
        [false, true, true, true]
    );
    assert!(
        json(run(&app, "songs", json!({})).unwrap())["songs"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let tabs = json(run(&app, "restore_session", json!({})).unwrap());
    assert_eq!(tabs["missing"], json!([]));
    assert_eq!(tabs["active"], before["active"]);
    let after = tabs["songs"].as_array().unwrap();
    let ids = |tabs: &Value| -> Vec<Value> {
        tabs["songs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["id"].clone())
            .collect()
    };
    assert_eq!(ids(&tabs), ids(&before), "the same tabs in the same order");
    assert_eq!(
        after.iter().map(|s| s["dirty"].clone()).collect::<Vec<_>>(),
        dirty_before
    );
    for (index, volume) in [(0, -3.0), (1, -6.0), (2, -9.0), (3, -12.0)] {
        let id = after[index]["id"].as_str().unwrap().to_string();
        run(&app, "switch_song", json!({ "id": id })).unwrap();
        assert_eq!(front_volume(&app), json!(volume), "song {index}");
    }
    // Restored, the songs journal on: a second crash brings back the same again.
    drop(app);
    let app = app_on(&dir);
    assert_eq!(offered(&app).len(), 4);
    let tabs = json(run(&app, "restore_session", json!({})).unwrap());
    assert_eq!(ids(&tabs), ids(&before));
    assert_eq!(
        tabs["songs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["dirty"].clone())
            .collect::<Vec<_>>(),
        dirty_before
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the start page offers is what was open when the app ended: quit with two tabs, the next
/// start offers those two, however many runs came before; close the tabs by hand and quit, and
/// it offers nothing (#667).
#[test]
fn the_start_page_offers_exactly_the_tabs_that_were_open_last() {
    let dir = std::env::temp_dir().join(format!("taktloft-app-offer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Several runs that open songs and quit, never restoring: nothing piles up.
    for run_number in 0..4 {
        let app = app_on(&dir);
        let offer = offered(&app);
        assert_eq!(
            offer.len(),
            if run_number == 0 { 0 } else { 2 },
            "run {run_number}"
        );
        run(&app, "demo_song", json!({})).unwrap();
        run(&app, "new_song", json!({ "track": "Gitarre" })).unwrap();
        run(&app, "save", json!({ "name": format!("run-{run_number}") })).unwrap();
        app.close_all();
    }
    // Restoring brings back those two and no others.
    let app = app_on(&dir);
    let tabs = json(run(&app, "restore_session", json!({})).unwrap());
    assert_eq!(tabs["songs"].as_array().map(Vec::len), Some(2));
    // Closing both tabs by hand, then quitting: the next start has nothing to offer.
    let ids: Vec<String> = tabs["songs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap().to_string())
        .collect();
    for id in ids {
        run(
            &app,
            "close_song",
            json!({ "id": id, "discard": true, "track": "Guitar" }),
        )
        .unwrap();
    }
    app.close_all();
    drop(app);
    let app = app_on(&dir);
    assert!(offered(&app).is_empty());
    // A start that does nothing and ends on the start page leaves nothing either.
    app.close_all();
    drop(app);
    assert!(offered(&app_on(&dir)).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The song folders (journals) in the session folder of `dir`.
fn journal_folders(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir.join("session/songs"))
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Journals exist for a crash. They must not stay when the user no longer wants them (#667):
/// a song that was saved and closed, one whose changes were discarded, Taktloft quit with
/// either, and a start that restores nothing.
#[test]
fn journals_do_not_pile_up_when_nobody_wants_them_any_more() {
    let dir = std::env::temp_dir().join(format!("taktloft-app-leak-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let close = |app: &Arc<App>, discard: bool| {
        let tabs = json(run(app, "songs", json!({})).unwrap());
        let id = tabs["active"].as_str().unwrap().to_string();
        run(
            app,
            "close_song",
            json!({ "id": id, "discard": discard, "track": "Guitar" }),
        )
        .unwrap();
    };

    let app = app_on(&dir);
    // Edit, save, close the tab.
    run(&app, "new_song", json!({ "track": "Gitarre" })).unwrap();
    run(&app, "set_mixer", json!({ "track": 0, "volume": -3.0 })).unwrap();
    // The song's worker thread writes the journal: wait for it, a while at most (#687).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while journal_folders(&dir).is_empty() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(
        journal_folders(&dir).len(),
        1,
        "a journal while the song is open"
    );
    run(&app, "save", json!({ "name": "one" })).unwrap();
    close(&app, false);
    assert_eq!(
        journal_folders(&dir),
        Vec::<String>::new(),
        "saved and closed"
    );
    // Edit, close the tab and throw the changes away.
    run(&app, "new_song", json!({ "track": "Gitarre" })).unwrap();
    run(&app, "set_mixer", json!({ "track": 0, "volume": -3.0 })).unwrap();
    close(&app, true);
    assert_eq!(
        journal_folders(&dir),
        Vec::<String>::new(),
        "changes discarded"
    );
    // Three songs open at quit: saved and clean, changed and discarded at the quit's question,
    // and a new one that was never changed (its journal is all there is of it).
    run(&app, "new_song", json!({ "track": "Gitarre" })).unwrap();
    run(&app, "save", json!({ "name": "two" })).unwrap();
    run(&app, "new_song", json!({ "track": "Gitarre" })).unwrap();
    run(&app, "save", json!({ "name": "three" })).unwrap();
    run(&app, "set_mixer", json!({ "track": 0, "volume": -3.0 })).unwrap();
    run(&app, "new_song", json!({ "track": "Gitarre" })).unwrap();
    app.close_all();
    drop(app);
    assert_eq!(
        journal_folders(&dir).len(),
        1,
        "only the untouched new song's"
    );
    // The next start restores nothing and ends: that journal goes too.
    let app = app_on(&dir);
    assert_eq!(offered(&app).len(), 3);
    app.close_all();
    drop(app);
    assert_eq!(
        journal_folders(&dir),
        Vec::<String>::new(),
        "a start that restored nothing"
    );
    assert!(offered(&app_on(&dir)).is_empty());
    // A folder the session doesn't know (a crash while a song was being opened) goes at the
    // next start; the one it knows stays.
    let app = app_on(&dir);
    run(&app, "new_song", json!({ "track": "Gitarre" })).unwrap();
    run(&app, "set_mixer", json!({ "track": 0, "volume": -3.0 })).unwrap();
    std::fs::create_dir_all(dir.join("session/songs/stray")).unwrap();
    std::fs::write(dir.join("session/songs/stray/journal.tkj"), b"x").unwrap();
    drop(app);
    let app = app_on(&dir);
    assert_eq!(journal_folders(&dir).len(), 1, "the stray folder is gone");
    assert_eq!(offered(&app).len(), 1);
    // An index that can't be read says nothing about which folders are orphans: all stay.
    drop(app);
    std::fs::write(dir.join("session/session.json"), b"{ damaged").unwrap();
    let app = app_on(&dir);
    assert_eq!(
        journal_folders(&dir).len(),
        1,
        "a damaged index deletes no journal"
    );
    assert!(offered(&app).is_empty());
    drop(app);
    std::fs::write(
        dir.join("session/session.json"),
        br#"{"version":2,"songs":[]}"#,
    )
    .unwrap();
    let _app = app_on(&dir);
    assert_eq!(
        journal_folders(&dir).len(),
        1,
        "nor does an index of a newer version"
    );
    std::fs::remove_file(dir.join("session/session.json")).unwrap();
    let _app = app_on(&dir);
    assert_eq!(journal_folders(&dir).len(), 1, "nor a missing one");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each song keeps the view it was last seen in, also over a restart, and a song without one
/// has none (#144); the song and its file don't change by it.
#[test]
fn every_song_remembers_its_own_view() {
    let dir = std::env::temp_dir().join(format!("taktloft-app-data-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let start = || {
        let app = app_on(&dir);
        app.set_song_data(crate::SongData::new(dir.join("song-data.json")));
        app
    };
    let app = start();
    let mut files = Vec::new();
    for (name, view) in [("one", "grid"), ("two", "pages"), ("three", "")] {
        run(&app, "new_song", json!({ "track": "Guitar" })).unwrap();
        let saved = json(run(&app, "save", json!({ "name": name })).unwrap());
        files.push(saved["path"].as_str().unwrap().to_string());
        if !view.is_empty() {
            let value = json!({ "mode": view }).to_string();
            run(
                &app,
                "set_song_data",
                json!({ "key": "view", "value": value }),
            )
            .unwrap();
        }
        let state = json(run(&app, "session_state", json!({})).unwrap());
        assert_eq!(state["song"]["dirty"], false);
    }
    let bytes: Vec<_> = files
        .iter()
        .map(|file| std::fs::read(file).unwrap())
        .collect();
    drop(app);

    let app = start();
    for (file, view) in files
        .iter()
        .zip([json!("grid"), json!("pages"), json!(null)])
    {
        run(&app, "open_path", json!({ "path": file })).unwrap();
        let state = json(run(&app, "session_state", json!({})).unwrap());
        assert_eq!(state["data"]["view"]["mode"], view);
        let data = json(run(&app, "song_data", json!({})).unwrap());
        assert_eq!(data, state["data"]);
    }
    // Under another name it starts with the view it has.
    run(&app, "open_path", json!({ "path": files[0] })).unwrap();
    run(&app, "save", json!({ "name": "copy" })).unwrap();
    let data = json(run(&app, "song_data", json!({})).unwrap());
    assert_eq!(data["view"]["mode"], "grid");
    let after: Vec<_> = files
        .iter()
        .map(|file| std::fs::read(file).unwrap())
        .collect();
    assert_eq!(bytes, after);
    for bad in [
        json!({ "value": "1" }),
        json!({ "key": "view", "value": "{" }),
    ] {
        assert!(run(&app, "set_song_data", bad).is_err());
    }
}

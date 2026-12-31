// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use serde_json::json;

use super::*;
use crate::app::Host;
use crate::app::sound_tests::{app_with_sounds_and, move_second_track_up, write_only};
use crate::app::tests::{app, json, run};

fn names(parts: &[Part]) -> Vec<&str> {
    parts.iter().map(|part| part.name.as_str()).collect()
}

#[test]
fn files_are_named_after_the_song_and_the_track() {
    let tracks: Vec<String> = ["Guitar", "guitar ", "", "AC/DC", "Guitar"]
        .map(String::from)
        .into();
    let both = parts("Song", &tracks, None, "both");
    assert_eq!(
        names(&both),
        [
            "Song",
            "Song - Guitar",
            "Song - guitar (2)",
            "Song - 3",
            "Song - AC_DC",
            "Song - Guitar (3)",
        ]
    );
    assert_eq!(both[0].tracks, None);
    assert_eq!(both[4].tracks, Some(vec![3]));
    let one = parts("Song", &tracks, Some(vec![0, 3, 9]), "one");
    assert_eq!(names(&one), ["Song"]);
    assert_eq!(one[0].tracks, Some(vec![0, 3]));
    let each = parts("Song", &tracks, Some(vec![0, 3]), "parts");
    assert_eq!(names(&each), ["Song - Guitar", "Song - AC_DC"]);
    // One track is one file, however the files are asked for.
    for files in ["one", "parts", "both"] {
        let single = parts("Song", &tracks, Some(vec![3]), files);
        assert_eq!(names(&single), ["Song - AC_DC"], "{files}");
        let whole = parts("Song", &tracks[..1], None, files);
        assert_eq!(names(&whole), ["Song"], "{files}");
        assert_eq!(whole[0].tracks, None);
    }
    assert!(parts("Song", &tracks, Some(vec![]), "both").is_empty());
}

#[test]
fn only_a_missing_extension_is_added() {
    let named = |name: &str| with_extension(PathBuf::from(name), "pdf");
    assert_eq!(named("Song"), PathBuf::from("Song.pdf"));
    assert_eq!(named("Song v1.2"), PathBuf::from("Song v1.2.pdf"));
    assert_eq!(named("Song.PDF"), PathBuf::from("Song.PDF"));
}

/// Waits for the export and answers its status.
fn wait(app: &Arc<App>) -> Value {
    loop {
        let status = json(run(app, "export_status", json!({})).unwrap());
        if status["state"] != "running" {
            return status;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn a_pdf_of_the_score_and_of_every_track() {
    let app = app("export-pdf", true);
    let ask = |extra: Value| {
        let mut args = json!({ "format": "pdf", "files": "both", "name": "Demo", "tracks": "0,2" });
        for (key, value) in extra.as_object().unwrap() {
            args[key] = value.clone();
        }
        json(run(&app, "export_score", args).unwrap())
    };
    assert_eq!(ask(json!({})), json!({ "state": "started" }));
    let status = wait(&app);
    assert_eq!(status["state"], "done", "{status}");
    let files = app.export_files();
    let written: Vec<String> = files.iter().map(|f| crate::app::file_name(f)).collect();
    assert_eq!(
        written,
        ["Demo.pdf", "Demo - Guitar 1.pdf", "Demo - Bass.pdf"]
    );
    for file in &files {
        assert!(std::fs::read(file).unwrap().starts_with(b"%PDF-"));
    }
    // Again: nothing is replaced without asking.
    std::fs::write(&files[2], "mine").unwrap();
    std::fs::remove_file(&files[0]).unwrap();
    let exist = json!({ "state": "exist", "files": ["Demo - Guitar 1.pdf", "Demo - Bass.pdf"] });
    assert_eq!(ask(json!({})), exist);
    assert_eq!(std::fs::read(&files[2]).unwrap(), b"mine");
    assert!(!files[0].exists());
    assert_eq!(
        ask(json!({ "replace": true })),
        json!({ "state": "started" })
    );
    assert_eq!(wait(&app)["state"], "done");
    assert!(std::fs::read(&files[2]).unwrap().starts_with(b"%PDF-"));
    // The answer held for that one time.
    assert_eq!(ask(json!({ "replace": true })), exist_all());
    // One file goes where the save dialog says.
    assert_eq!(ask(json!({ "files": "one" }))["state"], "started");
    assert_eq!(wait(&app)["files"].as_array().unwrap().len(), 1);
}

#[test]
fn only_what_the_export_wrote_opens() {
    let app = app("export-open", true);
    let dir = std::env::temp_dir().join(format!("taktloft-app-export-open-{}", std::process::id()));
    let open = |what: &str| {
        run(
            &app,
            "export_open",
            json!({ "what": what, "path": "/etc/passwd" }),
        )
    };
    let opened = || std::fs::read_to_string(dir.join("opened.txt")).ok();
    assert!(matches!(open("file"), Err(Failure::Invalid(_))));
    let args = json!({ "format": "pdf", "files": "one", "name": "Demo" });
    run(&app, "export_score", args).unwrap();
    assert_eq!(wait(&app)["state"], "done");
    assert!(matches!(open("program"), Err(Failure::Invalid(_))));
    assert_eq!(opened(), None);
    open("file").unwrap();
    assert_eq!(opened().as_deref(), Some("File Demo.pdf"));
    open("folder").unwrap();
    assert_eq!(opened().as_deref(), Some("Folder Demo.pdf"));
}

fn exist_all() -> Value {
    json!({ "state": "exist", "files": ["Demo.pdf", "Demo - Guitar 1.pdf", "Demo - Bass.pdf"] })
}

#[test]
fn a_request_that_makes_no_sense_is_refused() {
    let app = app("export-refused", true);
    for args in [
        json!({ "format": "docx" }),
        json!({ "format": "pdf", "tracks": "17" }),
    ] {
        let answer = run(&app, "export_score", args);
        assert!(matches!(answer, Err(Failure::Invalid(_))), "{answer:?}");
    }
}

#[test]
fn a_cancelled_export_makes_no_files() {
    let score = engine::demo::score();
    let progress = Progress::default();
    progress.cancel.store(true, Ordering::Relaxed);
    let parts = parts("Demo", &["a".into(), "b".into()], None, "one");
    let outcome = write_files(&score, &FORMATS[0], &parts, &Value::Null, &progress);
    assert!(matches!(outcome, Err(player::Error::Cancelled)));
    progress.cancel.store(false, Ordering::Relaxed);
    let files = write_files(&score, &FORMATS[0], &parts, &Value::Null, &progress).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(progress.fraction(), 1.0);
}

#[test]
fn the_preview_follows_the_song() {
    let app = app("print-preview", true);
    let layout =
        |tracks: Value| json(run(&app, "print_layout", json!({ "tracks": tracks })).unwrap());
    let all = layout(Value::Null);
    let bass = layout(json!([2]));
    assert_eq!(
        (&all["width"], &all["height"]),
        (&json!(210.0), &json!(297.0))
    );
    assert!(bass["pages"].as_u64() < all["pages"].as_u64());
    let page = |n: u64| run(&app, "print_page", json!({ "tracks": [2], "page": n }));
    let Ok(Reply::Bytes(svg)) = page(0) else {
        panic!("a page is bytes");
    };
    assert!(svg.starts_with(b"<svg"));
    assert!(matches!(
        page(bass["pages"].as_u64().unwrap()),
        Err(Failure::NotFound(_))
    ));
    assert_eq!(lock(&app.printouts).0.len(), 2);
    // Another state of the song: the old pages are gone.
    let edit = json!({ "op": "add", "target": "masterVolume" });
    run(&app, "automation_set", json!({ "request": edit })).unwrap();
    layout(Value::Null);
    assert_eq!(lock(&app.printouts).0.len(), 1);
    run(&app, "print_done", json!({})).unwrap();
    assert!(lock(&app.printouts).0.is_empty());
}

/// The bytes of the file that this request writes.
fn exported(app: &Arc<App>, format: &str, extra: Value) -> Vec<u8> {
    let mut args = json!({ "format": format, "files": "one", "name": "Demo" });
    for (key, value) in extra.as_object().unwrap() {
        args[key] = value.clone();
    }
    let started = json(run(app, "export_score", args).unwrap());
    assert_eq!(started["state"], "started");
    let status = wait(app);
    assert_eq!(status["state"], "done", "{status}");
    std::fs::read(&app.export_files()[0]).unwrap()
}

#[test]
fn notes_for_other_programs() {
    let app = app("export-notes", true);
    let tracks = |file: &[u8]| -> Vec<(String, usize)> {
        let (engine, _) = engine::Engine::from_bytes(file).unwrap();
        let tracks = &engine.document().score().tracks;
        tracks
            .iter()
            .map(|t| (t.name.clone(), t.staves.len()))
            .collect()
    };
    let some = json!({ "tracks": "0,2" });
    let named = [("Guitar 1".to_string(), 1), ("Bass".to_string(), 1)];
    let midi = exported(&app, "midi", some.clone());
    assert!(midi.starts_with(b"MThd"));
    assert_eq!(tracks(&midi), named);
    let xml = exported(&app, "musicxml", some);
    assert_eq!(tracks(&xml), named);
    let has = |file: &[u8], text: &str| String::from_utf8_lossy(file).contains(text);
    assert!(has(&xml, "<fret>"));
    // Guitar Pro's, with the frets.
    let gp = exported(&app, "gp", json!({ "tracks": "0,2" }));
    assert_eq!(tracks(&gp), named);
    let (engine, _) = engine::Engine::from_bytes(&gp).unwrap();
    let guitar = &engine.document().score().tracks[0];
    let mut notes = guitar.staves[0].bars.iter().flat_map(|bar| bar.beats());
    let fretted = |n: &model::Note| matches!(n.pitch, model::NotePitch::Fretted { .. });
    assert!(notes.any(|beat| beat.notes.iter().any(fretted)));
    // Its options: which staves, and packed or not.
    let standard = exported(
        &app,
        "musicxml",
        json!({ "options": "{\"staves\":\"standard\"}" }),
    );
    assert!(!has(&standard, "<sign>TAB</sign>"));
    let tab = exported(
        &app,
        "musicxml",
        json!({ "tracks": "0", "options": "{\"staves\":\"tab\"}" }),
    );
    assert!(has(&tab, "<sign>TAB</sign>") && !has(&tab, "<sign>G</sign>"));
    let packed = exported(
        &app,
        "musicxml",
        json!({ "options": "{\"compressed\":true}" }),
    );
    assert!(packed.starts_with(b"PK"));
    assert_eq!(app.export_files()[0].extension().unwrap(), "mxl");
    assert_eq!(tracks(&packed).len(), 4);
}

#[test]
fn what_a_format_cannot_hold_is_said_before() {
    let app = app("export-issues", true);
    let ask = |format: &str| json(run(&app, "export_issues", json!({ "format": format })).unwrap());
    let of = |tracks: &str| {
        let args = json!({ "format": "musicxml", "tracks": tracks });
        json(run(&app, "export_issues", args).unwrap())
    };
    let nothing = json!({ "changed": [], "left_out": [] });
    assert_eq!(ask("pdf"), nothing);
    // One of the demo's tracks has bars of its own.
    let cut = json!({ "changed": ["meterRegions"], "left_out": [] });
    assert_eq!(ask("musicxml"), cut);
    assert_eq!(ask("gp")["changed"], json!(["meterRegions"]));
    let own: Vec<Value> = ["0", "1", "2", "3"].map(of).into();
    assert_eq!(own.iter().filter(|r| **r == cut).count(), 1);
    assert_eq!(own.iter().filter(|r| **r == nothing).count(), 3);
    use model::ExportIssue;
    let found = [
        ExportIssue::Automation,
        ExportIssue::MeterRegions,
        ExportIssue::Harmonics,
    ];
    let report = ExportReport::from(&BTreeSet::from(found));
    assert_eq!(
        serde_json::to_value(report).unwrap(),
        json!({ "changed": ["meterRegions", "harmonics"], "left_out": ["automation"] })
    );
    assert!(run(&app, "export_issues", json!({ "format": "docx" })).is_err());
}

/// What happens while the save dialog of an audio export is open.
type Meanwhile = Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>;

struct Dialog {
    dir: PathBuf,
    /// The file name the user types.
    typed: &'static str,
    meanwhile: Meanwhile,
}

impl Host for Dialog {
    fn print(&self, _: &str) {}
    fn save_path(&self, _: &SaveAsk<'_>) -> Result<Option<PathBuf>, Failure> {
        let meanwhile = lock(&self.meanwhile).take();
        if let Some(meanwhile) = meanwhile {
            meanwhile();
        }
        Ok(Some(self.dir.join(self.typed)))
    }
    fn export_folder(&self, _: Option<&Path>) -> Result<Option<PathBuf>, Failure> {
        Ok(None)
    }
    fn open_export(&self, _: &Path, _: OpenExport) -> Result<(), Failure> {
        Ok(())
    }
}

/// The first bar (`whole`: all) of the demo song as a file per track, with its first track
/// muted and its second on the guitar engine. `edit` comes while the save dialog is open;
/// `followed`: the player has followed it before the file is rendered. The status, and the
/// files by their tracks' names.
fn export_with(
    name: &str,
    whole: bool,
    followed: bool,
    edit: fn(&Arc<App>),
) -> (Value, Vec<(String, Vec<u8>)>) {
    let dir = std::env::temp_dir().join(format!("taktloft-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let meanwhile = Meanwhile::default();
    let host = Dialog {
        dir: dir.clone(),
        typed: "Song.wav",
        meanwhile: Arc::clone(&meanwhile),
    };
    let app = app_with_sounds_and(name, Box::new(host));
    run(&app, "set_mixer", json!({ "track": 0, "mute": true })).unwrap();
    for (track, kind) in ["soundfont", "guitar", "soundfont"].iter().enumerate() {
        run(&app, "set_sound", json!({ "track": track, "kind": kind })).unwrap();
    }
    let in_dialog = Arc::clone(&app);
    *lock(&meanwhile) = Some(Box::new(move || {
        edit(&in_dialog);
        if followed {
            in_dialog.follow();
        }
    }));
    let mut args = json!({ "format": "wav", "perTrack": "1" });
    if !whole {
        args["from"] = json!("0");
        args["until"] = json!("1");
    }
    let started = run(&app, "export_audio", args).unwrap();
    assert_eq!(started, Reply::Value(json!("started")));
    let status = wait(&app);
    let files = app.export_files();
    let read = |file: &PathBuf| {
        let name = crate::app::file_name(file);
        let name = name.trim_start_matches("Song - ").trim_end_matches(".wav");
        let name = name.split_once(' ').unwrap().1.to_string();
        (name, std::fs::read(file).unwrap())
    };
    let read = files.iter().map(read).collect();
    let written = std::fs::read_dir(&dir).unwrap().count();
    assert_eq!(written, files.len(), "nothing else is left");
    let _ = std::fs::remove_dir_all(&dir);
    (status, read)
}

/// #858: the player's settings are by the tracks' positions, and the file is rendered later
/// than it is asked for.
#[test]
fn an_audio_export_has_each_tracks_own_sound_whatever_is_edited_meanwhile() {
    let export = |name: &'static str, followed: bool, edit: fn(&Arc<App>)| {
        std::thread::spawn(move || export_with(name, false, followed, edit))
    };
    let plain = export("export-plain", true, |_| ());
    let moved = [("export-moved", true), ("export-behind", false)]
        .map(|(name, followed)| export(name, followed, |app| move_second_track_up(app)));
    let added = export("export-added", true, |app| {
        write_only(app, |score| {
            let first = score.tracks[0].id.to_string();
            json!({"addTrack": {"preset": "piano", "name": "Keys", "before": first}})
        });
    });
    let removed = export("export-removed", false, |app| {
        write_only(
            app,
            |score| json!({"removeTrack": score.tracks[1].id.to_string()}),
        );
    });
    let (_, plain) = plain.join().unwrap();
    assert_eq!(
        (plain[0].0.as_str(), plain[1].0.as_str()),
        ("Guitar 2", "Bass")
    );
    // The same files: the same track is muted, and every other one sounds as before.
    let same = |files: &[(String, Vec<u8>)], want: &[(String, Vec<u8>)]| {
        let names = |f: &[(String, Vec<u8>)]| f.iter().map(|f| f.0.clone()).collect::<Vec<_>>();
        assert_eq!(names(files), names(want));
        for (file, want) in files.iter().zip(want) {
            assert!(file.1 == want.1, "{} sounds different", file.0);
        }
    };
    for moved in moved {
        let (status, moved) = moved.join().unwrap();
        assert_eq!(status["state"], "done", "{status}");
        same(&moved, &plain);
    }
    same(&added.join().unwrap().1[1..], &plain);
    same(&removed.join().unwrap().1, &plain[1..]);
}

#[test]
fn an_audio_export_of_a_song_that_is_no_longer_in_front_writes_nothing() {
    let (status, files) = export_with("export-other", true, true, |app| {
        run(app, "new_song", json!({})).unwrap();
    });
    assert_eq!(status, json!({ "state": "songChanged" }));
    assert!(files.is_empty());
    // Cancelled as well: then that is what the user is told.
    let (status, _) = export_with("export-other-cancelled", true, false, |app| {
        run(app, "new_song", json!({})).unwrap();
        let app = Arc::clone(app);
        // The export has begun once its job is there; it waits for the player until then.
        let (held, holds) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let player = lock(&app.player);
            held.send(()).unwrap();
            while lock(&app.export).is_none() {
                std::thread::yield_now();
            }
            run(&app, "export_cancel", json!({})).unwrap();
            drop(player);
        });
        holds.recv().unwrap();
    });
    assert_eq!(status, json!({ "state": "cancelled" }));
}

/// The bars of an export are the ones that were chosen, wherever they are by now.
#[test]
fn the_bars_of_an_audio_export_stay_the_chosen_ones() {
    use engine::edit::{CursorRef, EditCode, EditCommand, encode_edit};
    let request = |from, until| player::export::Request {
        from,
        until,
        metronome: false,
        count_in: false,
        per_track: false,
    };
    // Inserts or deletes a bar at `bar`.
    let edit = |song: &mut Workspace, code: EditCode, bar: usize| {
        let score = song.engine.document().score();
        let cursor = CursorRef {
            staff: score.tracks[0].staves[0].id,
            bar: score.master_bars[bar].id,
            beat: None,
            voice: 0,
            string: 1,
        };
        let before = score.master_bars.len();
        let command = encode_edit(&EditCommand::new(code, cursor));
        song.engine.edit(&command).unwrap();
        assert_ne!(song.engine.document().score().master_bars.len(), before);
    };
    let mut song = Workspace::demo(None);
    let whole = Wanted::new(&song, request(0, None));
    let two = Wanted::new(&song, request(1, Some(3)));
    let first = Wanted::new(&song, request(0, Some(1)));
    assert_eq!(two.now(&song), Some(request(1, Some(3))));
    edit(&mut song, EditCode::InsertBars, 0);
    assert_eq!(two.now(&song), Some(request(2, Some(4))));
    assert_eq!(first.now(&song), Some(request(1, Some(2))));
    assert_eq!(whole.now(&song), Some(request(0, None)));
    // One of its ends is gone.
    edit(&mut song, EditCode::DeleteBars, 3);
    assert_eq!(two.now(&song), None);
    assert_eq!(first.now(&song), Some(request(1, Some(2))));
    // Past the end is the end as it was.
    let bars = song.engine.document().score().master_bars.len();
    let past = Wanted::new(&song, request(1, Some(bars + 9)));
    assert_eq!(past.now(&song), Some(request(1, Some(bars))));
    // Another song, even one with the same bars.
    assert_eq!(whole.now(&Workspace::demo(None)), None);
}

/// #875: the ".2" of "Song v1.2" is no extension, and the song's other file isn't replaced.
#[test]
fn an_audio_export_keeps_the_name_the_user_typed() {
    let names = [
        ("Song v1.2", "Song v1.2.wav"),
        ("Song v1.WAV", "Song v1.WAV"),
    ];
    for (index, (typed, want)) in names.into_iter().enumerate() {
        let name = format!("export-typed-{index}");
        let dir = std::env::temp_dir().join(format!("taktloft-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let other = dir.join("Song v1.wav");
        std::fs::write(&other, "other").unwrap();
        let host = Dialog {
            dir: dir.clone(),
            typed,
            meanwhile: Meanwhile::default(),
        };
        let app = app_with_sounds_and(&name, Box::new(host));
        let args = json!({ "format": "wav", "from": "0", "until": "1" });
        run(&app, "export_audio", args).unwrap();
        let status = wait(&app);
        assert_eq!(status["state"], "done", "{status}");
        let written = app.export_files();
        assert_eq!(crate::app::file_name(&written[0]), want);
        assert!(std::fs::read(&written[0]).unwrap().starts_with(b"RIFF"));
        // Where names differ by more than their case (Windows and macOS take these as one).
        if index == 0 {
            assert_eq!(std::fs::read(&other).unwrap(), b"other");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

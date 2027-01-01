// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use engine::protocol::{Command, CommandKind};
use model::{ChannelMix, InsertSpec, Mixer, SoundSpec};

use super::*;

pub(crate) fn temp(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("taktloft-workspace-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn gp_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp/drum-tabs.gp")
}

/// Sets a fret on the first beat of the first track of the demo song, as a keystroke would.
pub(crate) fn type_fret(engine: &mut Engine, fret: u8) {
    let score = engine.document().score();
    let staff = &score.tracks[0].staves[0];
    let bar = &staff.bars[0];
    let voice = &bar.voices[0];
    let beat = &voice.beats[0];
    let command = Command {
        kind: CommandKind::SetFret,
        voice: voice.slot,
        string: 1,
        fret,
        staff: staff.id,
        bar: score.master_bars[0].id,
        beat: beat.id,
        note: beat
            .notes
            .iter()
            .find(|n| matches!(n.pitch, model::NotePitch::Fretted { string: 1, .. }))
            .map(|n| n.id),
    };
    engine.edit_command(&command).unwrap();
}

fn a_mixer(score: &model::Score) -> (Mixer, Vec<(model::BlobHash, Vec<u8>)>) {
    let state = vec![5u8, 6, 7, 8];
    let hash = native::hash_blob(&state);
    let track = score.tracks[0].id;
    let mixer = Mixer {
        channels: vec![
            (
                None,
                ChannelMix {
                    volume_db: -2.5,
                    pan: 0.0,
                    mute: false,
                    solo: false,
                },
            ),
            (
                Some(track),
                ChannelMix {
                    volume_db: -7.0,
                    pan: 0.5,
                    mute: true,
                    solo: false,
                },
            ),
        ],
        chains: vec![(
            Some(track),
            vec![InsertSpec {
                id: 77,
                plugin_key: "clap:org.example.reverb:0001".into(),
                name: "Reverb".into(),
                bypass: true,
                state: Some(hash),
                amp: None,
            }],
        )],
        sounds: vec![(
            track,
            SoundSpec {
                kind: "soundfont".into(),
                plugin_key: String::new(),
                name: String::new(),
                state: None,
            },
        )],
        routing: vec![("input/master/db".into(), "1.5".into())],
        legacy_chains: Vec::new(),
    };
    (mixer, vec![(hash, state)])
}

#[test]
fn a_saved_song_opens_with_the_same_score_mixer_inserts_and_sounds() {
    let dir = temp("roundtrip");
    let mut ws = Workspace::demo(None);
    type_fret(&mut ws.engine, 7);
    let (mixer, blobs) = a_mixer(ws.engine.document().score());
    assert!(
        ws.engine
            .set_song_state(&mixer, blobs.clone(), false)
            .unwrap()
    );
    // Writing the same again changes nothing.
    assert!(
        !ws.engine
            .set_song_state(&mixer, blobs.clone(), false)
            .unwrap()
    );
    assert!(ws.engine.is_dirty());
    // A song that has no file needs a name.
    assert!(matches!(ws.begin_save(None), Err(Error::NeedsName)));
    let path = dir.join("my song.tlft");
    let info = ws.save_blocking(Some(&path)).unwrap();
    assert_eq!(info.path, path);
    assert!(!ws.engine.is_dirty());
    assert_eq!(ws.file(), Some(path.as_path()));

    let bytes = std::fs::read(&path).unwrap();
    let opened = Workspace::open(&bytes, &path, None).unwrap();
    assert_eq!(
        opened.engine.document().score(),
        ws.engine.document().score()
    );
    assert_eq!(opened.engine.document().score().mixer, mixer);
    assert_eq!(opened.engine.referenced_blobs(), blobs);
    assert_eq!(opened.source(), &Source::Native(path.clone()));
    assert!(!opened.engine.is_dirty());
    // And the file reads back the history too: undo still works in the new session? No: undo
    // is per session, but the document is the same.
    assert_eq!(
        opened.engine.document().read_from_store().unwrap(),
        *ws.engine.document().score()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_guitar_pro_import_is_never_overwritten() {
    let dir = temp("import");
    let gp = dir.join("tabs.gp");
    std::fs::copy(gp_fixture(), &gp).unwrap();
    let original = std::fs::read(&gp).unwrap();
    let mut ws = Workspace::open(&original, &gp, None).unwrap();
    assert_eq!(ws.source(), &Source::Imported(gp.clone()));
    // Save with no name: it asks for one.
    assert!(matches!(ws.begin_save(None), Err(Error::NeedsName)));
    // Save under the Guitar Pro name: it becomes a Taktloft name next to it.
    let info = ws.save_blocking(Some(&gp)).unwrap();
    assert_eq!(info.path, dir.join("tabs.tlft"));
    assert_eq!(std::fs::read(&gp).unwrap(), original);
    assert_eq!(ws.source(), &Source::Native(dir.join("tabs.tlft")));
    // "Save" now goes to the Taktloft file.
    ws.save_blocking(None).unwrap();
    assert_eq!(std::fs::read(&gp).unwrap(), original);
    // An existing file that isn't ours is not replaced either.
    let other = dir.join("notes.tlft");
    std::fs::write(&other, b"not a song").unwrap();
    assert!(matches!(
        ws.begin_save(Some(&other)),
        Err(Error::WouldOverwrite(_))
    ));
    assert_eq!(std::fs::read(&other).unwrap(), b"not a song");
    // The saved file opens as a Taktloft song with the imported score.
    let reopened = Workspace::open(
        &std::fs::read(info.path).unwrap(),
        &dir.join("tabs.tlft"),
        None,
    )
    .unwrap();
    assert_eq!(
        reopened.engine.document().score().tracks.len(),
        ws.engine.document().score().tracks.len()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// #877: the ".2" of "Song v1.2" is no extension; saving under that name replaced "Song v1".
#[test]
fn a_dot_in_a_songs_name_stays_and_no_other_song_is_replaced() {
    let named = |name: &str| native_path(Path::new(name));
    for (typed, want) in [
        ("Song", "Song.tlft"),
        ("Song.", "Song.tlft"),
        ("Song v1.2", "Song v1.2.tlft"),
        ("Op. 5 No. 3", "Op. 5 No. 3.tlft"),
        ("Song.TLFT", "Song.TLFT"),
        ("Song v1.2.tlft", "Song v1.2.tlft"),
        ("Song v1.2.GP5", "Song v1.2.tlft"),
        ("Song.musicxml", "Song.tlft"),
    ] {
        assert_eq!(named(typed), Path::new(want), "{typed}");
    }
    let dir = temp("dots");
    let mut ws = Workspace::demo(None);
    let first = ws.save_blocking(Some(&dir.join("Song v1"))).unwrap();
    assert_eq!(first.path, dir.join("Song v1.tlft"));
    let before = std::fs::read(&first.path).unwrap();
    let mut other = Workspace::open(
        &std::fs::read(gp_fixture()).unwrap(),
        gp_fixture().as_ref(),
        None,
    )
    .unwrap();
    let second = other.save_blocking(Some(&dir.join("Song v1.2"))).unwrap();
    assert_eq!(second.path, dir.join("Song v1.2.tlft"));
    assert_eq!(std::fs::read(&first.path).unwrap(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_newer_file_is_refused_with_a_clear_error() {
    let mut ws = Workspace::demo(None);
    let bytes = ws.engine.newer_format_file_for_tests();
    let error = Workspace::open(&bytes, Path::new("x.tlft"), None)
        .err()
        .unwrap();
    assert!(
        matches!(&error, Error::Engine(e) if e.is_newer_format()),
        "{error}"
    );
    // A manifest that says so is refused before the snapshot is read.
    let mut manifest_newer = bytes.clone();
    // Corrupt files give errors, not panics.
    manifest_newer.truncate(manifest_newer.len() / 2);
    assert!(Workspace::open(&manifest_newer, Path::new("x.tlft"), None).is_err());
    ws.engine.mark_changed_quiet();
}

#[test]
fn unsaved_changes_come_back_after_a_crash() {
    let dir = temp("crash");
    let session = SessionDir::new(dir.join("session"));
    let song = dir.join("song.tlft");

    // A saved song with changes after the save, and a view.
    let mut ws = Workspace::demo(Some(&session));
    ws.save_blocking(Some(&song)).unwrap();
    type_fret(&mut ws.engine, 9);
    let (mixer, blobs) = a_mixer(ws.engine.document().score());
    ws.engine.set_song_state(&mixer, blobs, false).unwrap();
    ws.set_view(serde_json::json!({"mode": "page", "zoom": 1.25, "x": 10, "y": 200}));
    ws.flush();
    let expected = ws.engine.document().score().clone();
    // The crash: no close, no final save.
    drop(ws);

    let (mut restored, missing) = Workspace::restore(&session);
    assert!(missing.is_empty());
    assert_eq!(restored.len(), 1);
    let r = restored.remove(0);
    assert!(r.from_journal);
    assert!(r.workspace.engine.is_dirty());
    assert_eq!(r.workspace.engine.document().score(), &expected);
    assert_eq!(r.workspace.source(), &Source::Native(song.clone()));
    assert_eq!(
        r.workspace.view_state(),
        Some(&serde_json::json!({"mode": "page", "zoom": 1.25, "x": 10, "y": 200}))
    );
    // The file on disk is the saved state, without the changes.
    let on_disk = Workspace::open(&std::fs::read(&song).unwrap(), &song, None).unwrap();
    assert_ne!(on_disk.engine.document().score(), &expected);

    // The restored song journals on: another crash, the same again, and the blob is back.
    let mut ws = r.workspace;
    type_fret(&mut ws.engine, 4);
    ws.flush();
    let expected = ws.engine.document().score().clone();
    assert_eq!(ws.engine.referenced_blobs().len(), 1);
    drop(ws);
    let (mut restored, _) = Workspace::restore(&session);
    let ws = restored.remove(0).workspace;
    assert_eq!(ws.engine.document().score(), &expected);
    assert_eq!(ws.engine.referenced_blobs().len(), 1);

    // Saving makes it clean: the next start opens the file, not the journal.
    let mut ws = ws;
    ws.save_blocking(None).unwrap();
    ws.flush();
    assert!(!ws.engine.is_dirty());
    drop(ws);
    let (mut restored, _) = Workspace::restore(&session);
    let r = restored.remove(0);
    assert!(!r.from_journal);
    assert!(!r.workspace.engine.is_dirty());
    assert_eq!(r.workspace.engine.document().score(), &expected);

    // A close deletes the journal; the next start opens the file again.
    r.workspace.close();
    assert!(
        !session
            .path()
            .join("songs")
            .read_dir()
            .is_ok_and(|mut d| d.next().is_some())
    );
    let (mut restored, missing) = Workspace::restore(&session);
    assert!(missing.is_empty());
    let r = restored.remove(0);
    assert!(!r.from_journal);
    assert_eq!(r.workspace.engine.document().score(), &expected);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_song_whose_file_is_gone_and_has_no_changes_is_reported() {
    let dir = temp("missing");
    let session = SessionDir::new(dir.join("session"));
    let gp = dir.join("tabs.gp");
    std::fs::copy(gp_fixture(), &gp).unwrap();
    let mut ws = Workspace::open(&std::fs::read(&gp).unwrap(), &gp, Some(&session)).unwrap();
    ws.flush();
    drop(ws);
    // Unmodified import: it comes back from the file.
    let (restored, missing) = Workspace::restore(&session);
    assert_eq!((restored.len(), missing.len()), (1, 0));
    assert!(!restored[0].from_journal);
    assert_eq!(
        restored[0].workspace.source(),
        &Source::Imported(gp.clone())
    );
    drop(restored);
    std::fs::remove_file(&gp).unwrap();
    let (restored, missing) = Workspace::restore(&session);
    assert!(restored.is_empty());
    assert_eq!(missing, vec!["tabs.gp".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_edited_import_comes_back_without_its_file_being_touched() {
    let dir = temp("import-crash");
    let session = SessionDir::new(dir.join("session"));
    let gp = dir.join("tabs.gp");
    std::fs::copy(gp_fixture(), &gp).unwrap();
    let original = std::fs::read(&gp).unwrap();
    let mut ws = Workspace::open(&original, &gp, Some(&session)).unwrap();
    let (mixer, blobs) = a_mixer(ws.engine.document().score());
    ws.engine.set_song_state(&mixer, blobs, false).unwrap();
    ws.flush();
    let expected = ws.engine.document().score().clone();
    drop(ws);
    let (mut restored, _) = Workspace::restore(&session);
    let r = restored.remove(0);
    assert!(r.from_journal);
    assert_eq!(r.workspace.engine.document().score(), &expected);
    assert_eq!(r.workspace.source(), &Source::Imported(gp.clone()));
    assert_eq!(std::fs::read(&gp).unwrap(), original);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_migration_is_quiet_and_happens_once() {
    let mut ws = Workspace::demo(None);
    let (mixer, blobs) = a_mixer(ws.engine.document().score());
    assert!(
        ws.engine
            .set_song_state(&mixer, blobs.clone(), true)
            .unwrap()
    );
    assert!(!ws.engine.is_dirty(), "a migration doesn't ask to save");
    assert!(!ws.engine.set_song_state(&mixer, blobs, true).unwrap());
    // The document holds it now, so a host that migrates only songs without settings
    // doesn't do it again.
    assert!(!ws.engine.document().score().mixer.is_empty());
}

#[test]
fn a_song_that_was_only_opened_stays_clean() {
    // #462: the UI sets the metronome's level after a song opens, and leaving a song or
    // closing its tab notes the player's settings; neither is an edit.
    let gp = gp_fixture();
    let mut ws = Workspace::open(&std::fs::read(&gp).unwrap(), &gp, None).unwrap();
    let mut session = player::Session::new(None, Default::default());
    ws.open_in_player(&mut session, None, None);
    assert!(!ws.engine.is_dirty());
    let score = ws.engine.document().score().clone();
    session.set_mixer(
        &score,
        None,
        &player::MixUpdate {
            metronome_db: Some(-6.0),
            ..Default::default()
        },
    );
    session.pause();
    session.save_settings();
    if let Some(changed) = session.take_changed() {
        ws.take_player_changes(&changed);
    }
    assert!(!ws.engine.is_dirty(), "nothing was changed");
    // A track's mixer values are the song's.
    session.set_mixer(
        &score,
        Some(0),
        &player::MixUpdate {
            volume_db: Some(-4.0),
            ..Default::default()
        },
    );
    let changed = session.take_changed().expect("the mixer changed");
    assert!(ws.take_player_changes(&changed));
    assert!(ws.engine.is_dirty());
}

#[test]
fn mixer_changes_are_not_undo_steps() {
    let mut ws = Workspace::demo(None);
    type_fret(&mut ws.engine, 3);
    let (mixer, blobs) = a_mixer(ws.engine.document().score());
    ws.engine.set_song_state(&mixer, blobs, false).unwrap();
    // Undo takes back the fret, not the mixer.
    let before = ws.engine.document().score().clone();
    let undo = Command {
        kind: CommandKind::Undo,
        voice: 0,
        string: 0,
        fret: 0,
        staff: before.tracks[0].staves[0].id,
        bar: before.master_bars[0].id,
        beat: before.tracks[0].staves[0].bars[0].voices[0].beats[0].id,
        note: None,
    };
    ws.engine.edit_command(&undo).unwrap();
    let after = ws.engine.document().score();
    assert_ne!(after.tracks, before.tracks);
    assert_eq!(after.mixer, mixer);
}

#[test]
fn the_old_settings_file_moves_into_the_song_once() {
    let dir = temp("migrate");
    let gp = dir.join("tabs.gp");
    std::fs::copy(gp_fixture(), &gp).unwrap();
    let bytes = std::fs::read(&gp).unwrap();
    let settings = dir.join("songs");
    std::fs::create_dir_all(&settings).unwrap();
    // The old file: master at -3 dB, one mix per track, a bypassed insert on the master.
    let key = player::SongKey {
        path: std::fs::canonicalize(&gp).unwrap().display().to_string(),
        hash: player::hash_bytes(&bytes),
    };
    let tracks = Workspace::open(&bytes, &gp, None)
        .unwrap()
        .engine
        .document()
        .score()
        .tracks
        .len();
    let mut text = format!(
        "taktloft-song 1\npath {}\nhash {:016x}\nmaster -3\n",
        key.path, key.hash
    );
    for _ in 0..tracks {
        text.push_str("track -6 0.5 1 0\n");
    }
    text.push_str("insert master 1 4c696d - 76737433 -\n");
    std::fs::write(player::saved::file_for(&settings, &key.path), text).unwrap();

    let mut ws = Workspace::open(&bytes, &gp, None).unwrap();
    let mut session = player::Session::new(None, Default::default());
    ws.open_in_player(&mut session, Some(&settings), None);
    let mixer = ws.engine.document().score().mixer.clone();
    assert_eq!(mixer.channel(None).unwrap().volume_db, -3.0);
    assert_eq!(mixer.chain(None).len(), 1);
    assert!(mixer.chain(None)[0].bypass);
    assert!(!ws.engine.is_dirty(), "a migration doesn't ask to save");
    assert_eq!(session.mixer(ws.engine.document().score()).master_db, -3.0);
    // Opening again in the same document doesn't migrate again: its settings are its own.
    let mut changed = mixer.clone();
    changed.channels[0].1.volume_db = -9.0;
    ws.engine
        .set_song_state(&changed, Vec::new(), false)
        .unwrap();
    ws.open_in_player(&mut session, Some(&settings), None);
    assert_eq!(ws.engine.document().score().mixer, changed);
    // A native song never reads the old files.
    let path = dir.join("tabs.tlft");
    ws.save_blocking(Some(&path)).unwrap();
    let mut native = Workspace::open(&std::fs::read(&path).unwrap(), &path, None).unwrap();
    native.open_in_player(&mut session, Some(&settings), None);
    assert_eq!(native.engine.document().score().mixer, changed);
    // Changes in the player go into the song.
    session.set_mixer(
        native.engine.document().score(),
        None,
        &player::MixUpdate {
            master_db: Some(-1.0),
            ..Default::default()
        },
    );
    let changes = session.take_changed().unwrap();
    assert!(native.take_player_changes(&changes));
    assert_eq!(
        native
            .engine
            .document()
            .score()
            .mixer
            .channel(None)
            .unwrap()
            .volume_db,
        -1.0
    );
    assert!(native.engine.is_dirty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Types a fret into the first bar of a new song.
pub(crate) fn type_into_blank(engine: &mut Engine, fret: u8) {
    use engine::edit::{CursorRef, EditCode, EditCommand};
    let score = engine.document().score();
    let cursor = CursorRef {
        staff: score.tracks[0].staves[0].id,
        bar: score.master_bars[0].id,
        voice: 0,
        beat: None,
        string: 0,
    };
    let command = EditCommand {
        a: fret,
        ..EditCommand::new(EditCode::SetFret, cursor)
    };
    engine.edit_v2(&command).unwrap();
}

pub(crate) fn ids(tabs: &Tabs, active: &Workspace) -> (Vec<String>, String) {
    let json: serde_json::Value = serde_json::from_str(&tabs.json(active)).unwrap();
    let songs = json["songs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap().to_string())
        .collect();
    (songs, json["active"].as_str().unwrap().to_string())
}

#[test]
fn tabs_open_switch_move_and_close_songs() {
    let dir = temp("tabs");
    let session = SessionDir::new(dir.join("session"));
    let gp = dir.join("tabs.gp");
    std::fs::copy(gp_fixture(), &gp).unwrap();

    // The untouched demo gives up its tab to the first song opened.
    let mut active = Workspace::demo(Some(&session));
    let demo_id = active.id().to_string();
    let mut tabs = Tabs::new(&active);
    let first = Workspace::open(&std::fs::read(&gp).unwrap(), &gp, Some(&session)).unwrap();
    let first_id = first.id().to_string();
    let replaced = tabs.add(&mut active, first).expect("the demo is replaced");
    assert_eq!(replaced.id(), demo_id);
    replaced.discard();
    assert_eq!(
        ids(&tabs, &active),
        (vec![first_id.clone()], first_id.clone())
    );
    assert_eq!(tabs.find_file(&active, &gp), Some(first_id.clone()));

    // A new song never takes a tab, and a changed song keeps its own: the new one opens after
    // the active one.
    type_fret(&mut active.engine, 1);
    let blank = Workspace::blank("Guitar", Some(&session));
    let blank_id = blank.id().to_string();
    assert!(tabs.add(&mut active, blank).is_none());
    let third = Workspace::blank("Bass", Some(&session));
    let third_id = third.id().to_string();
    assert!(tabs.switch(&mut active, &first_id));
    // Opened from the first tab: it goes between the first and the second.
    assert!(tabs.add(&mut active, third).is_none());
    assert_eq!(
        ids(&tabs, &active),
        (
            vec![first_id.clone(), third_id.clone(), blank_id.clone()],
            third_id.clone()
        )
    );
    assert_eq!(tabs.len(), 3);

    // The session knows the tabs, in order, and which is in front.
    let index = session.read();
    let listed: Vec<&str> = index.songs.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(listed, [&first_id, &third_id, &blank_id]);
    assert_eq!(index.active.as_deref(), Some(third_id.as_str()));

    // Each song keeps its own changes.
    assert!(tabs.switch(&mut active, &first_id));
    assert!(active.engine.is_dirty());
    assert!(tabs.switch(&mut active, &blank_id));
    assert!(!active.engine.is_dirty());
    assert!(!tabs.switch(&mut active, "nope"));

    assert!(tabs.move_to(&active, &blank_id, 0));
    assert_eq!(ids(&tabs, &active).0[0], blank_id);

    // Closing the active tab brings its right neighbour to the front, else its left one.
    let closed = tabs
        .close(&mut active, &blank_id, || unreachable!())
        .unwrap();
    assert!(closed.switched);
    assert_eq!(closed.song.id(), blank_id);
    closed.song.discard();
    assert_eq!(active.id(), first_id);
    let closed = tabs
        .close(&mut active, &third_id, || unreachable!())
        .unwrap();
    assert!(!closed.switched);
    closed.song.discard();
    assert_eq!(
        ids(&tabs, &active),
        (vec![first_id.clone()], first_id.clone())
    );

    // After the last tab there are none: the host holds the placeholder, which is no tab and
    // not in the session.
    let closed = tabs
        .close(&mut active, &first_id, || Workspace::blank("Guitar", None))
        .unwrap();
    assert!(closed.switched);
    closed.song.discard();
    assert_eq!(active.source(), &Source::New);
    assert!(tabs.is_empty());
    assert!(session.read().songs.is_empty());
    let json: serde_json::Value = serde_json::from_str(&tabs.json(&active)).unwrap();
    assert_eq!(json["active"], serde_json::Value::Null);
    assert_eq!(json["songs"].as_array().unwrap().len(), 0);
    assert!(tabs.song(&active, active.id()).is_none());

    // The next song takes the placeholder's place, whatever it is.
    let next = Workspace::blank("Guitar", Some(&session));
    let next_id = next.id().to_string();
    let placeholder = tabs.add(&mut active, next).expect("the placeholder");
    assert!(placeholder.session().is_none());
    placeholder.discard();
    assert_eq!(ids(&tabs, &active), (vec![next_id.clone()], next_id));
    assert_eq!(session.read().songs.len(), 1);
    drop(active);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn all_tabs_come_back_in_order_with_the_active_one() {
    let dir = temp("tabs-restore");
    let session = SessionDir::new(dir.join("session"));
    let song = dir.join("song.tlft");

    let mut active = Workspace::demo(Some(&session));
    active.save_blocking(Some(&song)).unwrap();
    let saved_id = active.id().to_string();
    let mut tabs = Tabs::new(&active);
    // A new song with a change, and an untouched new song.
    let mut edited = Workspace::blank("Guitar", Some(&session));
    type_into_blank(&mut edited.engine, 5);
    let edited_score = edited.engine.document().score().clone();
    let edited_id = edited.id().to_string();
    assert!(tabs.add(&mut active, edited).is_none());
    let empty = Workspace::blank("Guitar", Some(&session));
    let empty_id = empty.id().to_string();
    assert!(tabs.add(&mut active, empty).is_none());
    // Another new song next to the untouched one: both stay.
    let spare = Workspace::blank("Guitar", Some(&session));
    assert!(tabs.add(&mut active, spare).is_none());
    assert_eq!(tabs.len(), 4);
    let spare_id = active.id().to_string();
    let closed = tabs
        .close(&mut active, &spare_id, || unreachable!())
        .unwrap();
    closed.song.discard();
    assert!(tabs.switch(&mut active, &edited_id));
    active.flush();
    for parked in tabs.parked_mut() {
        parked.flush();
    }
    // The crash.
    drop(active);
    drop(tabs);

    let (restored, missing) = Workspace::restore(&session);
    assert!(missing.is_empty());
    let (active, tabs, from_journal) = Tabs::from_restored(restored).unwrap();
    assert_eq!(
        ids(&tabs, &active),
        (
            vec![saved_id.clone(), edited_id.clone(), empty_id.clone()],
            edited_id.clone()
        )
    );
    assert_eq!(from_journal, vec![false, true, false]);
    assert_eq!(active.source(), &Source::New);
    assert!(active.engine.is_dirty());
    assert_eq!(active.engine.document().score(), &edited_score);

    // Quitting: the unsaved new song was thrown away by the user, the empty one stays.
    active.close();
    tabs.close_all();
    let (restored, missing) = Workspace::restore(&session);
    assert!(missing.is_empty());
    let (active, tabs, _) = Tabs::from_restored(restored).unwrap();
    assert_eq!(
        ids(&tabs, &active).0,
        vec![saved_id.clone(), empty_id.clone()]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The start page: nothing is restored on its own. A song with unsaved changes that a crash left
/// stays on offer while other songs are opened (its journal is all there is of its work); the
/// clean ones don't (#667).
#[test]
fn the_last_session_waits_for_the_start_page() {
    let dir = temp("last-session");
    let session = SessionDir::new(dir.join("session"));
    let song = dir.join("kept.tlft");

    // The first run: a saved song and a new one with unsaved changes; then a crash.
    let mut active = Workspace::demo(Some(&session));
    active.save_blocking(Some(&song)).unwrap();
    let mut tabs = Tabs::new(&active);
    let mut edited = Workspace::blank("Guitar", Some(&session));
    type_into_blank(&mut edited.engine, 7);
    let edited_score = edited.engine.document().score().clone();
    let edited_id = edited.id().to_string();
    assert!(tabs.add(&mut active, edited).is_none());
    active.flush();
    drop(active);
    drop(tabs);

    // The second run starts on the start page and offers both songs.
    let session = SessionDir::new(dir.join("session"));
    let mut last = session.last_session();
    assert_eq!(last.len(), 2);
    let offered = last.songs(&session).songs;
    assert_eq!(offered[0].name, "kept.tlft");
    assert_eq!(offered[0].kind, LastSessionKind::File);
    assert!(!offered[0].unsaved);
    assert_eq!(offered[1].kind, LastSessionKind::New);
    assert!(offered[1].unsaved);
    let mut active = Workspace::blank("Guitar", None);
    let mut tabs = Tabs::empty();
    assert!(tabs.is_empty());
    // Nothing is opened yet: both stay in the session, as after a crash on the start page.
    assert_eq!(session.read().songs.len(), 2);

    // The user starts with the demo instead: the saved song is no longer the last session, the
    // one with unsaved changes stays.
    let demo = Workspace::demo(Some(&session));
    let demo_id = demo.id().to_string();
    tabs.add(&mut active, demo).unwrap().discard();
    let listed: Vec<String> = session.read().songs.into_iter().map(|s| s.id).collect();
    assert_eq!(listed, [demo_id.clone(), edited_id.clone()]);
    assert_eq!(last.len(), 1);
    assert_eq!(last.songs(&session).songs[0].kind, LastSessionKind::New);

    // Restoring later opens it after the demo and brings it to the front.
    let (restored, missing) = last.restore(&session);
    assert!(missing.is_empty());
    assert!(last.is_empty());
    assert!(tabs.add_restored(&mut active, restored).is_none());
    assert_eq!(
        ids(&tabs, &active),
        (vec![demo_id.clone(), edited_id.clone()], edited_id.clone())
    );
    assert!(active.engine.is_dirty());
    assert_eq!(active.engine.document().score(), &edited_score);
    let index = session.read();
    assert_eq!(index.songs.len(), 2);
    assert_eq!(index.active.as_deref(), Some(edited_id.as_str()));
    active.flush();
    for parked in tabs.parked_mut() {
        parked.flush();
    }
    drop(active);
    drop(tabs);

    // A third run restores straight from the start page: the placeholder is given back.
    let session = SessionDir::new(dir.join("session"));
    let mut last = session.last_session();
    assert_eq!(last.len(), 2);
    let mut active = Workspace::blank("Guitar", None);
    let mut tabs = Tabs::empty();
    let (restored, _) = last.restore(&session);
    let placeholder = tabs
        .add_restored(&mut active, restored)
        .expect("placeholder");
    assert!(placeholder.session().is_none());
    placeholder.discard();
    assert_eq!(tabs.len(), 2);
    assert_eq!(active.id(), edited_id);
    drop(active);
    drop(tabs);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_restart_mark_counts_for_an_hour() {
    let dir = temp("restart-mark");
    let session = SessionDir::new(dir.join("session"));
    assert!(!session.restart_marked());
    session.mark_restart();
    assert!(session.restart_marked());
    // One that a failed update left behind is no use long after.
    let hours_ago = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        - 2 * 60 * 60;
    std::fs::write(
        session.path().join("restart-after-update"),
        hours_ago.to_string(),
    )
    .unwrap();
    assert!(!session.restart_marked());
    std::fs::write(session.path().join("restart-after-update"), "no time").unwrap();
    assert!(!session.restart_marked());
    session.mark_restart();
    session.clear_restart_mark();
    assert!(!session.restart_marked());
    let _ = std::fs::remove_dir_all(&dir);
}

/// What an update restart relies on (#661): closing for it keeps the unsaved changes, with
/// the view, where a normal close (the user decided) deletes them.
#[test]
fn closing_for_a_restart_keeps_the_changes_and_a_normal_close_does_not() {
    let dir = temp("restart-close");
    let session = SessionDir::new(dir.join("session"));
    let song = dir.join("song.tlft");
    let mut ws = Workspace::demo(Some(&session));
    ws.save_blocking(Some(&song)).unwrap();
    type_fret(&mut ws.engine, 9);
    ws.set_view(serde_json::json!({"mode": "page", "zoom": 1.5}));
    let expected = ws.engine.document().score().clone();
    assert!(ws.engine.is_dirty());
    ws.close_keeping_changes();

    let (mut restored, missing) = Workspace::restore(&session);
    assert!(missing.is_empty());
    let r = restored.remove(0);
    assert!(r.from_journal);
    assert!(r.workspace.engine.is_dirty());
    assert_eq!(r.workspace.engine.document().score(), &expected);
    assert_eq!(
        r.workspace.view_state(),
        Some(&serde_json::json!({"mode": "page", "zoom": 1.5}))
    );

    // A song without changes closes as always: the file is what comes back.
    let mut ws = r.workspace;
    ws.save_blocking(None).unwrap();
    ws.close_keeping_changes();
    let (mut restored, _) = Workspace::restore(&session);
    let r = restored.remove(0);
    assert!(!r.from_journal);
    assert_eq!(r.workspace.engine.document().score(), &expected);

    // A normal close of a changed song throws the changes away.
    let mut ws = r.workspace;
    type_fret(&mut ws.engine, 4);
    ws.flush();
    ws.close();
    let (mut restored, _) = Workspace::restore(&session);
    let r = restored.remove(0);
    assert!(!r.from_journal);
    assert_eq!(r.workspace.engine.document().score(), &expected);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A start reads the restart mark of an update once (#661): the songs come back by themselves
/// at that start or not at all, so a file given at start, or a window closed without restoring,
/// doesn't make a later start restore on its own.
#[test]
fn a_start_uses_up_the_restart_mark() {
    let dir = temp("restart-mark-used");
    let session = SessionDir::new(dir.join("session"));
    let mut ws = Workspace::demo(Some(&session));
    type_fret(&mut ws.engine, 9);
    ws.close_keeping_changes();
    session.mark_restart();

    let mut last = session.last_session();
    assert!(!session.restart_marked());
    assert!(last.songs(&session).after_update);
    // Not restored at that start: the next one offers the songs on the start page.
    let next = SessionDir::new(dir.join("session")).last_session();
    assert!(!next.songs(&session).after_update);
    assert_eq!(next.len(), 1);
    // Restored: nothing is left to restore automatically.
    let (restored, _) = last.restore(&session);
    assert_eq!(restored.len(), 1);
    assert!(!last.songs(&session).after_update);
    // With nothing to bring back there is nothing to do by itself either.
    let session2 = SessionDir::new(dir.join("empty"));
    session2.mark_restart();
    assert!(!session2.last_session().songs(&session2).after_update);
    let _ = std::fs::remove_dir_all(&dir);
}

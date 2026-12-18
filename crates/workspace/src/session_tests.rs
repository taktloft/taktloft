// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the session holds (#667): exactly the songs that were open when the last run ended or
//! crashed, never the songs of many runs; and after a crash every open song comes back with its
//! unsaved changes.

use super::*;
use crate::tests::{ids, temp, type_fret, type_into_blank};

/// A saved Taktloft file `name` in `dir` (made without a session).
fn song_file(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    let mut song = Workspace::demo(None);
    song.save_blocking(Some(&path)).unwrap();
    song.close();
    path
}

/// The names the start page offers at a start.
fn offered(last: &LastSession, session: &SessionDir) -> Vec<String> {
    last.songs(session)
        .songs
        .into_iter()
        .map(|s| s.name)
        .collect()
}

/// One run of the app: starts (reading the last session), opens `files` the way the start page
/// does, and ends. Returns what the start offered. `crash` drops the songs instead of closing
/// them.
fn run(dir: &Path, files: &[PathBuf], crash: bool) -> Vec<String> {
    let session = SessionDir::new(dir.join("session"));
    let last = session.last_session();
    let shown = offered(&last, &session);
    let mut active = Workspace::blank("Guitar", None);
    let mut tabs = Tabs::empty();
    for file in files {
        let song = Workspace::open(&std::fs::read(file).unwrap(), file, Some(&session)).unwrap();
        if let Some(old) = tabs.add(&mut active, song) {
            old.discard();
        }
    }
    if crash {
        active.flush();
        drop(active);
        drop(tabs);
    } else {
        active.close();
        tabs.close_all();
        session.settle();
    }
    shown
}

/// Quit with some tabs open, start again: exactly those are offered. Run after run without ever
/// restoring, the session never holds more than the last run's tabs.
#[test]
fn the_session_does_not_collect_songs_over_many_runs() {
    let dir = temp("collect");
    let files: Vec<PathBuf> = (0..6)
        .map(|n| song_file(&dir, &format!("song-{n}.tlft")))
        .collect();

    assert_eq!(run(&dir, &files[0..2], false), Vec::<String>::new());
    for n in 1..5 {
        // Each run is offered the two songs of the one before, opens two others and quits.
        let before = [format!("song-{}.tlft", n - 1), format!("song-{n}.tlft")];
        let shown = run(&dir, &files[n..n + 2], false);
        assert_eq!(shown[..], before[..], "run {n}");
        let index = SessionDir::new(dir.join("session")).read();
        assert_eq!(index.songs.len(), 2, "run {n}: {:?}", index.songs);
    }
    // A run that opens nothing and ends on the start page leaves nothing to offer.
    assert_eq!(run(&dir, &[], false).len(), 2);
    assert_eq!(run(&dir, &[], false), Vec::<String>::new());
    assert!(SessionDir::new(dir.join("session")).read().songs.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Closing the tabs by hand, then quitting, leaves no session to restore.
#[test]
fn songs_closed_by_hand_are_not_offered_again() {
    let dir = temp("closed-by-hand");
    let a = song_file(&dir, "a.tlft");
    let b = song_file(&dir, "b.tlft");

    // Two tabs, closed one after the other, then quit on the start page.
    let session = SessionDir::new(dir.join("session"));
    let _ = session.last_session();
    let mut active = Workspace::blank("Guitar", None);
    let mut tabs = Tabs::empty();
    for file in [&a, &b] {
        let song = Workspace::open(&std::fs::read(file).unwrap(), file, Some(&session)).unwrap();
        if let Some(old) = tabs.add(&mut active, song) {
            old.discard();
        }
    }
    let first = ids(&tabs, &active).0[0].clone();
    tabs.close(&mut active, &first, || Workspace::blank("Guitar", None))
        .unwrap()
        .song
        .discard();
    let second = active.id().to_string();
    let closed = tabs
        .close(&mut active, &second, || Workspace::blank("Guitar", None))
        .unwrap();
    closed.song.discard();
    assert!(tabs.is_empty());
    active.close();
    tabs.close_all();
    session.settle();

    assert_eq!(run(&dir, &[], false), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A crash on the start page, before anything was opened, loses nothing: the next start offers
/// the same tabs again. Only a normal end of such a run drops the offer.
#[test]
fn a_crash_after_a_crash_brings_back_the_same_tabs() {
    let dir = temp("crash-crash");
    let files = [song_file(&dir, "a.tlft"), song_file(&dir, "b.tlft")];
    let names = vec!["a.tlft".to_string(), "b.tlft".to_string()];

    run(&dir, &files, true);
    assert_eq!(run(&dir, &[], true), names);
    assert_eq!(run(&dir, &[], true), names);
    // Opening another song replaces the offer (these songs have no unsaved changes) ...
    let c = song_file(&dir, "c.tlft");
    assert_eq!(run(&dir, std::slice::from_ref(&c), true), names);
    assert_eq!(run(&dir, &[], true), vec!["c.tlft".to_string()]);
    // ... and so does a normal end.
    assert_eq!(run(&dir, &[], false), vec!["c.tlft".to_string()]);
    assert_eq!(run(&dir, &[], false), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Three songs open, with unsaved changes in some or all of them; the program crashes; the next
/// start restores the same tabs in the same order, the same song in front, each with its
/// changes, and the view it had.
#[test]
fn every_tab_comes_back_with_its_changes_after_a_crash() {
    let dir = temp("crash-tabs");
    let session = SessionDir::new(dir.join("session"));
    let file = song_file(&dir, "saved.tlft");

    // A saved song, changed after it was opened; a new one with changes; the demo, unchanged.
    let mut active =
        Workspace::open(&std::fs::read(&file).unwrap(), &file, Some(&session)).unwrap();
    type_fret(&mut active.engine, 9);
    active.set_view(serde_json::json!({"mode": "page", "zoom": 1.5}));
    let mut tabs = Tabs::new(&active);
    let mut edited = Workspace::blank("Guitar", Some(&session));
    type_into_blank(&mut edited.engine, 7);
    let edited_score = edited.engine.document().score().clone();
    assert!(tabs.add(&mut active, edited).is_none());
    let demo = Workspace::demo(Some(&session));
    assert!(tabs.add(&mut active, demo).is_none());
    // The user goes back to the saved song, which is in front when the program crashes.
    let (order, _) = ids(&tabs, &active);
    assert!(tabs.switch(&mut active, &order[0]));
    let saved_score = active.engine.document().score().clone();
    active.flush();
    for parked in tabs.parked_mut() {
        parked.flush();
    }
    drop(active);
    drop(tabs);

    // The next start.
    let session = SessionDir::new(dir.join("session"));
    let mut last = session.last_session();
    let offered = last.songs(&session).songs;
    assert_eq!(
        offered.iter().map(|s| s.unsaved).collect::<Vec<_>>(),
        [true, true, false]
    );
    let (restored, missing) = last.restore(&session);
    assert!(missing.is_empty());
    let (active, mut tabs, from_journal) = Tabs::from_restored(restored).unwrap();
    assert_eq!(from_journal, [true, true, false]);
    assert_eq!(ids(&tabs, &active), (order.clone(), order[0].clone()));
    assert!(active.engine.is_dirty());
    assert_eq!(active.engine.document().score(), &saved_score);
    assert_eq!(
        active.view_state(),
        Some(&serde_json::json!({"mode": "page", "zoom": 1.5}))
    );
    let parked: Vec<(bool, model::Score)> = tabs
        .parked_mut()
        .map(|ws| (ws.engine.is_dirty(), ws.engine.document().score().clone()))
        .collect();
    assert_eq!(parked.len(), 2);
    assert!(parked[0].0, "the new song keeps its changes");
    assert_eq!(parked[0].1, edited_score);
    assert!(!parked[1].0, "the demo had none");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A song of the offer whose file is gone leaves the session and is reported; the rest comes
/// back.
#[test]
fn an_offered_song_whose_file_is_gone_is_reported() {
    let dir = temp("offer-missing");
    let files = [song_file(&dir, "gone.tlft"), song_file(&dir, "here.tlft")];
    run(&dir, &files, false);
    std::fs::remove_file(&files[0]).unwrap();
    let session = SessionDir::new(dir.join("session"));
    let mut last = session.last_session();
    let (restored, missing) = last.restore(&session);
    assert_eq!(missing, ["gone.tlft"]);
    assert_eq!(restored.len(), 1);
    assert_eq!(session.read().songs.len(), 1);
    drop(restored);
    let _ = std::fs::remove_dir_all(&dir);
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The session: the mix and the plugin state it takes from the song and saves with it.

use super::*;

#[test]
fn a_session_takes_the_mix_from_the_song() {
    let score = score("gp5/repeat-close.gp5");
    let mut first = Session::new(None, Default::default());
    first.open_song(&score, None);
    assert!(first.take_changed().is_none());
    first.set_mixer(
        &score,
        Some(0),
        &MixUpdate {
            volume_db: Some(-9.0),
            mute: Some(true),
            ..MixUpdate::default()
        },
    );
    first.set_mixer(
        &score,
        None,
        &MixUpdate {
            master_db: Some(-2.0),
            ..MixUpdate::default()
        },
    );
    let saved = first.mixer(&score);
    let changed = first.take_changed().expect("the settings changed");
    assert!(first.take_changed().is_none());
    // The song holds them: the next session opens it with the same mix.
    let song = with_settings(&score, &changed);
    let mut second = Session::new(None, Default::default());
    second.open_song(&song, saved::from_mixer(&song, &|_| None));
    assert_eq!(second.mixer(&song), saved);
    assert_eq!(saved.tracks[0].volume_db, -9.0);
    // A song without settings starts from what its file says.
    let mut plain = Session::new(None, Default::default());
    plain.open_song(&score, saved::from_mixer(&score, &|_| None));
    assert_eq!(plain.mixer(&score), initial_mix(&score));
    // Channels of tracks that are gone are dropped, the others kept by ID.
    let mut fewer = song.clone();
    fewer.tracks.remove(0);
    let mut third = Session::new(None, Default::default());
    third.open_song(&fewer, saved::from_mixer(&fewer, &|_| None));
    assert_eq!(third.mixer(&fewer).tracks.len(), fewer.tracks.len());
    assert_eq!(third.mixer(&fewer).master_db, -2.0);
}

#[test]
fn the_metronome_level_is_not_a_change_to_the_song() {
    let score = score("gp5/repeat-close.gp5");
    let mut session = Session::new(None, Default::default());
    session.open_song(&score, None);
    assert!(session.take_changed().is_none());
    session.set_mixer(
        &score,
        None,
        &MixUpdate {
            metronome_db: Some(-6.0),
            ..MixUpdate::default()
        },
    );
    assert!(session.take_changed().is_none(), "the song stays clean");
    // The level is kept all the same.
    assert_eq!(session.mixer(&score).metronome_db, -6.0);
    // Noting the settings again, as leaving the song does, is no change either.
    session.save_settings();
    assert!(session.take_changed().is_none());
    // A track's mixer values are the song's.
    session.set_mixer(
        &score,
        Some(0),
        &MixUpdate {
            volume_db: Some(-3.0),
            ..MixUpdate::default()
        },
    );
    assert!(session.take_changed().is_some());
}

#[test]
fn the_old_settings_file_is_read_and_becomes_a_mixer() {
    let score = score("gp5/repeat-close.gp5");
    let dir = temp_dir("migrate");
    let key = SongKey {
        path: "song.gp5".into(),
        hash: 7,
    };
    let old = SavedSong {
        mix: Some(MixState {
            tracks: initial_mix(&score).tracks,
            master_db: -3.0,
            metronome_db: 0.0,
        }),
        inserts: vec![SavedInsert {
            id: 0,
            track: audio::MASTER,
            name: "Limiter".into(),
            key: "vst3:AABB:00000001".into(),
            bypass: true,
            state: Some(vec![1, 2, 3]),
            amp: None,
        }],
        amp_chains: Vec::new(),
        routing: Default::default(),
        sounds: vec![SavedSound {
            track: 0,
            choice: SoundChoice::SoundFont,
            name: String::new(),
            state: None,
        }],
    };
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(saved::file_for(&dir, &key.path), old.to_text(&key)).unwrap();
    // Found for the same file content only.
    assert!(
        saved::load(
            &dir,
            &SongKey {
                hash: 8,
                ..key.clone()
            }
        )
        .is_none()
    );
    let loaded = saved::load(&dir, &key).expect("the old file is read");
    let (mixer, blobs) = saved::to_mixer(&score, &loaded);
    assert_eq!(blobs.len(), 1);
    assert_eq!(
        mixer.chain(None)[0].state,
        Some(saved::hash_state(&[1, 2, 3]))
    );
    assert_eq!(mixer.sound(score.tracks[0].id).unwrap().kind, "soundfont");
    // And back: the song's settings equal the old file's.
    let mut song = score.clone();
    song.mixer = mixer;
    let state = blobs[0].clone();
    let back = saved::from_mixer(&song, &|h| (h == &state.0).then(|| state.1.clone())).unwrap();
    let mut expected = old.clone();
    expected.mix.as_mut().unwrap().metronome_db = 0.0;
    // The master's chain is written in the current version.
    expected.amp_chains = vec![audio::MASTER];
    assert_eq!(back, expected);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_plugins_state_is_saved_and_restored_in_both_formats() {
    use plugins::{Format, Kind};
    // Tests run in-process. Never load arbitrary system plugins or their license
    // dialogs from the test runner. Opt in with a directory of known fixtures.
    if std::env::var_os("TAKTLOFT_PLUGIN_PATH_ONLY").is_none() {
        return;
    }
    let (found, _) = plugins::scan(&[]);
    for format in [Format::Clap, Format::Vst3] {
        let Some(info) = found
            .iter()
            .find(|p| p.format == format && p.kind == Kind::Effect)
        else {
            continue;
        };
        let mut inserts = Inserts::new();
        let insert = inserts.load(0, 0, info, 48_000, 0).unwrap();
        let id = insert.id;
        inserts.park(insert);
        let saved = inserts.export();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].key, plugin_key(info));
        let state = saved[0].state.clone().expect("the plugin has a state");
        assert!(!state.is_empty());
        assert!(
            inserts.load_state(id, &state),
            "{format:?} takes its own state"
        );
        // Garbage is refused rather than crashing the plugin host.
        let _ = inserts.load_state(id, &[1, 2, 3]);
        inserts.clear();
    }
}

/// The Add Track dialog names the amp's preset (#484): one the amp doesn't have is refused,
/// before anything is added.
#[test]
fn a_new_amp_insert_needs_a_preset_the_amp_has() {
    let score = score("gp/notes.gp");
    let mut session = Session::new(None, Default::default());
    session.open_song(&score, None);
    let error = session
        .add_insert(&score, Some(0), None, crate::AMP_KEY, Some("fuzz"))
        .unwrap_err();
    assert!(error.contains("no amp preset"), "{error}");
}

/// An undo that takes back a change of instrument gives the song's sound and amp back to the
/// player (#523): the amp that was removed comes back with its settings, and the sound the
/// song chose is chosen again. Redo takes them away again.
#[test]
fn the_player_follows_the_song_when_an_undo_brings_back_the_sound_and_the_amp() {
    // The IDs of amps have this bit.
    const AMP_ID: u64 = (1 << 52) + 7;
    let mut score = score("gp/notes.gp");
    let track = score.tracks[0].id;
    let amp = model::AmpSpec {
        preset: "crunch".into(),
        gain: 7.0,
        volume_db: 0.0,
        bass: 5.0,
        middle: 5.0,
        treble: 5.0,
    };
    let with_amp = model::Mixer {
        chains: vec![(
            Some(track),
            vec![model::InsertSpec {
                id: AMP_ID,
                plugin_key: crate::AMP_KEY.into(),
                name: "Taktloft Amp".into(),
                bypass: false,
                state: None,
                amp: Some(amp.clone()),
            }],
        )],
        sounds: vec![(
            track,
            model::SoundSpec {
                kind: "soundfont".into(),
                plugin_key: String::new(),
                name: String::new(),
                state: None,
            },
        )],
        ..model::Mixer::default()
    };
    let without = model::Mixer {
        chains: vec![(Some(track), Vec::new())],
        ..model::Mixer::default()
    };
    // The amps on the track, as the Effects tab lists them.
    let amps = |session: &mut Session, score: &model::Score| -> Vec<serde_json::Value> {
        let json: serde_json::Value = serde_json::from_str(&session.inserts_json(score)).unwrap();
        json["tracks"][0]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| !i["amp"].is_null())
            .map(|i| i["amp"].clone())
            .collect()
    };

    let sync = |session: &mut Session, score: &model::Score| {
        let saved = crate::saved::from_mixer(score, &|_| None);
        session.sync_mixer(score, saved, &[Some(score.tracks[0].id)], &[])
    };

    // The song has the amp and the sound; the session opens on them.
    score.mixer = with_amp.clone();
    // The amp is part of the audio graph, which needs the SoundFont.
    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/desktop/sounds/MuseScore_General.sf3");
    if !font.exists() {
        eprintln!("skipped: no SoundFont at {}", font.display());
        return;
    }
    let mut session = Session::new(Some(font), Default::default());
    session.open_song(&score, crate::saved::from_mixer(&score, &|_| None));
    assert_eq!(amps(&mut session, &score).len(), 1);
    assert_eq!(session.sound_choices()[0], SoundChoice::SoundFont);

    // The change of instrument took both away; the player followed (redo).
    score.mixer = without;
    assert!(session.sync_sounds(&score, &|_| None, &[score.tracks[0].id]));
    assert!(sync(&mut session, &score));
    assert!(amps(&mut session, &score).is_empty());
    assert_eq!(
        session.sound_choices().first().cloned().unwrap_or_default(),
        SoundChoice::Auto
    );

    // Undo: both are back, the amp with its knobs.
    score.mixer = with_amp;
    assert!(session.sync_sounds(&score, &|_| None, &[score.tracks[0].id]));
    assert!(sync(&mut session, &score));
    let back = amps(&mut session, &score);
    assert_eq!(back.len(), 1);
    assert_eq!(session.sound_choices()[0], SoundChoice::SoundFont);
    assert_eq!(back[0]["preset"], "crunch");
    assert_eq!(back[0]["gain"].as_f64().unwrap(), 7.0);
    let listed: serde_json::Value = serde_json::from_str(&session.inserts_json(&score)).unwrap();
    assert_eq!(
        listed["tracks"][0][0]["id"], AMP_ID,
        "the song names it by this"
    );
    // Nothing differs now: nothing to do.
    assert!(!session.sync_sounds(&score, &|_| None, &[score.tracks[0].id]));
    assert!(!sync(&mut session, &score));
}

// ---- Tracks that change places keep their settings (#579) ------------------------------------

/// A song of four tracks (the one the other tests use for a mix), with distinct settings on
/// each: volumes -3, -6, -9, -12, and the SoundFont chosen for the third.
fn four_tracks() -> (Session, Score) {
    let mut score = score("gp5/repeat-close.gp5");
    while score.tracks.len() < 4 {
        let mut copy = score.tracks[0].clone();
        copy.id = model::Id {
            origin: 9,
            counter: 1000 + score.tracks.len() as u32,
        };
        for staff in &mut copy.staves {
            staff.id = model::Id {
                origin: 9,
                counter: 2000 + score.tracks.len() as u32,
            };
            staff.bars.clear();
        }
        score.tracks.push(copy);
    }
    let mut session = Session::new(None, Default::default());
    session.open_song(&score, None);
    for track in 0..4 {
        session.set_mixer(
            &score,
            Some(track),
            &MixUpdate {
                volume_db: Some(-3.0 * (track as f32 + 1.0)),
                ..MixUpdate::default()
            },
        );
    }
    session
        .set_track_sound(&score, 2, SoundChoice::SoundFont)
        .unwrap();
    (session, score)
}

fn volumes(session: &mut Session, score: &Score) -> Vec<f32> {
    session
        .mixer(score)
        .tracks
        .iter()
        .map(|t| t.volume_db)
        .collect()
}

#[test]
fn a_moved_track_keeps_its_mix_and_sound() {
    let (mut session, score) = four_tracks();
    let mut moved = score.clone();
    moved.tracks.swap(0, 1);
    assert!(session.tracks_changed(&moved.tracks.iter().map(|t| t.id).collect::<Vec<_>>()));
    assert!(session.follow_tracks(&moved, None));
    assert_eq!(volumes(&mut session, &moved), [-6.0, -3.0, -9.0, -12.0]);
    assert_eq!(session.sound_choices()[2], SoundChoice::SoundFont);
    // Moving the track with the sound: the sound goes with it.
    let mut again = moved.clone();
    again.tracks.swap(2, 0);
    assert!(session.follow_tracks(&again, None));
    assert_eq!(volumes(&mut session, &again), [-9.0, -3.0, -6.0, -12.0]);
    assert_eq!(session.sound_choices()[0], SoundChoice::SoundFont);
    assert!(
        session.sound_choices()[1..]
            .iter()
            .all(|c| *c == SoundChoice::Auto)
    );
    // Nothing moved: nothing to do.
    assert!(!session.follow_tracks(&again, None));
    // What the song is to hold is in the new order: the document gets it by ID.
    let changed = session.take_changed().expect("the settings changed");
    let song = with_settings(&again, &changed);
    let saved = saved::from_mixer(&song, &|_| None).unwrap();
    assert_eq!(
        saved
            .mix
            .unwrap()
            .tracks
            .iter()
            .map(|t| t.volume_db)
            .collect::<Vec<_>>(),
        [-9.0, -3.0, -6.0, -12.0]
    );
    assert_eq!(saved.sounds.len(), 1);
    assert_eq!(saved.sounds[0].track, 0);
}

#[test]
fn a_track_added_above_others_leaves_theirs_where_they_are() {
    let (mut session, score) = four_tracks();
    let mut above = score.clone();
    let mut new = score.tracks[0].clone();
    new.id = model::Id {
        origin: 9,
        counter: 5000,
    };
    for staff in &mut new.staves {
        staff.id = model::Id {
            origin: 9,
            counter: 5001,
        };
    }
    above.tracks.insert(0, new);
    assert!(session.follow_tracks(&above, None));
    let volumes = volumes(&mut session, &above);
    assert_eq!(volumes.len(), 5);
    // The new track starts from its file; the others keep theirs.
    assert_eq!(volumes[1..], [-3.0, -6.0, -9.0, -12.0]);
    assert_eq!(session.sound_choices()[3], SoundChoice::SoundFont);
    assert_eq!(session.sound_choices()[2], SoundChoice::Auto);
}

#[test]
fn a_removed_track_comes_back_with_what_the_song_holds_for_it() {
    let (mut session, score) = four_tracks();
    // The song holds what the player has so far (the host writes it after each change).
    let changed = session.take_changed().expect("the settings changed");
    let song = with_settings(&score, &changed);
    let mut fewer = song.clone();
    fewer.tracks.remove(1);
    assert!(session.follow_tracks(&fewer, saved::from_mixer(&fewer, &|_| None)));
    assert_eq!(volumes(&mut session, &fewer), [-3.0, -9.0, -12.0]);
    assert_eq!(session.sound_choices()[1], SoundChoice::SoundFont);
    // Undo: the track is back at its place, with its volume from the document.
    assert!(session.follow_tracks(&song, saved::from_mixer(&song, &|_| None)));
    assert_eq!(volumes(&mut session, &song), [-3.0, -6.0, -9.0, -12.0]);
    assert_eq!(session.sound_choices()[2], SoundChoice::SoundFont);
}

#[test]
fn bus_chains_and_routing_survive_native_song_roundtrip() {
    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/desktop/sounds/MuseScore_General.sf3");
    if !font.exists() {
        return;
    }
    let mut score = engine::demo::score();
    let mut s = Session::new(Some(font), Default::default());
    s.open_song(&score, None);
    let links = serde_json::json!({
        "styles":[{"id":0,"color":"#6c70ad","notes":true},{"id":3,"notes":false,"collapsed":false}],
        "drums":[{"track":3,"key":38,"db":-9.0,"mute":false,"solo":true}],
        "inputs":[{"id":0,"db":2.5,"invert":true},{"id":999999,"db":-3.0,"invert":false}],
        "buses":[{"id":1000000,"name":"Kit","pan":0.0,"db":-3.0,"mute":false},
        {"id":1000001,"name":"FX","fx":true,"pan":0.0,"db":0.0,"mute":false}],
        "sends":[{"from":0,"to":1000000,"key":null,"db":0.0,"group":true},
        {"from":1000000,"to":1000001,"key":null,"db":-4.0,"group":false,"pre":true}]
    });
    // A song saved with the drum timing that a version had: it opens, plays without it, and
    // the next save leaves it out (#695).
    let mut old = links.clone();
    old["grooves"] = serde_json::json!([{"track":0,"grid":16,"quantize":15.0,"swing":0.0,
        "unit":8,"random":0.0,"nudge":3.0,"human":0.0}]);
    s.set_routing(&score, &old.to_string()).unwrap();
    s.add_insert(&score, Some(1000000), None, crate::AMP_KEY, Some("clean"))
        .unwrap();
    let (mixer, blobs) = crate::saved::to_mixer(&score, &s.full_state());
    score.mixer = mixer;
    let song = crate::saved::from_mixer(&score, &|h| {
        blobs.iter().find(|x| &x.0 == h).map(|x| x.1.clone())
    });
    s.open_song(&score, song);
    let data: serde_json::Value = serde_json::from_str(&s.inserts_json(&score)).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(data["routing"].as_str().unwrap()).unwrap(),
        links
    );
    assert_eq!(data["buses"][0].as_array().unwrap().len(), 1);
    let chain = s.export_chain(Some(1000000)).unwrap();
    let src = data["buses"][0][0]["id"].as_u64().unwrap();
    s.copy_insert(&score, src, Some(1000001), 0).unwrap();
    assert_eq!(s.export_chain(Some(1000000)).unwrap(), chain);
    assert_eq!(s.export_chain(Some(1000001)).unwrap(), chain);
    let mut broken: serde_json::Value = serde_json::from_str(&chain).unwrap();
    let mut bad = broken["inserts"][0].clone();
    bad["key"] = "absent".into();
    broken["inserts"].as_array_mut().unwrap().push(bad);
    assert!(
        s.append_chain(&score, Some(1000001), &broken.to_string())
            .is_err()
    );
    assert_eq!(s.export_chain(Some(1000001)).unwrap(), chain);
}

#[test]
fn exclusive_solo_replaces_even_an_already_selected_channel() {
    let score = engine::demo::score();
    let mut session = Session::new(None, Default::default());
    session.open_song(&score, None);
    for i in 0..3 {
        session.set_mixer(
            &score,
            Some(i),
            &MixUpdate {
                solo: Some(i < 2),
                volume_db: (i == 1).then_some(-6.),
                mute: Some(i == 2),
                ..Default::default()
            },
        );
    }
    session.solo_only(&score, 1).unwrap();
    session.solo_only(&score, 1).unwrap();
    assert!(session.solo_only(&score, audio::BUS_BASE).is_err());
    let tracks = &session.mixer(&score).tracks;
    assert!(tracks.iter().enumerate().all(|(i, t)| t.solo == (i == 1)));
    assert_eq!(tracks[1].volume_db, -6.);
    assert!(tracks[2].mute);
}

fn volume(db: f32) -> MixUpdate {
    MixUpdate {
        volume_db: Some(db),
        ..MixUpdate::default()
    }
}

/// #848: the host asks for the mixer after an edit, before the player follows the tracks.
#[test]
fn reading_the_mixer_before_the_tracks_are_followed_keeps_it() {
    let (_, score) = four_tracks();
    let mut fewer = score.clone();
    fewer.tracks.remove(1);
    let mut moved = score.clone();
    moved.tracks.swap(0, 3);
    let mut more = score.clone();
    let mut new = score.tracks[0].clone();
    new.id.counter += 7000;
    more.tracks.insert(1, new.clone());
    let own = initial_mix(&more).tracks[1].volume_db;
    for (edited, want) in [
        (&fewer, vec![-3.0, -9.0, -12.0]),
        (&moved, vec![-12.0, -6.0, -9.0, -3.0]),
        (&more, vec![-3.0, own, -6.0, -9.0, -12.0]),
    ] {
        let (mut session, _) = four_tracks();
        assert_eq!(volumes(&mut session, edited), want);
        // A copy of the song from before the edit has its tracks' settings too.
        assert_eq!(volumes(&mut session, &score), [-3.0, -6.0, -9.0, -12.0]);
        assert!(session.follow_tracks(edited, None));
        assert_eq!(volumes(&mut session, edited), want);
        assert_eq!(
            volumes(&mut session, &score)[2..],
            [-9.0, -12.0],
            "a late reader with the old order"
        );
        assert_eq!(volumes(&mut session, edited), want);
    }
}

#[test]
fn a_mixer_change_before_the_tracks_are_followed_reaches_its_track() {
    let (mut session, score) = four_tracks();
    session.take_changed();
    let mut edited = score.clone();
    edited.tracks.swap(0, 3);
    let mut new = score.tracks[0].clone();
    new.id.counter += 7000;
    edited.tracks.insert(0, new);
    // Now: new, 4th, 2nd, 3rd, 1st.
    let with_master = |db| MixUpdate {
        master_db: Some(db),
        ..volume(-20.0)
    };
    session.set_mixer(&edited, Some(0), &with_master(-1.0));
    session.set_mixer(&edited, Some(1), &volume(-21.0));
    session.set_mixer(
        &edited,
        None,
        &MixUpdate {
            volume_db: None,
            ..with_master(-2.0)
        },
    );
    session.set_mixer(&edited, Some(9), &volume(-22.0));
    let want = [-20.0, -21.0, -6.0, -9.0, -3.0];
    assert_eq!(volumes(&mut session, &edited), want);
    assert_eq!(
        volumes(&mut session, &score),
        [-3.0, -6.0, -9.0, -21.0],
        "the player still has the old order"
    );
    assert!(session.follow_tracks(&edited, None));
    assert_eq!(volumes(&mut session, &edited), want);
    assert_eq!(session.mixer(&edited).master_db, -2.0, "the later one");
    let changed = session.take_changed().expect("the song is told");
    assert_eq!(changed.mix.unwrap().tracks[1].volume_db, -21.0);
}

#[test]
fn an_exclusive_solo_before_the_tracks_are_followed_reaches_its_track() {
    let (mut session, score) = four_tracks();
    session.solo_only(&score, 1).unwrap();
    let mut moved = score.clone();
    moved.tracks.swap(0, 3);
    session.solo_only(&moved, 0).unwrap();
    let mut solos = |of: &Score| -> Vec<bool> {
        session.follow_tracks(of, None);
        session.mixer(of).tracks.iter().map(|t| t.solo).collect()
    };
    assert_eq!(solos(&moved), [true, false, false, false]);
    assert_eq!(solos(&score), [false, false, false, true]);
}

#[test]
fn the_undo_of_a_removal_gives_the_track_its_mix_back_after_a_read() {
    let (mut session, score) = four_tracks();
    let changed = session.take_changed().expect("the settings changed");
    let song = with_settings(&score, &changed);
    let mut fewer = song.clone();
    fewer.tracks.remove(1);
    session.follow_tracks(&fewer, saved::from_mixer(&fewer, &|_| None));
    // The track is back in the song, and the player is asked before it knows.
    let volumes_now = volumes(&mut session, &song);
    assert_eq!(
        [volumes_now[0], volumes_now[2], volumes_now[3]],
        [-3.0, -9.0, -12.0]
    );
    session.set_mixer(
        &song,
        Some(1),
        &MixUpdate {
            pan: Some(0.5),
            ..MixUpdate::default()
        },
    );
    session.follow_tracks(&song, saved::from_mixer(&song, &|_| None));
    assert_eq!(volumes(&mut session, &song), [-3.0, -6.0, -9.0, -12.0]);
    assert_eq!(session.mixer(&song).tracks[1].pan, 0.5);
}

#[test]
fn a_mixer_change_before_the_first_one_starts_from_the_file() {
    let (_, score) = four_tracks();
    let mut session = Session::new(None, Default::default());
    session.open_song(&score, None);
    let mut edited = score.clone();
    edited.tracks[1].instrument.gp_sound.mixer_volume = Some(0.5);
    edited.tracks.remove(0);
    let from_file = initial_mix(&edited).tracks[0].volume_db;
    session.set_mixer(&edited, Some(1), &volume(-20.0));
    assert_eq!(volumes(&mut session, &edited)[..2], [from_file, -20.0]);
    session.follow_tracks(&edited, None);
    assert_eq!(volumes(&mut session, &edited)[..2], [from_file, -20.0]);
}

#[test]
fn settings_that_could_not_be_written_are_told_again() {
    let (mut session, score) = four_tracks();
    let changed = session.take_changed().expect("the settings changed");
    assert!(session.take_changed().is_none());
    assert_eq!(session.known_tracks().len(), 4);
    session.untold();
    assert_eq!(session.take_changed(), Some(changed));
    // Untold ones are told in the new order, also if they look the same by position.
    for track in 0..4 {
        session.set_mixer(&score, Some(track), &volume(-5.0));
    }
    let mut moved = score.clone();
    moved.tracks.swap(0, 1);
    session.follow_tracks(&moved, None);
    let changed = session.take_changed().expect("told after following");
    assert!(
        changed
            .mix
            .unwrap()
            .tracks
            .iter()
            .all(|t| t.volume_db == -5.0)
    );
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use model::{Id, Score};
use proptest::collection::{btree_map, btree_set, vec};
use proptest::option;
use proptest::prelude::*;
use serde_json::json;

use super::super::{Bus, Input, Link, ParamPoint, ParameterLane, StripStyle};
use super::*;
use crate::Session;
use crate::mix::DrumFader;
use crate::saved::{self, SavedInsert};
use crate::session::Font;

const IDS: usize = 4;

fn ids() -> Vec<Id> {
    (0..IDS as u32)
        .map(|counter| Id {
            origin: 0x1f,
            counter,
        })
        .collect()
}

fn back_and_forth(console: &Console, ids: &[Id]) -> Console {
    let entries = console.entries(ids);
    Console::from_entries(entries.iter().map(|(k, v)| (k.as_str(), v.as_str())), ids)
}

fn db() -> impl Strategy<Value = f32> {
    (-1000i16..60).prop_map(|tenth| f32::from(tenth) / 10.0)
}

/// Any routing the song with [`ids`] can have.
fn console() -> impl Strategy<Value = Console> {
    let plain = btree_map(
        0usize..16,
        (".{1,8}", any::<bool>(), db(), any::<[bool; 2]>()),
        0..4,
    );
    let strips = btree_map((0..IDS, 0usize..200), (".{0,6}", db()), 0..4);
    (plain, strips).prop_flat_map(|(plain, strips)| {
        let mut buses: Vec<Bus> = (plain.into_iter())
            .map(|(slot, (name, fx, db, [solo, mute]))| Bus {
                port: None,
                solo,
                fx,
                id: BUS_BASE + slot,
                name,
                db,
                pan: -0.25,
                mute,
            })
            .collect();
        for (at, ((track, pair), (label, db))) in strips.into_iter().enumerate() {
            buses.push(Bus {
                port: Some(Port { track, pair, label }),
                solo: false,
                fx: false,
                id: BUS_BASE + 16 + at,
                name: "Out".into(),
                db,
                pan: 0.5,
                mute: false,
            });
        }
        let all: Vec<usize> = (0..IDS)
            .chain([MAIN])
            .chain(buses.iter().map(|b| b.id))
            .collect();
        let strip = || prop::sample::select(all.clone());
        let insert = || option::of(1u64..1 << 53);
        let sends = btree_map(
            (strip(), strip(), insert()),
            (db(), any::<[bool; 2]>()),
            0..5,
        );
        let inputs = btree_map(strip(), (db(), any::<bool>()), 0..4);
        let styles = btree_map(strip(), (option::of(0usize..9), any::<[bool; 2]>()), 0..4);
        let drums = btree_set((0..IDS, 0u8..128), 0..4);
        let lanes = btree_map(
            (strip(), insert(), "[a-z:/]{1,6}", 0u32..9),
            (option::of(any::<bool>()), vec(0u8..9, 0..3)),
            0..4,
        );
        (Just(buses), sends, inputs, styles, drums, lanes).prop_map(
            |(buses, sends, inputs, styles, drums, lanes)| {
                let mut seen = HashSet::new();
                // A strip has one output.
                let mut routed = HashSet::new();
                let mut console = Console {
                    parameters: (lanes.into_iter())
                        // One plugin has one lane per parameter.
                        .filter(|((track, insert, _, param), _)| {
                            insert.is_none() || seen.insert((*track, *insert, *param))
                        })
                        .map(
                            |((track, insert, plugin, param), (binary, points))| ParameterLane {
                                track,
                                insert,
                                plugin,
                                param,
                                name: "Cut/off".into(),
                                binary,
                                points: (points.into_iter())
                                    .map(|n| ParamPoint {
                                        time: f64::from(n) / 3.0,
                                        value: 0.1,
                                        shape: "step".into(),
                                    })
                                    .collect(),
                            },
                        )
                        .collect(),
                    inputs: (inputs.into_iter())
                        .map(|(id, (db, invert))| Input { id, db, invert })
                        .collect(),
                    styles: (styles.into_iter())
                        .map(|(id, (rank, [all_outputs, notes]))| StripStyle {
                            rank,
                            all_outputs,
                            id,
                            color: notes.then(|| "#6c70ad".into()),
                            notes,
                            collapsed: rank.map(|r| r > 4),
                        })
                        .collect(),
                    drums: (drums.into_iter())
                        .map(|(track, key)| DrumFader {
                            mono: (key > 99).then_some(true),
                            color: None,
                            track,
                            key,
                            db: -1.5,
                            mute: key > 50,
                            solo: false,
                        })
                        .collect(),
                    buses,
                    sends: (sends.into_iter())
                        .map(|((from, to, key), (db, [group, pre]))| Link {
                            from,
                            to,
                            key,
                            db,
                            group: group && routed.insert(from),
                            pre,
                        })
                        .collect(),
                };
                console.sort();
                console
            },
        )
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// The song gives a routing back as it was, whatever order its tracks are in.
    #[test]
    fn a_routing_is_the_same_after_the_song_held_it(console in console(), by in 0..IDS) {
        let ids = ids();
        prop_assert_eq!(&back_and_forth(&console, &ids), &console);
        // Tracks that changed their places: the same settings.
        let entries = console.entries(&ids);
        let mut moved = ids;
        moved.rotate_left(by);
        let there = Console::from_entries(entries.iter().map(|(k, v)| (k.as_str(), v.as_str())), &moved);
        prop_assert_eq!(there.entries(&moved), entries);
    }

    /// Without a track, nothing of it is left and nothing else is touched; with it again,
    /// everything is as it was.
    #[test]
    fn a_removed_track_takes_its_settings_along_and_brings_them_back(console in console()) {
        let ids = ids();
        let all = console.entries(&ids);
        let refs = || all.iter().map(|(k, v)| (k.as_str(), v.as_str()));
        let gone = ids[1];
        let left: Vec<Id> = ids.iter().copied().filter(|id| *id != gone).collect();
        let without = Console::from_entries(refs(), &left);
        let expected: Entries = (all.iter())
            .filter(|(key, _)| !Mixer::route_tracks(key).any(|id| id == gone))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        prop_assert_eq!(without.entries(&left), expected);
        let now = Console::from_entries(
            without.entries(&left).iter().map(|(k, v)| (k.as_str(), v.as_str())), &ids);
        prop_assert_eq!(now.with_returned(&console, &ids, &[gone]), console);
    }
}

fn session(score: &Score) -> Session {
    let mut s = Session::new(None, Default::default());
    s.font = Font::Ready(crate::tests::swells::sine_font());
    s.open_song(score, None);
    s
}

/// Everything a track has in the routing comes back with an undo of its removal, also
/// when another track has moved to its place, and nothing of it stays while it is gone.
#[test]
fn a_removed_track_comes_back_with_its_routing() {
    let score = engine::demo::score();
    let drums = (score.tracks.iter())
        .position(|t| t.instrument.kind == model::InstrumentKind::Drums)
        .unwrap();
    let other = usize::from(drums == 0);
    let (bus, output) = (BUS_BASE, BUS_BASE + 16);
    let mut s = session(&score);
    let point = json!([{"time": 0.0, "value": 0.25, "shape": "step"}]);
    let full = json!({
        "parameters": [{"track": output, "insert": null, "plugin": "builtin:pan", "param": 0,
            "name": "Pan", "points": point}],
        "inputs": [{"id": drums, "db": 2.5, "invert": true}, {"id": other, "db": -1.0, "invert": false},
            {"id": output, "db": 1.0, "invert": false}],
        "styles": [{"id": drums, "color": "#6c70ad", "notes": true}],
        "drums": [{"track": drums, "key": 38, "db": -9.0, "mute": false, "solo": false}],
        "buses": [{"id": bus, "name": "FX", "fx": true, "db": 0.0, "pan": 0.0, "mute": false},
            {"id": output, "port": {"track": drums, "pair": 128 + 38, "label": "Snare"},
                "name": "Snare", "db": -4.0, "pan": 0.5, "mute": true}],
        "sends": [{"from": drums, "to": bus, "key": null, "db": -6.0, "group": false, "pre": true},
            {"from": other, "to": bus, "key": null, "db": -3.0, "group": false},
            {"from": output, "to": drums, "key": null, "db": 0.0, "group": true}],
    });
    s.set_routing(&score, &full.to_string()).unwrap();
    let before = s.console.clone();
    let (mixer, blobs) = saved::to_mixer(&score, &s.full_state());
    let mut song = score.clone();
    song.mixer = mixer;
    let load = |song: &Score| {
        saved::from_mixer(song, &|h| {
            blobs.iter().find(|x| &x.0 == h).map(|x| x.1.clone())
        })
    };
    let mut fewer = song.clone();
    fewer.tracks.remove(drums);
    for _ in 0..2 {
        assert!(s.follow_tracks(&fewer, load(&fewer)));
        let gone = &s.console;
        assert_eq!((gone.sends.len(), gone.buses.len()), (1, 1), "{gone:?}");
        assert!(gone.drums.is_empty() && gone.parameters.is_empty());
        // Undone, and once more redone and undone.
        assert!(s.follow_tracks(&song, load(&song)));
        assert_eq!(s.console, before);
    }
}

/// The strip of an instrument's output that has effects stays as a bus when the instrument goes;
/// it is the instrument's again when that comes back, with what the user set since.
#[test]
fn a_strip_that_stayed_as_a_bus_is_the_instruments_again() {
    let ids = ids();
    let output = BUS_BASE + 16;
    let console = |port: serde_json::Value, db: f32, to: usize| -> Console {
        serde_json::from_value(json!({
            "buses": [{"id": output, "port": port, "name": "Snare", "db": db, "pan": 0.0, "mute": false}],
            "sends": [{"from": output, "to": to, "key": null, "db": 0.0, "group": true},
                {"from": 0, "to": output, "key": null, "db": -2.0, "group": false}],
        }))
        .unwrap()
    };
    let port = json!({"track": 1, "pair": 3, "label": "Snare"});
    let stored = console(port.clone(), -4.0, 1);
    let now = console(json!(null), -8.0, 2);
    let back = now.with_returned(&stored, &ids, &[ids[1]]);
    let mut expected = console(port, -8.0, 2);
    expected.sort();
    assert_eq!(back, expected);

    // The song holds both by then: the strip, and the bus it was meanwhile.
    let mut both = stored.entries(&ids);
    both.extend(now.entries(&ids));
    let both = Console::from_entries(both.iter().map(|(k, v)| (k.as_str(), v.as_str())), &ids);
    assert_eq!(both.buses[0].port, stored.buses[0].port);
    assert_eq!(now.with_returned(&both, &ids, &[ids[1]]), expected);

    // Another instrument has the slot by now, whichever of the two the song names first.
    for (gone, other) in [(0, 1), (1, 0)] {
        let strip = |track: usize, db: f32| {
            console(json!({"track": track, "pair": 3, "label": "Snare"}), db, 2)
        };
        let back = strip(other, -8.0).with_returned(&strip(gone, -4.0), &ids, &[ids[gone]]);
        assert_eq!((back.buses.len(), back.buses[0].db), (1, -8.0));
        assert_eq!(back.buses[0].port, strip(other, 0.0).buses[0].port);
    }
}

/// A sidechain that can't be heard goes with its bus: a new bus in the same slot has none.
#[test]
fn a_new_bus_gets_nothing_of_the_one_that_had_its_slot() {
    let score = engine::demo::score();
    let mut s = Session::new(None, Default::default());
    s.font = Font::Ready(crate::tests::swells::sine_font());
    s.open_song(&score, None);
    let with_bus: Console = serde_json::from_value(json!({
        "buses": [{"id": BUS_BASE, "name": "FX", "db": -2.0, "pan": 0.0, "mute": false}],
        "sends": [],
    }))
    .unwrap();
    s.apply_console(with_bus.clone()).unwrap();
    s.kept.push(SavedInsert {
        id: 5,
        track: 1,
        name: "P".into(),
        key: "clap:not-installed".into(),
        bypass: false,
        state: None,
        amp: None,
    });
    let sidechain: Console = serde_json::from_value(json!({
        "buses": [],
        "sends": [{"from": BUS_BASE, "to": 1, "key": 5, "db": 0.0, "group": false}],
    }))
    .unwrap();
    s.unheard.add_unheard(sidechain);
    assert_eq!(s.song_routing().sends.len(), 1);
    s.apply_console(Console::default()).unwrap();
    assert!(s.song_routing().sends.is_empty());
    s.apply_console(with_bus).unwrap();
    assert!(s.song_routing().sends.is_empty());
}

/// A song from before #922: one value for all, by position. It means the same, and the host is
/// told to write it in the new way.
#[test]
fn the_routing_of_an_older_song_is_read() {
    let score = engine::demo::score();
    let amp = || SavedInsert {
        id: 0,
        track: 0,
        name: "Amp".into(),
        key: crate::AMP_KEY.into(),
        bypass: false,
        state: None,
        amp: None,
    };
    let old = json!({
        "parameters": [{"track": 0, "insert": 1, "plugin": "builtin:amp", "param": 2, "name": "Gain",
            "points": []}, {"track": 0, "insert": 5, "plugin": "gone", "param": 2, "name": "X", "points": []}],
        "buses": [{"id": BUS_BASE, "name": "FX", "db": -2.0, "pan": 0.0, "mute": false}],
        "sends": [{"from": 0, "to": BUS_BASE, "key": null, "db": -6.0, "group": false}],
    });
    let on_bus = SavedInsert {
        track: MASTER,
        key: format!("builtin:bus/{BUS_BASE}/{}", crate::AMP_KEY),
        ..amp()
    };
    let routing = SavedInsert {
        track: MASTER,
        key: "builtin:routing-v1".into(),
        state: Some(old.to_string().into_bytes()),
        ..amp()
    };
    let song = crate::SavedSong {
        inserts: vec![amp(), amp(), on_bus, routing],
        amp_chains: vec![0, MASTER],
        ..Default::default()
    };
    let mut s = Session::new(None, Default::default());
    s.font = Font::Ready(crate::tests::swells::sine_font());
    s.open_song(&score, Some(song));
    let chain = |s: &Session, on| s.player.as_ref().unwrap().inserts().view(on, &[]);
    let second = chain(&s, 0)[1].id;
    assert_eq!(chain(&s, BUS_BASE).len(), 1);
    let lanes: Vec<_> = s.console.parameters.iter().map(|p| p.insert).collect();
    assert_eq!(lanes, [Some(second)]);
    assert_eq!((s.console.sends.len(), s.console.buses[0].db), (1, -2.0));

    let settings = s.take_migrated().expect("the host is to write it");
    assert!(s.take_migrated().is_none() && s.take_changed().is_none());
    let (mixer, _) = saved::to_mixer(&score, &settings);
    assert_eq!(mixer.route("bus/b:0/db"), Some("-2.0"));
    assert_eq!(mixer.chain(None).len(), 1, "without the old routing");
    // Opened again: the same, by the same IDs, and nothing to migrate.
    let mut song = score.clone();
    song.mixer = mixer;
    let console = s.console.clone();
    s.open_song(&song, saved::from_mixer(&song, &|_| None));
    assert_eq!(s.console, console);
    assert_eq!(chain(&s, 0)[1].id, second);
    assert!(s.take_migrated().is_none());
}

/// An older song that can't be heard as it is here, because a plugin isn't installed or there is
/// no SoundFont, is stored in the new way with all its routing.
#[test]
fn an_older_song_keeps_the_routing_that_cant_be_heard_here() {
    let score = engine::demo::score();
    let insert = |key: &str, state: Option<String>| SavedInsert {
        id: 0,
        track: if state.is_some() { MASTER } else { 0 },
        name: "P".into(),
        key: key.into(),
        bypass: false,
        state: state.map(String::into_bytes),
        amp: None,
    };
    let lane = |insert: usize, param: u32| {
        json!({"track": 0, "insert": insert, "plugin": "p", "param": param, "name": "Gain",
            "points": [{"time": 0.0, "value": 0.5, "shape": "step"}]})
    };
    let old = json!({
        "parameters": [lane(0, 1), lane(1, 2)],
        "inputs": [{"id": 0, "db": 3.0, "invert": true}],
        "buses": [{"id": BUS_BASE, "name": "FX", "db": -2.0, "pan": 0.0, "mute": false}],
        "sends": [{"from": 1, "to": 0, "key": 1, "db": -6.0, "group": false},
            {"from": 0, "to": BUS_BASE, "key": null, "db": -3.0, "group": false}],
    });
    for font in [true, false] {
        let mut s = Session::new(None, Default::default());
        s.font = if font {
            Font::Ready(crate::tests::swells::sine_font())
        } else {
            Font::Failed("no SoundFont".into())
        };
        let song = crate::SavedSong {
            inserts: vec![
                insert(crate::AMP_KEY, None),
                insert("clap:not-installed", None),
                insert("builtin:routing-v1", Some(old.to_string())),
            ],
            amp_chains: vec![0, MASTER],
            ..Default::default()
        };
        s.open_song(&score, Some(song));
        assert!(!s.console.sends.iter().any(|send| send.key.is_some()));
        let settings = s.take_migrated().unwrap();
        let on_track = |i: &&SavedInsert| i.track == 0;
        let id = |key: &str| {
            (settings.inserts.iter().filter(on_track))
                .find(|i| i.key == key)
                .unwrap()
                .id
        };
        let (amp, missing) = (id(crate::AMP_KEY), id("clap:not-installed"));
        let mut expected: Console = serde_json::from_value(old.clone()).unwrap();
        expected.parameters[0].insert = Some(amp);
        expected.parameters[1].insert = Some(missing);
        expected.sends[0].key = Some(missing);
        expected.sort();
        let mut routing = settings.routing.clone();
        // The player has asked the amp what its knob is.
        routing
            .parameters
            .iter_mut()
            .for_each(|lane| lane.binary = None);
        assert_eq!(routing, expected, "font: {font}");
        // That the player has less is no change to the song, also when the user changes another
        // setting.
        assert!(s.take_changed().is_none());
        let update = crate::MixUpdate {
            volume_db: Some(-3.0),
            ..Default::default()
        };
        s.set_mixer(&score, Some(0), &update);
        s.save_settings();
        assert_eq!(s.take_changed().unwrap().routing, settings.routing);
        // An undo or redo takes a setting away and brings it back, and leaves the others.
        let song_with = |routing: &Console| {
            let mut song = score.clone();
            let state = crate::SavedSong {
                routing: routing.clone(),
                ..settings.clone()
            };
            song.mixer = saved::to_mixer(&score, &state).0;
            song
        };
        let all = song_with(&settings.routing);
        let mut fewer = settings.routing.clone();
        fewer.sends.retain(|send| send.key.is_none());
        let mut without = song_with(&fewer);
        let keys: Vec<String> = (all.mixer.routing.iter().map(|(key, _)| key.clone()))
            .filter(|key| without.mixer.route(key).is_none())
            .collect();
        assert!(!keys.is_empty());
        // The song's other settings don't count: only what the step names.
        without
            .mixer
            .routing
            .retain(|(key, _)| !key.starts_with("lane/"));
        assert!(s.sync_mixer(&without, None, &[], &keys));
        assert_eq!(s.song_routing(), fewer, "font: {font}");
        assert!(s.sync_mixer(&all, None, &[], &keys));
        assert_eq!(s.song_routing(), settings.routing, "font: {font}");
        assert!(!s.sync_mixer(&all, None, &[], &keys));
        // A removed track brings its part back.
        let (mixer, _) = saved::to_mixer(&score, &s.full_state());
        let mut song = score.clone();
        song.mixer = mixer;
        let mut fewer = song.clone();
        fewer.tracks.remove(0);
        let load = |song: &Score| saved::from_mixer(song, &|_| None);
        assert!(s.follow_tracks(&fewer, load(&fewer)));
        assert!(s.song_routing().parameters.is_empty());
        assert!(s.follow_tracks(&song, load(&song)));
        assert_eq!(s.song_routing(), settings.routing, "font: {font}");
        // It follows its track, and goes with its insert.
        let mut turned = score.clone();
        turned.tracks.swap(0, 1);
        assert!(s.follow_tracks(&turned, None));
        let moved = s.song_routing();
        assert_eq!(moved.parameters.len(), 2);
        assert!(moved.parameters.iter().all(|lane| lane.track == 1));
        s.kept.retain(|i| i.id != missing);
        let left = s.song_routing();
        assert_eq!((left.parameters.len(), left.sends.len()), (1, 1));
    }
}

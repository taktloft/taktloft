// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The steps of the mixer (#867): which go together, and that any order of undoing them gives
//! the same mixer.

use model::{MAX_INSERTS, Mixer, SoundSpec};
use proptest::collection::vec;
use proptest::prelude::*;

use super::*;

fn insert(id: u64, bus: Option<usize>) -> InsertSpec {
    let key = bus.map_or("clap:x".into(), |bus| {
        format!("{}{}/clap:x", model::BUS_KEY, model::BUS_BASE + bus)
    });
    InsertSpec {
        id,
        plugin_key: key,
        name: format!("P{id}"),
        bypass: false,
        state: None,
        amp: None,
    }
}

fn put(track: Option<Id>, id: u64, before: Option<u64>) -> Op {
    Op::PutInsert {
        track,
        insert: Box::new(insert(id, None)),
        before,
    }
}

fn route(entries: &[(&str, Option<&str>)]) -> Op {
    let owned = |(key, value): &(&str, Option<&str>)| (key.to_string(), value.map(str::to_string));
    Op::SetRouting {
        entries: entries.iter().map(owned).collect(),
    }
}

fn bus(slot: usize, there: bool) -> Op {
    let value = |v: &str| there.then(|| v.to_string());
    Op::SetRouting {
        entries: vec![
            (format!("bus/b:{slot}/name"), value("\"B\"")),
            (format!("bus/b:{slot}/db"), value("0.0")),
        ],
    }
}

fn send(from: &str, to: &str, output: bool) -> Op {
    let group = format!("send/{from}/{to}/-/group");
    let db = format!("send/{from}/{to}/-/db");
    route(&[
        (&group, Some(if output { "true" } else { "false" })),
        (&db, Some("0.0")),
    ])
}

#[test]
fn mixer_steps_that_build_on_another_go_with_it() {
    let sidechain = |s: &Score| {
        let key = format!("send/t:{}/b:0/i:9/db", guitar(s));
        route(&[(&key, Some("-3.0"))])
    };
    let cases: [(&str, Make, Make); 12] = [
        (
            "a setting of a new bus",
            |_| bus(0, true),
            |_| route(&[("bus/b:0/db", Some("-3.0"))]),
        ),
        (
            "an amp's knob on a removed and returned amp",
            |s| Op::RemoveInsert {
                track: Some(guitar(s)),
                insert: 1,
            },
            |s| put(Some(guitar(s)), 1, None),
        ),
        (
            "bypass of a new insert",
            |s| put(Some(guitar(s)), 9, None),
            |s| Op::SetBypass {
                track: Some(guitar(s)),
                insert: 9,
                bypass: true,
            },
        ),
        (
            "a bypass twice",
            |s| Op::SetBypass {
                track: Some(guitar(s)),
                insert: 1,
                bypass: true,
            },
            |s| Op::SetBypass {
                track: Some(guitar(s)),
                insert: 1,
                bypass: false,
            },
        ),
        (
            "a moved new insert",
            |s| put(Some(guitar(s)), 9, None),
            |s| Op::MoveInsert {
                track: Some(guitar(s)),
                insert: 9,
                before: Some(1),
            },
        ),
        (
            "a new insert in a rearranged chain",
            |s| Op::MoveInsert {
                track: Some(guitar(s)),
                insert: 1,
                before: None,
            },
            |s| put(Some(guitar(s)), 9, Some(1)),
        ),
        (
            "the pan of a new bus",
            |_| bus(0, true),
            |_| route(&[("bus/b:0/pan", Some("0.5"))]),
        ),
        (
            "an insert of a new bus",
            |_| bus(0, true),
            |_| Op::PutInsert {
                track: None,
                insert: Box::new(insert(9, Some(0))),
                before: None,
            },
        ),
        (
            "a send to a new bus",
            |_| bus(0, true),
            |s| send(&format!("t:{}", guitar(s)), "b:0", false),
        ),
        (
            "an output to another bus",
            |s| send(&format!("t:{}", guitar(s)), "b:0", true),
            |s| send(&format!("t:{}", guitar(s)), "b:1", true),
        ),
        (
            "a sidechain of a new insert",
            |_| put(None, 9, None),
            sidechain,
        ),
        ("a send of a new track", new_track, |s| {
            send(&format!("t:{}", s.tracks.last().unwrap().id), "b:0", false)
        }),
    ];
    for (name, first, second) in cases {
        assert!(together(first, second), "{name}");
    }
}

#[test]
fn mixer_steps_that_stand_alone_stay() {
    let cases: [(&str, Make, Make); 7] = [
        (
            "two new inserts",
            |s| put(Some(guitar(s)), 8, Some(1)),
            |s| put(Some(guitar(s)), 9, Some(1)),
        ),
        (
            "an amp beside a new insert",
            |s| put(Some(guitar(s)), 9, None),
            |s| amp_gain(s, 1),
        ),
        (
            "bypass and knobs",
            |s| amp_gain(s, 1),
            |s| Op::SetBypass {
                track: Some(guitar(s)),
                insert: 1,
                bypass: true,
            },
        ),
        (
            "chains of two channels",
            |s| Op::MoveInsert {
                track: Some(guitar(s)),
                insert: 1,
                before: None,
            },
            |_| put(None, 9, None),
        ),
        ("two buses", |_| bus(0, true), |_| bus(1, true)),
        (
            "two sends",
            |s| send(&format!("t:{}", guitar(s)), "b:0", false),
            |s| send(&format!("t:{}", guitar(s)), "b:1", false),
        ),
        (
            "a trim and its polarity",
            |_| route(&[("input/master/db", Some("3.0"))]),
            |_| route(&[("input/master/invert", Some("true"))]),
        ),
    ];
    for (name, first, second) in cases {
        assert!(!together(first, second), "{name}");
    }
}

/// A bus's fader that was dragged: written without a step as it moved, then noted as one.
#[test]
fn a_fader_that_was_let_go_is_a_step() {
    let mut document = document();
    document.apply(bus(0, true)).unwrap();
    let before = document.score().mixer.routing.clone();
    assert!(!document.record_routing(&before));
    for db in ["-1.0", "-2.0"] {
        document
            .apply_untracked(route(&[("bus/b:0/db", Some(db))]))
            .unwrap();
    }
    let made = document.latest_step();
    assert!(document.record_routing(&before));
    assert!(document.latest_step() > made);
    assert_eq!(document.steps(true, 1)[0].kind, document::StepKind::Volume);
    document.undo().unwrap();
    assert_eq!(document.score().mixer.route("bus/b:0/db"), Some("0.0"));
    document.redo().unwrap();
    assert_eq!(document.score().mixer.route("bus/b:0/db"), Some("-2.0"));
    // It goes with the bus.
    document.undo_step(made).unwrap();
    assert_eq!(document.score().mixer.route("bus/b:0/db"), None);
}

/// The step says the value it set; one that is gone is as by default.
#[test]
fn a_changed_setting_says_from_what_to_what() {
    let mut document = document();
    let trim = |value| route(&[("input/master/db", value)]);
    document.apply(trim(Some("3.0"))).unwrap();
    document.apply(trim(Some("4.5"))).unwrap();
    for values in [(4.5, 3.0), (3.0, 0.0)] {
        document.undo().unwrap();
        assert_eq!(document.take_replay().unwrap().values, Some(values));
    }
    document.apply(bus(0, true)).unwrap();
    document.undo().unwrap();
    assert_eq!(document.take_replay().unwrap().values, None);
}

/// A chain that was rearranged and put back knows the places it had before.
#[test]
fn a_removed_insert_finds_its_place_after_a_move_was_undone() {
    let mut document = document();
    let track = Some(guitar(document.score()));
    for id in [11, 12, 13, 14] {
        document.apply(put(track, id, None)).unwrap();
    }
    let ids = |document: &Document| -> Vec<u64> {
        let chain = document.score().mixer.chain(track);
        chain.iter().map(|i| i.id).filter(|id| *id > 10).collect()
    };
    let remove = |insert| Op::RemoveInsert { track, insert };
    document.apply(remove(12)).unwrap();
    let first = document.latest_step();
    document.apply(remove(13)).unwrap();
    let to_the_end = Op::MoveInsert {
        track,
        insert: 11,
        before: None,
    };
    document.apply(to_the_end).unwrap();
    assert!(document.undo().unwrap());
    assert!(document.undo_step(first).unwrap());
    assert_eq!(ids(&document), [11, 12, 14]);
}

/// The song keeps what belongs to a track that was removed, for its undo; the player no longer
/// has it, which is no change.
#[test]
fn a_removed_track_keeps_its_part_of_the_mixer() {
    let mut document = document();
    let track = guitar(document.score());
    let mut next = document.score().mixer.clone();
    document.apply(Op::RemoveTrack { track }).unwrap();
    next.chains.retain(|(t, _)| *t != Some(track));
    next.sounds.retain(|(t, _)| *t != track);
    assert_eq!(document.mixer_steps(&next), []);
    let others = document.score().tracks.iter().map(|t| t.id);
    let other = others.into_iter().next().unwrap();
    next.chains.push((Some(other), vec![insert(50, None)]));
    assert_eq!(document.mixer_steps(&next).len(), 1);
}

/// Undoing the older of two steps can find its place taken since: then it stays undone, and
/// nothing breaks.
#[test]
fn what_no_longer_fits_stays_away() {
    let mut document = document();
    let track = Some(guitar(document.score()));
    for id in 3..=MAX_INSERTS as u64 {
        document.apply(put(track, id, None)).unwrap();
    }
    document
        .apply(Op::RemoveInsert { track, insert: 1 })
        .unwrap();
    let removal = document.latest_step();
    document.apply(put(track, 20, None)).unwrap();
    assert!(document.undo_step(removal).unwrap());
    let chain = document.score().mixer.chain(track);
    assert_eq!(chain.len(), MAX_INSERTS);
    assert!(chain.iter().all(|i| i.id != 1));
    // A bus with room for its own.
    document
        .apply(Op::PutInsert {
            track: None,
            insert: Box::new(insert(30, Some(2))),
            before: None,
        })
        .unwrap();
    assert_eq!(
        document.score().mixer.chain(None)[0].bus(),
        Some(model::BUS_BASE + 2)
    );

    // Sends in a circle have no sound.
    document.apply(send("b:0", "b:1", false)).unwrap();
    document
        .apply(route(&[
            ("send/b:0/b:1/-/group", None),
            ("send/b:0/b:1/-/db", None),
        ]))
        .unwrap();
    let gone = document.latest_step();
    document.apply(send("b:1", "b:2", false)).unwrap();
    document.apply(send("b:2", "b:0", false)).unwrap();
    assert!(document.undo_step(gone).unwrap());
    let mixer = &document.score().mixer;
    assert_eq!(mixer.route("send/b:0/b:1/-/db"), None);
    assert_eq!(mixer.route("send/b:2/b:0/-/db"), Some("0.0"));
    assert!(document.apply(send("b:0", "b:0", false)).is_err());
}

// ---- Any change of the mixer, in any order --------------------------------------------------

/// A mixer as the player could tell it, from random numbers.
fn mixers(tracks: &[Id], seed: &[(u8, u8, u8)]) -> Mixer {
    let mut mixer = Mixer::default();
    let mut chains: Vec<Vec<InsertSpec>> = vec![Vec::new(); tracks.len() + 1];
    for &(what, which, value) in seed {
        let at = usize::from(which) % chains.len();
        let on = tracks
            .get(at)
            .map_or("master".into(), |id| format!("t:{id}"));
        let route = |key: String, value: String| (key, value);
        match what % 6 {
            0 | 1 => {
                // An insert stays in its chain.
                let id = u64::from(value % 5) + 10 * (at as u64 + 1);
                let chain = &mut chains[at];
                if chain.iter().all(|i| i.id != id) {
                    let mut insert = insert(id, None);
                    insert.bypass = which > 128;
                    insert.amp = (id % 2 == 0).then(|| amp(f32::from(which % 10)));
                    chain.insert(usize::from(which) % (chain.len() + 1), insert);
                }
            }
            2 => {
                let name = format!("bus/b:{}", value % 3);
                mixer
                    .routing
                    .push(route(format!("{name}/name"), "\"B\"".into()));
                mixer
                    .routing
                    .push(route(format!("{name}/db"), format!("-{which}.0")));
                mixer
                    .routing
                    .push(route(format!("{name}/mute"), format!("{}", which > 128)));
            }
            3 => {
                mixer
                    .routing
                    .push(route(format!("input/{on}/db"), format!("{}.0", value % 9)));
                mixer.routing.push(route(
                    format!("input/{on}/invert"),
                    format!("{}", value > 99),
                ));
            }
            4 => mixer
                .routing
                .push(route(format!("style/{on}/color"), format!("\"#{value}\""))),
            _ => {
                if let Some(track) = tracks.get(at) {
                    let sound = SoundSpec {
                        kind: ["soundfont", "guitar", "kit"][usize::from(value % 3)].into(),
                        plugin_key: String::new(),
                        name: String::new(),
                        state: None,
                    };
                    if mixer.sound(*track).is_none() {
                        mixer.sounds.push((*track, sound));
                    }
                }
            }
        }
    }
    for (at, chain) in chains.into_iter().enumerate() {
        mixer.chains.push((tracks.get(at).copied(), chain));
    }
    mixer.chains.sort_by_key(|(track, _)| *track);
    mixer.sounds.sort_by_key(|(track, _)| *track);
    mixer.routing.sort();
    mixer.routing.dedup_by(|a, b| a.0 == b.0);
    mixer
}

/// What undo takes back of a mixer: without mute, and what isn't there is as by default.
fn undone(mixer: &Mixer) -> Mixer {
    let plain = |key: &str, value: &str| {
        key.ends_with("/mute") || key.starts_with("input/") && matches!(value, "0.0" | "false")
    };
    let mut mixer = mixer.clone();
    mixer.routing.retain(|(key, value)| !plain(key, value));
    mixer.chains.retain(|(_, chain)| !chain.is_empty());
    mixer.channels.clear();
    mixer
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(192))]

    /// The steps lead to the mixer the player told, and taking them back in any order, then
    /// making them again, ends where it began.
    #[test]
    fn mixer_changes_are_undone_in_any_order(
        seeds in vec(vec(any::<(u8, u8, u8)>(), 0..10), 2..6),
        picks in vec(any::<(bool, u8)>(), 0..12),
    ) {
        let mut document = Document::from_score(fixture()).unwrap();
        let tracks: Vec<Id> = document.score().tracks.iter().map(|t| t.id).collect();
        let start = undone(&document.score().mixer);
        let mut used = std::collections::HashMap::new();
        for seed in &seeds {
            let mut next = mixers(&tracks, seed);
            // An ID is never given again once its insert is gone: it gets another.
            let now = document.score().mixer.clone();
            for insert in next.chains.iter_mut().flat_map(|(_, chain)| chain) {
                let times = used.entry(insert.id).or_insert(0);
                let there = |id| now.chains.iter().any(|(_, c)| c.iter().any(|i| i.id == id));
                if !there(insert.id + 1000 * *times) {
                    *times += 1;
                }
                insert.id += 1000 * *times;
            }
            let steps = document.mixer_steps(&next);
            document.apply_group(steps).unwrap();
            prop_assert_eq!(undone(&document.score().mixer), undone(&next));
            prop_assert!(document.mixer_steps(&next).is_empty());
        }
        let end = document.score().mixer.clone();
        for (undo, which) in picks {
            let steps = document.steps(undo, 20);
            if steps.is_empty() { continue }
            let id = steps[usize::from(which) % steps.len()].id;
            if undo {
                document.undo_step(id).unwrap();
            } else {
                document.redo_step(id).unwrap();
            }
        }
        while document.redo().unwrap() {}
        prop_assert_eq!(&document.score().mixer, &end);
        while document.undo().unwrap() {}
        prop_assert_eq!(undone(&document.score().mixer), start);
        assert_read_model_is_current(&document);
    }
}

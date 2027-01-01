// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Knobs turned in a plugin's own window (#923): steps whose value only the plugin has.

use std::collections::HashMap;

use document::{Knob, SetKnob};
use model::SoundSpec;
use proptest::collection::vec;
use proptest::prelude::*;

use super::*;

fn knob(param: u32, from: f64, to: f64) -> Knob {
    let name = format!("K{param}");
    Knob {
        param,
        name,
        from,
        to,
    }
}

fn sound(key: &str) -> SoundSpec {
    SoundSpec {
        kind: if key.is_empty() { "guitar" } else { "plugin" }.into(),
        plugin_key: key.into(),
        name: "Synth".into(),
        state: None,
    }
}

fn set_sound(score: &Score, key: &str) -> Op {
    Op::SetSound {
        track: guitar(score),
        sound: Some(sound(key)),
    }
}

/// The song with two inserts and a synth on the first track, and the knobs as the player has
/// them.
struct Song {
    document: Document,
    track: Option<Id>,
    knobs: HashMap<(Option<u64>, u32), f64>,
}

impl Song {
    fn new() -> Song {
        let mut document = document();
        let op = set_sound(document.score(), "clap:synth");
        document.apply_untracked(op).unwrap();
        let track = Some(guitar(document.score()));
        let knobs = HashMap::new();
        Song {
            document,
            track,
            knobs,
        }
    }

    fn value(&self, insert: Option<u64>, param: u32) -> f64 {
        self.knobs.get(&(insert, param)).copied().unwrap_or(0.0)
    }

    /// The user turns knobs of one plugin.
    fn turn(&mut self, insert: Option<u64>, to: &[(u32, f64)]) -> u64 {
        let turned = |&(param, to): &(u32, f64)| knob(param, self.value(insert, param), to);
        let knobs = to.iter().map(turned).collect();
        assert!(self.document.record_knobs(self.track, insert, knobs));
        for &(param, value) in to {
            self.knobs.insert((insert, param), value);
        }
        assert!(self.document.take_set_knobs().is_empty());
        self.document.latest_step()
    }

    /// The player sets what undo and redo ask for.
    fn follow(&mut self) -> Vec<SetKnob> {
        let set = self.document.take_set_knobs();
        for knob in &set {
            assert_eq!(knob.track, self.track);
            self.knobs.insert((knob.insert, knob.param), knob.value);
        }
        set
    }
}

#[test]
fn a_turned_knob_is_set_back_and_again() {
    let mut song = Song::new();
    let before = song.document.score().clone();
    let first = song.turn(Some(1), &[(7, 0.25)]);
    let second = song.turn(Some(1), &[(7, 0.5), (8, 0.75)]);
    assert!(second > first);
    let steps = song.document.steps(true, 5);
    assert_eq!((steps[1].id, steps[0].id), (first, second));
    assert_eq!(steps[0].kind, StepKind::Knobs);
    assert_eq!(steps[0].touched.knobs, ["K8", "K7"]);

    assert!(song.document.undo().unwrap());
    let replay = song.document.take_replay().unwrap();
    assert_eq!((replay.kind, replay.values), (StepKind::Knobs, None));
    assert!(replay.touched.inserts.iter().all(|i| *i == 1));
    assert!(!replay.touched.inserts.is_empty());
    assert!(replay.touched.tracks.contains(&song.track.unwrap()));
    let set = |param, value| SetKnob {
        track: song.track,
        insert: Some(1),
        plugin: "builtin:amp".into(),
        param,
        value,
    };
    let back = [set(8, 0.0), set(7, 0.25)];
    let again = [set(7, 0.5), set(8, 0.75)];
    assert_eq!(song.follow(), back);
    assert!(song.document.redo().unwrap());
    assert_eq!(song.follow(), again);
    assert!(song.document.take_set_knobs().is_empty());
    // The song itself has nothing of it.
    assert_eq!(song.document.score(), &before);
}

#[test]
fn a_knob_of_the_sound_is_on_its_track() {
    let mut song = Song::new();
    song.turn(None, &[(1, 0.5)]);
    assert!(song.document.undo().unwrap());
    let replay = song.document.take_replay().unwrap();
    assert!(replay.touched.inserts.is_empty());
    assert!(replay.touched.tracks.contains(&song.track.unwrap()));
    let set = SetKnob {
        track: song.track,
        insert: None,
        plugin: "clap:synth".into(),
        param: 1,
        value: 0.0,
    };
    assert_eq!(song.follow(), [set]);
}

#[test]
fn nothing_is_noted_without_a_knob_or_a_plugin() {
    let mut song = Song::new();
    let (track, drums) = (song.track, Some(song.document.score().tracks[1].id));
    let turned = || vec![knob(1, 0.0, 1.0)];
    let document = &mut song.document;
    let made = document.latest_step();
    assert!(!document.record_knobs(track, Some(1), Vec::new()));
    assert!(!document.record_knobs(track, Some(99), turned()));
    assert!(!document.record_knobs(None, Some(1), turned()));
    assert!(!document.record_knobs(None, None, turned()));
    assert!(!document.record_knobs(drums, None, turned()));
    assert_eq!(document.latest_step(), made);
    // The guitar of Taktloft has no knobs of its own.
    let op = set_sound(document.score(), "");
    document.apply(op).unwrap();
    assert!(!document.record_knobs(track, None, turned()));
}

/// Which steps go with an older one that is taken back.
#[test]
fn knobs_go_with_what_they_build_on() {
    let also = |first: &dyn Fn(&mut Song), second: &dyn Fn(&mut Song)| {
        let mut song = Song::new();
        first(&mut song);
        let id = song.document.latest_step();
        second(&mut song);
        let steps = song.document.steps(true, 2);
        assert_eq!(steps[1].id, id);
        assert!(song.document.undo_step(id).unwrap());
        let names = song.document.take_replay().unwrap().touched.knobs;
        (steps[1].also, names.join(" "))
    };
    let turn = |insert, param| {
        move |song: &mut Song| {
            song.turn(insert, &[(param, 0.5)]);
        }
    };
    let other_synth = |song: &mut Song| {
        let op = set_sound(song.document.score(), "clap:other");
        song.document.apply(op).unwrap();
    };
    let bypass = |song: &mut Song| {
        let op = Op::SetBypass {
            track: song.track,
            insert: 1,
            bypass: true,
        };
        song.document.apply(op).unwrap();
    };
    let remove = |song: &mut Song| {
        let op = Op::RemoveInsert {
            track: song.track,
            insert: 1,
        };
        song.document.apply(op).unwrap();
    };
    let put = |song: &mut Song| {
        remove(song);
        let insert = InsertSpec {
            id: 1,
            plugin_key: "clap:x".into(),
            name: "X".into(),
            bypass: false,
            state: None,
            amp: None,
        };
        let op = Op::PutInsert {
            track: song.track,
            insert: Box::new(insert),
            before: None,
        };
        song.document.apply(op).unwrap();
    };
    let one = |names: &str| (1, names.to_string());
    let alone = |names: &str| (0, names.to_string());
    // The same knob; another; the same number in another plugin.
    assert_eq!(also(&turn(Some(1), 3), &turn(Some(1), 3)), one("K3"));
    assert_eq!(also(&turn(Some(1), 3), &turn(Some(1), 4)), alone("K3"));
    assert_eq!(also(&turn(Some(1), 3), &turn(Some(2), 3)), alone("K3"));
    assert_eq!(also(&turn(Some(1), 3), &turn(None, 3)), alone("K3"));
    assert_eq!(also(&turn(None, 3), &turn(None, 3)), one("K3"));
    // The plugin itself. The name is that of the step that was picked.
    assert_eq!(also(&put, &turn(Some(1), 3)), one(""));
    assert_eq!(also(&other_synth, &turn(None, 3)), one(""));
    assert_eq!(also(&turn(None, 3), &other_synth), one("K3"));
    assert_eq!(also(&bypass, &turn(Some(1), 3)), alone(""));
    let two = |song: &mut Song| {
        song.turn(Some(1), &[(3, 0.1), (4, 0.2)]);
    };
    assert_eq!(also(&turn(Some(1), 4), &two), one("K4"));
    assert_eq!(also(&two, &turn(Some(1), 4)), one("K4 K3"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// In any order, the plugins end where they began when everything is undone, and where the
    /// user left them when it is redone.
    #[test]
    fn knobs_are_set_back_in_any_order(
        turns in vec((0u8..3, 0u32..3, 1u8..100, any::<bool>()), 1..12),
        picks in vec(any::<(bool, u8)>(), 0..12),
    ) {
        let mut song = Song::new();
        for (plugin, param, value, both) in turns {
            let insert = [Some(1), Some(2), None][usize::from(plugin)];
            let mut to = vec![(param, f64::from(value))];
            if both {
                to.push((param + 1, f64::from(value) / 2.0));
            }
            song.turn(insert, &to);
        }
        let end = song.knobs.clone();
        for (undo, which) in picks {
            let steps = song.document.steps(undo, 20);
            if steps.is_empty() { continue }
            let id = steps[usize::from(which) % steps.len()].id;
            let done = if undo { song.document.undo_step(id) } else { song.document.redo_step(id) };
            prop_assert!(done.unwrap());
            song.follow();
        }
        while song.document.redo().unwrap() {}
        song.follow();
        prop_assert_eq!(&song.knobs, &end);
        while song.document.undo().unwrap() {}
        song.follow();
        prop_assert!(song.knobs.values().all(|value| *value == 0.0));
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The mixer in the document: operations, undo, merging, and what a snapshot keeps.

mod common;

use common::*;
use document::{Change, Document, Op, StepKind, Store};
use model::{AmpSpec, ChannelMix, InsertSpec, Mixer, SoundSpec};

fn channel(volume_db: f32) -> ChannelMix {
    ChannelMix {
        volume_db,
        pan: 0.25,
        mute: false,
        solo: true,
    }
}

fn insert(name: &str) -> InsertSpec {
    InsertSpec {
        id: u64::from(name.as_bytes()[0]),
        plugin_key: format!("clap:{name}:1"),
        name: name.into(),
        bypass: false,
        state: Some([3; 32]),
        amp: None,
    }
}

fn amp(preset: &str, gain: f32) -> AmpSpec {
    AmpSpec {
        preset: preset.into(),
        gain,
        volume_db: 0.0,
        bass: 5.0,
        middle: 5.0,
        treble: 5.0,
    }
}

fn amp_insert(preset: &str, gain: f32) -> InsertSpec {
    InsertSpec {
        id: 0,
        plugin_key: "builtin:amp".into(),
        name: "Taktloft Amp".into(),
        bypass: false,
        state: None,
        amp: Some(amp(preset, gain)),
    }
}

fn mixer_ops(doc: &mut Document) {
    let track = doc.score().tracks[0].id;
    doc.apply_untracked(Op::SetChannel {
        track: Some(track),
        mix: channel(-6.0),
    })
    .unwrap();
    doc.apply_untracked(Op::SetChannel {
        track: None,
        mix: channel(-1.0),
    })
    .unwrap();
    doc.apply_untracked(Op::SetChain {
        track: Some(track),
        inserts: vec![insert("a"), insert("b")],
    })
    .unwrap();
    doc.apply_untracked(Op::SetSound {
        track,
        sound: Some(SoundSpec {
            kind: "plugin".into(),
            plugin_key: "vst3:x".into(),
            name: "X".into(),
            state: None,
        }),
    })
    .unwrap();
    doc.apply_untracked(Op::SetRouting {
        entries: vec![
            ("bus/b:0/name".into(), Some("\"FX\"".into())),
            ("bus/b:0/db".into(), Some("-3.0".into())),
        ],
    })
    .unwrap();
}

#[test]
fn mixer_settings_round_trip_through_a_snapshot() {
    let mut doc = Document::from_score(fixture()).unwrap();
    mixer_ops(&mut doc);
    assert!(doc.take_changes().contains(&Change::Mixer));
    let track = doc.score().tracks[0].id;
    let mixer: &Mixer = &doc.score().mixer;
    assert_eq!(mixer.channel(Some(track)), Some(&channel(-6.0)));
    assert_eq!(mixer.channel(None), Some(&channel(-1.0)));
    assert_eq!(mixer.chain(Some(track)).len(), 2);
    assert_eq!(mixer.sound(track).unwrap().kind, "plugin");
    assert_eq!(mixer.chain(Some(track))[1].id, u64::from(b'b'));
    assert_eq!(mixer.route("bus/b:0/db"), Some("-3.0"));
    assert_eq!(mixer.route("bus/b:0/pan"), None);

    let reopened = Document::open(&doc.snapshot().unwrap()).unwrap();
    assert_eq!(reopened.score(), doc.score());
    assert_read_model_is_current(&reopened);
    // A document made from a score that already has a mixer keeps it.
    let again = Document::from_score(doc.score().clone()).unwrap();
    assert_eq!(again.score().mixer, doc.score().mixer);

    // Emptying a chain and removing a sound are writes too.
    let mut doc = reopened;
    doc.apply_untracked(Op::SetChain {
        track: Some(track),
        inserts: Vec::new(),
    })
    .unwrap();
    doc.apply_untracked(Op::SetSound { track, sound: None })
        .unwrap();
    assert!(doc.score().mixer.chain(Some(track)).is_empty());
    assert!(doc.score().mixer.sound(track).is_none());
    doc.apply_untracked(Op::SetRouting {
        entries: vec![("bus/b:0/db".into(), None), ("bus/b:1/db".into(), None)],
    })
    .unwrap();
    assert_eq!(doc.score().mixer.routing.len(), 1);
    assert_read_model_is_current(&doc);
}

#[test]
fn untracked_writes_leave_undo_alone() {
    let mut doc = Document::from_score(fixture()).unwrap();
    assert!(!doc.can_undo());
    mixer_ops(&mut doc);
    assert!(!doc.can_undo(), "a mixer write is not an undo step");
    // An edit, then a mixer write: undo takes back the edit, and redo survives the write.
    let note = note_ref(doc.score(), 0, 0, 0, 0);
    doc.apply(Op::SetPitch {
        note,
        pitch: fret(0, 12),
    })
    .unwrap();
    assert!(doc.undo().unwrap());
    assert!(doc.can_redo());
    doc.apply_untracked(Op::SetChannel {
        track: None,
        mix: channel(-3.0),
    })
    .unwrap();
    assert!(doc.can_redo(), "the redo stack is kept");
    assert!(doc.redo().unwrap());
    assert_eq!(doc.score().mixer.channel(None), Some(&channel(-3.0)));
    // Only mixer settings are accepted.
    assert!(
        doc.apply_untracked(Op::SetCapo {
            staff: staff_id(doc.score(), 0),
            fret: 2
        })
        .is_err()
    );
}

#[test]
fn concurrent_channel_writes_converge() {
    let mut a = Document::from_score(fixture()).unwrap();
    let mut b = replica(&a);
    let track = a.score().tracks[0].id;
    a.apply_untracked(Op::SetChannel {
        track: Some(track),
        mix: channel(-10.0),
    })
    .unwrap();
    b.apply_untracked(Op::SetChannel {
        track: Some(track),
        mix: channel(-20.0),
    })
    .unwrap();
    // Different channels both survive.
    a.apply_untracked(Op::SetChannel {
        track: None,
        mix: channel(-1.0),
    })
    .unwrap();
    sync(&mut a, &mut b);
    assert_eq!(a.score(), b.score());
    assert_read_model_is_current(&a);
    let winner = a.score().mixer.channel(Some(track)).unwrap().volume_db;
    assert!(winner == -10.0 || winner == -20.0);
    assert_eq!(b.score().mixer.channel(None), Some(&channel(-1.0)));
}

#[test]
fn take_updates_feeds_a_shadow_store() {
    let mut doc = Document::from_score(fixture()).unwrap();
    let mut shadow = Store::from_snapshot(&doc.store_handle().snapshot().unwrap()).unwrap();
    assert!(doc.take_updates().unwrap().is_none());
    mixer_ops(&mut doc);
    let note = note_ref(doc.score(), 0, 0, 0, 0);
    doc.apply(Op::SetPitch {
        note,
        pitch: fret(0, 9),
    })
    .unwrap();
    let updates = doc.take_updates().unwrap().expect("changes were made");
    assert!(doc.take_updates().unwrap().is_none());
    shadow.import(&updates).unwrap();
    // The shadow's snapshot opens to the same document.
    let from_shadow = Document::open(&shadow.snapshot().unwrap()).unwrap();
    assert_eq!(from_shadow.score(), doc.score());
}

/// The amp's knobs are structured values in the chain; turning one is an undo step that
/// takes back only that amp's settings, whatever else changed in the chain since (#382).
#[test]
fn amp_settings_are_undo_steps_of_their_own() {
    let mut doc = Document::from_score(fixture()).unwrap();
    let track = Some(doc.score().tracks[0].id);
    doc.apply_untracked(Op::SetChain {
        track,
        inserts: vec![amp_insert("crunch", 6.0), insert("a")],
    })
    .unwrap();
    assert!(!doc.can_undo());
    doc.apply(Op::SetAmp {
        track,
        amp: 0,
        settings: amp("high-gain", 8.5),
    })
    .unwrap();
    assert_eq!(
        doc.score().mixer.chain(track)[0].amp,
        Some(amp("high-gain", 8.5))
    );
    // Another plugin comes in meanwhile (not an undo step).
    doc.apply_untracked(Op::SetChain {
        track,
        inserts: vec![amp_insert("high-gain", 8.5), insert("a"), insert("b")],
    })
    .unwrap();
    assert!(doc.undo().unwrap());
    let chain = doc.score().mixer.chain(track).to_vec();
    assert_eq!(chain.len(), 3, "undo leaves the other inserts alone");
    assert_eq!(chain[0].amp, Some(amp("crunch", 6.0)));
    assert!(doc.redo().unwrap());
    assert_eq!(
        doc.score().mixer.chain(track)[0].amp,
        Some(amp("high-gain", 8.5))
    );
    // Snapshots keep the settings, and an empty chain stays an entry ("no amp").
    let reopened = Document::open(&doc.snapshot().unwrap()).unwrap();
    assert_eq!(reopened.score().mixer, doc.score().mixer);
    doc.apply_untracked(Op::SetChain {
        track,
        inserts: Vec::new(),
    })
    .unwrap();
    assert!(doc.score().mixer.has_chain(track));
    assert!(doc.score().mixer.legacy_chains.is_empty());
    // An amp that is gone: nothing happens, and undo has nothing to take back.
    doc.apply(Op::SetAmp {
        track,
        amp: 0,
        settings: amp("clean", 1.0),
    })
    .unwrap();
    assert!(doc.score().mixer.chain(track).is_empty());
    assert_read_model_is_current(&doc);
}

/// Moving a fader isn't a step; letting it go makes one, which takes the volume or pan back
/// and leaves mute and solo alone (#863).
#[test]
fn a_fader_let_go_is_an_undo_step() {
    let mut doc = Document::from_score(fixture()).unwrap();
    let track = Some(doc.score().tracks[0].id);
    let set = |doc: &mut Document, mix: ChannelMix| {
        doc.apply_untracked(Op::SetChannel { track, mix }).unwrap();
    };
    let now = |doc: &Document| *doc.score().mixer.channel(track).unwrap();
    // Not in the mixer yet.
    assert!(!doc.record_levels(track, Some(0.0), None));
    set(&mut doc, channel(-6.0));
    set(&mut doc, channel(-9.0));
    assert_eq!((doc.can_undo(), doc.latest_step()), (false, 0));
    assert!(
        !doc.record_levels(track, Some(-9.0), Some(0.25)),
        "as it is"
    );
    assert!(!doc.record_levels(track, Some(f32::NAN), None));
    assert!(!doc.record_levels(track, None, None));
    assert!(!doc.can_undo());

    assert!(doc.record_levels(track, Some(0.0), None));
    let volume = doc.latest_step();
    assert!(volume > 0 && doc.can_undo());
    set(
        &mut doc,
        ChannelMix {
            pan: -0.5,
            mute: true,
            ..channel(-9.0)
        },
    );
    assert!(doc.record_levels(track, Some(-9.0), Some(0.25)));
    let pan = doc.latest_step();
    assert!(pan > volume);
    set(
        &mut doc,
        ChannelMix {
            pan: -0.5,
            mute: true,
            solo: false,
            ..channel(-9.0)
        },
    );

    assert!(doc.undo().unwrap());
    assert_eq!(doc.latest_step(), volume);
    let replay = doc.take_replay().unwrap();
    assert_eq!(
        (replay.step, replay.undone, replay.kind),
        (pan, true, StepKind::Pan)
    );
    assert_eq!(replay.values, Some((-0.5, 0.25)));
    assert_eq!(replay.touched.tracks.first().copied(), track);
    assert!(!replay.touched.master);
    assert_eq!(doc.take_replay(), None, "once");
    let left = ChannelMix {
        mute: true,
        solo: false,
        ..channel(-9.0)
    };
    assert_eq!(now(&doc), left);
    assert!(doc.undo().unwrap());
    assert_eq!(
        now(&doc),
        ChannelMix {
            volume_db: 0.0,
            ..left
        }
    );
    let replay = doc.take_replay().unwrap();
    assert_eq!((replay.step, replay.kind), (volume, StepKind::Volume));
    assert_eq!(replay.values, Some((-9.0, 0.0)));
    assert!(doc.redo().unwrap());
    let replay = doc.take_replay().unwrap();
    assert_eq!((replay.step, replay.undone), (volume, false));
    assert_eq!(replay.values, Some((0.0, -9.0)));
    assert!(doc.redo().unwrap());
    assert_eq!(now(&doc), ChannelMix { pan: -0.5, ..left });
    assert_read_model_is_current(&doc);

    // The master, both at once, and a new step clears what could be redone.
    assert!(doc.undo().unwrap());
    doc.apply_untracked(Op::SetChannel {
        track: None,
        mix: channel(-3.0),
    })
    .unwrap();
    assert!(doc.record_levels(None, Some(0.0), Some(0.0)));
    assert!(!doc.can_redo());
    assert!(doc.undo().unwrap());
    let replay = doc.take_replay().unwrap();
    assert!(replay.touched.master && replay.touched.tracks.is_empty());
    assert_eq!((replay.kind, replay.values), (StepKind::Volume, None));
    let master = *doc.score().mixer.channel(None).unwrap();
    assert_eq!((master.volume_db, master.pan), (0.0, 0.0));
}

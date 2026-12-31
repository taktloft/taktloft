// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an undo or redo says about its step: the kind, the value and what it changed (#863).

mod common;

use std::collections::HashSet;

use common::*;
use document::{Document, Op, Replay, StepKind, TrackProperty};
use model::{ChannelMix, NotePitch};

/// Applies `op`, undoes it and says what that did.
fn undone(document: &mut Document, op: Op) -> Replay {
    let before = document.steps_recorded();
    document.apply(op).unwrap();
    assert_eq!(document.steps_recorded(), before + 1);
    let step = document.latest_step();
    assert!(document.undo().unwrap());
    let replay = document.take_replay().unwrap();
    assert_eq!((replay.step, replay.undone), (step, true));
    replay
}

#[test]
fn every_kind_has_a_name_of_its_own() {
    let names: HashSet<&str> = StepKind::ALL.iter().map(|kind| kind.name()).collect();
    assert_eq!(names.len(), StepKind::ALL.len());
    assert!(names.contains("volume") && names.contains("removeTrack"));
}

#[test]
fn the_kind_says_what_an_operation_did() {
    let mut document = Document::from_score(fixture()).unwrap();
    let voice = voice_ref(document.score(), 0, 1, 0);
    let mut rest = beats(document.score(), 0, 0, 0)[0].clone();
    assert!(!rest.notes.is_empty());
    let with_notes = vec![rest.clone()];
    rest.notes.clear();
    let insert = |beats| Op::InsertBeats {
        voice,
        before: None,
        beats,
    };
    let replay = undone(&mut document, insert(with_notes));
    assert_eq!((replay.kind, replay.values), (StepKind::AddNotes, None));
    assert_eq!(
        undone(&mut document, insert(vec![rest])).kind,
        StepKind::InsertBeats
    );

    let track = document.score().tracks[0].id;
    let property = |property| Op::SetTrackProperty { track, property };
    let instrument = document.score().tracks[1].instrument.clone();
    assert_ne!(document.score().tracks[0].instrument, instrument);
    let lanes = Some(model::DrumLanes::of(vec![model::DrumLane::Piece(0)]));
    for (change, kind) in [
        (TrackProperty::Instrument(instrument), StepKind::Instrument),
        (TrackProperty::DrumLanes(lanes), StepKind::DrumLanes),
        (TrackProperty::Name("Bass".into()), StepKind::TrackProperty),
    ] {
        let replay = undone(&mut document, property(change));
        assert_eq!(replay.kind, kind);
        assert!(replay.touched.tracks.contains(&track));
    }
}

#[test]
fn a_fret_and_a_capo_come_with_their_values() {
    let mut document = Document::from_score(fixture()).unwrap();
    let staff = staff_id(document.score(), 0);
    let replay = undone(&mut document, Op::SetCapo { staff, fret: 3 });
    assert_eq!(replay.values, Some((3.0, 2.0)));
    document.redo().unwrap();
    let replay = document.take_replay().unwrap();
    assert_eq!((replay.undone, replay.values), (false, Some((2.0, 3.0))));

    let note = note_ref(document.score(), 0, 0, 0, 0);
    let NotePitch::Fretted { string, fret: old } = pitch(document.score(), 0, 0, 0, 0) else {
        panic!("a fretted note");
    };
    let to = Op::SetPitch {
        note,
        pitch: fret(string, old + 2),
    };
    let replay = undone(&mut document, to);
    assert_eq!(
        replay.values,
        Some((f64::from(old + 2), f64::from(old))),
        "from what it was to what it is"
    );
    assert!(replay.touched.notes.contains(&(note.beat, note.note)));
}

#[test]
fn a_replaced_voice_says_what_it_had() {
    let mut document = Document::from_score(fixture()).unwrap();
    let voice = voice_ref(document.score(), 0, 0, 0);
    let op = Op::SetVoice {
        voice,
        beats: beats(document.score(), 0, 0, 0)[..1].to_vec(),
    };
    document.apply(op).unwrap();
    let pasted = beats(document.score(), 0, 0, 0).to_vec();
    document.undo().unwrap();
    let replay = document.take_replay().unwrap();
    assert_eq!(replay.touched.replaced, [(voice, pasted)]);
}

#[test]
fn a_mixer_setting_joins_only_the_latest_step() {
    let mut document = Document::from_score(fixture()).unwrap();
    let staff = staff_id(document.score(), 0);
    let track = Some(document.score().tracks[0].id);
    let volume = |document: &Document| {
        let channel = document.score().mixer.channel(track);
        channel.map(|c| c.volume_db)
    };
    let fader = |volume_db| Op::SetChannel {
        track,
        mix: ChannelMix {
            volume_db,
            pan: 0.0,
            mute: false,
            solo: false,
        },
    };
    document.apply_untracked(fader(-1.0)).unwrap();
    document.apply(Op::SetCapo { staff, fret: 3 }).unwrap();
    let step = document.steps_recorded();
    assert!(
        !document
            .apply_to_latest_step(step + 1, fader(-9.0))
            .unwrap()
    );
    assert_eq!(volume(&document), Some(-1.0));
    assert!(document.apply_to_latest_step(step, fader(-9.0)).unwrap());
    assert_eq!(volume(&document), Some(-9.0));
    document.undo().unwrap();
    assert_eq!(volume(&document), Some(-1.0));
}

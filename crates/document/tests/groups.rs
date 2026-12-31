// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Several operations as one undo step, and as all or nothing.

mod common;

use common::*;
use document::{Document, Error, Op, StepKind};
use model::MetaField;

fn document() -> Document {
    Document::from_score(fixture()).unwrap()
}

#[test]
fn a_group_is_one_undo_step_and_sees_what_it_created() {
    let mut d = document();
    let before = d.score().clone();
    let voice = voice_ref(d.score(), 0, 5, 0);
    let template = beats(d.score(), 0, 0, 0)[..1].to_vec();
    d.group(|d| {
        d.apply(Op::InsertBeats {
            voice,
            before: None,
            beats: template,
        })?;
        let beat = d.created()[0];
        let note = d.apply(Op::AddNote {
            beat: document::BeatRef { voice, beat },
            pitch: fret(5, 9),
        })?;
        assert!(note.is_some());
        d.apply(Op::SetMeta {
            field: MetaField::Album,
            text: "x".into(),
        })
    })
    .unwrap();
    assert_eq!(d.score().meta.album, "x");
    assert_eq!(beats(d.score(), 0, 5, 0)[0].notes.len(), 2);
    assert!(d.undo().unwrap());
    assert_eq!(d.score(), &before);
    assert!(!d.can_undo());
    assert!(d.redo().unwrap());
    assert_eq!(d.score().meta.album, "x");
    assert_read_model_is_current(&d);
}

#[test]
fn a_group_or_nothing_that_fails_leaves_no_trace() {
    let mut d = document();
    let set = |d: &mut document::Document, text: &str| {
        d.apply(Op::SetMeta {
            field: MetaField::Album,
            text: text.into(),
        })
    };
    set(&mut d, "one").unwrap();
    set(&mut d, "two").unwrap();
    assert!(d.undo().unwrap());
    let before = d.score().clone();
    let failed: Result<(), Error> = d.group_or_nothing(|d| {
        set(d, "three")?;
        set(d, "four")?;
        Err(Error::Occupied)
    });
    assert!(matches!(failed, Err(Error::Occupied)));
    assert_eq!(d.score(), &before);
    // What was undone can still be redone, and the step before can still be undone.
    assert!(d.redo().unwrap());
    assert_eq!(d.score().meta.album, "two");
    d.group_or_nothing(|d| set(d, "five").and_then(|_| set(d, "six")))
        .unwrap();
    assert_eq!(d.score().meta.album, "six");
    assert!(d.undo().unwrap());
    assert_eq!(d.score().meta.album, "two");
    assert_read_model_is_current(&d);
}

/// An undo goes to what it changed (#863): not to what a failed group did.
#[test]
fn a_group_or_nothing_that_fails_is_no_undo() {
    let mut d = document();
    let failed: Result<(), Error> = d.group_or_nothing(|d| {
        d.apply(Op::SetMeta {
            field: MetaField::Album,
            text: "x".into(),
        })?;
        Err(Error::Occupied)
    });
    assert!(failed.is_err());
    assert_eq!((d.latest_step(), d.take_replay()), (0, None));
    let note = note_ref(d.score(), 0, 0, 0, 0);
    d.apply(Op::RemoveNote { note }).unwrap();
    // One that wasn't asked for yet stays.
    assert!(d.undo().unwrap());
    let failed: Result<(), Error> = d.group_or_nothing(|_| Err(Error::Occupied));
    assert!(failed.is_err());
    let replay = d.take_replay().unwrap();
    assert_eq!(replay.kind, StepKind::RemoveNotes);
    assert!(d.redo().unwrap());
}

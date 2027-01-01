// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two replicas of one document: what merges, what wins, what undo takes back.

mod common;

use common::*;
use document::{BeatRef, Document, Op, Override, VoiceRef};
use model::{NoteValue, RegionProblem};
use timing::Rational;

/// A document and a second replica of it.
fn two_replicas() -> (Document, Document) {
    let a = Document::from_score(fixture()).unwrap();
    let b = replica(&a);
    assert_eq!(a.score(), b.score());
    (a, b)
}

fn assert_converged(a: &Document, b: &Document) {
    assert_eq!(a.score(), b.score());
    assert_read_model_is_current(a);
    assert_read_model_is_current(b);
}

#[test]
fn edits_to_different_beats_of_one_bar_both_survive() {
    let (mut a, mut b) = two_replicas();
    // Both work on bar 0 of the guitar, without a connection.
    a.apply(Op::SetPitch {
        note: note_ref(a.score(), 0, 0, 0, 0),
        pitch: fret(0, 11),
    })
    .unwrap();
    b.apply(Op::SetPitch {
        note: note_ref(b.score(), 0, 0, 0, 3),
        pitch: fret(1, 12),
    })
    .unwrap();
    b.apply(Op::InsertBeat {
        voice: voice_ref(b.score(), 0, 0, 0),
        before: Some(beats(b.score(), 0, 0, 0)[2].id),
        duration: duration(NoteValue::Eighth),
    })
    .unwrap();

    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    let score = a.score();
    assert_eq!(beats(score, 0, 0, 0).len(), 5);
    assert_eq!(pitch(score, 0, 0, 0, 0), fret(0, 11));
    assert_eq!(pitch(score, 0, 0, 0, 4), fret(1, 12));
}

#[test]
fn of_two_edits_to_the_same_beat_one_wins_on_both_replicas() {
    let (mut a, mut b) = two_replicas();
    // A beat is stored as one value (ADR 0003): two people changing the same beat at the
    // same moment don't merge, the later change replaces the earlier one.
    let beat = beat_ref(a.score(), 0, 1, 1, 0);
    a.apply(Op::SetPitch {
        note: note_ref(a.score(), 0, 1, 1, 0),
        pitch: fret(0, 7),
    })
    .unwrap();
    b.apply(Op::SetDuration {
        beat,
        duration: duration(NoteValue::Quarter),
    })
    .unwrap();

    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    let merged = &beats(a.score(), 0, 1, 1)[0];
    let a_won = merged.notes[0].pitch == fret(0, 7) && merged.duration == duration(NoteValue::Half);
    let b_won =
        merged.notes[0].pitch == fret(0, 0) && merged.duration == duration(NoteValue::Quarter);
    assert!(a_won || b_won, "{merged:?}");
    // Either way the beat is whole: three notes, as before.
    assert_eq!(merged.notes.len(), 3);
}

#[test]
fn two_people_filling_the_same_empty_bar_both_keep_their_notes() {
    let (mut a, mut b) = two_replicas();
    // Bar 5 of the guitar has no voice yet on either replica.
    let voice = voice_ref(a.score(), 0, 5, 0);
    let from_a = a
        .apply(Op::InsertBeat {
            voice,
            before: None,
            duration: duration(NoteValue::Half),
        })
        .unwrap()
        .unwrap();
    let from_b = b
        .apply(Op::InsertBeat {
            voice,
            before: None,
            duration: duration(NoteValue::Whole),
        })
        .unwrap()
        .unwrap();

    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    let merged = beats(a.score(), 0, 5, 0);
    assert_eq!(merged.len(), 2);
    assert!(merged.iter().any(|beat| beat.id == from_a));
    assert!(merged.iter().any(|beat| beat.id == from_b));
    // The bar is now too full (6/4 in a 4/4 bar): shown as a warning, not prevented.
    let filled: Rational = merged.iter().map(|beat| beat.bar_fill()).sum();
    assert_eq!(filled, Rational::new(3, 2));
}

#[test]
fn undo_takes_back_only_your_own_operations() {
    let (mut a, mut b) = two_replicas();
    let original = pitch(a.score(), 0, 0, 0, 0);
    a.apply(Op::SetPitch {
        note: note_ref(a.score(), 0, 0, 0, 0),
        pitch: fret(0, 11),
    })
    .unwrap();
    sync(&mut a, &mut b);
    // B's change is the newest one in the document.
    b.apply(Op::SetPitch {
        note: note_ref(b.score(), 1, 0, 0, 0),
        pitch: model::NotePitch::Drum { piece: 1 },
    })
    .unwrap();
    sync(&mut a, &mut b);

    // A's undo skips it and takes back A's own change.
    assert!(a.undo().unwrap());
    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    assert_eq!(pitch(b.score(), 0, 0, 0, 0), original);
    assert_eq!(
        pitch(b.score(), 1, 0, 0, 0),
        model::NotePitch::Drum { piece: 1 }
    );
    // B never did anything A could undo further, and B's own undo still works.
    assert!(!a.can_undo());
    assert!(b.undo().unwrap());
    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    assert_eq!(a.score(), &fixture());
}

#[test]
fn a_deleted_bar_keeps_what_others_wrote_into_it() {
    let (mut a, mut b) = two_replicas();
    let bar = bar_id(a.score(), 2);
    // A deletes bar 2 while B, offline, adds a note to it.
    a.apply(Op::DeleteMasterBar { bar }).unwrap();
    let added = b
        .apply(Op::AddNote {
            beat: beat_ref(b.score(), 0, 2, 0, 0),
            pitch: fret(5, 5),
        })
        .unwrap()
        .unwrap();

    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    assert_eq!(a.score().master_bars.len(), 5);
    assert!(a.score().master_bar_index(bar).is_none());

    // A changes their mind. The bar is back for everyone, with B's note in it.
    assert!(a.undo().unwrap());
    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    assert_eq!(b.score().master_bars[2].id, bar);
    let notes = &beats(b.score(), 0, 2, 0)[0].notes;
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[1].id, added);
}

#[test]
fn bars_inserted_at_the_same_place_are_both_kept() {
    let (mut a, mut b) = two_replicas();
    let before = bar_id(a.score(), 1);
    let from_a = a
        .apply(Op::InsertMasterBar {
            before: Some(before),
            time_signature: signature(3, 4),
        })
        .unwrap()
        .unwrap();
    let from_b = b
        .apply(Op::InsertMasterBar {
            before: Some(before),
            time_signature: signature(5, 4),
        })
        .unwrap()
        .unwrap();
    // B already writes into its new bar.
    b.apply(Op::InsertBeat {
        voice: VoiceRef {
            staff: staff_id(b.score(), 1),
            bar: from_b,
            voice: 0,
        },
        before: None,
        duration: duration(NoteValue::Quarter),
    })
    .unwrap();

    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    let score = a.score();
    assert_eq!(score.master_bars.len(), 8);
    let index_a = score.master_bar_index(from_a).unwrap();
    let index_b = score.master_bar_index(from_b).unwrap();
    // Both sit between the old bars 0 and 1, in the same order on both replicas.
    assert_eq!(index_a.min(index_b), 1);
    assert_eq!(index_a.max(index_b), 2);
    assert_eq!(score.master_bars[3].id, before);
    assert_eq!(score.tracks[1].staves[0].bars[index_b].voices.len(), 1);
    assert!(score.tracks[1].staves[0].bars[index_a].voices.is_empty());
}

#[test]
fn a_bar_moved_by_one_and_edited_by_another_is_moved_and_edited() {
    let (mut a, mut b) = two_replicas();
    let bar = bar_id(a.score(), 0);
    a.apply(Op::MoveMasterBar { bar, before: None }).unwrap();
    b.apply(Op::SetPitch {
        note: note_ref(b.score(), 0, 0, 0, 2),
        pitch: fret(2, 9),
    })
    .unwrap();
    b.apply(Op::SetTimeSignature {
        bar,
        time_signature: signature(9, 8),
    })
    .unwrap();

    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    let score = a.score();
    assert_eq!(score.master_bars[5].id, bar);
    assert_eq!(score.master_bars[5].time_signature, signature(9, 8));
    assert_eq!(pitch(score, 0, 5, 0, 2), fret(2, 9));
    // The first section started at the moved bar and moved with it: now the "Verse"
    // section comes first.
    let names: Vec<&str> = score.sections.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["Verse", "Intro"]);
}

#[test]
fn a_region_that_stops_fitting_after_a_merge_is_reported_on_both_replicas() {
    let (mut a, mut b) = two_replicas();
    let staff = staff_id(a.score(), 0);
    // A gives the guitar three bars of 5/8 in place of bars 4 and 5 (7/8 + 4/4 = 15/8).
    let region = a
        .apply(Op::AddMeterRegion {
            staff,
            first_bar: bar_id(a.score(), 4),
            last_bar: bar_id(a.score(), 5),
            time_signatures: vec![signature(5, 8); 3],
        })
        .unwrap()
        .unwrap();
    let local = a.score().tracks[0].staves[0].regions[0].bars[0].id;
    let voice = VoiceRef {
        staff,
        bar: local,
        voice: 0,
    };
    let beat = a
        .apply(Op::InsertBeat {
            voice,
            before: None,
            duration: duration(NoteValue::Eighth),
        })
        .unwrap()
        .unwrap();
    // Meanwhile B inserts a bar between bars 4 and 5.
    b.apply(Op::InsertMasterBar {
        before: Some(bar_id(b.score(), 5)),
        time_signature: signature(4, 4),
    })
    .unwrap();

    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    for document in [&a, &b] {
        let score = document.score();
        let guitar = &score.tracks[0].staves[0];
        assert_eq!(
            score.region_problems(guitar),
            vec![(
                region,
                RegionProblem::LengthMismatch {
                    master: Rational::new(23, 8),
                    local: Rational::new(15, 8),
                }
            )]
        );
        // Nothing was lost or repaired behind anyone's back.
        assert_eq!(guitar.regions[0].bars.len(), 3);
        assert_eq!(guitar.regions[0].bars[0].bar.voices[0].beats[0].id, beat);
    }

    // B, who has never seen the region before, can write into its local bars.
    b.apply(Op::AddNote {
        beat: BeatRef { voice, beat },
        pitch: fret(3, 3),
    })
    .unwrap();
    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    let local_bar = &a.score().tracks[0].staves[0].regions[0].bars[0].bar;
    assert_eq!(local_bar.voices[0].beats[0].notes[0].pitch, fret(3, 3));
}

#[test]
fn updates_may_arrive_twice_and_in_pieces() {
    let (mut a, mut b) = two_replicas();
    let start = b.version();
    a.apply(Op::SetPitch {
        note: note_ref(a.score(), 0, 0, 0, 0),
        pitch: fret(0, 1),
    })
    .unwrap();
    let middle = a.version();
    a.apply(Op::SetPitch {
        note: note_ref(a.score(), 0, 0, 0, 1),
        pitch: fret(1, 1),
    })
    .unwrap();

    let first = a.updates_since(&start).unwrap();
    let second = a.updates_since(&middle).unwrap();
    // The later update first: it waits until the one it builds on has arrived.
    let untouched = b.score().clone();
    b.apply_updates(&second).unwrap();
    assert_eq!(b.score(), &untouched);
    b.apply_updates(&first).unwrap();
    b.apply_updates(&first).unwrap();
    b.apply_updates(&second).unwrap();
    assert_converged(&a, &b);

    // Nothing left to exchange.
    assert_eq!(a.version(), b.version());
    assert!(b.updates_since(&a.version()).unwrap().len() < 64);
    assert!(Document::open(b"junk").is_err());
    assert!(b.apply_updates(b"junk").is_err());
    assert_converged(&a, &b);
}

#[test]
fn undo_keeps_what_others_did_to_the_same_beat_afterwards() {
    let (mut a, mut b) = two_replicas();
    // The chord in voice 1 of bar 1 has three notes. A changes the first one.
    let chord = beat_ref(a.score(), 0, 1, 1, 0);
    let notes: Vec<_> = beats(a.score(), 0, 1, 1)[0]
        .notes
        .iter()
        .map(|n| n.id)
        .collect();
    a.apply(Op::SetPitch {
        note: document::NoteRef {
            beat: chord,
            note: notes[0],
        },
        pitch: fret(0, 3),
    })
    .unwrap();
    sync(&mut a, &mut b);
    // Then B changes the third note and adds a fourth.
    b.apply(Op::SetPitch {
        note: document::NoteRef {
            beat: chord,
            note: notes[2],
        },
        pitch: fret(2, 4),
    })
    .unwrap();
    b.apply(Op::AddNote {
        beat: chord,
        pitch: fret(3, 2),
    })
    .unwrap();
    sync(&mut a, &mut b);

    // A's undo sets A's note back and nothing else, although the whole chord is one value
    // in the store.
    assert!(a.undo().unwrap());
    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    let chord = &beats(a.score(), 0, 1, 1)[0];
    let pitches: Vec<_> = chord.notes.iter().map(|note| note.pitch).collect();
    assert_eq!(
        pitches,
        vec![fret(0, 0), fret(1, 2), fret(2, 4), fret(3, 2)]
    );

    // Redo brings A's change back, again without touching B's.
    assert!(a.redo().unwrap());
    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    let chord = &beats(b.score(), 0, 1, 1)[0];
    assert_eq!(chord.notes[0].pitch, fret(0, 3));
    assert_eq!(chord.notes[2].pitch, fret(2, 4));
    assert_eq!(chord.notes.len(), 4);
}

#[test]
fn an_undo_whose_target_is_gone_is_skipped() {
    let (mut a, mut b) = two_replicas();
    let note = note_ref(a.score(), 0, 0, 0, 1);
    a.apply(Op::SetPitch {
        note,
        pitch: fret(0, 9),
    })
    .unwrap();
    a.apply(Op::SetPitch {
        note: note_ref(a.score(), 0, 3, 0, 0),
        pitch: fret(0, 8),
    })
    .unwrap();
    sync(&mut a, &mut b);
    // B deletes the beat A changed first.
    b.apply(Op::DeleteBeat { beat: note.beat }).unwrap();
    sync(&mut a, &mut b);
    let merged = a.score().clone();

    // A undoes both changes. The second one is taken back; the first has nothing left to
    // act on and is skipped without an error.
    assert!(a.undo().unwrap());
    assert_ne!(a.score(), &merged);
    let after_first_undo = a.score().clone();
    assert!(a.undo().unwrap());
    assert_eq!(a.score(), &after_first_undo);
    assert!(!a.undo().unwrap());
    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    assert_eq!(beats(b.score(), 0, 0, 0).len(), 3);
}

#[test]
fn an_undone_deletion_puts_the_beat_back_where_it_was() {
    let (mut a, mut b) = two_replicas();
    let ids: Vec<_> = beats(a.score(), 0, 0, 0)
        .iter()
        .map(|beat| beat.id)
        .collect();
    // A deletes the second beat of four.
    a.apply(Op::DeleteBeat {
        beat: beat_ref(a.score(), 0, 0, 0, 1),
    })
    .unwrap();
    sync(&mut a, &mut b);
    // B inserts a beat at the very beginning.
    let new = b
        .apply(Op::InsertBeat {
            voice: voice_ref(b.score(), 0, 0, 0),
            before: Some(ids[0]),
            duration: duration(NoteValue::Eighth),
        })
        .unwrap()
        .unwrap();
    sync(&mut a, &mut b);

    assert!(a.undo().unwrap());
    sync(&mut a, &mut b);
    assert_converged(&a, &b);
    let order: Vec<_> = beats(a.score(), 0, 0, 0)
        .iter()
        .map(|beat| beat.id)
        .collect();
    // Same beat, same ID, in front of the beat it used to be in front of.
    assert_eq!(order, vec![new, ids[0], ids[1], ids[2], ids[3]]);
}

// ---- Reporting what a merge threw away (ADR 0003, decision 14) ------------------------------

#[test]
fn edits_that_merge_report_nothing() {
    let (mut a, mut b) = two_replicas();
    // Different beats of the same bar, at the same time.
    a.apply(Op::SetPitch {
        note: note_ref(a.score(), 0, 0, 0, 0),
        pitch: fret(0, 11),
    })
    .unwrap();
    b.apply(Op::SetPitch {
        note: note_ref(b.score(), 0, 0, 0, 1),
        pitch: fret(0, 12),
    })
    .unwrap();
    assert_eq!(sync(&mut a, &mut b), (vec![], vec![]));

    // The same beat, one after the other: B had seen A's change.
    a.apply(Op::SetPitch {
        note: note_ref(a.score(), 0, 0, 0, 0),
        pitch: fret(0, 3),
    })
    .unwrap();
    sync(&mut a, &mut b);
    b.apply(Op::SetPitch {
        note: note_ref(b.score(), 0, 0, 0, 0),
        pitch: fret(0, 4),
    })
    .unwrap();
    assert_eq!(sync(&mut a, &mut b), (vec![], vec![]));
}

#[test]
fn two_edits_to_the_same_beat_are_reported_on_both_replicas() {
    let (mut a, mut b) = two_replicas();
    let beat = beat_ref(a.score(), 0, 1, 1, 0);
    a.apply(Op::SetPitch {
        note: note_ref(a.score(), 0, 1, 1, 0),
        pitch: fret(0, 7),
    })
    .unwrap();
    b.apply(Op::SetDuration {
        beat,
        duration: duration(NoteValue::Quarter),
    })
    .unwrap();

    let (at_a, at_b) = sync(&mut a, &mut b);
    assert_converged(&a, &b);
    assert_eq!(at_a.len(), 1, "{at_a:?}");
    assert_eq!(at_b.len(), 1, "{at_b:?}");
    let (report, other) = (&at_a[0], &at_b[0]);
    // Both name the same beat, where it is, and the same loser and winner.
    assert_eq!(
        (report.beat, report.staff, report.bar, report.voice),
        (beat.beat, beat.voice.staff, beat.voice.bar, 1)
    );
    assert_eq!(
        (report.lost, report.replaced_by),
        (other.lost, other.replaced_by)
    );
    assert_eq!(report.lost_here, !other.lost_here);

    // And they name the right one: the change that is not in the merged beat.
    let merged = &beats(a.score(), 0, 1, 1)[0];
    let a_won = merged.notes[0].pitch == fret(0, 7);
    let (winner, loser) = if a_won {
        (a.session(), b.session())
    } else {
        (b.session(), a.session())
    };
    assert_eq!((report.lost, report.replaced_by), (loser, Some(winner)));
    assert_eq!(report.lost_here, !a_won);
}

#[test]
fn an_edit_to_a_beat_that_the_other_deleted_is_reported() {
    let (mut a, mut b) = two_replicas();
    let beat = beat_ref(a.score(), 0, 0, 0, 2);
    a.apply(Op::SetPitch {
        note: note_ref(a.score(), 0, 0, 0, 2),
        pitch: fret(3, 9),
    })
    .unwrap();
    b.apply(Op::DeleteBeat { beat }).unwrap();

    let (at_a, at_b) = sync(&mut a, &mut b);
    assert_converged(&a, &b);
    assert!(beats(a.score(), 0, 0, 0).iter().all(|b| b.id != beat.beat));
    let expected = |lost_here| Override {
        beat: beat.beat,
        staff: beat.voice.staff,
        bar: beat.voice.bar,
        voice: 0,
        lost: a.session(),
        replaced_by: None,
        lost_here,
    };
    assert_eq!(at_a, vec![expected(true)]);
    assert_eq!(at_b, vec![expected(false)]);
}

#[test]
fn an_edit_in_a_bar_that_the_other_deleted_is_reported() {
    let (mut a, mut b) = two_replicas();
    let bar = bar_id(a.score(), 2);
    a.apply(Op::DeleteMasterBar { bar }).unwrap();
    let beat = beat_ref(b.score(), 0, 2, 0, 0);
    b.apply(Op::AddNote {
        beat,
        pitch: fret(5, 5),
    })
    .unwrap();

    let (at_a, at_b) = sync(&mut a, &mut b);
    assert_eq!(at_a.len(), 1, "{at_a:?}");
    assert_eq!(at_b.len(), 1, "{at_b:?}");
    for (report, lost_here) in [(&at_a[0], false), (&at_b[0], true)] {
        assert_eq!((report.beat, report.bar), (beat.beat, bar));
        assert_eq!((report.lost, report.replaced_by), (b.session(), None));
        assert_eq!(report.lost_here, lost_here);
    }
}

/// The autosave's first snapshot is taken on another thread while the song can already be
/// edited (#939).
#[test]
fn the_read_model_has_every_edit_made_while_another_thread_takes_snapshots() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let mut doc = Document::from_score(fixture()).unwrap();
    let (mut first, mut second) = (doc.score().tracks[0].id, doc.score().tracks[1].id);
    let handle = doc.store_handle();
    let done = AtomicBool::new(false);
    let missed = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                handle.snapshot().unwrap();
                // Lets the edits have their turn, too.
                std::thread::sleep(std::time::Duration::from_micros(50));
            }
        });
        let mut missed = 0;
        for _ in 0..5000 {
            let moved = doc.apply(Op::MoveTrack {
                track: second,
                before: Some(first),
            });
            missed += usize::from(moved.is_err() || doc.score().tracks[0].id != second);
            (first, second) = (second, first);
        }
        done.store(true, Ordering::Relaxed);
        missed
    });
    assert_eq!(missed, 0);
    assert_read_model_is_current(&doc);
}

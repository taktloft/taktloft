// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! One replica: saving and opening, every operation, undo and redo, errors.

mod common;

use common::*;
use document::{BeatRef, Change, Document, Error, NoteRef, Op, VoiceRef};
use model::{Clef, Id, NotePitch, NoteValue, RegionProblem, Score};
use timing::Rational;

#[test]
fn a_document_opens_as_it_was_saved() {
    let score = fixture();
    let document = Document::from_score(score.clone()).unwrap();
    assert_eq!(document.score(), &score);
    assert_read_model_is_current(&document);

    let opened = Document::open(&document.snapshot().unwrap()).unwrap();
    assert_eq!(opened.score(), &score);

    let compact = document.compact_snapshot().unwrap();
    assert!(compact.len() < document.snapshot().unwrap().len());
    assert_eq!(Document::open(&compact).unwrap().score(), &score);
}

#[test]
fn opening_something_else_is_an_error() {
    assert!(Document::open(b"not a document").is_err());
    assert!(Document::open(&[]).is_err());
}

#[test]
fn changing_a_fret_changes_one_note_and_reports_one_bar() {
    let mut document = Document::from_score(fixture()).unwrap();
    let before = document.score().clone();
    assert_eq!(document.take_changes(), Vec::new());

    let note = note_ref(document.score(), 0, 2, 0, 1);
    let created = document
        .apply(Op::SetPitch {
            note,
            pitch: fret(3, 12),
        })
        .unwrap();
    assert_eq!(created, None);

    let score = document.score();
    assert_eq!(pitch(score, 0, 2, 0, 1), fret(3, 12));
    // The note is still the same object, and nothing else moved.
    assert_eq!(beats(score, 0, 2, 0)[1].notes[0].id, note.note);
    let mut expected = before;
    expected.tracks[0].staves[0].bars[2].voices[0].beats[1].notes[0].pitch = fret(3, 12);
    assert_eq!(score, &expected);
    assert_read_model_is_current(&document);

    assert_eq!(
        document.take_changes(),
        vec![Change::Bar {
            staff: note.beat.voice.staff,
            bar: note.beat.voice.bar,
        }]
    );
    assert_eq!(document.take_changes(), Vec::new());
}

#[test]
fn notes_and_beats_can_be_added_changed_and_removed() {
    let mut document = Document::from_score(fixture()).unwrap();

    // A second note on the first beat of bar 0.
    let beat = beat_ref(document.score(), 0, 0, 0, 0);
    let added = document
        .apply(Op::AddNote {
            beat,
            pitch: fret(4, 7),
        })
        .unwrap()
        .expect("AddNote creates a note");
    let notes = &beats(document.score(), 0, 0, 0)[0].notes;
    assert_eq!(notes.len(), 2);
    assert_eq!((notes[1].id, notes[1].pitch), (added, fret(4, 7)));

    // Remove the original note; the added one stays.
    let original = note_ref(document.score(), 0, 0, 0, 0);
    document.apply(Op::RemoveNote { note: original }).unwrap();
    let notes = &beats(document.score(), 0, 0, 0)[0].notes;
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].id, added);

    // Remove that one too: the beat is now a rest, and still there.
    document
        .apply(Op::RemoveNote {
            note: NoteRef { beat, note: added },
        })
        .unwrap();
    assert!(beats(document.score(), 0, 0, 0)[0].is_rest());

    document
        .apply(Op::SetDuration {
            beat,
            duration: duration(NoteValue::Eighth),
        })
        .unwrap();
    assert_eq!(
        beats(document.score(), 0, 0, 0)[0].duration,
        duration(NoteValue::Eighth)
    );

    // A rest in front of the third beat, and one at the end.
    let voice = voice_ref(document.score(), 0, 0, 0);
    let third = beats(document.score(), 0, 0, 0)[2].id;
    let inserted = document
        .apply(Op::InsertBeat {
            voice,
            before: Some(third),
            duration: duration(NoteValue::Sixteenth),
        })
        .unwrap()
        .expect("InsertBeat creates a beat");
    let appended = document
        .apply(Op::InsertBeat {
            voice,
            before: None,
            duration: duration(NoteValue::Sixteenth),
        })
        .unwrap()
        .unwrap();
    let ids: Vec<Id> = beats(document.score(), 0, 0, 0)
        .iter()
        .map(|b| b.id)
        .collect();
    assert_eq!(ids.len(), 6);
    assert_eq!(ids[2], inserted);
    assert_eq!(ids[3], third);
    assert_eq!(ids[5], appended);

    document
        .apply(Op::DeleteBeat {
            beat: BeatRef {
                voice,
                beat: inserted,
            },
        })
        .unwrap();
    assert_eq!(beats(document.score(), 0, 0, 0).len(), 5);
    assert_read_model_is_current(&document);
}

#[test]
fn an_empty_bar_gets_a_voice_with_its_first_beat_and_loses_it_with_its_last() {
    let mut document = Document::from_score(fixture()).unwrap();
    // Bar 5 of the guitar is empty; write into its second voice.
    let voice = voice_ref(document.score(), 0, 5, 1);
    assert!(
        document.score().tracks[0].staves[0].bars[5]
            .voices
            .is_empty()
    );

    let beat = document
        .apply(Op::InsertBeat {
            voice,
            before: None,
            duration: duration(NoteValue::Whole),
        })
        .unwrap()
        .unwrap();
    let bar = &document.score().tracks[0].staves[0].bars[5];
    assert_eq!(bar.voices.len(), 1);
    assert_eq!(bar.voices[0].slot, 1);
    assert_eq!(bar.voices[0].beats[0].id, beat);

    document
        .apply(Op::DeleteBeat {
            beat: BeatRef { voice, beat },
        })
        .unwrap();
    assert!(
        document.score().tracks[0].staves[0].bars[5]
            .voices
            .is_empty()
    );
    assert_read_model_is_current(&document);

    // The emptied voice still opens.
    let opened = Document::open(&document.snapshot().unwrap()).unwrap();
    assert_eq!(opened.score(), document.score());
}

#[test]
fn every_operation_is_one_undo_step() {
    let mut document = Document::from_score(fixture()).unwrap();
    assert!(!document.can_undo());
    assert!(!document.undo().unwrap());

    // Apply a series of different operations and remember the score after each.
    let mut states: Vec<Score> = vec![document.score().clone()];
    let voice = voice_ref(document.score(), 0, 1, 0);
    let ops = vec![
        Op::SetPitch {
            note: note_ref(document.score(), 0, 1, 0, 0),
            pitch: fret(0, 9),
        },
        Op::AddNote {
            beat: beat_ref(document.score(), 0, 1, 0, 1),
            pitch: fret(5, 3),
        },
        Op::InsertBeat {
            voice,
            before: None,
            duration: duration(NoteValue::Half),
        },
        Op::DeleteBeat {
            beat: beat_ref(document.score(), 0, 1, 0, 2),
        },
        Op::SetDuration {
            beat: beat_ref(document.score(), 1, 0, 0, 7),
            duration: duration(NoteValue::Quarter),
        },
        Op::InsertMasterBar {
            before: Some(bar_id(document.score(), 2)),
            time_signature: signature(5, 4),
        },
        Op::SetVoice {
            voice: voice_ref(document.score(), 1, 4, 0),
            beats: beats(document.score(), 1, 0, 0).to_vec(),
        },
        Op::MoveMasterBar {
            bar: bar_id(document.score(), 0),
            before: None,
        },
        Op::SetTimeSignature {
            bar: bar_id(document.score(), 3),
            time_signature: signature(3, 4),
        },
        Op::DeleteMasterBar {
            bar: bar_id(document.score(), 1),
        },
        Op::AddMeterRegion {
            staff: staff_id(document.score(), 0),
            first_bar: bar_id(document.score(), 2),
            last_bar: bar_id(document.score(), 3),
            time_signatures: vec![signature(7, 8), signature(7, 8), signature(1, 4)],
        },
    ];
    for op in ops {
        document.apply(op).unwrap();
        assert_ne!(document.score(), states.last().unwrap());
        assert_read_model_is_current(&document);
        states.push(document.score().clone());
    }

    // Undo walks back through exactly these states, redo forward again.
    for expected in states.iter().rev().skip(1) {
        assert!(document.undo().unwrap());
        assert_eq!(document.score(), expected);
        assert_read_model_is_current(&document);
    }
    assert!(!document.can_undo());
    for expected in states.iter().skip(1) {
        assert!(document.redo().unwrap());
        assert_eq!(document.score(), expected);
        assert_read_model_is_current(&document);
    }
    assert!(!document.can_redo());
}

#[test]
fn a_failed_operation_changes_nothing() {
    let mut document = Document::from_score(fixture()).unwrap();
    let before = document.score().clone();
    let unknown = Id {
        origin: 99,
        counter: 99,
    };
    let voice = voice_ref(document.score(), 0, 0, 0);
    let beat = beat_ref(document.score(), 0, 0, 0, 0);

    let failing = vec![
        Op::InsertBeat {
            voice: VoiceRef {
                staff: unknown,
                ..voice
            },
            before: None,
            duration: duration(NoteValue::Quarter),
        },
        Op::InsertBeat {
            voice: VoiceRef {
                bar: unknown,
                ..voice
            },
            before: None,
            duration: duration(NoteValue::Quarter),
        },
        Op::InsertBeat {
            voice,
            before: Some(unknown),
            duration: duration(NoteValue::Quarter),
        },
        Op::DeleteBeat {
            beat: BeatRef {
                voice,
                beat: unknown,
            },
        },
        Op::SetPitch {
            note: NoteRef {
                beat,
                note: unknown,
            },
            pitch: fret(0, 0),
        },
        Op::RemoveNote {
            note: NoteRef {
                beat,
                note: unknown,
            },
        },
        Op::InsertMasterBar {
            before: Some(unknown),
            time_signature: signature(4, 4),
        },
        Op::DeleteMasterBar { bar: unknown },
        Op::MoveMasterBar {
            bar: bar_id(document.score(), 0),
            before: Some(unknown),
        },
        Op::AddMeterRegion {
            staff: staff_id(document.score(), 0),
            first_bar: bar_id(document.score(), 0),
            last_bar: unknown,
            time_signatures: vec![signature(4, 4)],
        },
        Op::RemoveMeterRegion {
            staff: staff_id(document.score(), 0),
            region: unknown,
        },
    ];
    for op in failing {
        let error = document.apply(op.clone()).unwrap_err();
        assert!(
            matches!(error, Error::NotFound(_, id) if id == unknown),
            "{op:?}: {error}"
        );
    }
    let error = document
        .apply(Op::InsertBeat {
            voice: VoiceRef { voice: 4, ..voice },
            before: None,
            duration: duration(NoteValue::Quarter),
        })
        .unwrap_err();
    assert!(matches!(error, Error::InvalidVoice(4)));
    assert_eq!(
        error.to_string(),
        "voice 4 does not exist: a bar has voices 0 to 3"
    );

    assert_eq!(document.score(), &before);
    assert_eq!(document.take_changes(), Vec::new());
    assert!(!document.can_undo());
    assert_read_model_is_current(&document);
}

#[test]
fn a_new_master_bar_appears_in_every_track() {
    let mut document = Document::from_score(fixture()).unwrap();
    let old_third = bar_id(document.score(), 3);

    // In front of bar 3, where the second section starts and a tempo change sits.
    let new_bar = document
        .apply(Op::InsertMasterBar {
            before: Some(old_third),
            time_signature: signature(6, 8),
        })
        .unwrap()
        .expect("InsertMasterBar creates a master bar");

    let score = document.score();
    assert_eq!(score.master_bars.len(), 7);
    assert_eq!(score.master_bars[3].id, new_bar);
    assert_eq!(score.master_bars[3].time_signature, signature(6, 8));
    // It continues the key of the bar in front of it.
    assert_eq!(
        score.master_bars[3].key_signature,
        score.master_bars[2].key_signature
    );
    assert_eq!(score.master_bars[4].id, old_third);
    for track in &score.tracks {
        let staff = &track.staves[0];
        assert_eq!(staff.bars.len(), 7);
        assert!(staff.bars[3].voices.is_empty());
        // The new bar takes the clef of the bar in front of it.
        assert_eq!(staff.bars[3].clef, staff.bars[2].clef);
    }
    // The section and the tempo change stay with their bar, one position later.
    assert_eq!(score.sections[1].first_bar, 4);
    assert_eq!(score.tempo_changes[1].bar, 4);
    // The guitar's 7/8 bar moved along with its notes.
    assert_eq!(beats(score, 0, 5, 0).len(), 7);

    // Reported: the bar list changed (tempo positions with it), and each staff has a new bar.
    assert_eq!(
        document.take_changes(),
        vec![
            Change::MasterBars,
            Change::Tempo,
            Change::Bar {
                staff: staff_id(document.score(), 0),
                bar: new_bar,
            },
            Change::Bar {
                staff: staff_id(document.score(), 1),
                bar: new_bar,
            },
        ]
    );

    // At the very beginning and at the very end.
    let first = bar_id(document.score(), 0);
    document
        .apply(Op::InsertMasterBar {
            before: Some(first),
            time_signature: signature(2, 4),
        })
        .unwrap();
    let last = document
        .apply(Op::InsertMasterBar {
            before: None,
            time_signature: signature(2, 4),
        })
        .unwrap()
        .unwrap();
    let score = document.score();
    assert_eq!(score.master_bars.len(), 9);
    assert_eq!(score.master_bars[1].id, first);
    assert_eq!(score.master_bars[8].id, last);
    assert_eq!(score.tracks[0].staves[0].bars[0].clef, Clef::Bass);
    assert_eq!(score.tracks[1].staves[0].bars[8].clef, Clef::Neutral);
    assert_eq!(score.sections[0].first_bar, 1);
    assert_read_model_is_current(&document);

    // The new bars can be written into like any other.
    let voice = VoiceRef {
        staff: staff_id(document.score(), 1),
        bar: last,
        voice: 0,
    };
    document
        .apply(Op::InsertBeat {
            voice,
            before: None,
            duration: duration(NoteValue::Half),
        })
        .unwrap();
    assert_eq!(beats(document.score(), 1, 8, 0).len(), 1);
}

#[test]
fn a_deleted_master_bar_comes_back_with_its_content() {
    let mut document = Document::from_score(fixture()).unwrap();
    let before = document.score().clone();
    let bar = bar_id(document.score(), 3);

    document.apply(Op::DeleteMasterBar { bar }).unwrap();
    let score = document.score();
    assert_eq!(score.master_bars.len(), 5);
    assert_eq!(score.tracks[0].staves[0].bars.len(), 5);
    // The section that started at the bar and the tempo change in it are gone with it.
    assert_eq!(score.sections.len(), 1);
    assert_eq!(score.tempo_changes.len(), 1);
    // The 7/8 bar moved up.
    assert_eq!(beats(score, 0, 3, 0).len(), 7);
    assert_read_model_is_current(&document);

    document.undo().unwrap();
    assert_eq!(document.score(), &before);
}

#[test]
fn a_moved_master_bar_takes_its_content_along() {
    let mut document = Document::from_score(fixture()).unwrap();
    let ids: Vec<Id> = document.score().master_bars.iter().map(|b| b.id).collect();
    let seven_eight = ids[4];

    // To the front.
    document
        .apply(Op::MoveMasterBar {
            bar: seven_eight,
            before: Some(ids[0]),
        })
        .unwrap();
    let order: Vec<Id> = document.score().master_bars.iter().map(|b| b.id).collect();
    assert_eq!(order, vec![ids[4], ids[0], ids[1], ids[2], ids[3], ids[5]]);
    assert_eq!(beats(document.score(), 0, 0, 0).len(), 7);
    assert_eq!(document.score().sections[0].first_bar, 1);

    // Forward, in front of the last bar.
    document
        .apply(Op::MoveMasterBar {
            bar: seven_eight,
            before: Some(ids[5]),
        })
        .unwrap();
    let order: Vec<Id> = document.score().master_bars.iter().map(|b| b.id).collect();
    assert_eq!(order, ids);

    // To the end; then "in front of itself" changes nothing.
    document
        .apply(Op::MoveMasterBar {
            bar: seven_eight,
            before: None,
        })
        .unwrap();
    document
        .apply(Op::MoveMasterBar {
            bar: seven_eight,
            before: Some(seven_eight),
        })
        .unwrap();
    let order: Vec<Id> = document.score().master_bars.iter().map(|b| b.id).collect();
    assert_eq!(order, vec![ids[0], ids[1], ids[2], ids[3], ids[5], ids[4]]);
    assert_eq!(beats(document.score(), 0, 5, 0).len(), 7);
    assert_read_model_is_current(&document);
}

#[test]
fn a_time_signature_change_keeps_the_section() {
    let mut document = Document::from_score(fixture()).unwrap();
    let bar = bar_id(document.score(), 3);
    document
        .apply(Op::SetTimeSignature {
            bar,
            time_signature: signature(12, 8),
        })
        .unwrap();
    let score = document.score();
    assert_eq!(score.master_bars[3].time_signature, signature(12, 8));
    assert_eq!(score.sections[1].first_bar, 3);
    assert_eq!(score.sections[1].name, "Verse");
    // Opened again, too: the section is stored with the bar.
    let opened = Document::open(&document.snapshot().unwrap()).unwrap();
    assert_eq!(opened.score(), score);
}

#[test]
fn a_paste_is_a_copy_and_one_undo_step() {
    let mut document = Document::from_score(fixture()).unwrap();
    let before = document.score().clone();

    // Paste the guitar's bars 0 and 1 over its bars 2 and 3.
    let ops: Vec<Op> = [(0, 2), (1, 3)]
        .into_iter()
        .map(|(from, to)| Op::SetVoice {
            voice: voice_ref(&before, 0, to, 0),
            beats: beats(&before, 0, from, 0).to_vec(),
        })
        .collect();
    document.apply_group(ops).unwrap();

    let score = document.score();
    for (from, to) in [(0, 2), (1, 3)] {
        let source = beats(score, 0, from, 0);
        let pasted = beats(score, 0, to, 0);
        assert_eq!(pasted.len(), source.len());
        for (copy, original) in pasted.iter().zip(source) {
            // Same music, different objects.
            assert_eq!(copy.duration, original.duration);
            assert_eq!(copy.notes[0].pitch, original.notes[0].pitch);
            assert_ne!(copy.id, original.id);
            assert_ne!(copy.notes[0].id, original.notes[0].id);
        }
    }
    assert_read_model_is_current(&document);

    assert!(document.undo().unwrap());
    assert_eq!(document.score(), &before);
    assert!(!document.can_undo());
}

#[test]
fn a_meter_region_gives_a_staff_its_own_bars() {
    let mut document = Document::from_score(fixture()).unwrap();
    let staff = staff_id(document.score(), 0);
    let first_bar = bar_id(document.score(), 0);
    let last_bar = bar_id(document.score(), 2);

    // The three bars of 4/4 of the first section are 24 eighths: 7 + 7 + 7 + 3.
    let region = document
        .apply(Op::AddMeterRegion {
            staff,
            first_bar,
            last_bar,
            time_signatures: vec![
                signature(7, 8),
                signature(7, 8),
                signature(7, 8),
                signature(3, 8),
            ],
        })
        .unwrap()
        .expect("AddMeterRegion creates a region");
    assert_eq!(document.take_changes(), vec![Change::Staff { staff }]);

    let score = document.score();
    let guitar = &score.tracks[0].staves[0];
    assert_eq!(guitar.regions.len(), 1);
    assert_eq!(guitar.regions[0].id, region);
    assert_eq!(guitar.regions[0].bars.len(), 4);
    // The local bars take the staff's clef.
    assert_eq!(guitar.regions[0].bars[0].bar.clef, Clef::Bass);
    assert_eq!(score.region_problems(guitar), Vec::new());
    // The drums are not affected.
    assert!(score.tracks[1].staves[0].regions.is_empty());
    // The guitar now has 4 local bars and the 3 master bars after them.
    let timeline = score.staff_timeline(guitar);
    assert_eq!(timeline.len(), 4 + 3);
    assert_eq!(timeline[3].start, Rational::new(21, 8));
    assert_eq!(timeline[4].start, Rational::integer(3));

    // Local bars are written into like any other bar.
    let local = guitar.regions[0].bars[1].id;
    let voice = VoiceRef {
        staff,
        bar: local,
        voice: 0,
    };
    let beat = document
        .apply(Op::InsertBeat {
            voice,
            before: None,
            duration: duration(NoteValue::Sixteenth),
        })
        .unwrap()
        .unwrap();
    document
        .apply(Op::AddNote {
            beat: BeatRef { voice, beat },
            pitch: fret(0, 5),
        })
        .unwrap();
    let local_bar = &document.score().tracks[0].staves[0].regions[0].bars[1];
    assert_eq!(local_bar.bar.voices[0].beats[0].notes[0].pitch, fret(0, 5));
    assert_eq!(
        document.take_changes(),
        vec![Change::Bar { staff, bar: local }]
    );
    assert_read_model_is_current(&document);

    // Saved and opened, the region and its notes are there.
    let opened = Document::open(&document.snapshot().unwrap()).unwrap();
    assert_eq!(opened.score(), document.score());

    // A master bar inserted inside the region is reported, and the notes are untouched.
    document
        .apply(Op::InsertMasterBar {
            before: Some(last_bar),
            time_signature: signature(4, 4),
        })
        .unwrap();
    let score = document.score();
    let guitar = &score.tracks[0].staves[0];
    assert_eq!(
        score.region_problems(guitar),
        vec![(
            region,
            RegionProblem::LengthMismatch {
                master: Rational::integer(4),
                local: Rational::integer(3),
            }
        )]
    );
    assert_eq!(guitar.regions[0].bars[1].bar.voices[0].beats.len(), 1);
    document.undo().unwrap();

    // Removing the region shows the master-grid bars again; undo brings it back, notes
    // included.
    let with_region = document.score().clone();
    document
        .apply(Op::RemoveMeterRegion { staff, region })
        .unwrap();
    let score = document.score();
    assert!(score.tracks[0].staves[0].regions.is_empty());
    assert_eq!(score.staff_timeline(&score.tracks[0].staves[0]).len(), 6);
    // Its local bars can't be written into any more.
    let error = document
        .apply(Op::InsertBeat {
            voice,
            before: None,
            duration: duration(NoteValue::Sixteenth),
        })
        .unwrap_err();
    assert!(matches!(error, Error::NotFound("bar", id) if id == local));
    document.undo().unwrap();
    assert_eq!(document.score(), &with_region);
    assert_read_model_is_current(&document);
}

#[test]
fn objects_created_in_a_session_get_that_sessions_ids() {
    let mut document = Document::from_score(fixture()).unwrap();
    let voice = voice_ref(document.score(), 0, 5, 0);
    let mut created = Vec::new();
    for _ in 0..3 {
        let beat = document
            .apply(Op::InsertBeat {
                voice,
                before: None,
                duration: duration(NoteValue::Quarter),
            })
            .unwrap()
            .unwrap();
        created.push(beat);
    }
    // Imported objects have origin 0; this session has its own, and counts from 0.
    assert!(created.iter().all(|id| id.origin != 0));
    assert!(created.iter().all(|id| id.origin == created[0].origin));
    let counters: Vec<u32> = created.iter().map(|id| id.counter).collect();
    assert_eq!(counters, vec![0, 1, 2]);

    // Opened again, the document is a new session with a new origin.
    let mut later = Document::open(&document.snapshot().unwrap()).unwrap();
    let beat = later
        .apply(Op::InsertBeat {
            voice,
            before: None,
            duration: duration(NoteValue::Quarter),
        })
        .unwrap()
        .unwrap();
    assert_ne!(beat.origin, created[0].origin);
    assert!(!created.contains(&beat));
}

#[test]
fn scores_that_break_the_rules_are_refused() {
    // What the error message must mention, and how to break the fixture.
    type Damage = fn(&mut Score);
    let broken: Vec<(&str, Damage)> = vec![
        ("has 5 bars", |score| {
            score.tracks[0].staves[0].bars.pop();
        }),
        ("voice 4", |score| {
            score.tracks[0].staves[0].bars[0].voices[0].slot = 4;
        }),
        ("voice 0 twice", |score| {
            score.tracks[0].staves[0].bars[1].voices[1].slot = 0;
        }),
        ("section 1 starts after the last bar", |score| {
            score.sections[1].first_bar = 6;
        }),
        ("section 1 doesn't start after", |score| {
            score.sections[1].first_bar = 0;
        }),
        ("tempo change 1 is after the last bar", |score| {
            score.tempo_changes[1].bar = 7;
        }),
    ];
    for (expected, damage) in broken {
        let mut score = fixture();
        damage(&mut score);
        match Document::from_score(score) {
            Err(Error::InvalidScore(message)) => {
                assert!(message.contains(expected), "{message}");
            }
            Err(other) => panic!("{expected}: unexpected error {other}"),
            Ok(_) => panic!("{expected}: accepted"),
        }
    }
}

#[test]
fn what_a_pitch_means_is_up_to_the_track() {
    // The store doesn't check that a drum track gets drum pieces: that is the editor's job.
    let mut document = Document::from_score(fixture()).unwrap();
    let note = note_ref(document.score(), 1, 0, 0, 0);
    document
        .apply(Op::SetPitch {
            note,
            pitch: NotePitch::Drum { piece: 1 },
        })
        .unwrap();
    assert_eq!(
        pitch(document.score(), 1, 0, 0, 0),
        NotePitch::Drum { piece: 1 }
    );
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The editor's operations (notes, beats, bars, sections, tempo, song information, tracks):
//! each applies, undoes exactly, redoes, and reports what changed; and how they merge.

mod common;

use common::*;
use document::{
    Change, Document, Error, NewStaff, NewTrack, NoteRef, Op, SectionText, TrackProperty,
};
use model::{
    Align, BarClef, Beat, BeatMarks, Clef, Dynamic, Fade, Humanize, Id, MasterBarProperties,
    MetaField, NoteEffects, NotePitch, NoteValue, OctaveSign, Score, Simile, StyleField,
    StyleValue, Switch, Tempo, TripletFeel,
};
use timing::Rational;

/// Applies `op`, checks the read model against the store, undoes it (the score is what it
/// was), redoes it (the score is what it was after the operation), and returns the changes
/// the operation reported and the score after it.
fn round_trip(document: &mut Document, op: Op) -> (Vec<Change>, Score) {
    let before = document.score().clone();
    document.take_changes();
    document
        .apply(op.clone())
        .unwrap_or_else(|error| panic!("{op:?}: {error}"));
    let changes = document.take_changes();
    let after = document.score().clone();
    assert_ne!(after, before, "{op:?} changed nothing");
    assert_read_model_is_current(document);

    assert!(document.undo().unwrap());
    assert_eq!(document.score(), &before, "undo of {op:?}");
    assert_read_model_is_current(document);

    assert!(document.redo().unwrap());
    assert_eq!(document.score(), &after, "redo of {op:?}");
    assert_read_model_is_current(document);
    // Leave the operation applied; the caller can keep going.
    document.take_changes();
    (changes, after)
}

fn document() -> Document {
    Document::from_score(fixture()).unwrap()
}

#[test]
fn note_effects_ties_and_beat_properties() {
    let mut d = document();
    let note = note_ref(d.score(), 0, 0, 0, 1);
    let bar = Change::Bar {
        staff: note.beat.voice.staff,
        bar: note.beat.voice.bar,
    };
    let effects = NoteEffects {
        palm_mute: true,
        dynamic: Some(Dynamic::FF),
        ..NoteEffects::default()
    };
    let (changes, _) = round_trip(&mut d, Op::SetNoteEffects { note, effects });
    assert_eq!(changes, vec![bar]);
    let (changes, _) = round_trip(&mut d, Op::SetTie { note, tied: true });
    assert_eq!(changes, vec![bar]);

    let beat = note.beat;
    let mut properties = beats(d.score(), 0, 0, 0)[1].properties();
    properties.dynamic = Dynamic::PP;
    properties.marks = BeatMarks {
        fade: Some(Fade::In),
        ..BeatMarks::default()
    };
    properties.duration = duration(NoteValue::Eighth);
    let (changes, score) = round_trip(&mut d, Op::SetBeatProperties { beat, properties });
    assert_eq!(changes, vec![bar]);
    assert_eq!(beats(&score, 0, 0, 0)[1].dynamic, Dynamic::PP);
    // The notes of the beat are untouched.
    assert!(beats(&score, 0, 0, 0)[1].notes[0].tied);
}

#[test]
fn clearing_notes_makes_a_rest_and_undo_brings_the_notes_back() {
    let mut d = document();
    // The chord of voice 1, bar 1.
    let beat = beat_ref(d.score(), 0, 1, 1, 0);
    let notes = beats(d.score(), 0, 1, 1)[0].notes.clone();
    assert_eq!(notes.len(), 3);
    let (_, score) = round_trip(&mut d, Op::ClearNotes { beat });
    assert!(beats(&score, 0, 1, 1)[0].is_rest());
    d.undo().unwrap();
    // Same notes, same IDs, same order.
    assert_eq!(beats(d.score(), 0, 1, 1)[0].notes, notes);

    // A note somebody added in the meantime is not touched by the undo of a clear.
    d.apply(Op::ClearNotes { beat }).unwrap();
    let added = d
        .apply(Op::AddNote {
            beat,
            pitch: fret(5, 5),
        })
        .unwrap()
        .unwrap();
    d.undo().unwrap();
    d.undo().unwrap();
    let ids: Vec<Id> = beats(d.score(), 0, 1, 1)[0]
        .notes
        .iter()
        .map(|n| n.id)
        .collect();
    assert!(!ids.contains(&added));
    assert_eq!(ids.len(), 3);
    assert_read_model_is_current(&d);
}

#[test]
fn moving_a_note_keeps_its_id() {
    let mut d = document();
    let note = note_ref(d.score(), 0, 0, 0, 0);
    let id = note.note;

    // To another beat of the same voice.
    let to = beat_ref(d.score(), 0, 0, 0, 2);
    let (_, score) = round_trip(
        &mut d,
        Op::MoveNote {
            note,
            to,
            pitch: fret(0, 9),
        },
    );
    assert!(beats(&score, 0, 0, 0)[0].is_rest());
    let moved = &beats(&score, 0, 0, 0)[2].notes;
    assert!(moved.iter().any(|n| n.id == id && n.pitch == fret(0, 9)));

    // To a beat of another bar and voice.
    let note = NoteRef { beat: to, note: id };
    let to = beat_ref(d.score(), 0, 1, 1, 1);
    let (_, score) = round_trip(
        &mut d,
        Op::MoveNote {
            note,
            to,
            pitch: fret(4, 3),
        },
    );
    assert!(beats(&score, 0, 1, 1)[1].notes.iter().any(|n| n.id == id));

    // Within its own beat, to another string.
    let note = NoteRef { beat: to, note: id };
    round_trip(
        &mut d,
        Op::MoveNote {
            note,
            to,
            pitch: fret(3, 3),
        },
    );
}

#[test]
fn moving_a_note_onto_an_occupied_string_changes_nothing() {
    let mut d = document();
    // The chord has notes on strings 0, 1 and 2.
    let to = beat_ref(d.score(), 0, 1, 1, 0);
    let note = note_ref(d.score(), 0, 0, 0, 0);
    let before = d.score().clone();
    let result = d.apply(Op::MoveNote {
        note,
        to,
        pitch: fret(1, 7),
    });
    assert!(matches!(result, Err(Error::Occupied)), "{result:?}");
    assert_eq!(d.score(), &before);
    assert!(!d.can_undo());
    // A free string works.
    d.apply(Op::MoveNote {
        note,
        to,
        pitch: fret(4, 7),
    })
    .unwrap();
}

/// Undo puts a moved note back even if another note took its place meanwhile (found by the
/// property tests, #636).
#[test]
fn undo_moves_a_note_back_onto_a_place_taken_meanwhile() {
    let mut d = document();
    let original = d.score().clone();
    let note = note_ref(d.score(), 0, 0, 0, 0);
    let place = pitch(d.score(), 0, 0, 0, 0);
    d.apply(Op::AddNote {
        beat: note.beat,
        pitch: place,
    })
    .unwrap();
    let to = beat_ref(d.score(), 0, 1, 1, 1);
    d.apply(Op::MoveNote {
        note,
        to,
        pitch: fret(5, 5),
    })
    .unwrap();
    d.undo().unwrap();
    d.undo().unwrap();
    assert_eq!(first_difference(&original, d.score()), None);
}

#[test]
fn inserting_beats_gives_fresh_ids_and_undoes_as_one_step() {
    let mut d = document();
    let voice = voice_ref(d.score(), 0, 5, 0);
    let template = beats(d.score(), 0, 0, 0)[..2].to_vec();
    let (changes, score) = round_trip(
        &mut d,
        Op::InsertBeats {
            voice,
            before: None,
            beats: template.clone(),
        },
    );
    assert_eq!(changes.len(), 1);
    let inserted = beats(&score, 0, 5, 0);
    assert_eq!(inserted.len(), 2);
    assert_ne!(inserted[0].id, template[0].id);
    assert_ne!(inserted[0].notes[0].id, template[0].notes[0].id);

    // In front of a beat; `created` lists the beats first, then the notes.
    let before = Some(beats(d.score(), 0, 0, 0)[1].id);
    let voice = voice_ref(d.score(), 0, 0, 0);
    d.apply(Op::InsertBeats {
        voice,
        before,
        beats: template.clone(),
    })
    .unwrap();
    let created = d.created().to_vec();
    assert_eq!(created.len(), 4);
    let list = beats(d.score(), 0, 0, 0);
    assert_eq!((list[1].id, list[2].id), (created[0], created[1]));
    assert_eq!(list[1].notes[0].id, created[2]);
    assert_eq!(list.len(), 6);
    d.undo().unwrap();
    assert_eq!(beats(d.score(), 0, 0, 0).len(), 4);
}

#[test]
fn master_bar_properties_sections_and_bar_insertion() {
    let mut d = document();
    let bar = bar_id(d.score(), 2);
    let mut properties = d.score().master_bars[2].properties();
    properties.repeat_start = true;
    properties.triplet_feel = TripletFeel::Dotted8th;
    let (changes, _) = round_trip(
        &mut d,
        Op::SetMasterBarProperties {
            bar,
            properties: properties.clone(),
        },
    );
    assert_eq!(changes, vec![Change::MasterBar { bar }, Change::Tempo]);

    // A key signature change moves everything.
    properties.key_signature.accidentals = 3;
    let (changes, _) = round_trip(&mut d, Op::SetMasterBarProperties { bar, properties });
    assert!(changes.contains(&Change::MasterBars));

    // A new section keeps its ID when its text changes, and undo brings the exact mark back.
    let (changes, score) = round_trip(
        &mut d,
        Op::SetSection {
            bar,
            section: Some(SectionText {
                letter: "X".into(),
                name: "Bridge".into(),
            }),
        },
    );
    assert_eq!(changes, vec![Change::MasterBar { bar }, Change::Tempo]);
    let section = score.sections.iter().find(|s| s.first_bar == 2).unwrap().id;
    d.apply(Op::SetSection {
        bar,
        section: Some(SectionText {
            letter: "Y".into(),
            name: "Bridge 2".into(),
        }),
    })
    .unwrap();
    let renamed = d
        .score()
        .sections
        .iter()
        .find(|s| s.first_bar == 2)
        .unwrap();
    assert_eq!((renamed.id, renamed.name.as_str()), (section, "Bridge 2"));
    d.undo().unwrap();
    // Removing the first section and undoing restores its ID.
    let first = bar_id(d.score(), 0);
    let first_id = d.score().sections[0].id;
    round_trip(
        &mut d,
        Op::SetSection {
            bar: first,
            section: None,
        },
    );
    d.undo().unwrap();
    assert_eq!(d.score().sections[0].id, first_id);

    // Several bars in one write.
    let before = Some(bar_id(d.score(), 1));
    let plain: MasterBarProperties = d.score().master_bars[0].properties();
    let (changes, score) = round_trip(
        &mut d,
        Op::InsertMasterBars {
            before,
            bars: vec![plain.clone(), plain.clone(), plain],
        },
    );
    assert!(changes.contains(&Change::MasterBars));
    assert_eq!(score.master_bars.len(), 9);
    assert_eq!(score.tracks[0].staves[0].bars.len(), 9);
    // Redo in the round trip made fresh bars with the IDs of the first time.
    d.undo().unwrap();
    d.apply(Op::InsertMasterBars {
        before,
        bars: vec![d.score().master_bars[0].properties(); 2],
    })
    .unwrap();
    let created = d.created().to_vec();
    assert_eq!(
        created,
        vec![d.score().master_bars[1].id, d.score().master_bars[2].id]
    );
    // The new bars have the bass clef of the guitar.
    assert_eq!(d.score().tracks[0].staves[0].bars[1].clef, Clef::Bass);
}

#[test]
fn tempo_changes_and_song_information() {
    let mut d = document();
    let bar = bar_id(d.score(), 1);
    let tempo = Tempo {
        quarters_per_minute: 90.0,
        beats_per_minute: 90.0,
        beat_unit: Rational::new(1, 4),
        ramp_to_next: false,
        text: String::new(),
    };
    let count = d.score().tempo_changes.len();
    let (changes, score) = round_trip(
        &mut d,
        Op::AddTempoChange {
            bar,
            offset: Rational::new(1, 2),
            tempo: tempo.clone(),
        },
    );
    assert!(changes.contains(&Change::Tempo));
    assert_eq!(score.tempo_changes.len(), count + 1);
    let change = d
        .score()
        .tempo_changes
        .iter()
        .find(|c| c.bar == 1)
        .unwrap()
        .id;

    let faster = Tempo {
        quarters_per_minute: 150.0,
        text: "Allegro".into(),
        ..tempo
    };
    let second = bar_id(d.score(), 2);
    let (_, score) = round_trip(
        &mut d,
        Op::SetTempoChange {
            change,
            bar: second,
            offset: Rational::ZERO,
            tempo: faster,
        },
    );
    assert!(
        score
            .tempo_changes
            .iter()
            .any(|c| c.id == change && c.bar == 2 && c.text == "Allegro")
    );
    // Removing and undoing brings it back with the same ID and its text.
    round_trip(&mut d, Op::RemoveTempoChange { change });
    assert!(d.score().tempo_changes.iter().all(|c| c.id != change));
    d.undo().unwrap();
    assert!(
        d.score()
            .tempo_changes
            .iter()
            .any(|c| c.id == change && c.text == "Allegro")
    );

    let (changes, score) = round_trip(
        &mut d,
        Op::SetMeta {
            field: MetaField::Title,
            text: "Neue Lieder".into(),
        },
    );
    assert_eq!(changes, vec![Change::Meta]);
    assert_eq!(score.meta.title, "Neue Lieder");
    // An empty text removes the field.
    round_trip(
        &mut d,
        Op::SetMeta {
            field: MetaField::Title,
            text: String::new(),
        },
    );
    assert_eq!(d.score().meta.title, "");
    assert_read_model_is_current(&d);
}

/// #606: each track has its own humanize amount, saved with the track; a track that doesn't
/// say plays at half.
#[test]
fn humanize_amount_of_a_track() {
    let mut d = document();
    let track = d.score().tracks[0].id;
    assert_eq!(d.score().tracks[0].humanize, Humanize::DEFAULT);
    let (_, score) = round_trip(
        &mut d,
        Op::SetTrackProperty {
            track,
            property: TrackProperty::Humanize(Humanize::new(40)),
        },
    );
    assert_eq!(score.tracks[0].humanize.percent(), 40);
    // Saved and opened again; the other tracks keep the default.
    let opened = Document::open(&d.snapshot().unwrap()).unwrap();
    assert_eq!(opened.score().tracks[0].humanize.percent(), 40);
    assert!(
        opened.score().tracks[1..]
            .iter()
            .all(|t| t.humanize == Humanize::DEFAULT)
    );
    let mut fresh = fixture();
    fresh.tracks[0].humanize = Humanize::NONE;
    let written = Document::from_score(fresh).unwrap();
    let opened = Document::open(&written.snapshot().unwrap()).unwrap();
    assert_eq!(opened.score().tracks[0].humanize, Humanize::NONE);
    // Back to the default takes the entry out of the store.
    round_trip(
        &mut d,
        Op::SetTrackProperty {
            track,
            property: TrackProperty::Humanize(Humanize::DEFAULT),
        },
    );
    assert_eq!(d.score().tracks[0].humanize, Humanize::DEFAULT);
}

/// #713: Adrian mode and an amount above 100 % are saved with the track.
#[test]
fn adrian_mode_is_saved_with_the_track() {
    let mut d = document();
    let track = d.score().tracks[0].id;
    let adrian = Humanize::DEFAULT.with_adrian(true).with_percent(300);
    let set = |humanize| Op::SetTrackProperty {
        track,
        property: TrackProperty::Humanize(humanize),
    };
    let (_, score) = round_trip(&mut d, set(adrian));
    assert_eq!(score.tracks[0].humanize, adrian);
    let opened = Document::open(&d.snapshot().unwrap()).unwrap();
    assert_eq!(opened.score().tracks[0].humanize, adrian);
    round_trip(&mut d, set(adrian.with_adrian(false)));
    let opened = Document::open(&d.snapshot().unwrap()).unwrap();
    assert_eq!(opened.score().tracks[0].humanize, Humanize::FULL);
}

#[test]
fn stylesheet_settings() {
    let mut d = document();
    let (changes, score) = round_trip(
        &mut d,
        Op::SetStyle {
            field: StyleField::Switch(Switch::HideTabRhythm),
            value: Some(StyleValue::Bool(true)),
        },
    );
    assert_eq!(changes, vec![Change::Style]);
    assert!(score.stylesheet.switch(Switch::HideTabRhythm));
    let (_, score) = round_trip(
        &mut d,
        Op::SetStyle {
            field: StyleField::Footer(Align::Right),
            value: Some(StyleValue::Text("%TITLE%".into())),
        },
    );
    assert_eq!(score.stylesheet.footer[2], "%TITLE%");
    // `None` is the default again.
    round_trip(
        &mut d,
        Op::SetStyle {
            field: StyleField::Switch(Switch::HideTabRhythm),
            value: None,
        },
    );
    assert!(!d.score().stylesheet.switch(Switch::HideTabRhythm));
    // A value that doesn't suit the field is refused.
    assert!(
        d.apply(Op::SetStyle {
            field: StyleField::StaffSize,
            value: Some(StyleValue::Number(50.0)),
        })
        .is_err()
    );
    // It is saved with the song.
    let opened = Document::open(&d.snapshot().unwrap()).unwrap();
    assert_eq!(opened.score().stylesheet, d.score().stylesheet);
    assert_read_model_is_current(&d);
}

fn new_track(clef: Clef) -> NewTrack {
    NewTrack {
        name: "Lead".into(),
        short_name: "Ld".into(),
        color: [10, 20, 30],
        instrument: d_instrument(),
        staves: vec![NewStaff {
            tuning: vec![40, 45, 50, 55, 59, 64],
            capo_fret: 2,
            clef,
        }],
    }
}

fn d_instrument() -> model::Instrument {
    fixture().tracks[0].instrument.clone()
}

#[test]
fn tracks_can_be_added_removed_moved_and_changed() {
    let mut d = document();
    let (changes, score) = round_trip(
        &mut d,
        Op::AddTrack {
            before: None,
            track: new_track(Clef::Treble),
        },
    );
    assert!(changes.contains(&Change::Tracks));
    assert_eq!(score.tracks.len(), 3);
    let track = &score.tracks[2];
    assert_eq!(track.name, "Lead");
    let staff = &track.staves[0];
    assert_eq!((staff.capo_fret, staff.bars.len()), (2, 6));
    assert_eq!(staff.bars[3].clef, Clef::Treble);
    // IDs: the track, then its staves.
    d.undo().unwrap();
    d.apply(Op::AddTrack {
        before: Some(d.score().tracks[0].id),
        track: new_track(Clef::Bass),
    })
    .unwrap();
    assert_eq!(d.created().len(), 2);
    assert_eq!(d.score().tracks[0].id, d.created()[0]);
    assert_eq!(d.score().tracks[0].staves[0].id, d.created()[1]);
    // A bar inserted afterwards gets the clef as well.
    let before = Some(bar_id(d.score(), 0));
    d.apply(Op::InsertMasterBars {
        before,
        bars: vec![d.score().master_bars[0].properties()],
    })
    .unwrap();
    assert_eq!(d.score().tracks[0].staves[0].bars[0].clef, Clef::Bass);
    assert_read_model_is_current(&d);
    d.undo().unwrap();
    d.undo().unwrap();

    let first = d.score().tracks[0].id;
    round_trip(
        &mut d,
        Op::MoveTrack {
            track: first,
            before: None,
        },
    );
    assert_eq!(d.score().tracks.last().unwrap().id, first);
    let (_, score) = round_trip(&mut d, Op::RemoveTrack { track: first });
    assert_eq!(score.tracks.len(), 1);

    let remaining = d.score().tracks[0].id;
    for property in [
        TrackProperty::Name("Bass".into()),
        TrackProperty::ShortName("Bs".into()),
        TrackProperty::Color([1, 2, 3]),
        TrackProperty::Instrument(model::Instrument {
            midi_program: 33,
            midi_bank: 0,
            ..d_instrument()
        }),
        // A setup from before the groups (issue #317): lanes only.
        TrackProperty::DrumLanes(Some(model::DrumLanes::of(vec![
            model::DrumLane::Piece(3),
            model::DrumLane::Sound(47),
            model::DrumLane::Piece(0),
        ]))),
        // With collapsed groups (issue #338), then without them again.
        TrackProperty::DrumLanes(Some(model::DrumLanes {
            lanes: vec![model::DrumLane::Piece(0), model::DrumLane::Piece(3)],
            collapsed: vec![model::DrumGroup::Toms, model::DrumGroup::Crash],
        })),
        TrackProperty::DrumLanes(Some(model::DrumLanes::of(vec![model::DrumLane::Piece(0)]))),
        TrackProperty::DrumLanes(Some(model::DrumLanes {
            lanes: vec![model::DrumLane::Piece(0)],
            collapsed: vec![model::DrumGroup::Percussion],
        })),
        TrackProperty::DrumLanes(None),
        // Issue #141: tab only, standard notation only, then back to the default (both).
        TrackProperty::Notation(model::Notation::TAB_ONLY),
        TrackProperty::Notation(model::Notation::STANDARD_ONLY),
        TrackProperty::Notation(model::Notation::default()),
    ] {
        round_trip(
            &mut d,
            Op::SetTrackProperty {
                track: remaining,
                property,
            },
        );
    }
    let staff = d.score().tracks[0].staves[0].id;
    let (changes, _) = round_trip(
        &mut d,
        Op::SetTuning {
            staff,
            tuning: vec![38, 45, 50, 55, 59, 64],
        },
    );
    assert_eq!(changes, vec![Change::Staff { staff }]);
    round_trip(&mut d, Op::SetCapo { staff, fret: 4 });
}

/// #523: the clef of a whole staff changes in one step, also for bars inserted later.
#[test]
fn the_clef_of_a_staff_is_set_for_every_bar_and_undone() {
    let mut d = document();
    let staff = d.score().tracks[0].staves[0].id;
    let was = d.score().tracks[0].staves[0].bars[0].clef;
    let clef = if was == Clef::Bass {
        Clef::Treble
    } else {
        Clef::Bass
    };
    let (changes, score) = round_trip(&mut d, Op::SetClef { staff, clef });
    assert!(
        changes
            .iter()
            .all(|change| matches!(change, Change::Bar { .. }))
    );
    assert!(
        score.tracks[0].staves[0]
            .bars
            .iter()
            .all(|b| b.clef == clef)
    );
    // Another staff keeps its clef.
    let other = &score.tracks[1].staves[0];
    assert!(other.bars.iter().all(|b| b.clef == other.bars[0].clef));
    // A bar inserted after the change starts with the new clef.
    d.apply(Op::InsertMasterBar {
        before: None,
        time_signature: score.master_bars[0].time_signature,
    })
    .unwrap();
    assert_eq!(
        d.score().tracks[0].staves[0].bars.last().unwrap().clef,
        clef
    );
}

#[test]
fn a_staff_can_be_added_to_a_track_and_removed_again() {
    let mut d = document();
    let track = d.score().tracks[0].id;
    let first = d.score().tracks[0].staves[0].id;
    // A grand staff (issue #141): a second, empty staff with a bass clef.
    let (changes, score) = round_trip(
        &mut d,
        Op::AddStaff {
            track,
            staff: NewStaff {
                tuning: Vec::new(),
                capo_fret: 0,
                clef: Clef::Bass,
            },
        },
    );
    assert!(changes.contains(&Change::Tracks));
    let staves = &score.tracks[0].staves;
    assert_eq!(staves.len(), 2);
    assert_eq!(staves[0].id, first);
    assert_eq!(staves[1].bars.len(), 6);
    assert!(
        staves[1]
            .bars
            .iter()
            .all(|bar| bar.clef == Clef::Bass && bar.voices.is_empty())
    );
    let second = staves[1].id;
    // Removing it (or the first) keeps the content in the store: undo brings it back.
    round_trip(
        &mut d,
        Op::RemoveStaff {
            track,
            staff: second,
        },
    );
    d.undo().unwrap();
    let (_, score) = round_trip(
        &mut d,
        Op::RemoveStaff {
            track,
            staff: first,
        },
    );
    assert_eq!(score.tracks[0].staves[0].id, second);
    // The last staff stays.
    assert!(matches!(
        d.apply(Op::RemoveStaff {
            track,
            staff: second
        }),
        Err(Error::LastStaff)
    ));
    let opened = Document::open(&d.snapshot().unwrap()).unwrap();
    assert_eq!(opened.score(), d.score());
}

#[test]
fn a_removed_track_comes_back_with_what_others_wrote() {
    let a = document();
    let b = replica(&a);
    let (mut a, mut b) = (a, b);
    let track = a.score().tracks[0].id;
    a.apply(Op::RemoveTrack { track }).unwrap();
    // B edits a note in the track A removed.
    let note = note_ref(b.score(), 0, 0, 0, 0);
    b.apply(Op::SetPitch {
        note,
        pitch: fret(5, 17),
    })
    .unwrap();
    sync(&mut a, &mut b);
    assert_eq!(a.score().tracks.len(), 1);
    assert_eq!(b.score().tracks.len(), 1);
    a.undo().unwrap();
    sync(&mut a, &mut b);
    for d in [&a, &b] {
        assert_eq!(d.score().tracks.len(), 2);
        assert_eq!(d.score().tracks[0].id, track);
        assert_eq!(pitch(d.score(), 0, 0, 0, 0), fret(5, 17));
        assert_read_model_is_current(d);
    }
    assert_eq!(a.score(), b.score());
}

#[test]
fn concurrent_adds_edits_and_tempo_changes_converge() {
    let a = document();
    let b = replica(&a);
    let (mut a, mut b) = (a, b);
    // Two tracks at the same place: both stay.
    a.apply(Op::AddTrack {
        before: None,
        track: new_track(Clef::Treble),
    })
    .unwrap();
    b.apply(Op::AddTrack {
        before: None,
        track: new_track(Clef::Bass),
    })
    .unwrap();
    // Different meta fields, and the same one (one wins, on both).
    a.apply(Op::SetMeta {
        field: MetaField::Artist,
        text: "A".into(),
    })
    .unwrap();
    b.apply(Op::SetMeta {
        field: MetaField::Album,
        text: "B".into(),
    })
    .unwrap();
    a.apply(Op::SetMeta {
        field: MetaField::Title,
        text: "from a".into(),
    })
    .unwrap();
    b.apply(Op::SetMeta {
        field: MetaField::Title,
        text: "from b".into(),
    })
    .unwrap();
    // Tempo changes at the same bar: both stay.
    let tempo = Tempo {
        quarters_per_minute: 100.0,
        beats_per_minute: 100.0,
        beat_unit: Rational::new(1, 4),
        ramp_to_next: false,
        text: String::new(),
    };
    for d in [&mut a, &mut b] {
        let bar = bar_id(d.score(), 2);
        d.apply(Op::AddTempoChange {
            bar,
            offset: Rational::ZERO,
            tempo: tempo.clone(),
        })
        .unwrap();
    }
    sync(&mut a, &mut b);
    assert_eq!(a.score(), b.score());
    assert_read_model_is_current(&a);
    assert_read_model_is_current(&b);
    assert_eq!(a.score().tracks.len(), 4);
    assert_eq!(
        a.score()
            .tempo_changes
            .iter()
            .filter(|c| c.bar == 2)
            .count(),
        2
    );
    assert_eq!(
        (
            a.score().meta.artist.as_str(),
            a.score().meta.album.as_str()
        ),
        ("A", "B")
    );
    assert!(["from a", "from b"].contains(&a.score().meta.title.as_str()));
}

#[test]
fn format_level_is_written_and_newer_documents_are_refused() {
    let mut d = document();
    assert_eq!(d.format_level(), document::FORMAT_LEVEL);

    // A document that never named a level (made by an older version) gets it with the
    // first local operation.
    let mut old = Document::from_score(fixture()).unwrap();
    old.write_format_level_for_tests(0).unwrap();
    assert!(Document::open(&old.snapshot().unwrap()).is_ok());

    d.write_format_level_for_tests(99).unwrap();
    assert_eq!(d.format_level(), 99);
    let error = Document::open(&d.snapshot().unwrap()).err().unwrap();
    assert!(
        matches!(error, Error::NewerFormat { level: 99 }),
        "{error:?}"
    );
    let _ = (NotePitch::Pitched { midi: 1 }, Beat::rest);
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

fn chord(name: &str, frets: &[Option<u8>]) -> model::Chord {
    model::Chord {
        id: Id {
            origin: 0,
            counter: 0,
        },
        name: name.to_string(),
        diagram: model::ChordDiagram {
            first_fret: 1,
            frets: frets.to_vec(),
            fingers: Vec::new(),
            barres: Vec::new(),
        },
        show_diagram: true,
    }
}

#[test]
fn chords_are_added_changed_removed_and_shown_by_beats() {
    let mut d = document();
    let staff = staff_id(d.score(), 0);
    let am = chord("Am", &[None, Some(0), Some(2), Some(2), Some(1), Some(0)]);
    let (changes, score) = round_trip(
        &mut d,
        Op::AddChord {
            staff,
            chord: am.clone(),
        },
    );
    assert_eq!(changes, vec![Change::Staff { staff }]);
    let stored = &score.tracks[0].staves[0].chords;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].name, "Am");
    assert_eq!(stored[0].diagram, am.diagram);
    let id = stored[0].id;

    let mut renamed = stored[0].clone();
    renamed.name = "Am7".to_string();
    renamed.show_diagram = false;
    let (_, score) = round_trip(
        &mut d,
        Op::SetChord {
            staff,
            chord: renamed.clone(),
        },
    );
    assert_eq!(score.tracks[0].staves[0].chords, [renamed.clone()]);

    // A beat shows it; the beat's other properties and its notes stay.
    let beat = beat_ref(d.score(), 0, 0, 0, 1);
    let mut properties = beats(d.score(), 0, 0, 0)[1].properties();
    let notes = beats(d.score(), 0, 0, 0)[1].notes.clone();
    properties.chord = Some(id);
    let (_, score) = round_trip(&mut d, Op::SetBeatProperties { beat, properties });
    assert_eq!(beats(&score, 0, 0, 0)[1].chord, Some(id));
    assert_eq!(beats(&score, 0, 0, 0)[1].notes, notes);

    // Removing the chord and undoing brings it back with its ID, and the beat still refers
    // to it.
    let (_, score) = round_trip(&mut d, Op::RemoveChord { staff, chord: id });
    assert!(score.tracks[0].staves[0].chords.is_empty());
    d.undo().unwrap();
    assert_eq!(d.score().tracks[0].staves[0].chords, [renamed]);
    assert_eq!(beats(d.score(), 0, 0, 0)[1].chord, Some(id));

    // The document, its snapshot and a document made from the score agree.
    let reopened = Document::open(&d.snapshot().unwrap()).unwrap();
    assert_eq!(reopened.score(), d.score());
    let rebuilt = Document::from_score(d.score().clone()).unwrap();
    assert_eq!(rebuilt.score(), d.score());
    assert_eq!(d.format_level(), document::FORMAT_LEVEL);
}

#[test]
fn chords_of_missing_things_fail_cleanly() {
    let mut d = document();
    let staff = staff_id(d.score(), 0);
    let ghost = Id {
        origin: 9,
        counter: 9,
    };
    let before = d.score().clone();
    assert!(matches!(
        d.apply(Op::RemoveChord {
            staff,
            chord: ghost
        }),
        Err(Error::NotFound("chord", _))
    ));
    let mut missing = chord("X", &[]);
    missing.id = ghost;
    assert!(matches!(
        d.apply(Op::SetChord {
            staff,
            chord: missing
        }),
        Err(Error::NotFound("chord", _))
    ));
    let too_many = chord("X", &[Some(1); 40]);
    assert!(matches!(
        d.apply(Op::AddChord {
            staff,
            chord: too_many
        }),
        Err(Error::InvalidScore(_))
    ));
    assert_eq!(d.score(), &before);
}

#[test]
fn chords_added_on_two_replicas_are_both_kept() {
    let mut a = document();
    let mut b = replica(&a);
    let staff = staff_id(a.score(), 0);
    a.apply(Op::AddChord {
        staff,
        chord: chord("C", &[]),
    })
    .unwrap();
    b.apply(Op::AddChord {
        staff,
        chord: chord("G", &[]),
    })
    .unwrap();
    sync(&mut a, &mut b);
    let mut names: Vec<&str> = a.score().tracks[0].staves[0]
        .chords
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    names.sort();
    assert_eq!(names, ["C", "G"]);
    assert_same_score(a.score(), b.score(), "after sync");
}

#[test]
fn lyrics_are_a_beat_property_with_undo() {
    let mut d = document();
    let beat = beat_ref(d.score(), 0, 0, 0, 0);
    let mut properties = beats(d.score(), 0, 0, 0)[0].properties();
    let notes = beats(d.score(), 0, 0, 0)[0].notes.clone();
    properties.lyrics = vec!["Hel-".to_string(), String::new(), "x".to_string()];
    let (_, score) = round_trip(
        &mut d,
        Op::SetBeatProperties {
            beat,
            properties: properties.clone(),
        },
    );
    assert_eq!(beats(&score, 0, 0, 0)[0].lyrics, properties.lyrics);
    assert_eq!(beats(&score, 0, 0, 0)[0].notes, notes);

    // More lines than a beat has are refused and change nothing.
    properties.lyrics = vec!["a".to_string(); model::MAX_LYRIC_LINES + 1];
    assert!(d.apply(Op::SetBeatProperties { beat, properties }).is_err());
    assert_eq!(beats(d.score(), 0, 0, 0)[0].lyrics.len(), 3);

    d.undo().unwrap();
    assert!(beats(d.score(), 0, 0, 0)[0].lyrics.is_empty());
    let reopened = Document::open(&d.snapshot().unwrap()).unwrap();
    assert_eq!(reopened.score(), d.score());
    d.redo().unwrap();
    assert_eq!(beats(d.score(), 0, 0, 0)[0].lyrics.len(), 3);
    assert_read_model_is_current(&d);
}

#[test]
fn a_sections_groove_is_set_undone_kept_through_renames_and_refused_where_invalid() {
    use model::{Groove, GrooveTemplate, SwingGrid};

    let mut d = document();
    let first = bar_id(d.score(), 0);
    let groove = Groove {
        grid: SwingGrid::Sixteenth,
        swing: Rational::new(58, 100),
        template: Some(GrooveTemplate::HipHop),
        amount: 70,
    };
    let (changes, score) = round_trip(
        &mut d,
        Op::SetSectionGroove {
            bar: first,
            groove: Some(groove),
        },
    );
    assert_eq!(
        changes,
        vec![Change::MasterBar { bar: first }, Change::Tempo]
    );
    assert_eq!(score.sections[0].groove, Some(groove));
    assert_eq!(score.sections[1].groove, None);

    // Renaming the section keeps its groove (and its ID); undo restores the old text only.
    let id = d.score().sections[0].id;
    d.apply(Op::SetSection {
        bar: first,
        section: Some(SectionText {
            letter: "Z".into(),
            name: "Renamed".into(),
        }),
    })
    .unwrap();
    let section = &d.score().sections[0];
    assert_eq!((section.id, section.groove), (id, Some(groove)));
    d.undo().unwrap();
    assert_eq!(d.score().sections[0].groove, Some(groove));

    // Removing the section and undoing brings the groove back with it.
    d.apply(Op::SetSection {
        bar: first,
        section: None,
    })
    .unwrap();
    d.undo().unwrap();
    assert_eq!(d.score().sections[0].groove, Some(groove));

    // Clearing the groove.
    let (_, score) = round_trip(
        &mut d,
        Op::SetSectionGroove {
            bar: first,
            groove: None,
        },
    );
    assert_eq!(score.sections[0].groove, None);

    // A bar without a section has no groove to set; swing beyond 75 % is refused.
    let plain = bar_id(d.score(), 1);
    assert!(
        d.apply(Op::SetSectionGroove {
            bar: plain,
            groove: Some(groove),
        })
        .is_err()
    );
    let too_much = Groove {
        swing: Rational::new(4, 5),
        ..groove
    };
    assert!(
        d.apply(Op::SetSectionGroove {
            bar: first,
            groove: Some(too_much),
        })
        .is_err()
    );
    assert_read_model_is_current(&d);

    // It survives a save and a reload of the store.
    d.apply(Op::SetSectionGroove {
        bar: first,
        groove: Some(groove),
    })
    .unwrap();
    let reopened = Document::open(&d.snapshot().unwrap()).unwrap();
    assert_eq!(reopened.score().sections[0].groove, Some(groove));
}

/// #179: a simile sign is one change, undone as one, and stays when the clef changes.
#[test]
fn a_simile_sign_is_set_and_taken_away() {
    let mut d = document();
    let staff = d.score().tracks[0].staves[0].id;
    let bars: Vec<Id> = d.score().master_bars.iter().map(|b| b.id).collect();
    let set = |bar: usize, simile| Op::SetSimile {
        staff,
        bar: bars[bar],
        simile,
    };
    let changed = |bar: usize| Change::Bar {
        staff,
        bar: bars[bar],
    };
    let (changes, score) = round_trip(&mut d, set(1, Some(Simile::Single)));
    assert_eq!(changes, [changed(1)]);
    let sign = |score: &Score, bar: usize| score.tracks[0].staves[0].bars[bar].simile;
    assert_eq!(sign(&score, 1), Some(Simile::Single));
    // Half of a double sign counts with the other one, so both bars are drawn again.
    d.apply(set(0, Some(Simile::DoubleFirst))).unwrap();
    d.take_changes();
    d.apply(set(1, Some(Simile::DoubleSecond))).unwrap();
    assert_eq!(d.take_changes(), [changed(0), changed(1)]);
    let clef = Clef::Tenor;
    d.apply(Op::SetClef { staff, clef }).unwrap();
    assert_eq!(sign(d.score(), 0), Some(Simile::DoubleFirst));
    d.apply(set(0, None)).unwrap();
    assert_eq!(sign(d.score(), 0), None);
    assert_eq!(d.score().tracks[0].staves[0].bars[0].clef, clef);
    let nowhere = Op::SetSimile {
        staff,
        bar: staff,
        simile: None,
    };
    assert!(d.apply(nowhere).is_err());
}

/// #177: the clef of single bars, also of a staff's own ones; bars inserted later have the clef
/// of the bar in front of them.
#[test]
fn the_clef_of_one_bar_is_set_and_undone() {
    let mut d = document();
    let staff = d.score().tracks[0].staves[0].id;
    let bars: Vec<Id> = d.score().master_bars.iter().map(|b| b.id).collect();
    let clef = BarClef {
        clef: Clef::Tenor,
        octave: Some(OctaveSign::Down8),
    };
    let op = |bar| Op::SetBarClef { staff, bar, clef };
    let old = d.score().tracks[0].staves[0].bars[0].bar_clef();
    let (changes, score) = round_trip(&mut d, op(bars[1]));
    let changed = Change::Bar {
        staff,
        bar: bars[1],
    };
    assert_eq!(changes, [changed]);
    let now = &score.tracks[0].staves[0].bars;
    assert_eq!((now[0].bar_clef(), now[1].bar_clef()), (old, clef));

    let insert = Op::InsertMasterBar {
        before: bars.get(2).copied(),
        time_signature: score.master_bars[0].time_signature,
    };
    let (_, score) = round_trip(&mut d, insert);
    assert_eq!(score.tracks[0].staves[0].bars[2].bar_clef(), clef);

    let region = Op::AddMeterRegion {
        staff,
        first_bar: bars[1],
        last_bar: bars[1],
        time_signatures: vec![score.master_bars[0].time_signature],
    };
    d.apply(region).unwrap();
    let local = &d.score().tracks[0].staves[0].regions[0].bars[0];
    assert_eq!(local.bar.bar_clef(), clef);
    let plain = Op::SetBarClef {
        staff,
        bar: local.id,
        clef: Clef::Alto.into(),
    };
    let (_, score) = round_trip(&mut d, plain);
    let local = &score.tracks[0].staves[0].regions[0].bars[0];
    assert_eq!(local.bar.bar_clef(), Clef::Alto.into());
    assert!(d.apply(op(staff)).is_err());
}

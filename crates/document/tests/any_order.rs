// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Undoing any step, not only the latest (#865): which steps go with it, and that the others
//! stay. `properties.rs` has the property (any order gives the same song).

mod common;

use common::*;
use document::{Document, NewStaff, NewTrack, Op, PointAt, SectionText, StepKind, TrackProperty};
use model::{
    AmpSpec, AutomationTarget, ChannelMix, Clef, CurveShape, Id, InsertSpec, InstrumentKind,
    MetaField, NotePitch, NoteValue, Score, Tempo,
};
use timing::Rational;

const NO_ID: Id = Id {
    origin: 0,
    counter: 0,
};

fn chord(id: Id, name: &str) -> model::Chord {
    model::Chord {
        id,
        name: name.into(),
        diagram: Default::default(),
        show_diagram: true,
    }
}

fn amp(gain: f32) -> AmpSpec {
    AmpSpec {
        preset: "clean".into(),
        gain,
        volume_db: 0.0,
        bass: 5.0,
        middle: 5.0,
        treble: 5.0,
    }
}

/// The fixture with a chord and a mixer whose first track has two amps.
fn document() -> Document {
    let mut document = Document::from_score(fixture()).unwrap();
    let staff = staff_id(document.score(), 0);
    let add = Op::AddChord {
        staff,
        chord: chord(NO_ID, "Em"),
    };
    document.apply(add).unwrap();
    let track = document.score().tracks[0].id;
    let insert = InsertSpec {
        plugin_key: "builtin:amp".into(),
        name: "Amp".into(),
        bypass: false,
        state: None,
        amp: Some(amp(1.0)),
    };
    for op in [
        Op::SetChannel {
            track: Some(track),
            mix: ChannelMix {
                volume_db: 0.0,
                pan: 0.0,
                mute: false,
                solo: false,
            },
        },
        Op::SetChain {
            track: Some(track),
            inserts: vec![insert.clone(), insert],
        },
    ] {
        document.apply_untracked(op).unwrap();
    }
    document
}

type Make = fn(&Score) -> Op;

/// Makes the two steps and takes the first one back: says whether the second went with it, and
/// checks that both ways give the songs they should.
fn together(first: Make, second: Make) -> bool {
    let mut document = document();
    let start = document.score().clone();
    document.apply(first(&start)).unwrap();
    let id = document.latest_step();
    let op = second(document.score());
    document.apply(op.clone()).unwrap();
    let edited = document.score().clone();
    let steps = document.steps(true, 2);
    assert_eq!((steps.len(), steps[0].also), (2, 0));
    assert_eq!(steps[1].id, id);
    let also = steps[1].also;

    assert!(document.undo_step(id).unwrap());
    let replay = document.take_replay().unwrap();
    assert_eq!((replay.step, replay.also), (id, also));
    assert_read_model_is_current(&document);
    if also == 0 {
        assert!(document.undo().unwrap());
    }
    assert_eq!(document.score(), &start, "{op:?}");
    while document.redo().unwrap() {}
    assert_eq!(document.score(), &edited, "{op:?}");
    also == 1
}

fn note(score: &Score, bar: usize, beat: usize) -> document::NoteRef {
    note_ref(score, 0, bar, 0, beat)
}

fn guitar(score: &Score) -> Id {
    score.tracks[0].id
}

fn effect(score: &Score, bar: usize, set: fn(&mut model::NoteEffects)) -> Op {
    let mut effects = beats(score, 0, bar, 0)[0].notes[0].effects.clone();
    set(&mut effects);
    Op::SetNoteEffects {
        note: note(score, bar, 0),
        effects,
    }
}

fn beat_text(score: &Score) -> Op {
    let mut properties = beats(score, 0, 0, 0)[0].properties();
    properties.text = "slowly".into();
    Op::SetBeatProperties {
        beat: beat_ref(score, 0, 0, 0, 0),
        properties,
    }
}

fn beat_chord(score: &Score) -> Op {
    let mut properties = beats(score, 0, 0, 0)[0].properties();
    properties.chord = Some(score.tracks[0].staves[0].chords[0].id);
    Op::SetBeatProperties {
        beat: beat_ref(score, 0, 0, 0, 0),
        properties,
    }
}

fn half(score: &Score) -> Op {
    Op::SetDuration {
        beat: beat_ref(score, 0, 0, 0, 0),
        duration: duration(NoteValue::Half),
    }
}

fn pitch(score: &Score, to: u8) -> Op {
    Op::SetPitch {
        note: note(score, 0, 0),
        pitch: fret(0, to),
    }
}

fn add_note(score: &Score, string: u8) -> Op {
    Op::AddNote {
        beat: beat_ref(score, 0, 0, 0, 0),
        pitch: fret(string, 9),
    }
}

fn delete_beat(score: &Score, index: usize) -> Op {
    Op::DeleteBeat {
        beat: beat_ref(score, 0, 0, 0, index),
    }
}

fn delete_bar(score: &Score, index: usize) -> Op {
    Op::DeleteMasterBar {
        bar: bar_id(score, index),
    }
}

fn double_bar(score: &Score) -> Op {
    let mut properties = score.master_bars[0].properties();
    properties.double_bar = true;
    Op::SetMasterBarProperties {
        bar: bar_id(score, 0),
        properties,
    }
}

fn meter(score: &Score, bar: usize) -> Op {
    Op::SetTimeSignature {
        bar: bar_id(score, bar),
        time_signature: signature(3, 4),
    }
}

fn region(score: &Score, bar: usize) -> Op {
    Op::AddMeterRegion {
        staff: staff_id(score, 0),
        first_bar: bar_id(score, bar),
        last_bar: bar_id(score, bar),
        time_signatures: vec![signature(4, 4)],
    }
}

fn section(score: &Score, bar: usize) -> Op {
    Op::SetSection {
        bar: bar_id(score, bar),
        section: Some(SectionText {
            letter: "C".into(),
            name: "Chorus".into(),
        }),
    }
}

fn tempo(score: &Score, bar: usize) -> Op {
    Op::AddTempoChange {
        bar: bar_id(score, bar),
        offset: Rational::ZERO,
        tempo: Tempo {
            quarters_per_minute: 90.0,
            beats_per_minute: 90.0,
            beat_unit: Rational::new(1, 4),
            ramp_to_next: false,
            text: String::new(),
        },
    }
}

fn point(score: &Score, bar: usize, value: f32) -> PointAt {
    PointAt {
        id: None,
        bar: bar_id(score, bar),
        offset: Rational::ZERO,
        value,
        shape: CurveShape::Linear,
    }
}

fn lane(score: &Score) -> Op {
    Op::AddAutomationLane {
        target: AutomationTarget::TrackVolume(guitar(score)),
        points: vec![point(score, 2, -3.0)],
    }
}

fn new_track(score: &Score) -> Op {
    Op::AddTrack {
        before: None,
        track: NewTrack {
            name: "Bass".into(),
            short_name: "B.".into(),
            color: [1, 2, 3],
            instrument: score.tracks[0].instrument.clone(),
            staves: vec![new_staff()],
        },
    }
}

fn new_staff() -> NewStaff {
    NewStaff {
        tuning: vec![28, 33, 38, 43],
        capo_fret: 0,
        clef: Clef::Bass,
    }
}

fn property(score: &Score, track: usize, property: TrackProperty) -> Op {
    Op::SetTrackProperty {
        track: score.tracks[track].id,
        property,
    }
}

fn tuning(score: &Score, strings: usize) -> Op {
    Op::SetTuning {
        staff: staff_id(score, 0),
        tuning: vec![38; strings],
    }
}

fn levels(score: &Score, volume_db: Option<f32>, pan: Option<f32>) -> Op {
    Op::SetLevels {
        track: Some(guitar(score)),
        volume_db,
        pan,
    }
}

fn amp_gain(score: &Score, amp_index: u16) -> Op {
    Op::SetAmp {
        track: Some(guitar(score)),
        amp: amp_index,
        settings: amp(7.0),
    }
}

fn snare(score: &Score) -> Op {
    Op::AddNote {
        beat: beat_ref(score, 1, 0, 0, 0),
        pitch: NotePitch::Drum { piece: 1 },
    }
}

/// The drum kit with another name for a piece.
fn kit(score: &Score, piece: usize) -> Op {
    let mut instrument = score.tracks[1].instrument.clone();
    instrument.drum_pieces[piece].name = "Other".into();
    property(score, 1, TrackProperty::Instrument(instrument))
}

#[test]
fn steps_that_build_on_another_go_with_it() {
    let pairs: &[(&str, Make, Make)] = &[
        ("a note's fret twice", |s| pitch(s, 5), |s| pitch(s, 7)),
        (
            "an effect of a new note",
            |s| add_note(s, 4),
            |s| {
                let beat = beat_ref(s, 0, 0, 0, 0);
                let note = beats(s, 0, 0, 0)[0].notes.last().unwrap();
                Op::SetTie {
                    note: document::NoteRef {
                        beat,
                        note: note.id,
                    },
                    tied: true,
                }
            },
        ),
        (
            "a note in the place of a deleted one",
            |s| Op::RemoveNote {
                note: note(s, 0, 0),
            },
            |s| add_note(s, 0),
        ),
        (
            "a note in the place of cleared ones",
            |s| Op::ClearNotes {
                beat: beat_ref(s, 0, 0, 0, 0),
            },
            |s| add_note(s, 0),
        ),
        (
            "a moved note's effect",
            |s| Op::MoveNote {
                note: note(s, 0, 0),
                to: beat_ref(s, 0, 0, 0, 1),
                pitch: fret(4, 1),
            },
            |s| {
                let beat = beat_ref(s, 0, 0, 0, 1);
                let note = beats(s, 0, 0, 0)[1].notes.last().unwrap();
                Op::SetTie {
                    note: document::NoteRef {
                        beat,
                        note: note.id,
                    },
                    tied: true,
                }
            },
        ),
        (
            "a tie twice",
            |s| Op::SetTie {
                note: note(s, 0, 0),
                tied: true,
            },
            |s| Op::SetTie {
                note: note(s, 0, 0),
                tied: false,
            },
        ),
        (
            "a deleted beat's fret",
            |s| pitch(s, 5),
            |s| delete_beat(s, 0),
        ),
        ("a note value twice", half, |s| {
            let mut properties = beats(s, 0, 0, 0)[0].properties();
            properties.duration = duration(NoteValue::Whole);
            Op::SetBeatProperties {
                beat: beat_ref(s, 0, 0, 0, 0),
                properties,
            }
        }),
        (
            "the same effect twice",
            |s| effect(s, 0, |e| e.ghost = true),
            |s| effect(s, 0, |e| e.ghost = false),
        ),
        (
            "a note in an inserted beat",
            |s| Op::InsertBeat {
                voice: voice_ref(s, 0, 5, 0),
                before: None,
                duration: duration(NoteValue::Whole),
            },
            |s| Op::AddNote {
                beat: beat_ref(s, 0, 5, 0, 0),
                pitch: fret(1, 1),
            },
        ),
        (
            "a change in a pasted voice",
            |s| Op::SetVoice {
                voice: voice_ref(s, 0, 0, 0),
                beats: beats(s, 0, 1, 0).to_vec(),
            },
            |s| pitch(s, 7),
        ),
        (
            "a beat with a new chord",
            |s| Op::SetChord {
                staff: staff_id(s, 0),
                chord: chord(s.tracks[0].staves[0].chords[0].id, "G"),
            },
            beat_chord,
        ),
        ("a chord removed from the staff", beat_chord, |s| {
            Op::RemoveChord {
                staff: staff_id(s, 0),
                chord: s.tracks[0].staves[0].chords[0].id,
            }
        }),
        (
            "a meter twice",
            |s| meter(s, 0),
            |s| {
                let mut properties = s.master_bars[0].properties();
                properties.time_signature = signature(2, 4);
                Op::SetMasterBarProperties {
                    bar: bar_id(s, 0),
                    properties,
                }
            },
        ),
        (
            "a deleted bar's meter",
            |s| meter(s, 0),
            |s| delete_bar(s, 0),
        ),
        (
            "a deleted bar's note",
            |s| pitch(s, 5),
            |s| delete_bar(s, 0),
        ),
        (
            "the bars' order",
            |s| Op::MoveMasterBar {
                bar: bar_id(s, 0),
                before: None,
            },
            |s| delete_bar(s, 2),
        ),
        (
            "a deleted bar and a move",
            |s| delete_bar(s, 2),
            |s| Op::MoveMasterBar {
                bar: bar_id(s, 0),
                before: None,
            },
        ),
        (
            "a section twice",
            |s| section(s, 0),
            |s| Op::SetSectionGroove {
                bar: bar_id(s, 0),
                groove: Some(Default::default()),
            },
        ),
        (
            "a tempo at the same place",
            |s| tempo(s, 2),
            |s| tempo(s, 2),
        ),
        (
            "a tempo in a deleted bar",
            |s| tempo(s, 2),
            |s| delete_bar(s, 2),
        ),
        (
            "a new tempo changed",
            |s| tempo(s, 2),
            |s| Op::RemoveTempoChange {
                change: s.tempo_changes[1].id,
            },
        ),
        ("a new lane's points", lane, |s| Op::SetAutomationPoints {
            lane: s.automation[0].id,
            points: vec![point(s, 1, -5.0)],
        }),
        ("a lane in a deleted bar", lane, |s| delete_bar(s, 2)),
        (
            "a region with a deleted bar",
            |s| region(s, 1),
            |s| delete_bar(s, 1),
        ),
        (
            "pasted notes after a change of strings",
            |s| tuning(s, 7),
            |s| Op::SetVoice {
                voice: voice_ref(s, 0, 2, 0),
                beats: beats(s, 0, 1, 0).to_vec(),
            },
        ),
        (
            "a note in a region",
            |s| region(s, 1),
            |s| {
                let mut voice = voice_ref(s, 0, 1, 0);
                voice.bar = s.tracks[0].staves[0].regions[0].bars[0].id;
                Op::InsertBeat {
                    voice,
                    before: None,
                    duration: duration(NoteValue::Half),
                }
            },
        ),
        ("two regions of a staff", |s| region(s, 1), |s| region(s, 3)),
        ("a new track's name", new_track, |s| {
            property(s, 2, TrackProperty::Name("Low".into()))
        }),
        ("a new track's capo", new_track, |s| Op::SetCapo {
            staff: staff_id(s, 2),
            fret: 3,
        }),
        ("a removed track's lane", lane, |s| Op::RemoveTrack {
            track: guitar(s),
        }),
        ("a new track's place", new_track, |s| Op::MoveTrack {
            track: s.tracks[0].id,
            before: None,
        }),
        (
            "two staves of a track",
            |s| Op::AddStaff {
                track: guitar(s),
                staff: new_staff(),
            },
            |s| Op::RemoveStaff {
                track: guitar(s),
                staff: staff_id(s, 0),
            },
        ),
        (
            "a tuning twice",
            |s| tuning(s, 6),
            |s| Op::SetTuning {
                staff: staff_id(s, 0),
                tuning: vec![40; 6],
            },
        ),
        (
            "a note after a change of strings",
            |s| tuning(s, 7),
            |s| add_note(s, 4),
        ),
        (
            "a capo twice",
            |s| Op::SetCapo {
                staff: staff_id(s, 0),
                fret: 1,
            },
            |s| Op::SetCapo {
                staff: staff_id(s, 0),
                fret: 4,
            },
        ),
        (
            "a bar's clef after the staff's",
            |s| Op::SetClef {
                staff: staff_id(s, 0),
                clef: Clef::Treble,
            },
            |s| Op::SetBarClef {
                staff: staff_id(s, 0),
                bar: bar_id(s, 2),
                clef: Clef::Alto.into(),
            },
        ),
        (
            "a simile sign twice",
            |s| Op::SetSimile {
                staff: staff_id(s, 0),
                bar: bar_id(s, 5),
                simile: Some(model::Simile::Single),
            },
            |s| Op::SetSimile {
                staff: staff_id(s, 0),
                bar: bar_id(s, 5),
                simile: None,
            },
        ),
        ("a drum hit on a changed piece", |s| kit(s, 1), snare),
        (
            "notes after a change of the kind of instrument",
            |s| {
                let mut instrument = s.tracks[0].instrument.clone();
                instrument.kind = InstrumentKind::Pitched;
                property(s, 0, TrackProperty::Instrument(instrument))
            },
            |s| pitch(s, 5),
        ),
        (
            "a volume twice",
            |s| levels(s, Some(-3.0), None),
            |s| levels(s, Some(-6.0), Some(0.5)),
        ),
        (
            "a pan twice",
            |s| levels(s, None, Some(0.1)),
            |s| levels(s, None, Some(0.5)),
        ),
        (
            "an amp twice",
            |s| amp_gain(s, 1),
            |s| Op::SetAmp {
                track: Some(guitar(s)),
                amp: 1,
                settings: amp(3.0),
            },
        ),
        (
            "a title twice",
            |_| Op::SetMeta {
                field: MetaField::Title,
                text: "One".into(),
            },
            |_| Op::SetMeta {
                field: MetaField::Title,
                text: "Two".into(),
            },
        ),
        (
            "a style twice",
            |_| Op::SetStyle {
                field: model::StyleField::Landscape,
                value: Some(model::StyleValue::Bool(true)),
            },
            |_| Op::SetStyle {
                field: model::StyleField::Landscape,
                value: None,
            },
        ),
    ];
    for (what, first, second) in pairs {
        assert!(together(*first, *second), "{what}");
    }
}

#[test]
fn steps_that_stand_alone_stay() {
    let pairs: &[(&str, Make, Make)] = &[
        (
            "frets of two notes",
            |s| pitch(s, 5),
            |s| Op::SetPitch {
                note: note(s, 0, 1),
                pitch: fret(1, 9),
            },
        ),
        (
            "two effects of a note",
            |s| effect(s, 0, |e| e.ghost = true),
            |s| effect(s, 0, |e| e.palm_mute = true),
        ),
        (
            "a fret and an effect",
            |s| pitch(s, 5),
            |s| effect(s, 0, |e| e.ghost = true),
        ),
        (
            "a note's fret and a note on another string",
            |s| pitch(s, 5),
            |s| add_note(s, 4),
        ),
        ("a beat's text and its value", beat_text, half),
        ("a beat's text and its chord", beat_text, beat_chord),
        (
            "deleted beats, side by side",
            |s| delete_beat(s, 1),
            |s| delete_beat(s, 1),
        ),
        (
            "... in the other direction",
            |s| delete_beat(s, 1),
            |s| delete_beat(s, 0),
        ),
        (
            "a deleted beat and another's note",
            |s| delete_beat(s, 2),
            |s| pitch(s, 5),
        ),
        ("deleted bars", |s| delete_bar(s, 1), |s| delete_bar(s, 1)),
        (
            "deleted bars, backwards",
            |s| delete_bar(s, 2),
            |s| delete_bar(s, 1),
        ),
        (
            "a bar's meter and its double bar line",
            |s| meter(s, 0),
            double_bar,
        ),
        (
            "a bar's meter and its section",
            |s| meter(s, 0),
            |s| section(s, 0),
        ),
        (
            "a bar's meter and its notes",
            |s| meter(s, 0),
            |s| pitch(s, 5),
        ),
        ("tempos of two bars", |s| tempo(s, 2), |s| tempo(s, 4)),
        (
            "a tempo and a bar deleted before",
            |s| tempo(s, 2),
            |s| delete_bar(s, 0),
        ),
        (
            "a region and another bar's note",
            |s| region(s, 2),
            |s| pitch(s, 5),
        ),
        ("a new track and a note", new_track, |s| pitch(s, 5)),
        ("a new track and another removed", new_track, |s| {
            Op::RemoveTrack {
                track: s.tracks[1].id,
            }
        }),
        (
            "a track's name and its color",
            |s| property(s, 0, TrackProperty::Name("Lead".into())),
            |s| property(s, 0, TrackProperty::Color([9, 9, 9])),
        ),
        (
            "another tuning and a note",
            |s| tuning(s, 6),
            |s| add_note(s, 4),
        ),
        ("a drum piece and a hit on another", |s| kit(s, 0), snare),
        (
            "volume and pan",
            |s| levels(s, Some(-3.0), None),
            |s| levels(s, None, Some(0.5)),
        ),
        ("two amps", |s| amp_gain(s, 0), |s| amp_gain(s, 1)),
        (
            "a volume and a note",
            |s| levels(s, Some(-3.0), None),
            |s| pitch(s, 5),
        ),
    ];
    for (what, first, second) in pairs {
        assert!(!together(*first, *second), "{what}");
    }
}

/// A song keeps a track: the one that stayed isn't taken away under one that was removed.
#[test]
fn the_last_track_is_not_undone_away() {
    let mut document = document();
    let start = document.score().clone();
    document.apply(new_track(&start)).unwrap();
    let added = document.latest_step();
    for track in [&start.tracks[0], &start.tracks[1]] {
        document.apply(Op::RemoveTrack { track: track.id }).unwrap();
    }
    assert_eq!(document.score().tracks.len(), 1);
    assert_eq!(document.steps(true, 3)[2].also, 1);
    assert!(document.undo_step(added).unwrap());
    assert_eq!(document.score().tracks.len(), 1);
}

#[test]
fn the_last_bar_is_not_undone_away() {
    let mut document = document();
    let bars: Vec<Id> = document.score().master_bars.iter().map(|b| b.id).collect();
    let add = Op::InsertMasterBar {
        before: None,
        time_signature: signature(4, 4),
    };
    document.apply(add).unwrap();
    let added = document.latest_step();
    let delete = bars.iter().map(|&bar| Op::DeleteMasterBar { bar });
    document.apply_group(delete.collect()).unwrap();
    assert_eq!(document.score().master_bars.len(), 1);
    assert!(document.undo_step(added).unwrap());
    assert_eq!(document.score().master_bars.len(), bars.len());
}

/// What went together comes back together with one redo, and goes together again, until there
/// is a new change: then it is one step at a time.
#[test]
fn undone_together_is_redone_together() {
    let mut document = document();
    let score = document.score().clone();
    let start = score.clone();
    for op in [
        pitch(&score, 5),
        Op::SetPitch {
            note: note(&score, 0, 1),
            pitch: fret(1, 9),
        },
        pitch(&score, 7),
        pitch(&score, 8),
    ] {
        document.apply(op).unwrap();
    }
    let edited = document.score().clone();
    let steps = document.steps(true, 4);
    let also: Vec<usize> = steps.iter().map(|s| s.also).collect();
    assert_eq!(also, [0, 1, 0, 2]);
    assert!(steps.iter().all(|s| s.kind == StepKind::Pitch));
    assert_eq!(
        steps[0].touched.notes,
        [(note(&score, 0, 0).beat, note(&score, 0, 0).note)]
    );
    assert_eq!(document.steps(true, 1), steps[..1]);

    assert!(document.undo_step(steps[3].id).unwrap());
    let replay = document.take_replay().unwrap();
    assert_eq!(
        (replay.step, replay.also, replay.values),
        (steps[3].id, 2, None)
    );
    assert_eq!(replay.touched.notes.len(), 6);
    let without = document.score().clone();
    assert_eq!(document.steps(true, 9).len(), 2);
    for _ in 0..2 {
        assert!(document.redo().unwrap());
        let replay = document.take_replay().unwrap();
        assert_eq!(
            (replay.step, replay.undone, replay.also),
            (steps[3].id, false, 2)
        );
        assert_eq!(document.score(), &edited);
        assert!(!document.can_redo());
        assert!(document.undo().unwrap());
        assert_eq!(document.score(), &without);
    }

    // The last of them again, with the two it builds on.
    let undone = document.steps(false, 9);
    let ids: Vec<(u64, usize)> = undone.iter().map(|s| (s.id, s.also)).collect();
    assert_eq!(ids, [(steps[3].id, 0), (steps[1].id, 1), (steps[0].id, 2)]);
    assert!(document.redo_step(steps[1].id).unwrap());
    let replay = document.take_replay().unwrap();
    assert_eq!(
        (replay.step, replay.undone, replay.also),
        (steps[1].id, false, 1)
    );
    // The one left goes alone.
    assert!(document.redo().unwrap());
    assert_eq!(document.take_replay().unwrap().also, 0);
    assert_eq!(document.score(), &edited);
    assert!(document.undo_step(steps[3].id).unwrap());
    assert!(document.redo().unwrap());

    // Something new: from now on one by one.
    document.apply(half(&score)).unwrap();
    assert!(document.undo().unwrap());
    assert_eq!(document.score(), &edited);
    assert!(document.undo().unwrap());
    assert_eq!(document.take_replay().unwrap().also, 0);
    while document.undo().unwrap() {
        if document.steps(true, 9).len() == 1 {
            break;
        }
    }
    assert_eq!(document.score(), &start);
}

#[test]
fn a_step_that_is_not_there_does_nothing() {
    let mut document = document();
    let score = document.score().clone();
    document.apply(pitch(&score, 5)).unwrap();
    let id = document.latest_step();
    let edited = document.score().clone();
    assert!(!document.redo_step(id).unwrap());
    assert!(!document.undo_step(id + 1).unwrap());
    assert_eq!(document.take_replay(), None);
    assert_eq!(document.score(), &edited);
    assert!(document.undo_step(id).unwrap());
    assert!(!document.undo_step(id).unwrap());
}

/// What a failed group or operation did doesn't count for the next step.
#[test]
fn a_change_that_failed_leaves_no_trace() {
    let mut document = document();
    let score = document.score().clone();
    document.apply(pitch(&score, 5)).unwrap();
    let first = document.latest_step();
    let failed: Result<(), document::Error> = document.group_or_nothing(|document| {
        document.apply(pitch(&score, 7))?;
        document.apply(delete_beat(&score, 0))?;
        document.apply(pitch(&score, 9))?;
        Ok(())
    });
    assert!(failed.is_err());
    document.apply(double_bar(&score)).unwrap();
    let steps = document.steps(true, 2);
    assert_eq!((steps[1].id, steps[1].also), (first, 0));
}

/// A fader let go, and a mixer setting written into an edit's step, count for what they are.
#[test]
fn mixer_settings_of_a_step_count() {
    let mut document = document();
    let score = document.score().clone();
    let mix = |volume_db| Op::SetChannel {
        track: Some(guitar(&score)),
        mix: ChannelMix {
            volume_db,
            pan: 0.0,
            mute: false,
            solo: false,
        },
    };
    for volume in [-3.0, -6.0] {
        let old = document
            .score()
            .mixer
            .channel(Some(guitar(&score)))
            .unwrap()
            .volume_db;
        document.apply_untracked(mix(volume)).unwrap();
        assert!(document.record_levels(Some(guitar(&score)), Some(old), None));
    }
    assert_eq!(document.steps(true, 2)[1].also, 1);
    document.apply(pitch(&score, 5)).unwrap();
    assert_eq!(document.steps(true, 3)[2].also, 1);
    let recorded = document.steps_recorded();
    assert!(document.apply_to_latest_step(recorded, mix(-9.0)).unwrap());
    assert_eq!(document.steps(true, 3)[2].also, 2);
}

#[test]
fn a_lane_in_the_place_of_a_removed_one_builds_on_its_removal() {
    let mut document = document();
    let score = document.score().clone();
    document.apply(lane(&score)).unwrap();
    let remove = Op::RemoveAutomationLane {
        lane: document.score().automation[0].id,
    };
    document.apply(remove).unwrap();
    document.apply(lane(&score)).unwrap();
    assert_eq!(document.steps(true, 3)[1].also, 1);
}

/// Of what was undone together, the part made again alone is alone from then on.
#[test]
fn a_part_redone_alone_is_undone_and_redone_alone() {
    let mut document = document();
    let score = document.score().clone();
    document.apply(pitch(&score, 5)).unwrap();
    let first = document.latest_step();
    let once = document.score().clone();
    document.apply(pitch(&score, 7)).unwrap();
    assert!(document.undo_step(first).unwrap());
    assert!(document.redo_step(first).unwrap());
    assert!(document.undo().unwrap());
    assert!(document.redo().unwrap());
    assert_eq!(document.score(), &once);
}

/// Deleted tracks come back to their places in any order, also after a move was taken back.
#[test]
fn deleted_tracks_come_back_to_their_places_after_a_move() {
    let mut document = document();
    for _ in 0..2 {
        document.apply(new_track(&fixture())).unwrap();
    }
    let ids =
        |document: &Document| -> Vec<Id> { document.score().tracks.iter().map(|t| t.id).collect() };
    let all = ids(&document);
    let remove = |track| Op::RemoveTrack { track };
    document.apply(remove(all[1])).unwrap();
    let first = document.latest_step();
    document.apply(remove(all[2])).unwrap();
    let to_the_end = Op::MoveTrack {
        track: all[0],
        before: None,
    };
    document.apply(to_the_end).unwrap();
    assert!(document.undo().unwrap());
    assert!(document.undo_step(first).unwrap());
    assert_eq!(ids(&document), [all[0], all[1], all[3]]);
}

/// A bar that was deleted while the staff's clef changed has none of its own and follows it.
#[test]
fn a_bar_that_comes_back_follows_the_clef_of_its_staff() {
    let mut document = document();
    let add = Op::AddStaff {
        track: guitar(document.score()),
        staff: new_staff(),
    };
    document.apply(add).unwrap();
    document.apply(delete_bar(&fixture(), 1)).unwrap();
    let deleted = document.latest_step();
    let staff = document.score().tracks[0].staves[1].id;
    let clef = Clef::Treble;
    document.apply(Op::SetClef { staff, clef }).unwrap();
    assert!(document.undo_step(deleted).unwrap());
    for clef in [Clef::Treble, Clef::Bass] {
        let bars = &document.score().tracks[0].staves[1].bars;
        assert_eq!(bars.len(), 6);
        assert!(bars.iter().all(|bar| bar.clef == clef));
        assert_read_model_is_current(&document);
        assert!(document.undo().unwrap());
    }
}

/// How many later steps go with each of these, the oldest first. Undoing each of them alone
/// leaves the store and the read model as they should be.
fn also(steps: &[Make]) -> Vec<usize> {
    let mut document = document();
    for step in steps {
        let op = step(document.score());
        document.apply(op).unwrap();
    }
    let edited = document.score().clone();
    let steps = document.steps(true, steps.len());
    for step in &steps {
        assert!(document.undo_step(step.id).unwrap());
        assert_read_model_is_current(&document);
        assert!(document.redo().unwrap());
        assert_eq!(document.score(), &edited);
    }
    steps.iter().rev().map(|step| step.also).collect()
}

fn wide_region(score: &Score, first: usize, last: usize) -> Op {
    let bars = score.master_bars[first..=last].iter();
    Op::AddMeterRegion {
        staff: staff_id(score, 0),
        first_bar: bar_id(score, first),
        last_bar: bar_id(score, last),
        time_signatures: bars.map(|b| b.time_signature).collect(),
    }
}

fn insert_bar(score: &Score, before: usize) -> Op {
    Op::InsertMasterBar {
        before: Some(bar_id(score, before)),
        time_signature: signature(4, 4),
    }
}

/// What a deleted bar, staff or region brings back has to fit the song as it is then.
#[test]
fn what_comes_back_goes_with_what_its_notes_need() {
    let delete: Make = |s| delete_bar(s, 0);
    assert_eq!(also(&[delete, |s| tuning(s, 7)]), [1, 0], "strings");
    assert_eq!(also(&[delete, |s| tuning(s, 6)]), [0, 0], "same strings");
    assert_eq!(also(&[delete, |s| kit(s, 1)]), [1, 0], "drum pieces");
    let remove_chord: Make = |s| Op::RemoveChord {
        staff: staff_id(s, 0),
        chord: s.tracks[0].staves[0].chords[0].id,
    };
    assert_eq!(
        also(&[beat_chord, delete, remove_chord]),
        [2, 1, 0],
        "chord"
    );
    let other_kind: Make = |s| {
        let mut instrument = s.tracks[0].instrument.clone();
        instrument.kind = InstrumentKind::Pitched;
        property(s, 0, TrackProperty::Instrument(instrument))
    };
    let add_staff: Make = |s| Op::AddStaff {
        track: guitar(s),
        staff: new_staff(),
    };
    let remove_staff: Make = |s| Op::RemoveStaff {
        track: guitar(s),
        staff: staff_id(s, 0),
    };
    assert_eq!(
        also(&[add_staff, remove_staff, other_kind]),
        [2, 1, 0],
        "staff"
    );
    let beat_in_region: Make = |s| {
        let mut voice = voice_ref(s, 0, 1, 0);
        voice.bar = s.tracks[0].staves[0].regions[0].bars[0].id;
        Op::InsertBeats {
            voice,
            before: None,
            beats: beats(s, 0, 0, 0)[..1].to_vec(),
        }
    };
    let remove_region: Make = |s| Op::RemoveMeterRegion {
        staff: staff_id(s, 0),
        region: s.tracks[0].staves[0].regions[0].id,
    };
    let steps: [Make; 4] = [
        |s| region(s, 1),
        beat_in_region,
        remove_region,
        |s| tuning(s, 7),
    ];
    assert_eq!(also(&steps), [3, 2, 1, 0], "region");
}

/// A meter region is as long as the bars it covers.
#[test]
fn regions_go_with_the_bars_they_cover() {
    let later: Make = |s| wide_region(s, 1, 3);
    assert_eq!(also(&[|s| insert_bar(s, 2), later]), [1, 0]);
    assert_eq!(
        also(&[|s| delete_bar(s, 2), |s| wide_region(s, 1, 2)]),
        [1, 0]
    );
    assert_eq!(also(&[|s| meter(s, 2), later]), [1, 0]);
    assert_eq!(also(&[|s| meter(s, 5), later]), [0, 0]);
    let pickup: Make = |s| {
        let mut properties = s.master_bars[0].properties();
        properties.pickup = true;
        Op::SetMasterBarProperties {
            bar: bar_id(s, 0),
            properties,
        }
    };
    assert_eq!(also(&[pickup, |s| region(s, 0)]), [1, 0]);
    assert_eq!(also(&[double_bar, |s| region(s, 0)]), [0, 0]);
    let remove: Make = |s| Op::RemoveMeterRegion {
        staff: staff_id(s, 0),
        region: s.tracks[0].staves[0].regions[0].id,
    };
    assert_eq!(also(&[later, remove, |s| insert_bar(s, 2)]), [2, 1, 0]);
    let track: Make = |s| Op::RemoveTrack { track: guitar(s) };
    assert_eq!(also(&[later, track, |s| insert_bar(s, 2)]), [2, 1, 0]);
    assert_eq!(also(&[track, |s| insert_bar(s, 2)]), [0, 0]);
    let steps: [Make; 4] = [later, remove, track, |s| insert_bar(s, 2)];
    assert_eq!(also(&steps), [3, 2, 0, 0], "a track that had one");
}

/// A beat with a note on string 0, tied.
fn tied_beat(score: &Score) -> Vec<model::Beat> {
    let mut beats = beats(score, 0, 0, 0)[..1].to_vec();
    beats[0].notes[0].tied = true;
    beats
}

/// A tie continues the note before it on the same string.
#[test]
fn a_tie_goes_with_the_note_it_continues() {
    let tie: Make = |s| Op::SetTie {
        note: note(s, 0, 1),
        tied: true,
    };
    assert_eq!(also(&[|s| add_note(s, 1), tie]), [1, 0]);
    assert_eq!(also(&[|s| add_note(s, 4), tie]), [0, 0], "another string");
    let untie: Make = |s| Op::SetTie {
        note: note(s, 0, 1),
        tied: false,
    };
    assert_eq!(also(&[|s| add_note(s, 1), untie]), [0, 0]);
    // The last beat of the bar.
    let last: Make = |s| Op::AddNote {
        beat: beat_ref(s, 0, 0, 0, 3),
        pitch: fret(0, 1),
    };
    let next_bar: Make = |s| Op::SetTie {
        note: note(s, 1, 0),
        tied: true,
    };
    assert_eq!(also(&[last, next_bar]), [1, 0], "over the bar line");
    let append: Make = |s| Op::InsertBeats {
        voice: voice_ref(s, 0, 0, 0),
        before: None,
        beats: tied_beat(s),
    };
    assert_eq!(also(&[last, append]), [1, 0], "a new beat");
    let between: Make = |s| Op::InsertBeats {
        voice: voice_ref(s, 0, 0, 0),
        before: Some(beat_ref(s, 0, 0, 0, 1).beat),
        beats: tied_beat(s),
    };
    assert_eq!(also(&[last, between]), [0, 0], "behind another beat");
    assert_eq!(also(&[|s| pitch(s, 7), between]), [1, 0]);
    let paste: Make = |s| Op::SetVoice {
        voice: voice_ref(s, 0, 1, 0),
        beats: tied_beat(s),
    };
    assert_eq!(also(&[last, paste]), [1, 0], "pasted at the start of a bar");
}

/// Another tuning that keeps the pitches finds new frets for the notes there are. Notes deleted
/// before would come back with the old ones.
#[test]
fn deleted_notes_go_with_a_new_fingering() {
    let removals: [Make; 5] = [
        |s| delete_bar(s, 1),
        |s| delete_beat(s, 1),
        |s| Op::RemoveNote {
            note: note(s, 0, 1),
        },
        |s| Op::ClearNotes {
            beat: beat_ref(s, 0, 0, 0, 1),
        },
        |s| Op::SetVoice {
            voice: voice_ref(s, 0, 1, 0),
            beats: Vec::new(),
        },
    ];
    let capo = |s: &Score| Op::SetCapo {
        staff: staff_id(s, 0),
        fret: 5,
    };
    for remove in removals {
        for (tune, fingered, also) in [
            (tuning(&fixture(), 6), true, 1),
            (capo(&fixture()), true, 1),
            (tuning(&fixture(), 6), false, 0),
        ] {
            let mut document = document();
            let op = remove(document.score());
            document.apply(op).unwrap();
            let mut ops = vec![tune];
            ops.extend(fingered.then(|| pitch(document.score(), 9)));
            document.apply_group(ops).unwrap();
            assert_eq!(document.steps(true, 2)[1].also, also);
        }
    }
}

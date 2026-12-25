// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A small hand-made score and helpers shared by the document tests.

// Each test file uses a different part of this module.
#![allow(dead_code)]

use document::{BeatRef, Document, NoteRef, Override, VoiceRef};
use model::{
    Bar, Beat, Clef, DrumPiece, Duration, Dynamic, Id, IdGen, Instrument, InstrumentKind,
    KeySignature, MasterBar, Meta, Note, NoteEffects, NotePitch, NoteValue, Score, Section, Staff,
    TempoChange, Track, TripletFeel, Voice,
};
use timing::{Rational, TimeSignature};

pub fn signature(numerator: u8, denominator: u8) -> TimeSignature {
    TimeSignature {
        numerator,
        denominator,
    }
}

pub fn duration(value: NoteValue) -> Duration {
    Duration {
        value,
        dots: 0,
        tuplet: None,
    }
}

pub fn fret(string: u8, fret: u8) -> NotePitch {
    NotePitch::Fretted { string, fret }
}

fn note(ids: &mut IdGen, pitch: NotePitch) -> Note {
    Note {
        id: ids.next_id(),
        pitch,
        tied: false,
        effects: NoteEffects::default(),
    }
}

fn beat(ids: &mut IdGen, value: NoteValue, pitches: &[NotePitch]) -> Beat {
    Beat {
        id: ids.next_id(),
        duration: duration(value),
        grace: None,
        dynamic: Dynamic::MF,
        stroke: None,
        marks: Default::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes: pitches.iter().map(|&pitch| note(ids, pitch)).collect(),
    }
}

fn master_bar(ids: &mut IdGen, time_signature: TimeSignature) -> MasterBar {
    MasterBar {
        id: ids.next_id(),
        time_signature,
        key_signature: KeySignature {
            accidentals: 1,
            minor: true,
        },
        repeat_start: false,
        repeat_end: None,
        alternate_endings: 0,
        targets: Vec::new(),
        jumps: Vec::new(),
        triplet_feel: TripletFeel::None,
        double_bar: false,
        free_time: false,
        fermatas: Vec::new(),
        pickup: false,
    }
}

/// Six master bars (4/4 ×4, 7/8, 4/4), two sections, two tempo changes, and two tracks:
///
/// - track 0, a guitar in the bass clef: bars 0–3 have four quarter notes in voice 0, bar 1
///   also a half-note chord and a rest in voice 1, bar 4 seven eighth notes, bar 5 is empty;
/// - track 1, drums: bars 0–2 have eight eighth notes, the rest is empty.
pub fn fixture() -> Score {
    let mut ids = IdGen::default();
    let mut master_bars: Vec<MasterBar> = [
        signature(4, 4),
        signature(4, 4),
        signature(4, 4),
        signature(4, 4),
        signature(7, 8),
        signature(4, 4),
    ]
    .into_iter()
    .map(|time_signature| master_bar(&mut ids, time_signature))
    .collect();
    master_bars[1].repeat_start = true;
    master_bars[2].repeat_end = Some(2);

    let sections = vec![
        Section {
            id: ids.next_id(),
            first_bar: 0,
            letter: "A".to_string(),
            name: "Intro".to_string(),
            groove: None,
        },
        Section {
            id: ids.next_id(),
            first_bar: 3,
            letter: "B".to_string(),
            name: "Verse".to_string(),
            groove: None,
        },
    ];
    let tempo_changes = vec![
        TempoChange {
            id: ids.next_id(),
            bar: 0,
            offset: Rational::ZERO,
            quarters_per_minute: 120.0,
            beats_per_minute: 120.0,
            beat_unit: Rational::new(1, 4),
            ramp_to_next: false,
            text: String::new(),
        },
        TempoChange {
            id: ids.next_id(),
            bar: 3,
            offset: Rational::new(1, 4),
            quarters_per_minute: 210.0,
            beats_per_minute: 140.0,
            beat_unit: Rational::new(3, 8),
            ramp_to_next: true,
            text: String::new(),
        },
    ];

    let mut guitar_bars = Vec::new();
    for index in 0..6u8 {
        let mut voices = Vec::new();
        if index < 4 {
            let beats = (0..4u8)
                .map(|n| beat(&mut ids, NoteValue::Quarter, &[fret(n % 6, index + n)]))
                .collect();
            voices.push(Voice { slot: 0, beats });
        }
        if index == 1 {
            let beats = vec![
                beat(
                    &mut ids,
                    NoteValue::Half,
                    &[fret(0, 0), fret(1, 2), fret(2, 2)],
                ),
                beat(&mut ids, NoteValue::Half, &[]),
            ];
            voices.push(Voice { slot: 1, beats });
        }
        if index == 4 {
            let beats = (0..7u8)
                .map(|n| beat(&mut ids, NoteValue::Eighth, &[fret(5, n)]))
                .collect();
            voices.push(Voice { slot: 0, beats });
        }
        guitar_bars.push(Bar {
            simile: None,
            clef_octave: None,
            clef: Clef::Bass,
            voices,
        });
    }
    let guitar = Track {
        drum_lanes: None,
        notation: Default::default(),
        humanize: Default::default(),
        id: ids.next_id(),
        name: "Guitar".to_string(),
        short_name: "Gtr.".to_string(),
        color: [200, 30, 30],
        instrument: Instrument {
            kind: InstrumentKind::Fretted,
            gp_type: "electricGuitar".to_string(),
            midi_program: 30,
            midi_bank: 0,
            drum_pieces: Vec::new(),
            pickup: None,
            gp_sound: model::GpSound::default(),
        },
        staves: vec![Staff {
            id: ids.next_id(),
            tuning: vec![40, 45, 50, 55, 59, 64],
            capo_fret: 2,
            bars: guitar_bars,
            regions: Vec::new(),
            chords: Vec::new(),
        }],
    };

    let mut drum_bars = Vec::new();
    for index in 0..6u16 {
        let mut voices = Vec::new();
        if index < 3 {
            let beats = (0..8u16)
                .map(|n| {
                    let piece = NotePitch::Drum { piece: n % 2 };
                    beat(&mut ids, NoteValue::Eighth, &[piece])
                })
                .collect();
            voices.push(Voice { slot: 0, beats });
        }
        drum_bars.push(Bar {
            simile: None,
            clef_octave: None,
            clef: Clef::Neutral,
            voices,
        });
    }
    let drums = Track {
        drum_lanes: None,
        notation: Default::default(),
        humanize: Default::default(),
        id: ids.next_id(),
        name: "Drums".to_string(),
        short_name: "Dr.".to_string(),
        color: [30, 30, 200],
        instrument: Instrument {
            kind: InstrumentKind::Drums,
            gp_type: "drumKit".to_string(),
            midi_program: 0,
            midi_bank: 0,
            drum_pieces: vec![
                DrumPiece {
                    name: "Kick".to_string(),
                    staff_line: 7,
                    midi_note: 36,
                },
                DrumPiece {
                    name: "Snare".to_string(),
                    staff_line: 3,
                    midi_note: 38,
                },
            ],
            pickup: None,
            gp_sound: model::GpSound::default(),
        },
        staves: vec![Staff {
            id: ids.next_id(),
            tuning: Vec::new(),
            capo_fret: 0,
            bars: drum_bars,
            regions: Vec::new(),
            chords: Vec::new(),
        }],
    };

    Score {
        stylesheet: Default::default(),
        mixer: Default::default(),
        automation: Vec::new(),
        meta: Meta {
            title: "Fixture".to_string(),
            artist: "The Tests".to_string(),
            ..Meta::default()
        },
        master_bars,
        sections,
        tempo_changes,
        tracks: vec![guitar, drums],
    }
}

/// Exchanges everything two replicas don't have from each other yet. Returns what each
/// reported as overridden: (A's report, B's report).
pub fn sync(a: &mut Document, b: &mut Document) -> (Vec<Override>, Vec<Override>) {
    let for_b = a.updates_since(&b.version()).unwrap();
    let for_a = b.updates_since(&a.version()).unwrap();
    let at_b = b.apply_updates(&for_b).unwrap();
    let at_a = a.apply_updates(&for_a).unwrap();
    (at_a, at_b)
}

/// A second replica of a document, as another band member would get it.
pub fn replica(of: &Document) -> Document {
    Document::open(&of.snapshot().unwrap()).unwrap()
}

/// The incrementally updated read model must equal a fresh read of the whole store.
pub fn assert_read_model_is_current(document: &Document) {
    assert_eq!(document.score(), &document.read_from_store().unwrap());
}

pub fn staff_id(score: &Score, track: usize) -> Id {
    score.tracks[track].staves[0].id
}

pub fn bar_id(score: &Score, bar: usize) -> Id {
    score.master_bars[bar].id
}

/// A voice of a bar on the master grid, by track and bar index.
pub fn voice_ref(score: &Score, track: usize, bar: usize, voice: u8) -> VoiceRef {
    VoiceRef {
        staff: staff_id(score, track),
        bar: bar_id(score, bar),
        voice,
    }
}

/// The beats of a voice of a bar on the master grid; empty if the voice has none.
pub fn beats(score: &Score, track: usize, bar: usize, voice: u8) -> &[Beat] {
    score.tracks[track].staves[0].bars[bar]
        .voices
        .iter()
        .find(|v| v.slot == voice)
        .map(|v| v.beats.as_slice())
        .unwrap_or(&[])
}

pub fn beat_ref(score: &Score, track: usize, bar: usize, voice: u8, index: usize) -> BeatRef {
    BeatRef {
        voice: voice_ref(score, track, bar, voice),
        beat: beats(score, track, bar, voice)[index].id,
    }
}

/// The first note of a beat.
pub fn note_ref(score: &Score, track: usize, bar: usize, voice: u8, index: usize) -> NoteRef {
    NoteRef {
        beat: beat_ref(score, track, bar, voice, index),
        note: beats(score, track, bar, voice)[index].notes[0].id,
    }
}

/// What the first note of a beat plays.
pub fn pitch(score: &Score, track: usize, bar: usize, voice: u8, index: usize) -> NotePitch {
    beats(score, track, bar, voice)[index].notes[0].pitch
}

/// Where two scores differ, in a few words: comparing whole scores with `assert_eq!` prints
/// thousands of lines.
pub fn first_difference(a: &Score, b: &Score) -> Option<String> {
    if a.meta != b.meta {
        return Some("meta".to_string());
    }
    if a.master_bars != b.master_bars {
        let ids = |score: &Score| -> Vec<String> {
            score
                .master_bars
                .iter()
                .map(|bar| bar.id.to_string())
                .collect()
        };
        return Some(format!("master bars: {:?} vs {:?}", ids(a), ids(b)));
    }
    if a.sections != b.sections {
        return Some(format!("sections: {:?} vs {:?}", a.sections, b.sections));
    }
    if a.tempo_changes != b.tempo_changes {
        return Some(format!(
            "tempo: {:?} vs {:?}",
            a.tempo_changes, b.tempo_changes
        ));
    }
    if a.tracks.len() != b.tracks.len() {
        return Some("number of tracks".to_string());
    }
    for (index, (track_a, track_b)) in a.tracks.iter().zip(&b.tracks).enumerate() {
        if track_a.staves.len() != track_b.staves.len() {
            return Some(format!("track {index}: number of staves"));
        }
        for (staff_a, staff_b) in track_a.staves.iter().zip(&track_b.staves) {
            if staff_a.bars.len() != staff_b.bars.len() {
                return Some(format!(
                    "track {index}: {} vs {} bars",
                    staff_a.bars.len(),
                    staff_b.bars.len()
                ));
            }
            for (bar, (bar_a, bar_b)) in staff_a.bars.iter().zip(&staff_b.bars).enumerate() {
                if bar_a != bar_b {
                    return Some(format!(
                        "track {index}, bar {bar} ({}):\n  {bar_a:?}\n  {bar_b:?}",
                        a.master_bars[bar].id
                    ));
                }
            }
            if staff_a.regions != staff_b.regions {
                return Some(format!(
                    "track {index}, regions:\n  {:?}\n  {:?}",
                    staff_a.regions, staff_b.regions
                ));
            }
        }
        if track_a != track_b {
            return Some(format!("track {index}: properties"));
        }
    }
    None
}

/// Like `assert_eq!` for scores, with a short message.
pub fn assert_same_score(a: &Score, b: &Score, context: &str) {
    if let Some(difference) = first_difference(a, b) {
        panic!("{context}: the scores differ in {difference}");
    }
}

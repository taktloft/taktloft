// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Notes, beats and bars for the tests of the playback compiler.

use model::{
    Bar, Beat, BeatMarks, Bend, Clef, Duration, Dynamic, IdGen, Instrument, InstrumentKind,
    KeySignature, MasterBar, Note, NoteEffects, NotePitch, NoteValue, Score, Staff, Track,
    TripletFeel, Voice,
};
use playback::{Part, Performance};
use timing::TimeSignature;

/// A written note: string 0 (low E, key 40), fret, effects.
pub fn note(ids: &mut IdGen, string: u8, fret: u8, effects: NoteEffects) -> Note {
    Note {
        id: ids.next_id(),
        pitch: NotePitch::Fretted { string, fret },
        tied: false,
        effects,
    }
}

pub fn beat(ids: &mut IdGen, value: NoteValue, marks: BeatMarks, notes: Vec<Note>) -> Beat {
    Beat {
        id: ids.next_id(),
        duration: Duration {
            value,
            dots: 0,
            tuplet: None,
        },
        grace: None,
        dynamic: Dynamic::MF,
        stroke: None,
        marks,
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes,
    }
}

/// One 4/4 bar at 120 quarters per minute (a quarter is half a second) of `beats`, on a
/// standard-tuned six-string guitar.
pub fn compile(beats: Vec<Beat>) -> Part {
    compile_bars(vec![beats])
}

/// Like [`compile`], one 4/4 bar per entry of `bars`.
pub fn compile_bars(bars: Vec<Vec<Beat>>) -> Part {
    compile_on(InstrumentKind::Fretted, Vec::new(), bars)
}

/// Like [`compile_bars`], on an instrument of `kind` with these drum pieces.
pub fn compile_on(
    kind: InstrumentKind,
    pieces: Vec<model::DrumPiece>,
    bars: Vec<Vec<Beat>>,
) -> Part {
    Performance::compile(&score_on(kind, pieces, bars))
        .parts
        .remove(0)
}

/// The song that [`compile_on`] plays.
pub fn score_on(
    kind: InstrumentKind,
    pieces: Vec<model::DrumPiece>,
    bars: Vec<Vec<Beat>>,
) -> Score {
    let mut ids = IdGen::default();
    Score {
        master_bars: (0..bars.len())
            .map(|_| MasterBar {
                id: ids.next_id(),
                time_signature: TimeSignature {
                    numerator: 4,
                    denominator: 4,
                },
                key_signature: KeySignature::default(),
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
            })
            .collect(),
        tracks: vec![Track {
            drum_lanes: None,
            notation: Default::default(),
            humanize: Default::default(),
            id: ids.next_id(),
            name: String::new(),
            short_name: String::new(),
            color: [0; 3],
            instrument: Instrument {
                kind,
                gp_type: String::new(),
                midi_program: 29,
                midi_bank: 0,
                drum_pieces: pieces,
                pickup: None,
                gp_sound: model::GpSound::default(),
            },
            staves: vec![Staff {
                id: ids.next_id(),
                tuning: vec![40, 45, 50, 55, 59, 64],
                capo_fret: 0,
                bars: bars
                    .into_iter()
                    .map(|beats| Bar {
                        simile: None,
                        clef_octave: None,
                        clef: Clef::Treble,
                        voices: vec![Voice { slot: 0, beats }],
                    })
                    .collect(),
                regions: Vec::new(),
                chords: Vec::new(),
            }],
        }],
        ..Score::default()
    }
}

pub fn fx() -> NoteEffects {
    NoteEffects::default()
}

pub fn bend(points: [(f32, f32); 4]) -> Bend {
    Bend {
        origin: points[0],
        middle1: points[1],
        middle2: points[2],
        destination: points[3],
    }
}

/// A bend as the editor writes a full bend: up a whole tone, reached at 30 % and held.
pub fn full_bend() -> Bend {
    bend([(0.0, 0.0), (30.0, 100.0), (30.0, 100.0), (60.0, 100.0)])
}

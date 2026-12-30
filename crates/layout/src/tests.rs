// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the layout, by topic: one module per topic in `tests/`. The helpers every topic
//! uses are here.

use model::{
    Bar, Beat, Clef, DrumPiece, Duration, Dynamic, IdGen, Instrument, InstrumentKind, KeySignature,
    LocalBar, MasterBar, MeterRegion, Notation, Note, NoteEffects, NotePitch, NoteValue, Score,
    Staff, Track, TripletFeel, Tuplet, Voice,
};
use timing::{Rational, TimeSignature};

use crate::display::{color, quad_kind};
use crate::glyphs::{GlyphId, Smufl, text_glyph};
use crate::{Column, Layout, Options, StaffKind};

mod checks;
mod chords;
mod clefs;
mod columns;
mod corpus;
mod dynamics;
mod fermatas;
mod graces;
mod hairpins;
mod lanes;
mod line;
mod lyrics;
mod notation;
mod page;
mod piano;
mod pickup;
mod placement;
mod regions;
mod similes;
mod slashes;
mod staves;
mod strokes;
mod stylesheet;
mod targets;
mod techniques;
mod tempo;
mod texts;
mod voices;

fn ts(numerator: u8, denominator: u8) -> TimeSignature {
    TimeSignature {
        numerator,
        denominator,
    }
}

fn duration(value: NoteValue) -> Duration {
    Duration {
        value,
        dots: 0,
        tuplet: None,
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
        notes: pitches
            .iter()
            .map(|&pitch| Note {
                id: ids.next_id(),
                pitch,
                tied: false,
                effects: NoteEffects::default(),
            })
            .collect(),
    }
}

fn fretted(string: u8, fret: u8) -> NotePitch {
    NotePitch::Fretted { string, fret }
}

fn bar(beats: Vec<Beat>) -> Bar {
    Bar {
        simile: None,
        clef_octave: None,
        clef: Clef::Treble,
        voices: vec![Voice { slot: 0, beats }],
    }
}

fn master_bar(ids: &mut IdGen, time_signature: TimeSignature) -> MasterBar {
    MasterBar {
        id: ids.next_id(),
        time_signature,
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
    }
}

fn track(ids: &mut IdGen, kind: InstrumentKind, bars: Vec<Bar>) -> Track {
    let tuning = match kind {
        InstrumentKind::Fretted => vec![40, 45, 50, 55, 59, 64],
        _ => Vec::new(),
    };
    Track {
        drum_lanes: None,
        notation: Default::default(),
        humanize: Default::default(),
        id: ids.next_id(),
        name: String::new(),
        short_name: String::new(),
        color: [0, 0, 0],
        instrument: Instrument {
            kind,
            gp_type: String::new(),
            // A fretted track is a guitar (written an octave up); see `written_octave_up`.
            midi_program: if kind == InstrumentKind::Fretted {
                27
            } else {
                0
            },
            midi_bank: 0,
            drum_pieces: vec![
                DrumPiece {
                    name: "Snare".into(),
                    staff_line: 3,
                    midi_note: 38,
                },
                DrumPiece {
                    name: "Hi-hat".into(),
                    staff_line: -1,
                    midi_note: 42,
                },
            ],
            pickup: None,
            gp_sound: model::GpSound::default(),
        },
        staves: vec![Staff {
            id: ids.next_id(),
            tuning,
            capo_fret: 0,
            bars,
            regions: Vec::new(),
            chords: Vec::new(),
        }],
    }
}

/// A guitar playing `per_bar` quarter notes in each of `bars` 4/4 bars.
pub(crate) fn guitar_score(bars: usize) -> Score {
    let mut ids = IdGen::default();
    let master_bars = (0..bars).map(|_| master_bar(&mut ids, ts(4, 4))).collect();
    let content = (0..bars)
        .map(|b| {
            bar((0..4)
                .map(|i| {
                    beat(
                        &mut ids,
                        NoteValue::Quarter,
                        &[fretted(i % 6, (b + i as usize) as u8)],
                    )
                })
                .collect())
        })
        .collect();
    Score {
        master_bars,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, content)],
        ..Score::default()
    }
}

fn all_columns(score: &Score) -> Layout {
    let mut layout = Layout::new(score, Options::default());
    let count = layout.column_count();
    layout.lay_out(score, 0..count);
    layout
}

fn glyph_count(column: &crate::Column, glyph: impl Into<crate::glyphs::GlyphId>) -> usize {
    let glyph = glyph.into();
    column
        .display
        .glyphs
        .iter()
        .filter(|g| g.glyph == glyph)
        .count()
}

fn first_beat(score: &mut Score) -> &mut Beat {
    &mut score.tracks[0].staves[0].bars[0].voices[0].beats[0]
}

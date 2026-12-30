// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A piano exercise in C major made for the tests (#238): its pedal is pressed, renewed at the
//! bar line and inside a bar, held over a bar without a mark and lifted; its notes have fingers.

use model::*;
use timing::TimeSignature;

use NoteValue::{Eighth, Half, Quarter, Whole};

struct Write {
    ids: IdGen,
}

impl Write {
    /// A beat of these keys and their fingers (0: none).
    fn beat(&mut self, value: NoteValue, notes: &[(u8, u8)]) -> Beat {
        let notes = notes.iter().map(|&(midi, finger)| Note {
            id: self.ids.next_id(),
            pitch: NotePitch::Pitched { midi },
            tied: false,
            effects: NoteEffects {
                finger: (finger > 0).then_some(finger),
                ..NoteEffects::default()
            },
        });
        let notes = notes.collect();
        Beat {
            id: self.ids.next_id(),
            duration: Duration {
                value,
                dots: 0,
                tuplet: None,
            },
            grace: None,
            dynamic: Dynamic::MF,
            stroke: None,
            marks: BeatMarks::default(),
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
            notes,
        }
    }

    fn marked(&mut self, value: NoteValue, notes: &[(u8, u8)], pedal: Pedal) -> Beat {
        let mut beat = self.beat(value, notes);
        beat.marks.pedal = Some(pedal);
        beat
    }
}

fn staff(w: &mut Write, clef: Clef, bars: Vec<Vec<Vec<Beat>>>) -> Staff {
    let bars = bars.into_iter().map(|voices| Bar {
        simile: None,
        clef_octave: None,
        clef,
        voices: (0..)
            .zip(voices)
            .map(|(slot, beats)| Voice { slot, beats })
            .collect(),
    });
    Staff {
        id: w.ids.next_id(),
        tuning: Vec::new(),
        capo_fret: 0,
        bars: bars.collect(),
        regions: Vec::new(),
        chords: Vec::new(),
    }
}

/// An octave down and up again in eighths, with the fingers of the left hand.
fn broken(w: &mut Write, root: u8, inside: Option<Pedal>) -> Vec<Beat> {
    let keys = [0, 7, 12, 7, 0, 7, 12, 7];
    let fingers = [5, 2, 1, 2, 0, 0, 0, 0];
    let mut beats: Vec<Beat> = keys
        .iter()
        .zip(fingers)
        .map(|(key, finger)| w.beat(Eighth, &[(root + key, finger)]))
        .collect();
    beats[4].marks.pedal = inside;
    beats
}

pub fn score() -> Score {
    use Pedal::{Change, Down, Up};
    let mut w = Write {
        ids: IdGen::new(0x238),
    };
    let w = &mut w;
    // The right hand: chords, a grace note, then two voices.
    let mut grace = w.beat(Eighth, &[(74, 2)]);
    grace.grace = Some(Grace::BeforeBeat);
    let right = vec![
        vec![vec![
            w.beat(Half, &[(64, 1), (67, 2), (72, 5)]),
            w.beat(Quarter, &[(76, 5)]),
            w.beat(Quarter, &[(74, 4)]),
        ]],
        vec![vec![
            grace,
            w.beat(Quarter, &[(72, 3)]),
            w.beat(Quarter, &[(69, 1)]),
            w.beat(Half, &[(65, 1), (69, 3)]),
        ]],
        vec![
            vec![
                w.beat(Quarter, &[(79, 5)]),
                w.beat(Quarter, &[(77, 4)]),
                w.beat(Half, &[(76, 3)]),
            ],
            vec![w.beat(Half, &[(67, 1)]), w.beat(Half, &[(65, 2)])],
        ],
        vec![vec![w.beat(Whole, &[])]],
        vec![vec![
            w.beat(Half, &[(71, 2), (74, 4)]),
            w.beat(Half, &[(72, 3)]),
        ]],
        vec![vec![w.beat(Whole, &[(64, 1), (67, 2), (72, 5)])]],
    ];
    let mut left = vec![
        broken(w, 48, None),
        broken(w, 41, Some(Change)),
        broken(w, 43, None),
        broken(w, 45, Some(Up)),
        broken(w, 43, Some(Change)),
        vec![w.marked(Whole, &[(36, 5), (48, 1)], Change)],
    ];
    for (bar, mark) in [(0, Down), (1, Change), (2, Change), (4, Down)] {
        left[bar][0].marks.pedal = Some(mark);
    }
    let left = left.into_iter().map(|beats| vec![beats]).collect();
    let staves = vec![staff(w, Clef::Treble, right), staff(w, Clef::Bass, left)];
    let master_bars = (0..6).map(|_| MasterBar {
        id: w.ids.next_id(),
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
    });
    let master_bars = master_bars.collect();
    let entry = model::instruments::find("acoustic-grand-piano").unwrap();
    let track = Track {
        id: w.ids.next_id(),
        name: "Piano".to_string(),
        short_name: "Pno.".to_string(),
        color: [70, 110, 160],
        instrument: Instrument {
            kind: InstrumentKind::Pitched,
            gp_type: entry.gp_type().to_string(),
            midi_program: 0,
            midi_bank: 0,
            drum_pieces: Vec::new(),
            pickup: None,
            gp_sound: GpSound::default(),
        },
        staves,
        drum_lanes: None,
        notation: Notation::default(),
        humanize: Default::default(),
    };
    Score {
        master_bars,
        tracks: vec![track],
        ..Score::default()
    }
}

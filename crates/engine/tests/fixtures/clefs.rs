// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Clef changes (#177) and octave signs (#178) for a guitar and a cello.

use model::*;
use timing::Rational;

use OctaveSign::{Down8, Down15, Up8, Up15};

/// A bar of the guitar: strings (lowest first) and frets, each with its sign.
type GuitarBar = [((u8, u8), Option<OctaveSign>); 4];

const LOW: [(u8, u8); 4] = [(3, 5), (3, 7), (4, 5), (4, 8)];
const HIGH: [(u8, u8); 4] = [(5, 12), (5, 15), (5, 17), (5, 20)];
const DEEP: [(u8, u8); 4] = [(0, 0), (0, 3), (1, 0), (1, 2)];

const fn all(notes: [(u8, u8); 4], sign: Option<OctaveSign>) -> GuitarBar {
    [
        (notes[0], sign),
        (notes[1], sign),
        (notes[2], sign),
        (notes[3], sign),
    ]
}

const GUITAR: [GuitarBar; 9] = [
    all(LOW, None),
    // Over a bar line, and to the middle of a bar.
    all(HIGH, Some(Up8)),
    [
        ((5, 17), Some(Up8)),
        ((5, 8), None),
        ((5, 5), None),
        ((5, 15), Some(Up8)),
    ],
    // From the system before over a single beat, then two octaves.
    [
        ((5, 12), Some(Up8)),
        ((5, 7), None),
        ((5, 22), Some(Up15)),
        ((5, 24), Some(Up15)),
    ],
    all(DEEP, None),
    // The clef changes to a plain treble clef, with a sign below, and back.
    all(LOW, None),
    all(DEEP, Some(Down8)),
    all(DEEP, Some(Down15)),
    all(LOW, None),
];

/// The guitar's clef in each bar: with 8va it is written as it sounds.
const GUITAR_CLEFS: [Option<OctaveSign>; 9] = [
    None,
    None,
    None,
    None,
    None,
    Some(Up8),
    Some(Up8),
    Some(Up8),
    None,
];

/// The cello: its clefs and the notes of the bar.
const CELLO: [(Clef, Option<OctaveSign>, [u8; 2]); 9] = [
    (Clef::Bass, None, [36, 43]),
    (Clef::Bass, None, [50, 57]),
    (Clef::Tenor, None, [57, 62]),
    (Clef::Treble, None, [67, 72]),
    (Clef::Treble, Some(Up8), [76, 81]),
    (Clef::Alto, None, [60, 57]),
    (Clef::Alto, Some(Down8), [48, 45]),
    (Clef::Bass, Some(Down8), [36, 38]),
    (Clef::Bass, None, [43, 36]),
];

fn beat(ids: &mut IdGen, value: NoteValue, pitch: NotePitch, octave: Option<OctaveSign>) -> Beat {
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
        marks: BeatMarks {
            octave,
            ..BeatMarks::default()
        },
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes: vec![Note {
            id: ids.next_id(),
            pitch,
            tied: false,
            effects: NoteEffects::default(),
        }],
    }
}

pub fn score() -> Score {
    let mut score = engine::demo::blank("Guitar");
    let mut ids = IdGen::new(177);
    score.meta.title = "Clefs and octave signs".into();
    score.master_bars.truncate(GUITAR.len());
    let mut cello = score.tracks[0].clone();

    let staff = &mut score.tracks[0].staves[0];
    staff.bars.truncate(GUITAR.len());
    for (bar, notes) in staff.bars.iter_mut().zip(GUITAR) {
        let notes = notes.into_iter().map(|((string, fret), sign)| {
            let pitch = NotePitch::Fretted { string, fret };
            beat(&mut ids, NoteValue::Quarter, pitch, sign)
        });
        let beats = notes.collect();
        bar.voices = vec![Voice { slot: 0, beats }];
    }
    for (bar, octave) in staff.bars.iter_mut().zip(GUITAR_CLEFS) {
        bar.clef_octave = octave;
    }
    // What else is above and below the notes makes room for the signs.
    let beats =
        |staff: &mut Staff, bar: usize| std::mem::take(&mut staff.bars[bar].voices[0].beats);
    let mut second = beats(staff, 1);
    second[1].text = "let it sing".into();
    second[2].dynamic = Dynamic::FF;
    staff.bars[1].voices[0].beats = second;
    let mut seventh = beats(staff, 6);
    seventh[0].marks.hairpin = Some(Hairpin::Crescendo);
    seventh[1].marks.hairpin = Some(Hairpin::Crescendo);
    seventh[2].dynamic = Dynamic::FF;
    staff.bars[6].voices[0].beats = seventh;
    score.master_bars[1].fermatas = vec![Fermata::new(Rational::new(3, 4), FermataKind::Medium)];
    score.master_bars[4].repeat_end = Some(2);
    score.master_bars[7].double_bar = true;

    cello.id = ids.next_id();
    cello.name = "Cello".into();
    cello.instrument.kind = InstrumentKind::Pitched;
    cello.instrument.gp_type = "strings".into();
    cello.instrument.midi_program = 42;
    let staff = &mut cello.staves[0];
    staff.id = ids.next_id();
    staff.tuning.clear();
    staff.bars.truncate(CELLO.len());
    for (bar, (clef, octave, notes)) in staff.bars.iter_mut().zip(CELLO) {
        bar.set_bar_clef(BarClef { clef, octave });
        let notes = notes
            .into_iter()
            .map(|midi| beat(&mut ids, NoteValue::Half, NotePitch::Pitched { midi }, None));
        let beats = notes.collect();
        bar.voices = vec![Voice { slot: 0, beats }];
    }
    score.tracks.push(cello);
    score
}

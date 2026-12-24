// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A short song with free text (#138), a change of feel in every bar from the fourth on, free
//! time (#139), and strums of different lengths (#367).

use model::*;
use timing::Rational;

fn beat(ids: &mut IdGen, value: NoteValue, notes: &[(u8, u8)]) -> Beat {
    let note = |&(string, fret): &(u8, u8)| Note {
        id: ids.next_id(),
        pitch: NotePitch::Fretted { string, fret },
        tied: false,
        effects: NoteEffects::default(),
    };
    let notes = notes.iter().map(note).collect();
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
        marks: BeatMarks::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes,
    }
}

const E_MINOR: [(u8, u8); 6] = [(0, 0), (1, 2), (2, 2), (3, 0), (4, 0), (5, 0)];

fn strum(ids: &mut IdGen, direction: StrokeDirection, length: Rational, early: u16) -> Beat {
    Beat {
        stroke: Some(Stroke {
            direction,
            kind: StrokeKind::Brush { length, early },
        }),
        ..beat(ids, NoteValue::Half, &E_MINOR)
    }
}

/// Twelve bars of one guitar.
pub fn score() -> Score {
    let mut score = engine::demo::blank("Guitar");
    let mut ids = IdGen::default();
    // IDs the blank song doesn't have.
    for _ in 0..1000 {
        ids.next_id();
    }
    score.meta.title = "Texts, feels and strums".into();
    score.master_bars.truncate(12);
    let staff = &mut score.tracks[0].staves[0];
    staff.bars.truncate(12);
    for bar in &mut staff.bars {
        let beats = (0..8).map(|k| beat(&mut ids, NoteValue::Eighth, &[(2, k % 3)]));
        bar.voices = vec![Voice {
            slot: 0,
            beats: beats.collect(),
        }];
    }
    let mut write = |bar: usize, beat: usize, text: &str| {
        staff.bars[bar].voices[0].beats[beat].text = text.into();
    };
    // One text, texts closer together than they are wide, and a long one at the bar's end
    // before a bar that begins with one.
    write(0, 0, "with distortion");
    write(1, 0, "clean");
    write(1, 1, "let ring");
    write(1, 2, "sul ponticello");
    write(1, 7, "let the feedback grow");
    write(2, 0, "rubato");
    let (down, up) = (StrokeDirection::Down, StrokeDirection::Up);
    let natural = Rational::ZERO;
    staff.bars[10].voices[0].beats = vec![
        strum(&mut ids, down, natural, 0),
        strum(&mut ids, up, Rational::new(1, 8), 0),
    ];
    staff.bars[11].voices[0].beats = vec![
        strum(&mut ids, down, Rational::new(1, 4), 0),
        strum(&mut ids, down, Rational::new(1, 4), MAX_STRUM_EARLY),
    ];
    score.master_bars[2].free_time = true;
    let feels = [
        TripletFeel::Triplet8th,
        TripletFeel::Triplet16th,
        TripletFeel::Dotted8th,
        TripletFeel::Dotted16th,
        TripletFeel::Scottish8th,
        TripletFeel::Scottish16th,
    ];
    for (bar, feel) in score.master_bars[3..].iter_mut().zip(feels) {
        bar.triplet_feel = feel;
    }
    let groove = Groove {
        swing: Rational::new(62, 100),
        template: Some(GrooveTemplate::LaidBack),
        amount: 80,
        ..Groove::default()
    };
    for (first_bar, name, groove) in [(9, "Groove", Some(groove)), (10, "Straight", None)] {
        score.sections.push(Section {
            id: ids.next_id(),
            first_bar,
            letter: String::new(),
            name: name.into(),
            groove,
        });
    }
    score
}

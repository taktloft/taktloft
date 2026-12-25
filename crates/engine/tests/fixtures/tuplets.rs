// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tuplets of any ratio, and tuplets inside others (#181), for one guitar in 4/4.

use model::*;

const FIVE: Ratio = Ratio::new(5, 4);
const THREE: Ratio = Ratio::new(3, 2);

const fn alone(ratio: Ratio) -> Option<Tuplet> {
    Some(Tuplet::new(ratio.actual, ratio.normal))
}

const fn inside(own: Ratio, outer: Ratio) -> Option<Tuplet> {
    Some(Tuplet::new(own.actual, own.normal).inside(outer))
}

/// How many notes, their value and their tuplet.
type Run = (u8, NoteValue, Option<Tuplet>);

use NoteValue::{Eighth, Half, Quarter, Sixteenth, ThirtySecond};

/// Every bar is full.
const BARS: [&[Run]; 6] = [
    // The usual ones: 3, 6, 5 and 7.
    &[
        (3, Eighth, alone(THREE)),
        (6, Sixteenth, alone(Ratio::new(6, 4))),
        (5, Sixteenth, alone(FIVE)),
        (7, Sixteenth, alone(Ratio::new(7, 4))),
    ],
    // Others, that name both numbers.
    &[
        (7, Sixteenth, alone(Ratio::new(7, 5))),
        (5, Sixteenth, alone(Ratio::new(5, 3))),
        (1, Half, None),
    ],
    // A triplet inside a quintuplet, not at its edge.
    &[
        (1, Eighth, alone(FIVE)),
        (3, Sixteenth, inside(THREE, FIVE)),
        (3, Eighth, alone(FIVE)),
        (1, Half, None),
    ],
    // A quintuplet inside a triplet.
    &[
        (1, Quarter, alone(THREE)),
        (5, Sixteenth, inside(FIVE, THREE)),
        (1, Quarter, alone(THREE)),
        (1, Half, None),
    ],
    // Triplets at both ends of one, and a quintuplet of triplets only.
    &[
        (3, Eighth, inside(THREE, THREE)),
        (1, Quarter, alone(THREE)),
        (3, Eighth, inside(THREE, THREE)),
        (15, ThirtySecond, inside(THREE, FIVE)),
        (1, Quarter, None),
    ],
    &[(4, Quarter, None)],
];

/// Strings and frets, one after the other.
const NOTES: [(u8, u8); 8] = [
    (3, 5),
    (3, 7),
    (4, 5),
    (4, 8),
    (5, 5),
    (5, 8),
    (4, 7),
    (3, 9),
];

pub fn score() -> Score {
    let mut score = engine::demo::blank("Guitar");
    let mut ids = IdGen::new(181);
    score.meta.title = "Tuplets".into();
    score.master_bars.truncate(BARS.len());
    let staff = &mut score.tracks[0].staves[0];
    staff.bars.truncate(BARS.len());
    let mut notes = NOTES.iter().cycle();
    for (bar, runs) in staff.bars.iter_mut().zip(BARS) {
        let mut beats = Vec::new();
        for &(count, value, tuplet) in runs {
            for _ in 0..count {
                let &(string, fret) = notes.next().unwrap();
                beats.push(Beat {
                    id: ids.next_id(),
                    duration: Duration {
                        value,
                        dots: 0,
                        tuplet,
                    },
                    grace: None,
                    dynamic: Dynamic::MF,
                    stroke: None,
                    marks: BeatMarks::default(),
                    chord: None,
                    lyrics: Vec::new(),
                    text: String::new(),
                    notes: vec![Note {
                        id: ids.next_id(),
                        pitch: NotePitch::Fretted { string, fret },
                        tied: false,
                        effects: NoteEffects::default(),
                    }],
                });
            }
        }
        bar.voices = vec![Voice { slot: 0, beats }];
    }
    score
}

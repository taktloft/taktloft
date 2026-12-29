// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a pitch is written: its note name and accidental.

use crate::KeySignature;

/// Diatonic number of a note name: octave × 7 + step (C = 0 … B = 6), octave as in
/// scientific pitch notation (middle C is C4 = 28).
pub type Diatonic = i32;

/// A pitch as written: diatonic number and alteration (−2 … 2 semitones).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spelled {
    pub diatonic: Diatonic,
    pub alter: i8,
}

/// Spells a MIDI note with sharps (keys with sharps, and C major) or flats (keys with
/// flats).
pub fn spell(midi: u8, key: KeySignature) -> Spelled {
    const SHARPS: [(i32, i8); 12] = [
        (0, 0),
        (0, 1),
        (1, 0),
        (1, 1),
        (2, 0),
        (3, 0),
        (3, 1),
        (4, 0),
        (4, 1),
        (5, 0),
        (5, 1),
        (6, 0),
    ];
    const FLATS: [(i32, i8); 12] = [
        (0, 0),
        (1, -1),
        (1, 0),
        (2, -1),
        (2, 0),
        (3, 0),
        (4, -1),
        (4, 0),
        (5, -1),
        (5, 0),
        (6, -1),
        (6, 0),
    ];
    let octave = i32::from(midi) / 12 - 1;
    let (step, alter) = if key.accidentals < 0 {
        FLATS[usize::from(midi % 12)]
    } else {
        SHARPS[usize::from(midi % 12)]
    };
    Spelled {
        diatonic: octave * 7 + step,
        alter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pitch of an octave in a key with sharps (or none) and in one with flats.
    #[test]
    fn a_pitch_gets_its_name_from_the_key() {
        let names = |accidentals: i8, midi: std::ops::Range<u8>| -> Vec<(Diatonic, i8)> {
            let key = KeySignature {
                accidentals,
                minor: false,
            };
            midi.map(|m| spell(m, key))
                .map(|s| (s.diatonic, s.alter))
                .collect()
        };
        let sharps = [
            (28, 0),
            (28, 1),
            (29, 0),
            (29, 1),
            (30, 0),
            (31, 0),
            (31, 1),
            (32, 0),
            (32, 1),
            (33, 0),
            (33, 1),
            (34, 0),
        ];
        assert_eq!(names(0, 60..72), sharps);
        assert_eq!(names(2, 60..72), sharps);
        let flats = [
            (28, 0),
            (29, -1),
            (29, 0),
            (30, -1),
            (30, 0),
            (31, 0),
            (32, -1),
            (32, 0),
            (33, -1),
            (33, 0),
            (34, -1),
            (34, 0),
        ];
        assert_eq!(names(-1, 60..72), flats);
        assert_eq!(names(0, 0..1), [(-7, 0)]);
        assert_eq!(names(0, 72..73), [(35, 0)]);
    }
}

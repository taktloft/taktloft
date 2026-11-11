// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rules of standard notation that don't depend on space: spelling pitches, where a note sits
//! on the staff, clefs, key signatures, which beats share a beam, and which glyph shows what.
//!
//! Staff positions count **steps below the top line**: 0 is the top line, 1 the space below
//! it, 8 the bottom line of a five-line staff; negative is above the staff. A step is half a
//! staff space, so a position's y is `position * 0.5` below the top line.

use model::{Clef, KeySignature, NoteValue};
use timing::{Rational, TimeSignature};

use crate::glyphs::Smufl;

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

/// Order in which sharps and flats enter a key signature, as steps (C = 0 … B = 6).
const SHARP_ORDER: [i32; 7] = [3, 0, 4, 1, 5, 2, 6];
const FLAT_ORDER: [i32; 7] = [6, 2, 5, 1, 4, 0, 3];

/// The alteration the key signature gives a step.
pub fn key_alter(key: KeySignature, step: i32) -> i8 {
    let count = key.accidentals.unsigned_abs().min(7) as usize;
    if key.accidentals > 0 && SHARP_ORDER[..count].contains(&step) {
        1
    } else if key.accidentals < 0 && FLAT_ORDER[..count].contains(&step) {
        -1
    } else {
        0
    }
}

/// How a clef is drawn and what it means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ClefInfo {
    pub glyph: Smufl,
    /// Position of the glyph's origin (the line the clef names).
    pub position: i32,
    /// Diatonic number of the note on the top line.
    pub top_line: Diatonic,
    /// Offset of the key signature's accidentals from their treble clef positions.
    pub key_offset: i32,
}

/// The clef of a five-line staff. Guitars and basses are written an octave above how they
/// sound, with the "8 below" clef (`octave_down`).
pub fn clef_info(clef: Clef, octave_down: bool) -> ClefInfo {
    match clef {
        Clef::Treble => ClefInfo {
            glyph: if octave_down {
                Smufl::GClef8vb
            } else {
                Smufl::GClef
            },
            position: 6,
            top_line: 5 * 7 + 3, // F5
            key_offset: 0,
        },
        Clef::Bass => ClefInfo {
            glyph: if octave_down {
                Smufl::FClef8vb
            } else {
                Smufl::FClef
            },
            position: 2,
            top_line: 3 * 7 + 5, // A3
            key_offset: 2,
        },
        Clef::Alto => ClefInfo {
            glyph: Smufl::CClef,
            position: 4,
            top_line: 4 * 7 + 4, // G4
            key_offset: 1,
        },
        Clef::Tenor => ClefInfo {
            glyph: Smufl::CClef,
            position: 2,
            top_line: 4 * 7 + 2, // E4
            key_offset: -1,
        },
        Clef::Neutral => ClefInfo {
            glyph: Smufl::UnpitchedPercussionClef1,
            position: 4,
            top_line: 5 * 7 + 3,
            key_offset: 0,
        },
    }
}

/// Positions of a key signature's accidentals on a treble staff, in the order they are
/// drawn. Other clefs add [`ClefInfo::key_offset`].
pub fn key_signature_positions(key: KeySignature) -> (Smufl, &'static [i32]) {
    const SHARPS: [i32; 7] = [0, 3, -1, 2, 5, 1, 4];
    const FLATS: [i32; 7] = [4, 1, 5, 2, 6, 3, 7];
    let count = key.accidentals.unsigned_abs().min(7) as usize;
    if key.accidentals >= 0 {
        (Smufl::AccidentalSharp, &SHARPS[..count])
    } else {
        (Smufl::AccidentalFlat, &FLATS[..count])
    }
}

/// Number of beams (or flags) a note value has: 1 for eighths, 2 for sixteenths, …
pub fn beam_count(value: NoteValue) -> u8 {
    match value {
        NoteValue::Eighth => 1,
        NoteValue::Sixteenth => 2,
        NoteValue::ThirtySecond => 3,
        NoteValue::SixtyFourth => 4,
        NoteValue::OneHundredTwentyEighth => 5,
        NoteValue::TwoHundredFiftySixth => 6,
        _ => 0,
    }
}

/// Notes in the same window of a bar share a beam: a quarter note in simple time, a dotted
/// quarter in compound time (6/8, 9/8, 12/8), an eighth in sixteenth-note meters.
pub fn beam_window(time_signature: TimeSignature) -> Rational {
    let TimeSignature {
        numerator,
        denominator,
    } = time_signature;
    let denominator = i64::from(denominator.max(1));
    if denominator <= 4 {
        Rational::new(1, 4)
    } else if numerator > 3 && numerator % 3 == 0 {
        Rational::new(3, denominator)
    } else {
        Rational::new(2, denominator).min(Rational::new(1, 4))
    }
}

pub fn rest_glyph(value: NoteValue) -> Smufl {
    match value {
        NoteValue::Long => Smufl::RestLonga,
        NoteValue::DoubleWhole => Smufl::RestDoubleWhole,
        NoteValue::Whole => Smufl::RestWhole,
        NoteValue::Half => Smufl::RestHalf,
        NoteValue::Quarter => Smufl::RestQuarter,
        NoteValue::Eighth => Smufl::Rest8th,
        NoteValue::Sixteenth => Smufl::Rest16th,
        NoteValue::ThirtySecond => Smufl::Rest32nd,
        NoteValue::SixtyFourth => Smufl::Rest64th,
        NoteValue::OneHundredTwentyEighth => Smufl::Rest128th,
        NoteValue::TwoHundredFiftySixth => Smufl::Rest256th,
    }
}

/// The notehead for a value; `cross` for dead notes and cymbals.
pub fn notehead_glyph(value: NoteValue, cross: bool) -> Smufl {
    match (value, cross) {
        (NoteValue::Long | NoteValue::DoubleWhole, false) => Smufl::NoteheadDoubleWhole,
        (NoteValue::Whole, false) => Smufl::NoteheadWhole,
        (NoteValue::Half, false) => Smufl::NoteheadHalf,
        (_, false) => Smufl::NoteheadBlack,
        (NoteValue::Long | NoteValue::DoubleWhole | NoteValue::Whole, true) => {
            Smufl::NoteheadXWhole
        }
        (NoteValue::Half, true) => Smufl::NoteheadXHalf,
        (_, true) => Smufl::NoteheadXBlack,
    }
}

/// Whether a note value has a stem.
pub fn has_stem(value: NoteValue) -> bool {
    !matches!(
        value,
        NoteValue::Long | NoteValue::DoubleWhole | NoteValue::Whole
    )
}

pub fn flag_glyph(beams: u8, up: bool) -> Smufl {
    let index = beams.clamp(1, 6) - 1;
    let up_glyphs = [
        Smufl::Flag8thUp,
        Smufl::Flag16thUp,
        Smufl::Flag32ndUp,
        Smufl::Flag64thUp,
        Smufl::Flag128thUp,
        Smufl::Flag256thUp,
    ];
    let down_glyphs = [
        Smufl::Flag8thDown,
        Smufl::Flag16thDown,
        Smufl::Flag32ndDown,
        Smufl::Flag64thDown,
        Smufl::Flag128thDown,
        Smufl::Flag256thDown,
    ];
    if up {
        up_glyphs[usize::from(index)]
    } else {
        down_glyphs[usize::from(index)]
    }
}

/// How a drum piece is drawn on the percussion staff: crossed noteheads for hi-hats and
/// cymbals (General MIDI percussion numbers), a circled cross for the open hi-hat.
pub fn drum_notehead(midi: u8, value: NoteValue) -> Smufl {
    match midi {
        46 => Smufl::NoteheadCircleX,
        42 | 44 | 49 | 51 | 52 | 53 | 55 | 57 | 59 => notehead_glyph(value, true),
        _ => notehead_glyph(value, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(accidentals: i8) -> KeySignature {
        KeySignature {
            accidentals,
            minor: false,
        }
    }

    #[test]
    fn spelling() {
        // Middle C, C#4 / Db4, B3.
        assert_eq!(
            spell(60, key(0)),
            Spelled {
                diatonic: 28,
                alter: 0
            }
        );
        assert_eq!(
            spell(61, key(2)),
            Spelled {
                diatonic: 28,
                alter: 1
            }
        );
        assert_eq!(
            spell(61, key(-3)),
            Spelled {
                diatonic: 29,
                alter: -1
            }
        );
        assert_eq!(spell(59, key(0)).diatonic, 27);
    }

    #[test]
    fn key_signatures() {
        // D major: F# and C#.
        assert_eq!(key_alter(key(2), 3), 1);
        assert_eq!(key_alter(key(2), 0), 1);
        assert_eq!(key_alter(key(2), 4), 0);
        // E flat major: B, E, A flat.
        assert_eq!(key_alter(key(-3), 6), -1);
        assert_eq!(key_alter(key(-3), 5), -1);
        assert_eq!(key_alter(key(-3), 1), 0);
        assert_eq!(key_signature_positions(key(3)).1, &[0, 3, -1]);
    }

    #[test]
    fn treble_positions() {
        let treble = clef_info(Clef::Treble, false);
        // E4 on the bottom line, F5 on the top line.
        assert_eq!(treble.top_line - spell(64, key(0)).diatonic, 8);
        assert_eq!(treble.top_line - spell(77, key(0)).diatonic, 0);
        let bass = clef_info(Clef::Bass, false);
        // G2 on the bottom line of the bass staff.
        assert_eq!(bass.top_line - spell(43, key(0)).diatonic, 8);
    }

    #[test]
    fn beam_windows() {
        let ts = |numerator, denominator| TimeSignature {
            numerator,
            denominator,
        };
        assert_eq!(beam_window(ts(4, 4)), Rational::new(1, 4));
        assert_eq!(beam_window(ts(6, 8)), Rational::new(3, 8));
        assert_eq!(beam_window(ts(7, 8)), Rational::new(1, 4));
        assert_eq!(beam_window(ts(23, 16)), Rational::new(1, 8));
    }
}

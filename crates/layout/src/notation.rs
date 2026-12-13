// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rules of standard notation that don't depend on space: spelling pitches, where a note sits
//! on the staff, clefs, key signatures, which beats share a beam, and which glyph shows what.
//!
//! Staff positions count **steps below the top line**: 0 is the top line, 1 the space below
//! it, 8 the bottom line of a five-line staff; negative is above the staff. A step is half a
//! staff space, so a position's y is `position * 0.5` below the top line.

use model::{Bar, Bend, Clef, DirectionJump, DirectionTarget, KeySignature, NoteValue, Tuplet};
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

/// How far the notes of a staff reach above and below its five lines, in staff spaces (0 when
/// they stay inside): the highest and lowest notehead of all its bars, written as the staff
/// shows them. The skyline of the staff over the whole song: the layout keeps this much room
/// free next to it (ledger lines, and what hangs on them). Keys only move a note by a step,
/// which the margin in the caller covers.
pub fn pitch_reach<'a>(
    bars: impl Iterator<Item = &'a Bar>,
    tuning: &[u8],
    capo: u8,
    octave_up: bool,
) -> (f32, f32) {
    let (mut top, mut bottom) = (0i32, 8i32);
    let octave = if octave_up { 12 } else { 0 };
    for bar in bars {
        let clef = clef_info(bar.clef, octave_up);
        for note in bar.beats().flat_map(|beat| &beat.notes) {
            let midi = match note.pitch {
                model::NotePitch::Fretted { string, fret } => {
                    let open = tuning.get(usize::from(string)).copied().unwrap_or(40);
                    i32::from(open) + i32::from(capo) + i32::from(fret) + octave
                }
                model::NotePitch::Pitched { midi } => i32::from(midi),
                model::NotePitch::Drum { .. } => continue,
            };
            let spelled = spell(midi.clamp(0, 127) as u8, KeySignature::default());
            let position = clef.top_line - spelled.diatonic;
            top = top.min(position);
            bottom = bottom.max(position);
        }
    }
    // A position is half a staff space; the top line is 0, the bottom line 8.
    (-top as f32 / 2.0, (bottom - 8) as f32 / 2.0)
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

/// The size music symbols are drawn at, in staff spaces (Bravura's em is four staff spaces).
pub const MUSIC_SIZE: f32 = 4.0;
/// The size of a rest in a tab staff.
pub const TAB_REST_SIZE: f32 = 3.6;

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

/// A natural harmonic's diamond notehead for a value.
pub fn harmonic_notehead(value: NoteValue) -> Smufl {
    match value {
        NoteValue::Long | NoteValue::DoubleWhole | NoteValue::Whole => Smufl::NoteheadDiamondWhole,
        NoteValue::Half => Smufl::NoteheadDiamondHalf,
        _ => Smufl::NoteheadDiamondBlack,
    }
}

pub use model::articulation::{ACCENT, HEAVY_ACCENT, STACCATO, TENUTO};

/// The articulation marks of a note, nearest to the notehead first: staccato, tenuto, then
/// accent or heavy accent (marcato). `above`: the glyphs for above the note.
pub fn articulation_glyphs(flags: u8, above: bool) -> Vec<Smufl> {
    let pick = |a: Smufl, b: Smufl| if above { a } else { b };
    let mut glyphs = Vec::new();
    if flags & STACCATO != 0 {
        glyphs.push(pick(Smufl::ArticStaccatoAbove, Smufl::ArticStaccatoBelow));
    }
    if flags & TENUTO != 0 {
        glyphs.push(pick(Smufl::ArticTenutoAbove, Smufl::ArticTenutoBelow));
    }
    if flags & HEAVY_ACCENT != 0 {
        glyphs.push(pick(Smufl::ArticMarcatoAbove, Smufl::ArticMarcatoBelow));
    } else if flags & ACCENT != 0 {
        glyphs.push(pick(Smufl::ArticAccentAbove, Smufl::ArticAccentBelow));
    }
    glyphs
}

pub use model::slide::{
    IN_FROM_ABOVE as SLIDE_IN_FROM_ABOVE, IN_FROM_BELOW as SLIDE_IN_FROM_BELOW,
    LEGATO as SLIDE_LEGATO, OUT_DOWN as SLIDE_OUT_DOWN, OUT_UP as SLIDE_OUT_UP,
    SHIFT as SLIDE_SHIFT,
};

/// A bend as drawn in tab: the bend at the start (a pre-bend, 0 for none) and the heights it
/// moves to after that, in hundredths of a whole tone (100 = "full"), rounded to quarter
/// tones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BendShape {
    pub start: u32,
    pub steps: Vec<u32>,
}

/// Reads Guitar Pro's four bend points (values 50 per semitone, so 100 per whole tone).
/// `None` for a curve that never leaves the fret. Points on the way (a full bend passes
/// "½" at its middle point) are left out.
pub fn bend_shape(bend: &Bend) -> Option<BendShape> {
    let round = |value: f32| ((value.max(0.0) / 25.0).round() as u32) * 25;
    let mut values = vec![round(bend.origin.1)];
    for point in [bend.middle1, bend.middle2, bend.destination] {
        let value = round(point.1);
        if values.last() != Some(&value) {
            values.push(value);
        }
    }
    if values.iter().all(|&v| v == 0) {
        return None;
    }
    // A bend that goes on in the same direction is one arrow: keep the turning points.
    let mut k = 1;
    while k + 1 < values.len() {
        let rising = values[k] > values[k - 1];
        if rising == (values[k + 1] > values[k]) {
            values.remove(k);
        } else {
            k += 1;
        }
    }
    Some(BendShape {
        start: values[0],
        steps: values[1..].to_vec(),
    })
}

/// "full", "½", "1½", "2", … for a bend of `value` hundredths of a whole tone.
pub fn bend_label(value: u32) -> String {
    let whole = value / 100;
    let fraction = match (value % 100 + 12) / 25 {
        1 => "¼",
        2 => "½",
        3 => "¾",
        _ => "",
    };
    match (whole, fraction) {
        (1, "") => "full".to_string(),
        (0, fraction) => fraction.to_string(),
        (whole, fraction) => format!("{whole}{fraction}"),
    }
}

/// The text of an alternate ending: bit `n` set means pass `n + 1`. Runs of three or more
/// passes are shortened: "1.–3.", "1., 2.", "1., 3.–5.".
pub fn volta_label(passes: u32) -> String {
    let mut parts = Vec::new();
    let mut n = 0;
    while n < 32 {
        if passes & (1 << n) == 0 {
            n += 1;
            continue;
        }
        let first = n;
        while n + 1 < 32 && passes & (1 << (n + 1)) != 0 {
            n += 1;
        }
        match n - first {
            0 => parts.push(format!("{}.", first + 1)),
            1 => parts.push(format!("{}., {}.", first + 1, n + 1)),
            _ => parts.push(format!("{}.\u{2013}{}.", first + 1, n + 1)),
        }
        n += 1;
    }
    parts.join(", ")
}

/// How a jump is written: its text, and whether a coda sign follows ("To Coda 𝄌").
/// Standard Italian terms, the same in every language of the app.
pub fn jump_text(jump: DirectionJump) -> (&'static str, bool) {
    match jump {
        DirectionJump::DaCapo => ("D.C.", false),
        DirectionJump::DaCapoAlCoda => ("D.C. al Coda", false),
        DirectionJump::DaCapoAlDoubleCoda => ("D.C. al Double Coda", false),
        DirectionJump::DaCapoAlFine => ("D.C. al Fine", false),
        DirectionJump::DalSegno => ("D.S.", false),
        DirectionJump::DalSegnoAlCoda => ("D.S. al Coda", false),
        DirectionJump::DalSegnoAlDoubleCoda => ("D.S. al Double Coda", false),
        DirectionJump::DalSegnoAlFine => ("D.S. al Fine", false),
        DirectionJump::DalSegnoSegno => ("D.S.S.", false),
        DirectionJump::DalSegnoSegnoAlCoda => ("D.S.S. al Coda", false),
        DirectionJump::DalSegnoSegnoAlDoubleCoda => ("D.S.S. al Double Coda", false),
        DirectionJump::DalSegnoSegnoAlFine => ("D.S.S. al Fine", false),
        DirectionJump::DaCoda => ("To Coda", true),
        DirectionJump::DaDoubleCoda => ("To Double Coda", true),
    }
}

/// The signs of a navigation mark: glyphs, or text for Fine.
pub fn target_signs(target: DirectionTarget) -> (&'static [Smufl], &'static str) {
    match target {
        DirectionTarget::Segno => (&[Smufl::Segno], ""),
        DirectionTarget::SegnoSegno => (&[Smufl::Segno, Smufl::Segno], ""),
        DirectionTarget::Coda => (&[Smufl::Coda], ""),
        DirectionTarget::DoubleCoda => (&[Smufl::Coda, Smufl::Coda], ""),
        DirectionTarget::Fine => (&[], "Fine"),
    }
}

/// Splits a voice's beats into tuplet groups. `beats` holds each beat's tuplet and written
/// length (value and dots, without the tuplet); returns index ranges. A group is a run of
/// beats with the same tuplet that is complete: its written lengths add up to `actual` times
/// a plain note value at least as long as its first beat's (3 eighths, eighth + quarter,
/// 3 quarters, eighth + eighth + quarter + quarter, …). The beats of a run that never
/// completes form one group.
pub fn tuplet_groups(beats: &[(Option<Tuplet>, Rational)]) -> Vec<std::ops::Range<usize>> {
    let mut groups = Vec::new();
    let mut k = 0;
    while k < beats.len() {
        let Some(tuplet) = beats[k].0 else {
            k += 1;
            continue;
        };
        let start = k;
        let first = beats[k].1;
        let mut total = Rational::ZERO;
        while k < beats.len() && beats[k].0 == Some(tuplet) {
            total += beats[k].1;
            k += 1;
            let unit = total * Rational::new(1, i64::from(tuplet.actual.max(1)));
            let fraction = unit.num() == 1 && (unit.den() as u64).is_power_of_two();
            let multiple = unit.den() == 1 && (unit.num() as u64).is_power_of_two();
            if (fraction || multiple) && unit >= first {
                break;
            }
        }
        groups.push(start..k);
    }
    groups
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
    #[test]
    fn bends() {
        let bend = |o: f32, m: f32, d: f32| Bend {
            origin: (0.0, o),
            middle1: (30.0, m),
            middle2: (60.0, m),
            destination: (100.0, d),
        };
        assert_eq!(
            bend_shape(&bend(0.0, 50.0, 100.0)),
            Some(BendShape {
                start: 0,
                steps: vec![100]
            })
        );
        // Bend and release.
        assert_eq!(
            bend_shape(&bend(0.0, 100.0, 0.0)).unwrap().steps,
            vec![100, 0]
        );
        // Pre-bend.
        let pre = bend_shape(&bend(100.0, 100.0, 100.0)).unwrap();
        assert_eq!((pre.start, pre.steps.len()), (100, 0));
        assert_eq!(bend_shape(&bend(0.0, 0.0, 0.0)), None);
        assert_eq!(bend_label(100), "full");
        assert_eq!(bend_label(50), "½");
        assert_eq!(bend_label(150), "1½");
        assert_eq!(bend_label(200), "2");
        assert_eq!(bend_label(25), "¼");
    }

    #[test]
    fn volta_labels() {
        assert_eq!(volta_label(0b1), "1.");
        assert_eq!(volta_label(0b10), "2.");
        assert_eq!(volta_label(0b11), "1., 2.");
        assert_eq!(volta_label(0b111), "1.\u{2013}3.");
        assert_eq!(volta_label(0b11101), "1., 3.\u{2013}5.");
    }

    #[test]
    fn tuplet_grouping() {
        let triplet = Some(Tuplet {
            actual: 3,
            normal: 2,
        });
        let eighth = Rational::new(1, 8);
        let quarter = Rational::new(1, 4);
        // Six triplet eighths: two groups.
        let beats = vec![(triplet, eighth); 6];
        assert_eq!(tuplet_groups(&beats), vec![0..3, 3..6]);
        // Eighth + quarter, then a plain quarter.
        let beats = vec![(triplet, eighth), (triplet, quarter), (None, quarter)];
        assert_eq!(tuplet_groups(&beats), vec![0..2]);
        // A quarter-note triplet with an eighth pair inside.
        let beats = vec![
            (triplet, quarter),
            (triplet, eighth),
            (triplet, eighth),
            (triplet, quarter),
        ];
        assert_eq!(tuplet_groups(&beats), vec![0..4]);
        // Two eighths and two quarters: three quarters, one group.
        let beats = vec![
            (triplet, eighth),
            (triplet, eighth),
            (triplet, quarter),
            (triplet, quarter),
        ];
        assert_eq!(tuplet_groups(&beats), vec![0..4]);
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parsers for the values GPIF writes as text.

use super::Result;
use super::xml::{child_text, format_error, parse};
use model::{
    DirectionJump, DirectionTarget, Dynamic, FermataKind, NoteValue, StrokeDirection, TripletFeel,
};
use roxmltree::Node;
use timing::{Rational, TimeSignature};

pub(super) fn parse_note_value(text: &str) -> Result<NoteValue> {
    Ok(match text {
        "Long" => NoteValue::Long,
        "DoubleWhole" => NoteValue::DoubleWhole,
        "Whole" => NoteValue::Whole,
        "Half" => NoteValue::Half,
        "Quarter" => NoteValue::Quarter,
        "Eighth" => NoteValue::Eighth,
        "16th" => NoteValue::Sixteenth,
        "32nd" => NoteValue::ThirtySecond,
        "64th" => NoteValue::SixtyFourth,
        "128th" => NoteValue::OneHundredTwentyEighth,
        "256th" => NoteValue::TwoHundredFiftySixth,
        other => return Err(format_error(format!("unknown note value \"{other}\""))),
    })
}

pub(super) fn parse_time_signature(text: &str) -> Result<TimeSignature> {
    let (numerator, denominator) = text
        .split_once('/')
        .ok_or_else(|| format_error(format!("bad time signature \"{text}\"")))?;
    let signature = TimeSignature {
        numerator: parse(numerator.trim())?,
        denominator: parse(denominator.trim())?,
    };
    if signature.numerator == 0 || signature.denominator == 0 {
        return Err(format_error(format!("bad time signature \"{text}\"")));
    }
    Ok(signature)
}

/// A stroke direction as Guitar Pro writes it.
pub(super) fn direction(text: &str) -> Option<StrokeDirection> {
    match text.trim() {
        "Down" => Some(StrokeDirection::Down),
        "Up" => Some(StrokeDirection::Up),
        _ => None,
    }
}

pub(super) fn parse_dynamic(text: &str) -> Option<Dynamic> {
    Some(match text {
        "PPP" => Dynamic::PPP,
        "PP" => Dynamic::PP,
        "P" => Dynamic::P,
        "MP" => Dynamic::MP,
        "MF" => Dynamic::MF,
        "F" => Dynamic::F,
        "FF" => Dynamic::FF,
        "FFF" => Dynamic::FFF,
        _ => return None,
    })
}

pub(super) fn parse_triplet_feel(text: &str) -> Option<TripletFeel> {
    Some(match text {
        "NoTripletFeel" => TripletFeel::None,
        "Triplet8th" => TripletFeel::Triplet8th,
        "Triplet16th" => TripletFeel::Triplet16th,
        "Dotted8th" => TripletFeel::Dotted8th,
        "Dotted16th" => TripletFeel::Dotted16th,
        "Scottish8th" => TripletFeel::Scottish8th,
        "Scottish16th" => TripletFeel::Scottish16th,
        _ => return None,
    })
}

pub(super) fn parse_fermata(text: &str) -> Option<FermataKind> {
    Some(match text {
        "Short" => FermataKind::Short,
        "Medium" => FermataKind::Medium,
        "Long" => FermataKind::Long,
        _ => return None,
    })
}

/// A fraction ("1/2").
pub(super) fn parse_fraction(text: &str) -> Option<Rational> {
    let (num, den) = text.split_once('/')?;
    let (num, den): (i32, i32) = (num.trim().parse().ok()?, den.trim().parse().ok()?);
    (den > 0).then(|| Rational::new(num.into(), den.into()))
}

pub(super) fn parse_target(text: &str) -> Option<DirectionTarget> {
    Some(match text {
        "Coda" => DirectionTarget::Coda,
        "DoubleCoda" => DirectionTarget::DoubleCoda,
        "Segno" => DirectionTarget::Segno,
        "SegnoSegno" => DirectionTarget::SegnoSegno,
        "Fine" => DirectionTarget::Fine,
        _ => return None,
    })
}

/// Guitar Pro writes "DaSegno…" for what musicians call "Dal Segno".
pub(super) fn parse_jump(text: &str) -> Option<DirectionJump> {
    Some(match text {
        "DaCapo" => DirectionJump::DaCapo,
        "DaCapoAlCoda" => DirectionJump::DaCapoAlCoda,
        "DaCapoAlDoubleCoda" => DirectionJump::DaCapoAlDoubleCoda,
        "DaCapoAlFine" => DirectionJump::DaCapoAlFine,
        "DaSegno" => DirectionJump::DalSegno,
        "DaSegnoAlCoda" => DirectionJump::DalSegnoAlCoda,
        "DaSegnoAlDoubleCoda" => DirectionJump::DalSegnoAlDoubleCoda,
        "DaSegnoAlFine" => DirectionJump::DalSegnoAlFine,
        "DaSegnoSegno" => DirectionJump::DalSegnoSegno,
        "DaSegnoSegnoAlCoda" => DirectionJump::DalSegnoSegnoAlCoda,
        "DaSegnoSegnoAlDoubleCoda" => DirectionJump::DalSegnoSegnoAlDoubleCoda,
        "DaSegnoSegnoAlFine" => DirectionJump::DalSegnoSegnoAlFine,
        "DaCoda" => DirectionJump::DaCoda,
        "DaDoubleCoda" => DirectionJump::DaDoubleCoda,
        _ => return None,
    })
}

/// MIDI pitch from `<Pitch><Step>C</Step><Accidental/><Octave>3</Octave></Pitch>`.
/// Guitar Pro numbers octaves so that MIDI = 12 × octave + pitch class (C3 = 36), checked
/// against the `<Midi>` property of the benchmark file.
pub(super) fn pitch_to_midi(pitch: Node) -> Option<u8> {
    let class: i32 = match child_text(pitch, "Step")? {
        "C" => 0,
        "D" => 2,
        "E" => 4,
        "F" => 5,
        "G" => 7,
        "A" => 9,
        "B" => 11,
        _ => return None,
    };
    let accidental = match child_text(pitch, "Accidental").unwrap_or_default() {
        "" => 0,
        "#" => 1,
        "b" => -1,
        "##" | "x" => 2,
        "bb" => -2,
        _ => return None,
    };
    let octave: i32 = child_text(pitch, "Octave")?.parse().ok()?;
    u8::try_from(12 * octave + class + accidental)
        .ok()
        .filter(|&m| m <= 127)
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The enum tables: an enum is stored as its position in its table, so the tables are part of the file format.

use model::CurveShape;
use model::{
    Clef, DirectionJump, DirectionTarget, DrumGroup, Dynamic, FermataKind, Finger, Grace,
    InstrumentKind, NoteValue, OctaveSign, Pickup, Simile, SwingGrid, TripletFeel,
};

pub(super) const NOTE_VALUES: [NoteValue; 11] = [
    NoteValue::Long,
    NoteValue::DoubleWhole,
    NoteValue::Whole,
    NoteValue::Half,
    NoteValue::Quarter,
    NoteValue::Eighth,
    NoteValue::Sixteenth,
    NoteValue::ThirtySecond,
    NoteValue::SixtyFourth,
    NoteValue::OneHundredTwentyEighth,
    NoteValue::TwoHundredFiftySixth,
];

pub(super) const CURVE_SHAPES: [CurveShape; 4] = [
    CurveShape::Step,
    CurveShape::Linear,
    CurveShape::Exponential,
    CurveShape::SCurve,
];

pub(super) const FERMATA_KINDS: [FermataKind; 3] =
    [FermataKind::Short, FermataKind::Medium, FermataKind::Long];

pub(super) const GRACES: [Grace; 2] = [Grace::BeforeBeat, Grace::OnBeat];

pub(super) const DYNAMICS: [Dynamic; 8] = [
    Dynamic::PPP,
    Dynamic::PP,
    Dynamic::P,
    Dynamic::MP,
    Dynamic::MF,
    Dynamic::F,
    Dynamic::FF,
    Dynamic::FFF,
];

pub(super) const OCTAVE_SIGNS: [OctaveSign; 4] = [
    OctaveSign::Up8,
    OctaveSign::Down8,
    OctaveSign::Up15,
    OctaveSign::Down15,
];

pub(super) const CLEFS: [Clef; 5] = [
    Clef::Treble,
    Clef::Bass,
    Clef::Alto,
    Clef::Tenor,
    Clef::Neutral,
];

pub(super) const SIMILES: [Simile; 3] = [Simile::Single, Simile::DoubleFirst, Simile::DoubleSecond];

pub(super) const TRIPLET_FEELS: [TripletFeel; 7] = [
    TripletFeel::None,
    TripletFeel::Triplet8th,
    TripletFeel::Triplet16th,
    TripletFeel::Dotted8th,
    TripletFeel::Dotted16th,
    TripletFeel::Scottish8th,
    TripletFeel::Scottish16th,
];

pub(super) const DIRECTION_TARGETS: [DirectionTarget; 5] = [
    DirectionTarget::Coda,
    DirectionTarget::DoubleCoda,
    DirectionTarget::Segno,
    DirectionTarget::SegnoSegno,
    DirectionTarget::Fine,
];

pub(super) const DIRECTION_JUMPS: [DirectionJump; 14] = [
    DirectionJump::DaCapo,
    DirectionJump::DaCapoAlCoda,
    DirectionJump::DaCapoAlDoubleCoda,
    DirectionJump::DaCapoAlFine,
    DirectionJump::DalSegno,
    DirectionJump::DalSegnoAlCoda,
    DirectionJump::DalSegnoAlDoubleCoda,
    DirectionJump::DalSegnoAlFine,
    DirectionJump::DalSegnoSegno,
    DirectionJump::DalSegnoSegnoAlCoda,
    DirectionJump::DalSegnoSegnoAlDoubleCoda,
    DirectionJump::DalSegnoSegnoAlFine,
    DirectionJump::DaCoda,
    DirectionJump::DaDoubleCoda,
];

pub(super) const INSTRUMENT_KINDS: [InstrumentKind; 3] = [
    InstrumentKind::Fretted,
    InstrumentKind::Drums,
    InstrumentKind::Pitched,
];

pub(super) const PICKUPS: [Pickup; 7] = [
    Pickup::BridgeHumbucker,
    Pickup::NeckHumbucker,
    Pickup::BridgeSingleCoil,
    Pickup::BridgeMiddle,
    Pickup::MiddleSingleCoil,
    Pickup::NeckMiddle,
    Pickup::NeckSingleCoil,
];

pub(super) const SWING_GRIDS: [SwingGrid; 2] = [SwingGrid::Eighth, SwingGrid::Sixteenth];

/// The drum grid's groups (issue #338), in the order of [`DrumGroup`]: part of the format.
pub(super) const DRUM_GROUPS: [DrumGroup; 9] = [
    DrumGroup::Crash,
    DrumGroup::China,
    DrumGroup::Splash,
    DrumGroup::Ride,
    DrumGroup::HiHat,
    DrumGroup::Toms,
    DrumGroup::Snare,
    DrumGroup::Kick,
    DrumGroup::Percussion,
];

pub(super) const FINGERS: [Finger; 5] = [
    Finger::Thumb,
    Finger::Index,
    Finger::Middle,
    Finger::Ring,
    Finger::Pinky,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_match_the_enums() {
        for (code, value) in NOTE_VALUES.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in GRACES.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in DRUM_GROUPS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in DYNAMICS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in OCTAVE_SIGNS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in CLEFS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in SIMILES.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in TRIPLET_FEELS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in DIRECTION_TARGETS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in DIRECTION_JUMPS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in INSTRUMENT_KINDS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in PICKUPS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in FINGERS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in CURVE_SHAPES.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for ((_, shape), stored) in CurveShape::ALL.iter().zip(&CURVE_SHAPES) {
            assert_eq!(shape, stored);
        }
    }
}

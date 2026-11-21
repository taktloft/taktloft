// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Triplet feel ("swing", plan §12.2): moves the off-beat eighths (or sixteenths) of a bar.
//!
//! Each beat unit (a quarter for eighth feels, an eighth for sixteenth feels) is split at its
//! middle, and the two halves are stretched so the middle lands where the feel puts it: two
//! thirds of the unit for the triplet feels, three quarters for the dotted ones and one
//! quarter for the Scottish ones. Note starts and ends are both moved, so a pair of eighths
//! becomes a long and a short note, and notes on the beat stay where they are.

use model::TripletFeel;
use timing::Rational;

/// The beat unit and where its middle moves to, as a fraction of the unit.
fn shape(feel: TripletFeel) -> Option<(Rational, Rational)> {
    let eighths = Rational::new(1, 4);
    let sixteenths = Rational::new(1, 8);
    Some(match feel {
        TripletFeel::None => return None,
        TripletFeel::Triplet8th => (eighths, Rational::new(2, 3)),
        TripletFeel::Triplet16th => (sixteenths, Rational::new(2, 3)),
        TripletFeel::Dotted8th => (eighths, Rational::new(3, 4)),
        TripletFeel::Dotted16th => (sixteenths, Rational::new(3, 4)),
        TripletFeel::Scottish8th => (eighths, Rational::new(1, 4)),
        TripletFeel::Scottish16th => (sixteenths, Rational::new(1, 4)),
    })
}

/// Where `offset` (whole notes from the bar start) is played under `feel`.
pub fn apply(feel: TripletFeel, offset: Rational) -> Rational {
    match shape(feel) {
        Some((unit, middle)) => warp(unit, middle, offset),
        None => offset,
    }
}

/// Where `offset` is played when every pair of grid notes of length `unit` has its second note
/// at `middle` (a fraction of the pair; 1/2 is straight). This is the swing of a section's
/// groove ([`crate::groove`]): a drum machine's swing percentage is `middle`.
pub fn warp(unit: Rational, middle: Rational, offset: Rational) -> Rational {
    if middle == Rational::new(1, 2) {
        return offset;
    }
    // unit = 1/d: the beat this offset falls in is floor(offset * d).
    let d = unit.den() / unit.num();
    let beat = Rational::integer((offset.num() * d).div_euclid(offset.den()));
    let beat_start = beat * unit;
    let x = offset - beat_start;
    let half = unit * Rational::new(1, 2);
    let moved_middle = unit * middle;
    let two = Rational::integer(2);
    let local = if x <= half {
        // x * moved_middle / half
        x * middle * two
    } else {
        moved_middle + (x - half) * (Rational::ONE - middle) * two
    };
    beat_start + local
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eighths_swing_and_beats_stay() {
        let e = |n| Rational::new(n, 8);
        let feel = TripletFeel::Triplet8th;
        assert_eq!(apply(feel, e(0)), e(0));
        assert_eq!(apply(feel, e(1)), Rational::new(1, 6));
        assert_eq!(apply(feel, e(2)), e(2));
        assert_eq!(apply(feel, e(3)), Rational::new(1, 4) + Rational::new(1, 6));
        assert_eq!(apply(feel, Rational::ONE), Rational::ONE);
        assert_eq!(apply(TripletFeel::None, e(1)), e(1));
    }

    #[test]
    fn dotted_and_scottish() {
        let off = Rational::new(1, 16);
        assert_eq!(apply(TripletFeel::Dotted16th, off), Rational::new(3, 32));
        assert_eq!(apply(TripletFeel::Scottish16th, off), Rational::new(1, 32));
        assert_eq!(
            apply(TripletFeel::Dotted8th, Rational::new(1, 8)),
            Rational::new(3, 16)
        );
    }

    #[test]
    fn warp_of_a_straight_middle_changes_nothing() {
        let unit = Rational::new(1, 4);
        for n in 0..16 {
            let x = Rational::new(n, 16);
            assert_eq!(warp(unit, Rational::new(1, 2), x), x);
        }
    }

    #[test]
    fn sixteenths_inside_a_swung_eighth_pair_move_proportionally() {
        // The second sixteenth (1/16) lies halfway into the first half of the beat.
        assert_eq!(
            apply(TripletFeel::Triplet8th, Rational::new(1, 16)),
            Rational::new(1, 12)
        );
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Trills and tremolo picking: one written note performed as many short ones. Shared by the
//! SoundFont path and the guitar engine, so both play the same notes.

use timing::Rational;

/// One short note of a trill or of tremolo picking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slice {
    /// Start and end, in whole notes from the start of the written note.
    pub start: Rational,
    pub end: Rational,
    /// A trill's upper note (the note with the trill's fret); every other slice.
    pub alternate: bool,
}

/// The note value a trill alternates in: sixteenths, thirty-seconds if the note is shorter
/// than a quarter.
pub fn trill_step(length: Rational) -> Rational {
    if length < Rational::new(1, 4) {
        Rational::new(1, 32)
    } else {
        Rational::new(1, 16)
    }
}

/// The note value tremolo picking repeats in: `slashes` 1, 2, 3 are eighths, sixteenths and
/// thirty-seconds.
pub fn tremolo_step(slashes: u8) -> Option<Rational> {
    match slashes {
        1 => Some(Rational::new(1, 8)),
        2 => Some(Rational::new(1, 16)),
        3 => Some(Rational::new(1, 32)),
        _ => None,
    }
}

/// The notes a written note of `length` is performed as: a trill alternates with its upper
/// note, starting on the written one; tremolo picking repeats the note. A trill wins if a
/// note has both. A note shorter than one step, or with neither, stays a single slice.
/// A last slice shorter than half a step joins the one before it.
pub fn slices(length: Rational, trill: bool, tremolo: u8) -> Vec<Slice> {
    let step = if trill {
        Some(trill_step(length))
    } else {
        tremolo_step(tremolo)
    };
    let single = || {
        vec![Slice {
            start: Rational::ZERO,
            end: length,
            alternate: false,
        }]
    };
    let Some(step) = step.filter(|&s| s > Rational::ZERO && length >= s) else {
        return single();
    };
    let mut out = Vec::new();
    let mut at = Rational::ZERO;
    while at < length {
        let end = (at + step).min(length);
        if end - at < step * Rational::new(1, 2) && !out.is_empty() {
            if let Some(last) = out.last_mut() {
                let last: &mut Slice = last;
                last.end = length;
            }
            break;
        }
        out.push(Slice {
            start: at,
            end,
            alternate: trill && out.len() % 2 == 1,
        });
        at = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarter_trill_is_four_sixteenths() {
        let s = slices(Rational::new(1, 4), true, 0);
        assert_eq!(s.len(), 4);
        assert_eq!(s[1].start, Rational::new(1, 16));
        assert_eq!(
            s.iter().map(|s| s.alternate).collect::<Vec<_>>(),
            [false, true, false, true]
        );
        assert_eq!(s[3].end, Rational::new(1, 4));
    }

    #[test]
    fn a_short_trill_uses_thirty_seconds() {
        assert_eq!(slices(Rational::new(1, 8), true, 0).len(), 4);
    }

    #[test]
    fn tremolo_steps() {
        assert_eq!(slices(Rational::new(1, 4), false, 1).len(), 2);
        assert_eq!(slices(Rational::new(1, 4), false, 2).len(), 4);
        assert_eq!(slices(Rational::new(1, 4), false, 3).len(), 8);
        assert!(
            slices(Rational::new(1, 4), false, 2)
                .iter()
                .all(|s| !s.alternate)
        );
    }

    #[test]
    fn short_notes_and_plain_notes_stay_whole() {
        assert_eq!(slices(Rational::new(1, 16), false, 1).len(), 1);
        assert_eq!(slices(Rational::new(1, 4), false, 0).len(), 1);
    }

    #[test]
    fn a_rest_of_less_than_half_a_step_joins_the_last_slice() {
        // 9/64: sixteenths of 4/64 with 1/64 left over → the last one is 5/64 long.
        let s = slices(Rational::new(9, 64), false, 2);
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].end, Rational::new(9, 64));
    }
}

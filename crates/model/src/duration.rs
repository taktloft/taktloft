// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Note values and written durations.

use timing::Rational;

/// A written duration: note value, dots and tuplet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Duration {
    pub value: NoteValue,
    pub dots: u8,
    pub tuplet: Option<Tuplet>,
}

impl Duration {
    /// Length in whole notes.
    pub fn length(self) -> Rational {
        let base = self.value.length();
        // Each dot adds half of the previous addition: 1 dot = 3/2, 2 dots = 7/4, …
        let dot_factor = Rational::new((1 << (self.dots + 1)) - 1, 1 << self.dots);
        let tuplet_factor = match self.tuplet {
            Some(t) => Rational::new(i64::from(t.normal), i64::from(t.actual)),
            None => Rational::ONE,
        };
        base * dot_factor * tuplet_factor
    }
}

impl Duration {
    /// Writes `length` (whole notes) as a sum of durations, longest first: greedy over the
    /// note values from long to short, with at most one dot each. `None` if it can't be
    /// written exactly (a seventh, for example). The tuplet, if any, is given to every part.
    pub fn decompose(length: Rational, tuplet: Option<Tuplet>) -> Option<Vec<Duration>> {
        const VALUES: [NoteValue; 11] = [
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
        if length <= Rational::ZERO {
            return None;
        }
        let mut rest = length;
        let mut parts = Vec::new();
        while !rest.is_zero() {
            let mut found = None;
            for value in VALUES {
                for dots in [1u8, 0] {
                    let candidate = Duration {
                        value,
                        dots,
                        tuplet,
                    };
                    if candidate.length() <= rest {
                        found = Some(candidate);
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            let part = found?;
            rest = rest - part.length();
            parts.push(part);
            if parts.len() > 64 {
                return None;
            }
        }
        Some(parts)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoteValue {
    /// Four whole notes ("longa").
    Long,
    DoubleWhole,
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    OneHundredTwentyEighth,
    TwoHundredFiftySixth,
}

impl NoteValue {
    /// Length in whole notes.
    pub fn length(self) -> Rational {
        match self {
            NoteValue::Long => Rational::integer(4),
            NoteValue::DoubleWhole => Rational::integer(2),
            NoteValue::Whole => Rational::ONE,
            NoteValue::Half => Rational::new(1, 2),
            NoteValue::Quarter => Rational::new(1, 4),
            NoteValue::Eighth => Rational::new(1, 8),
            NoteValue::Sixteenth => Rational::new(1, 16),
            NoteValue::ThirtySecond => Rational::new(1, 32),
            NoteValue::SixtyFourth => Rational::new(1, 64),
            NoteValue::OneHundredTwentyEighth => Rational::new(1, 128),
            NoteValue::TwoHundredFiftySixth => Rational::new(1, 256),
        }
    }
}

/// `actual` notes in the time of `normal` notes: a triplet is 3 in the time of 2.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tuplet {
    pub actual: u8,
    pub normal: u8,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn duration(value: NoteValue, dots: u8, tuplet: Option<(u8, u8)>) -> Duration {
        Duration {
            value,
            dots,
            tuplet: tuplet.map(|(actual, normal)| Tuplet { actual, normal }),
        }
    }

    #[test]
    fn duration_lengths() {
        assert_eq!(
            duration(NoteValue::Quarter, 0, None).length(),
            Rational::new(1, 4)
        );
        assert_eq!(
            duration(NoteValue::Quarter, 1, None).length(),
            Rational::new(3, 8)
        );
        assert_eq!(
            duration(NoteValue::Quarter, 2, None).length(),
            Rational::new(7, 16)
        );
        assert_eq!(
            duration(NoteValue::Eighth, 0, Some((3, 2))).length(),
            Rational::new(1, 12)
        );
        assert_eq!(
            duration(NoteValue::Sixteenth, 0, Some((5, 4))).length(),
            Rational::new(1, 20)
        );
        assert_eq!(
            duration(NoteValue::Long, 0, None).length(),
            Rational::integer(4)
        );
    }

    #[test]
    fn decomposes_lengths_into_durations() {
        let d = |value, dots| Duration {
            value,
            dots,
            tuplet: None,
        };
        assert_eq!(
            Duration::decompose(Rational::new(3, 8), None),
            Some(vec![d(NoteValue::Quarter, 1)])
        );
        assert_eq!(
            Duration::decompose(Rational::new(5, 16), None),
            Some(vec![d(NoteValue::Quarter, 0), d(NoteValue::Sixteenth, 0)])
        );
        let triplet = Some(Tuplet {
            actual: 3,
            normal: 2,
        });
        assert_eq!(
            Duration::decompose(Rational::new(1, 12), triplet),
            Some(vec![Duration {
                value: NoteValue::Eighth,
                dots: 0,
                tuplet: triplet
            }])
        );
        assert_eq!(Duration::decompose(Rational::new(1, 7), None), None);
        assert_eq!(Duration::decompose(Rational::ZERO, None), None);
        // A whole note and a half.
        assert_eq!(
            Duration::decompose(Rational::new(3, 2), None),
            Some(vec![d(NoteValue::Whole, 1)])
        );
    }
}

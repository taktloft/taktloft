// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Places in the song: MuseScore says them as a number of measures and a share of a whole note
//! from here (`<location>`).

use io_musicxml::xml::{Node, child, number, text};
use timing::Rational;

use crate::{Result, damaged};

/// Longer than this many whole notes is a damaged file.
const MAX_LENGTH: i64 = 64;
/// Times with larger denominators than this don't come from note values.
const MAX_DENOMINATOR: i64 = 100_000_000;

/// A fraction as MuseScore writes it: `-3/8`.
pub(crate) fn fraction(text: &str) -> Option<Rational> {
    let (num, den) = text.trim().split_once('/')?;
    let (num, den) = (num.parse::<i64>().ok()?, den.parse::<i64>().ok()?);
    let usual =
        (1..=65_536).contains(&den) && (-MAX_LENGTH * den..=MAX_LENGTH * den).contains(&num);
    usual.then(|| Rational::new(num, den))
}

/// The sum, if it is one that music has.
pub(crate) fn add(a: Rational, b: Rational) -> Result<Rational> {
    let sum = a + b;
    let most = Rational::integer(MAX_LENGTH);
    if sum > most || sum < Rational::ZERO - most || sum.den() > MAX_DENOMINATOR {
        return Err(damaged("a measure is too long"));
    }
    Ok(sum)
}

/// A measure and a time in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place {
    pub measure: usize,
    pub at: Rational,
}

/// How far away something is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Distance {
    measures: i64,
    time: Rational,
}

impl Distance {
    /// Of the `<location>` in a `<next>`.
    pub fn read(node: Node) -> Distance {
        let location = child(node, "location").unwrap_or(node);
        Distance {
            measures: number(location, "measures").unwrap_or(0),
            time: fraction(text(location, "fractions")).unwrap_or(Rational::ZERO),
        }
    }

    /// Where that is. The end of a measure is not the start of the next one here.
    pub fn from(self, place: Place, lengths: &[Rational]) -> Place {
        let measure = i64::try_from(place.measure).unwrap_or(0);
        let last = lengths.len().saturating_sub(1);
        let mut measure = usize::try_from(measure.saturating_add(self.measures))
            .unwrap_or(0)
            .min(last);
        let length = |measure: usize| lengths.get(measure).copied().unwrap_or(Rational::ONE);
        let mut at = add(place.at, self.time).unwrap_or(Rational::ZERO);
        while at < Rational::ZERO && measure > 0 {
            measure -= 1;
            at = add(at, length(measure)).unwrap_or(Rational::ZERO);
        }
        while at > length(measure) && measure < last && length(measure) > Rational::ZERO {
            at = at - length(measure);
            measure += 1;
        }
        Place {
            measure,
            at: at.max(Rational::ZERO),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractions() {
        assert_eq!(fraction("-3/8"), Some(Rational::new(-3, 8)));
        assert_eq!(fraction(" 4/4 "), Some(Rational::ONE));
        for odd in [
            "",
            "1",
            "1/0",
            "1/-4",
            "99999999999999999999/4",
            "65/1",
            "1/65537",
        ] {
            assert_eq!(fraction(odd), None, "{odd}");
        }
    }

    #[test]
    fn distances_go_over_measures() {
        let lengths = [Rational::new(3, 4), Rational::ONE, Rational::ONE];
        let from = |measure, at: (i64, i64), measures, time: (i64, i64)| {
            let distance = Distance {
                measures,
                time: Rational::new(time.0, time.1),
            };
            let at = Rational::new(at.0, at.1);
            let to = distance.from(Place { measure, at }, &lengths);
            (to.measure, (to.at.num(), to.at.den()))
        };
        assert_eq!(from(0, (1, 4), 1, (-1, 4)), (1, (0, 1)));
        assert_eq!(from(0, (0, 1), 0, (3, 4)), (0, (3, 4)));
        assert_eq!(from(0, (1, 2), 0, (1, 2)), (1, (1, 4)));
        assert_eq!(from(1, (0, 1), 0, (-1, 4)), (0, (1, 2)));
        assert_eq!(from(2, (0, 1), 9, (0, 1)), (2, (0, 1)));
        assert_eq!(from(0, (0, 1), -9, (-1, 4)), (0, (0, 1)));
    }
}

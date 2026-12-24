// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which beats one tuplet bracket is over, also for tuplets inside others (#181).

use std::ops::Range;

use timing::Rational;

use crate::{Ratio, Tuplet};

/// The beats under one bracket.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TupletGroup {
    pub beats: Range<usize>,
    pub ratio: Ratio,
    /// Inside another tuplet, whose own group has these beats too.
    pub inside: bool,
}

/// What a bracket is built from: a beat, or a whole tuplet inside it.
struct Part {
    beats: Range<usize>,
    /// The tuplet it is in; `None` ends a run.
    ratio: Option<Ratio>,
    /// Its length without that tuplet.
    length: Rational,
}

/// Splits a voice's beats into tuplet groups, inner ones before the one around them. `beats`
/// holds each beat's tuplet and written length (value and dots, without the tuplet). A group is
/// a run of beats with the same tuplet that is complete: its written lengths add up to `actual`
/// times a plain note value at least as long as its first beat's (3 eighths, eighth + quarter,
/// 3 quarters, eighth + eighth + quarter + quarter, …). The beats of a run that never
/// completes form one group.
pub fn tuplet_groups(beats: &[(Option<Tuplet>, Rational)]) -> Vec<TupletGroup> {
    let mut groups = Vec::new();
    let mut parts = Vec::new();
    let mut k = 0;
    while let Some(&(tuplet, length)) = beats.get(k) {
        let nested = tuplet.and_then(|t| Some((t, t.outer?)));
        let Some((own, outer)) = nested else {
            parts.push(Part {
                beats: k..k + 1,
                ratio: tuplet.map(Tuplet::inner),
                length,
            });
            k += 1;
            continue;
        };
        let run = beats[k..].iter().take_while(|b| b.0 == tuplet);
        let (count, written) = complete(own.inner(), run.map(|b| b.1));
        groups.push(TupletGroup {
            beats: k..k + count,
            ratio: own.inner(),
            inside: true,
        });
        parts.push(Part {
            beats: k..k + count,
            ratio: Some(outer),
            length: written * own.inner().factor(),
        });
        k += count;
    }
    let mut at = 0;
    while let Some(part) = parts.get(at) {
        let Some(ratio) = part.ratio else {
            at += 1;
            continue;
        };
        let run = parts[at..].iter().take_while(|p| p.ratio == part.ratio);
        let (count, _) = complete(ratio, run.map(|p| p.length));
        groups.push(TupletGroup {
            beats: part.beats.start..parts[at + count - 1].beats.end,
            ratio,
            inside: false,
        });
        at += count;
    }
    groups.sort_by_key(|g| (g.beats.start, !g.inside));
    groups
}

/// How many of these lengths fill the tuplet, and what they add up to: all if they never do.
fn complete(ratio: Ratio, lengths: impl Iterator<Item = Rational>) -> (usize, Rational) {
    let share = Rational::new(1, i64::from(ratio.actual.max(1)));
    let (mut count, mut total) = (0, Rational::ZERO);
    let mut first = None;
    for length in lengths {
        let first = *first.get_or_insert(length);
        count += 1;
        total += length;
        let unit = total * share;
        let fraction = unit.num() == 1 && (unit.den() as u64).is_power_of_two();
        let multiple = unit.den() == 1 && (unit.num() as u64).is_power_of_two();
        if (fraction || multiple) && unit >= first {
            break;
        }
    }
    (count, total)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRIPLET: Tuplet = Tuplet::new(3, 2);
    const FIVE: Ratio = Ratio::new(5, 4);

    fn one(den: i64) -> Rational {
        Rational::new(1, den)
    }

    /// The groups as (first beat, end, notes, inside).
    fn groups(beats: &[(Option<Tuplet>, Rational)]) -> Vec<(usize, usize, u8, bool)> {
        let groups = tuplet_groups(beats).into_iter();
        groups
            .map(|g| (g.beats.start, g.beats.end, g.ratio.actual, g.inside))
            .collect()
    }

    #[test]
    fn a_group_ends_when_it_is_full() {
        let triplet = Some(TRIPLET);
        let (eighth, quarter) = (one(8), one(4));
        // Six triplet eighths: two groups.
        let beats = [(triplet, eighth); 6];
        assert_eq!(groups(&beats), [(0, 3, 3, false), (3, 6, 3, false)]);
        // Eighth + quarter, then a plain quarter.
        let beats = [(triplet, eighth), (triplet, quarter), (None, quarter)];
        assert_eq!(groups(&beats), [(0, 2, 3, false)]);
        // A quarter-note triplet with an eighth pair inside, and two eighths and two quarters.
        let beats = [quarter, eighth, eighth, quarter].map(|l| (triplet, l));
        assert_eq!(groups(&beats), [(0, 4, 3, false)]);
        let beats = [eighth, eighth, quarter, quarter].map(|l| (triplet, l));
        assert_eq!(groups(&beats), [(0, 4, 3, false)]);
        // One that is never full, and another ratio.
        let five = Some(Tuplet::new(5, 4));
        let beats = [(triplet, eighth), (triplet, eighth), (five, eighth)];
        assert_eq!(groups(&beats), [(0, 2, 3, false), (2, 3, 5, false)]);
        // A triplet of whole notes.
        let beats = [(triplet, Rational::ONE); 4];
        assert_eq!(groups(&beats), [(0, 3, 3, false), (3, 4, 3, false)]);
    }

    /// A triplet of sixteenths in the place of the second eighth of a quintuplet.
    #[test]
    fn a_tuplet_in_a_tuplet_has_two_brackets() {
        let five = (Some(Tuplet::new(5, 4)), one(8));
        let small = (Some(TRIPLET.inside(FIVE)), one(16));
        let plain = (None, one(8));
        let beats = [five, small, small, small, five, five, five, plain];
        assert_eq!(groups(&beats), [(0, 7, 5, false), (1, 4, 3, true)]);
        // At the start; and two of them, one after the other.
        let beats = [small, small, small, small, small, small, five, five, five];
        assert_eq!(
            groups(&beats),
            [(0, 3, 3, true), (0, 9, 5, false), (3, 6, 3, true)]
        );
        // The next quintuplet begins a new group.
        let beats = [five, five, five, five, five, small, small, small];
        assert_eq!(
            groups(&beats),
            [(0, 5, 5, false), (5, 8, 3, true), (5, 8, 5, false)]
        );
    }
}

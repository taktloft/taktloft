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
    let mut at = 0;
    for run in beats.chunk_by(|a, b| a.0 == b.0) {
        let lengths = run.iter().map(|b| b.1);
        let tuplet = run.first().and_then(|b| b.0);
        let Some((own, outer)) = tuplet.and_then(|t| Some((t.inner(), t.outer?))) else {
            parts.extend(lengths.zip(at..).map(|(length, k)| Part {
                beats: k..k + 1,
                ratio: tuplet.map(Tuplet::inner),
                length,
            }));
            at += run.len();
            continue;
        };
        for (count, written) in split(own, lengths) {
            groups.push(TupletGroup {
                beats: at..at + count,
                ratio: own,
                inside: true,
            });
            parts.push(Part {
                beats: at..at + count,
                ratio: Some(outer),
                length: written * own.factor(),
            });
            at += count;
        }
    }
    for run in parts.chunk_by(|a, b| a.ratio == b.ratio) {
        let Some(ratio) = run.first().and_then(|p| p.ratio) else {
            continue;
        };
        let mut rest = run;
        for (count, _) in split(ratio, run.iter().map(|p| p.length)) {
            let (group, after) = rest.split_at(count);
            rest = after;
            if let [first, ..] = group
                && let [.., last] = group
            {
                groups.push(TupletGroup {
                    beats: first.beats.start..last.beats.end,
                    ratio,
                    inside: false,
                });
            }
        }
    }
    groups.sort_by_key(|g| (g.beats.start, !g.inside));
    groups
}

/// Cuts a run of these lengths where the tuplet is full: how many each piece has and what they
/// add up to. The last piece may be what never fills it.
fn split(ratio: Ratio, lengths: impl Iterator<Item = Rational>) -> Vec<(usize, Rational)> {
    let share = Rational::new(1, i64::from(ratio.actual.max(1)));
    let mut pieces = Vec::new();
    let mut open: Vec<Rational> = Vec::new();
    for length in lengths {
        open.push(length);
        let total = open.iter().fold(Rational::ZERO, |sum, &l| sum + l);
        let unit = total * share;
        let fraction = unit.num() == 1 && (unit.den() as u64).is_power_of_two();
        let multiple = unit.den() == 1 && (unit.num() as u64).is_power_of_two();
        let full = (fraction || multiple) && open.first().is_some_and(|&first| unit >= first);
        if full {
            pieces.push((open.len(), total));
            open.clear();
        }
    }
    if !open.is_empty() {
        let total = open.iter().fold(Rational::ZERO, |sum, &l| sum + l);
        pieces.push((open.len(), total));
    }
    pieces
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

    #[test]
    fn pieces_have_their_exact_length() {
        let lengths = [one(8), one(4), one(8), one(16)].into_iter();
        let full = one(8) + one(4);
        let left = one(8) + one(16);
        assert_eq!(split(TRIPLET.inner(), lengths), [(2, full), (2, left)]);
    }

    /// A triplet of sixteenths in the place of the second eighth of a quintuplet.
    #[test]
    fn a_tuplet_in_a_tuplet_has_two_brackets() {
        let five = (Some(Tuplet::new(5, 4)), one(8));
        let small = (Some(TRIPLET.inside(FIVE)), one(16));
        let plain = (None, one(8));
        let beats = [five, small, small, small, five, five, five, plain];
        assert_eq!(groups(&beats), [(0, 7, 5, false), (1, 4, 3, true)]);
        // What is inside counts with its length for when the outer one is full.
        let beats = [five, small, small, small, five, five, five, five, five];
        assert_eq!(
            groups(&beats),
            [(0, 7, 5, false), (1, 4, 3, true), (7, 9, 5, false)]
        );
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

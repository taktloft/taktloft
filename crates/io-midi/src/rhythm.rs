// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! From times to note values.
//!
//! A bar is cut into windows of a quarter note (what is left of an odd bar into shorter ones).
//! Each window gets a grid: the coarsest one that every note start and end in it lies on
//! exactly, straight or as a triplet, quintuplet or septuplet; if there is none, the one that
//! only the starts lie on; and for played music, where nothing is exact, the one closest to the
//! starts, where a finer grid has to be clearly closer to be chosen. Then every length is
//! written with the note values of its windows, tied where one isn't enough.

use model::{Duration, NoteValue, Tuplet};
use timing::Rational;

/// A time in the file, in units of which `Ruler::whole` make a whole note.
pub(crate) type Fine = u64;

/// How the file's times relate to whole notes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ruler {
    /// Units in a whole note, a multiple of 256.
    pub whole: Fine,
    /// Units in a tick of the file.
    pub tick: Fine,
}

/// A part of a bar with its grid.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Window {
    /// Where it starts in the file.
    pub at: Fine,
    pub length: Fine,
    /// Where it starts in the song, in whole notes.
    pub start: Rational,
    pub span: Rational,
    /// Into how many equal steps the grid cuts it.
    pub steps: u8,
    /// How sure the grid is.
    pub fit: Fit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Fit {
    /// Starts and ends lie on the grid.
    Exact,
    /// The starts do.
    Starts,
    /// Nothing does: the grid is a guess.
    Guess,
}

impl Window {
    pub fn end(&self) -> Rational {
        self.start + self.span
    }

    /// The grid's tuplet; `None` for a straight one.
    fn tuplet(&self) -> Option<Tuplet> {
        match self.steps {
            3 | 6 | 12 | 24 => Some(Tuplet {
                actual: 3,
                normal: 2,
            }),
            5 | 10 => Some(Tuplet {
                actual: 5,
                normal: 4,
            }),
            7 => Some(Tuplet {
                actual: 7,
                normal: 4,
            }),
            _ => None,
        }
    }

    pub fn step(&self) -> Rational {
        self.span * Rational::new(1, i64::from(self.steps.max(1)))
    }

    /// The point of the grid nearest to `at`, which lies in the window.
    pub fn place(&self, at: Fine) -> Rational {
        let steps = u64::from(self.steps.max(1));
        let into = at.saturating_sub(self.at);
        let step = (into * steps * 2 + self.length) / (self.length.max(1) * 2);
        self.start + self.step() * Rational::integer(step.min(steps) as i64)
    }
}

/// Grids for exact times, by preference.
const EXACT: [u8; 12] = [1, 2, 4, 3, 8, 6, 5, 7, 16, 12, 10, 24];
/// Finer grids than this need more than one time that lies on them.
const FINE: u8 = 8;
/// Grids for played ones, with what a finer one costs, as a part of the window.
const PLAYED: [(u8, f64); 6] = [
    (1, 0.0),
    (2, 0.01),
    (4, 0.02),
    (3, 0.025),
    (6, 0.045),
    (8, 0.05),
];

/// How far `at` is from the nearest point of a grid of `steps`, in units times `steps`.
fn off(at: Fine, length: Fine, steps: u8) -> Fine {
    let rest = at * Fine::from(steps) % length.max(1);
    rest.min(length - rest)
}

/// The windows of a bar that starts at `at` in the file and at `start` in the song and is `bar`
/// whole notes long, for a voice with these note starts and ends (sorted, any range).
pub(crate) fn windows(
    ruler: Ruler,
    (at, start): (Fine, Rational),
    bar: Rational,
    starts: &[Fine],
    ends: &[Fine],
) -> Vec<Window> {
    let mut found: Vec<Window> = Vec::new();
    let mut inner: Vec<Vec<Fine>> = Vec::new();
    let mut offset = Rational::ZERO;
    let mut span = Rational::new(1, 4);
    while offset < bar {
        while offset + span > bar {
            span = span * Rational::new(1, 2);
            if span.den() > 256 {
                return found;
            }
        }
        let units = |r: Rational| (r.num() as Fine) * ruler.whole / (r.den() as Fine);
        let mut window = Window {
            at: at + units(offset),
            length: units(span),
            start: start + offset,
            span,
            steps: 1,
            fit: Fit::Exact,
        };
        let inside = |times: &[Fine]| -> Vec<Fine> {
            let from = times.partition_point(|&t| t < window.at);
            let to = times.partition_point(|&t| t < window.at + window.length);
            let within = times.get(from..to).unwrap_or(&[]);
            within.iter().map(|t| t - window.at).collect()
        };
        let (starts, ends) = (inside(starts), inside(ends));
        let (steps, fit) = grid(ruler, window.length, span, &starts, &ends);
        (window.steps, window.fit) = (steps, fit);
        found.push(window);
        inner.push(starts);
        offset += span;
    }
    // Next to played notes, one that is exactly on a very fine grid is there by chance.
    if found.iter().any(|w| w.fit == Fit::Guess) {
        for (window, starts) in found.iter_mut().zip(&inner) {
            if window.steps > FINE {
                window.steps = played(ruler, window.length, window.span, starts);
                window.fit = Fit::Guess;
            }
        }
    }
    quarter_triplets(ruler, found, starts, ends)
}

fn grid(ruler: Ruler, length: Fine, span: Rational, starts: &[Fine], ends: &[Fine]) -> (u8, Fit) {
    // Exact is as close as whole ticks can be.
    let exact = |times: &[Fine], steps: u8| {
        times
            .iter()
            .all(|&t| off(t, length, steps) * 10 <= 6 * ruler.tick * Fine::from(steps))
    };
    let find = |fits: &dyn Fn(u8) -> bool| {
        EXACT
            .into_iter()
            .find(|&s| usable(ruler, length, span, s) && fits(s))
    };
    // Notes are often shorter than written, by any amount: an end that needs a very fine grid is
    // one of those.
    let alone = |s: u8| s > FINE && find(&|t| exact(starts, t)).is_some_and(|t| t <= FINE);
    if let Some(steps) = find(&|s| exact(starts, s) && exact(ends, s) && !alone(s)) {
        return (steps, Fit::Exact);
    }
    if let Some(steps) = find(&|s| exact(starts, s)) {
        return (steps, Fit::Starts);
    }
    (played(ruler, length, span, starts), Fit::Guess)
}

/// Whether a grid can be used at all: a file with few ticks fits every fine one, and no note is
/// shorter than a 256th.
fn usable(ruler: Ruler, length: Fine, span: Rational, steps: u8) -> bool {
    let wide = length >= 2 * ruler.tick * Fine::from(steps);
    steps == 1 || (wide && span.den() * i64::from(steps) <= 256)
}

/// The grid closest to starts that are on none.
fn played(ruler: Ruler, length: Fine, span: Rational, starts: &[Fine]) -> u8 {
    let cost = |(steps, cost): (u8, f64)| {
        let off: f64 = starts
            .iter()
            .map(|&t| off(t, length, steps) as f64 / f64::from(steps))
            .sum();
        cost + off / (starts.len().max(1) as f64 * length as f64)
    };
    let best = PLAYED
        .into_iter()
        .filter(|(steps, _)| usable(ruler, length, span, *steps))
        .min_by(|a, b| cost(*a).total_cmp(&cost(*b)));
    best.map_or(1, |(steps, _)| steps)
}

/// Two quarters on a beat whose times are the thirds of a half note become one window with a
/// triplet of quarters.
fn quarter_triplets(
    ruler: Ruler,
    windows: Vec<Window>,
    starts: &[Fine],
    ends: &[Fine],
) -> Vec<Window> {
    let quarter = Rational::new(1, 4);
    let mut found: Vec<Window> = Vec::with_capacity(windows.len());
    let mut rest = windows.into_iter().enumerate().peekable();
    while let Some((index, window)) = rest.next() {
        let next = rest.peek().map(|(_, next)| next);
        let pair = index % 2 == 0
            && window.span == quarter
            && window.steps == 3
            && next.is_some_and(|n| n.span == quarter && n.steps == 3);
        if pair {
            let length = window.length * 2;
            let thirds = |times: &[Fine]| {
                times
                    .iter()
                    .filter(|&&t| t >= window.at && t < window.at + length)
                    .all(|t| off(t - window.at, length, 3) * 10 <= 18 * ruler.tick)
            };
            if thirds(starts) && thirds(ends) {
                found.push(Window {
                    length,
                    span: Rational::new(1, 2),
                    ..window
                });
                rest.next();
                continue;
            }
        }
        found.push(window);
    }
    found
}

/// The one duration with at most one dot that is `length` long.
fn single(length: Rational, tuplet: Option<Tuplet>) -> Option<Duration> {
    let parts = Duration::decompose(length, tuplet)?;
    match parts[..] {
        [one] if one.value != NoteValue::Long => Some(one),
        _ => None,
    }
}

/// The note values from `from` to `to` (times in the song, inside the bar of `windows`), to be
/// tied. A time off every grid can't be written: it is left out.
pub(crate) fn split(windows: &[Window], from: Rational, to: Rational) -> Vec<Duration> {
    let mut found = Vec::new();
    let mut now = from;
    while now < to {
        let Some(index) = windows.iter().position(|w| now < w.end()) else {
            break;
        };
        let Some(window) = windows.get(index) else {
            break;
        };
        let whole = |w: &Window, from: Rational| from <= w.start && to >= w.end();
        if window.tuplet().is_some() && !whole(window, now) {
            let end = to.min(window.end());
            found.extend(Duration::decompose(end - now, window.tuplet()).unwrap_or_default());
            now = end;
            continue;
        }
        // Up to the next tuplet that isn't covered as a whole.
        let end = windows
            .iter()
            .skip(index + 1)
            .find(|w| w.tuplet().is_some() && w.start < to && !whole(w, now))
            .map_or(to, |w| w.start);
        let length = end - now;
        let on_beat = now == window.start;
        // Across a beat only a plain note up to a quarter, as in a syncopation.
        let readable = |d: &Duration| {
            on_beat || end <= window.end() || (d.dots == 0 && length <= Rational::new(1, 4))
        };
        if let Some(one) = single(length, None).filter(readable) {
            found.push(one);
            now = end;
            continue;
        }
        let end = if on_beat { end } else { end.min(window.end()) };
        found.extend(Duration::decompose(end - now, None).unwrap_or_default());
        now = end;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULER: Ruler = Ruler {
        whole: 480 * 4 * 64,
        tick: 64,
    };

    /// Ticks at 480 per quarter.
    fn fine(ticks: &[u64]) -> Vec<Fine> {
        ticks.iter().map(|t| t * 64).collect()
    }

    fn bar(length: Rational, starts: &[u64], ends: &[u64]) -> Vec<Window> {
        let zero = (0, Rational::ZERO);
        windows(RULER, zero, length, &fine(starts), &fine(ends))
    }

    fn grids(length: Rational, starts: &[u64], ends: &[u64]) -> Vec<(Rational, u8, Fit)> {
        let windows = bar(length, starts, ends);
        windows.iter().map(|w| (w.span, w.steps, w.fit)).collect()
    }

    fn written(windows: &[Window], from: (i64, i64), to: (i64, i64)) -> String {
        let at = |(n, d)| Rational::new(n, d);
        let parts = split(windows, at(from), at(to));
        let parts = parts.iter().map(|d| {
            let tuplet = d.tuplet.map_or(String::new(), |t| format!(":{}", t.actual));
            format!("{}{}{tuplet}", d.value.length(), ".".repeat(d.dots.into()))
        });
        parts.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn exact_times_get_the_coarsest_grid() {
        let quarter = Rational::new(1, 4);
        let one = |starts: &[u64], ends: &[u64]| {
            let found = grids(quarter, starts, ends);
            assert_eq!(found.len(), 1);
            (found[0].1, found[0].2)
        };
        assert_eq!(one(&[], &[]), (1, Fit::Exact));
        assert_eq!(one(&[0, 240], &[]), (2, Fit::Exact));
        assert_eq!(one(&[0, 160, 320], &[]), (3, Fit::Exact));
        assert_eq!(one(&[0, 80], &[80]), (6, Fit::Exact));
        assert_eq!(one(&[0, 96, 192], &[]), (5, Fit::Exact));
        assert_eq!(one(&[0, 69, 137], &[]), (7, Fit::Exact));
        assert_eq!(one(&[0, 30], &[]), (16, Fit::Exact));
        assert_eq!(one(&[0, 240], &[228]), (2, Fit::Starts));
        assert_eq!(one(&[7, 249], &[]), (2, Fit::Guess));
        assert_eq!(one(&[4, 170, 309], &[]), (3, Fit::Guess));
        assert_eq!(one(&[4, 125, 236, 366], &[]), (4, Fit::Guess));
    }

    /// Times that lie on a very fine grid by chance: 460 is 23 of 24 steps, 40 is one of 12.
    #[test]
    fn a_chance_hit_makes_no_fine_grid() {
        let quarter = Rational::new(1, 4);
        assert_eq!(grids(quarter, &[0], &[460]), [(quarter, 1, Fit::Starts)]);
        let bar = grids(Rational::new(1, 2), &[40, 471, 727], &[]);
        assert_eq!(bar, [(quarter, 1, Fit::Guess), (quarter, 2, Fit::Guess)]);
    }

    #[test]
    fn odd_bars_end_with_shorter_windows() {
        let spans: Vec<Rational> = bar(Rational::new(7, 16), &[], &[])
            .iter()
            .map(|w| w.span)
            .collect();
        let of = |d| Rational::new(1, d);
        assert_eq!(spans, [of(4), of(8), of(16)]);
    }

    #[test]
    fn three_quarters_in_a_half_are_one_triplet() {
        let one = Rational::ONE;
        let found = grids(one, &[0, 320, 640, 960], &[]);
        assert_eq!(found[0], (Rational::new(1, 2), 3, Fit::Exact));
        assert_eq!(found.len(), 3);
        let windows = bar(one, &[0, 320, 640, 960], &[]);
        assert_eq!(written(&windows, (1, 6), (1, 3)), "1/4:3");
        // On the second quarter it isn't one.
        assert_eq!(grids(one, &[480, 800, 1120], &[]).len(), 4);
    }

    #[test]
    fn lengths_become_note_values() {
        let straight = bar(Rational::ONE, &[0, 240], &[]);
        assert_eq!(written(&straight, (0, 1), (1, 1)), "1");
        assert_eq!(written(&straight, (0, 1), (3, 8)), "1/4.");
        assert_eq!(written(&straight, (1, 8), (3, 8)), "1/4");
        assert_eq!(written(&straight, (1, 8), (1, 2)), "1/8 1/4");
        assert_eq!(written(&straight, (0, 1), (5, 8)), "1/2 1/8");
        assert_eq!(written(&straight, (1, 8), (1, 1)), "1/8 1/2.");
        let mixed = bar(Rational::ONE, &[480, 640, 800], &[]);
        assert_eq!(written(&mixed, (0, 1), (5, 12)), "1/4 1/4:3");
        assert_eq!(written(&mixed, (5, 12), (1, 1)), "1/8:3 1/2");
        assert_eq!(written(&mixed, (0, 1), (1, 1)), "1");
    }
}

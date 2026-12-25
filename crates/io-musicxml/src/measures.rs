// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bars of a staff as MusicXML can hold them: every part has the bar lines of the song. A
//! staff with bars of its own (a meter region) is cut at the song's bar lines, with ties, and
//! a voice that is longer than its bar ends with it.

use model::{BarClef, Beat, Duration, Score, Simile, Staff};
use timing::Rational;

/// A beat, or the part of one that is in the measure.
#[derive(Clone, Debug)]
pub(crate) struct Piece<'a> {
    pub beat: &'a Beat,
    /// Where it starts in the measure; [`Piece::length`] is zero for grace notes.
    pub at: Rational,
    pub length: Rational,
    /// The note value; `None` if a cut left something that has none.
    pub value: Option<Duration>,
    /// Whether the beat starts with this piece, and whether it goes on in the next one.
    pub first: bool,
    pub goes_on: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Measure<'a> {
    pub clef: BarClef,
    pub simile: Option<Simile>,
    /// Per voice (0 to 3) its beats in order.
    pub voices: [Vec<Piece<'a>>; 4],
}

/// What the cutting changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Changed {
    pub regions: bool,
    pub overfull: bool,
}

/// Cuts a beat into note values: `length` of it from `at` on.
fn cut<'a>(
    beat: &'a Beat,
    at: Rational,
    length: Rational,
    (first, goes_on): (bool, bool),
    out: &mut Vec<Piece<'a>>,
) {
    if length == beat.duration.length() {
        out.push(Piece {
            beat,
            at,
            length,
            value: Some(beat.duration),
            first,
            goes_on,
        });
        return;
    }
    let values = Duration::decompose(length, beat.duration.tuplet);
    let values: Vec<(Rational, Option<Duration>)> = match values {
        Some(values) => values.into_iter().map(|v| (v.length(), Some(v))).collect(),
        None => vec![(length, None)],
    };
    let (mut at, count) = (at, values.len());
    for (index, (length, value)) in values.into_iter().enumerate() {
        out.push(Piece {
            beat,
            at,
            length,
            value,
            first: first && index == 0,
            goes_on: goes_on || index + 1 < count,
        });
        at += length;
    }
}

pub(crate) fn measures<'a>(score: &Score, staff: &'a Staff) -> (Vec<Measure<'a>>, Changed) {
    let starts = score.master_bar_starts();
    let mut found: Vec<Measure<'a>> = vec![Measure::default(); score.master_bars.len()];
    let mut changed = Changed::default();
    let end_of = |index: usize| starts.get(index + 1).copied();
    for placed in score.staff_timeline(staff) {
        let first = starts.partition_point(|&s| s <= placed.start) - 1;
        changed.regions |= placed.region.is_some();
        // A bar of a region can go on in the next measures.
        let after = starts.partition_point(|&s| s < placed.start + placed.length);
        for measure in found.iter_mut().take(after).skip(first) {
            measure.clef = placed.bar.bar_clef();
        }
        if let Some(measure) = found.get_mut(first) {
            if placed.region.is_none() {
                measure.simile = score.simile(staff, first);
            }
        }
        let bar_end = placed.start + placed.length;
        for voice in &placed.bar.voices {
            let mut at = placed.start;
            for beat in &voice.beats {
                // Grace notes after the last beat lead into the next bar, and are in this one.
                let last = at == bar_end && beat.grace.is_some();
                if at >= bar_end && !last {
                    changed.overfull |= !beat.is_rest();
                    continue;
                }
                let after = starts.partition_point(|&s| s < at || (s == at && !last));
                let index = after.saturating_sub(1);
                let slot = usize::from(voice.slot).min(3);
                if beat.grace.is_some() {
                    let start = starts.get(index).copied().unwrap_or(at);
                    let voice = found.get_mut(index).and_then(|m| m.voices.get_mut(slot));
                    if let Some(voice) = voice {
                        voice.push(Piece {
                            beat,
                            at: at - start,
                            length: Rational::ZERO,
                            value: Some(beat.duration),
                            first: true,
                            goes_on: false,
                        });
                    }
                    continue;
                }
                let written = at + beat.duration.length();
                let until = written.min(bar_end);
                changed.overfull |= written > bar_end && !beat.is_rest();
                let mut from = at;
                for index in index..found.len() {
                    let (Some(&start), Some(end)) = (starts.get(index), end_of(index)) else {
                        break;
                    };
                    let to = until.min(end);
                    let voice = found.get_mut(index).and_then(|m| m.voices.get_mut(slot));
                    if let Some(voice) = voice {
                        let ends = (from == at, to < until);
                        cut(beat, from - start, to - from, ends, voice);
                    }
                    from = to;
                    if from >= until {
                        break;
                    }
                }
                at = written;
            }
        }
    }
    (found, changed)
}

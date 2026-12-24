// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A range of bars played once, in order, with the score's own tempo: the timeline of tools
//! and tests that perform a bit of a track without the player (the player's own timeline
//! comes from [`crate::Performance`], with repeats, jumps, speed and count-in).

use std::ops::Range;

use model::Score;
use timing::Rational;

use crate::compile::holds;
use crate::{Occurrence, TempoMap, TempoPoint};

/// The bars of a range as occurrences on a timeline that starts at 0, and the tempo there.
#[derive(Clone, Debug)]
pub struct Once {
    pub bars: Vec<Occurrence>,
    pub tempo: TempoMap,
}

/// `bars` (master bar indices, cut at the song's end) played once in order, starting at 0
/// seconds, with the score's tempo (the tempo in force where the range starts, then the
/// changes inside it).
pub fn bars_once(score: &Score, bars: Range<usize>) -> Once {
    let bars = bars.start..bars.end.min(score.master_bars.len());
    let mut occurrences = Vec::with_capacity(bars.len());
    let mut position = Rational::ZERO;
    for bar in bars.clone() {
        let length = score.bar_length(bar);
        occurrences.push(Occurrence {
            bar,
            pass: 1,
            start: position,
            length,
        });
        position += length;
    }
    let mut points: Vec<TempoPoint> = score
        .tempo_changes
        .iter()
        .filter(|c| c.bar < bars.start)
        .max_by_key(|c| (c.bar, c.offset))
        .map(|c| TempoPoint {
            position: Rational::ZERO,
            qpm: c.quarters_per_minute,
            ramp: false,
        })
        .into_iter()
        .collect();
    for o in &occurrences {
        for change in score.tempo_changes.iter().filter(|c| c.bar == o.bar) {
            points.push(TempoPoint {
                position: o.start + change.offset,
                qpm: change.quarters_per_minute,
                ramp: change.ramp_to_next,
            });
        }
    }
    Once {
        tempo: TempoMap::new(&points).held(&holds(score, &occurrences)),
        bars: occurrences,
    }
}

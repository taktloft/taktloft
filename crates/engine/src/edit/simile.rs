// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Setting simile signs (#179) on the bars of the cursor or the selection.

use std::collections::BTreeMap;

use document::{Op, VoiceRef};
use model::{Score, Simile, Staff};

use super::cursor::staff_of;
use super::selection::{master_of, master_range};
use super::{CursorRef, Problem, Selection};

/// What a bar shows, whichever half of a double sign it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sign {
    Single,
    Double,
}

pub(crate) fn at(score: &Score, cursor: &CursorRef) -> Option<Sign> {
    let (_, staff) = staff_of(score, cursor.staff)?;
    let sign = score.simile(staff, score.master_bar_index(cursor.bar)?)?;
    Some(match sign {
        Simile::Single => Sign::Single,
        Simile::DoubleFirst | Simile::DoubleSecond => Sign::Double,
    })
}

/// Gives the bars a sign in place of their notes, or takes the signs away. A double sign takes
/// two bars: with the cursor or one bar selected also the next one, of an odd number not the
/// last.
pub(crate) fn set(
    score: &Score,
    cursor: &CursorRef,
    selection: Option<&Selection>,
    sign: Option<Sign>,
) -> Result<Vec<Op>, Problem> {
    let (range, staves) = match selection {
        Some(selection) => (master_range(score, selection), selection.staves.clone()),
        None => {
            let bar = master_of(score, cursor.bar);
            (bar.map(|bar| bar..bar + 1), vec![cursor.staff])
        }
    };
    let mut range = range.ok_or(Problem::NothingSelected)?;
    range.end = range.end.min(score.master_bars.len());
    if range.is_empty() {
        return Err(Problem::NothingSelected);
    }
    match sign {
        Some(Sign::Single) if range.start < 1 => return Err(Problem::SimileFirst),
        Some(Sign::Double) if range.start < 2 => return Err(Problem::SimileFirst),
        Some(Sign::Double) if range.start + 1 >= score.master_bars.len() => {
            return Err(Problem::SimileLast);
        }
        Some(Sign::Double) => range.end = range.start + (range.len() / 2).max(1) * 2,
        _ => {}
    }
    let mut ops = Vec::new();
    for id in staves {
        let Some((_, staff)) = staff_of(score, id) else {
            continue;
        };
        if sign.is_some() && range.clone().any(|bar| score.in_region(staff, bar)) {
            return Err(Problem::SimileRegion);
        }
        let mut signs: BTreeMap<usize, Option<Simile>> = BTreeMap::new();
        for bar in range.clone() {
            // The other half of a double sign goes with this one.
            match stored(staff, bar) {
                Some(Simile::DoubleFirst) => signs.insert(bar + 1, None),
                Some(Simile::DoubleSecond) => signs.insert(bar - 1, None),
                _ => None,
            };
        }
        for bar in range.clone() {
            let new = sign.map(|sign| match sign {
                Sign::Single => Simile::Single,
                Sign::Double if (bar - range.start).is_multiple_of(2) => Simile::DoubleFirst,
                Sign::Double => Simile::DoubleSecond,
            });
            signs.insert(bar, new);
        }
        for (bar, simile) in signs {
            let (Some(master), Some(content)) = (score.master_bars.get(bar), staff.bars.get(bar))
            else {
                continue;
            };
            if simile.is_some() {
                ops.extend(content.voices.iter().map(|voice| Op::SetVoice {
                    voice: VoiceRef {
                        staff: id,
                        bar: master.id,
                        voice: voice.slot,
                    },
                    beats: Vec::new(),
                }));
            }
            if content.simile != simile {
                ops.push(Op::SetSimile {
                    staff: id,
                    bar: master.id,
                    simile,
                });
            }
        }
    }
    Ok(ops)
}

fn stored(staff: &Staff, bar: usize) -> Option<Simile> {
    staff.bars.get(bar)?.simile
}

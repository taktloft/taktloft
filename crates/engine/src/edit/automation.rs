// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Automation points that travel with bars (ADR 0008): copy and paste carry them in a clip,
//! the arranger copies them with a duplicated section. Both write whole lanes with
//! `SetAutomationPoints`, inside the command's undo step.

use document::{Document, Error, Op, PointAt};
use model::{AutomationTarget, CurveShape};
use timing::Rational;

/// A point to add: bar index, offset into the bar, value, shape.
pub(super) type NewPoint = (usize, Rational, f32, CurveShape);

/// Writes `points` into the lane of `target`, first dropping the lane's existing points whose
/// bar is in `replace` (an index range). Adds the lane if there is none and there are points.
pub(super) fn write(
    doc: &mut Document,
    target: AutomationTarget,
    replace: std::ops::Range<usize>,
    points: &[NewPoint],
) -> Result<(), Error> {
    let score = doc.score();
    let lane = score.automation.iter().find(|l| l.target == target);
    let mut out: Vec<PointAt> = match lane {
        Some(lane) => lane
            .points
            .iter()
            .filter(|p| !replace.contains(&p.bar))
            .map(|p| PointAt {
                id: Some(p.id),
                bar: score.master_bars[p.bar].id,
                offset: p.offset,
                value: p.value,
                shape: p.shape,
            })
            .collect(),
        None => Vec::new(),
    };
    let changed = out.len() != lane.map_or(0, |l| l.points.len()) || !points.is_empty();
    for &(bar, offset, value, shape) in points {
        out.push(PointAt {
            id: None,
            bar: score.master_bars[bar].id,
            offset,
            value,
            shape,
        });
    }
    if !changed {
        return Ok(());
    }
    let op = match lane {
        Some(lane) => Op::SetAutomationPoints {
            lane: lane.id,
            points: out,
        },
        None => Op::AddAutomationLane {
            target,
            points: out,
        },
    };
    doc.apply(op)?;
    Ok(())
}

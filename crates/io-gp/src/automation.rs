// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Volume and pan changes during a song become automation lanes (ADR 0008).
//!
//! A lane holds the *change* relative to where the track starts: its first point is the
//! start value at the beginning of the song (0 dB for a volume, because the track's fader
//! already starts at the file's value; the file's pan for a pan), then one point per later
//! change. A song without later changes (or whose changes keep the start value) gets no lane.

use model::{AutomationLane, AutomationPoint, AutomationTarget, CurveShape, Id, IdGen};
use timing::Rational;

/// A change after the start: where, the lane's value there, and the curve to the next change.
pub(crate) struct Change {
    pub bar: usize,
    pub offset: Rational,
    pub value: f32,
    pub shape: CurveShape,
}

/// The lane of `target`, or `None` if there is no change inside the song (`bars` master bars).
/// `start` is the lane's value at the first bar and the curve leaving it.
pub(crate) fn lane(
    ids: &mut IdGen,
    target: AutomationTarget,
    start: (f32, CurveShape),
    mut changes: Vec<Change>,
    bars: usize,
) -> Option<AutomationLane> {
    changes.retain(|c| c.bar < bars);
    // Values that never leave the start value change nothing.
    if changes.iter().all(|c| c.value == start.0) {
        return None;
    }
    changes.sort_by_key(|c| (c.bar, c.offset));
    let point = |ids: &mut IdGen, bar, offset, value, shape| AutomationPoint {
        id: ids.next_id(),
        bar,
        offset,
        value,
        shape,
    };
    let lane_id: Id = ids.next_id();
    let mut points = vec![point(ids, 0, Rational::ZERO, start.0, start.1)];
    for c in changes {
        points.push(point(ids, c.bar, c.offset, c.value, c.shape));
    }
    Some(AutomationLane {
        id: lane_id,
        target,
        points,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lane_needs_a_change_inside_the_song() {
        let mut ids = IdGen::default();
        let target = AutomationTarget::MasterVolume;
        let change = |bar| Change {
            bar,
            offset: Rational::ZERO,
            value: -3.0,
            shape: CurveShape::Step,
        };
        assert!(lane(&mut ids, target, (0.0, CurveShape::Step), vec![], 4).is_none());
        // Setting the start value again is no change.
        let same = Change {
            value: 0.0,
            ..change(2)
        };
        assert!(lane(&mut ids, target, (0.0, CurveShape::Step), vec![same], 4).is_none());
        assert!(
            lane(
                &mut ids,
                target,
                (0.0, CurveShape::Step),
                vec![change(9)],
                4
            )
            .is_none()
        );
        let lane = lane(
            &mut ids,
            target,
            (0.0, CurveShape::Step),
            vec![change(3), change(1)],
            4,
        )
        .unwrap();
        let bars: Vec<usize> = lane.points.iter().map(|p| p.bar).collect();
        assert_eq!(bars, [0, 1, 3]);
    }
}

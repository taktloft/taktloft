// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Automation lanes on the performance timeline (plan §5.3, ADR 0008).
//!
//! Each lane becomes an [`AutomationCurve`]: knots in seconds, joined by straight lines. The
//! lane's points are placed once per occurrence of their bar, so a point in a repeated bar
//! shows up in every pass, and the curve runs from the last point of one pass to the first one
//! of the next like any other pair of neighbours. Everything else that a lane can say is
//! turned into knots here, so the audio side only needs straight lines:
//!
//! - **Step**: the point's value, held until the next point's time (two knots, same value).
//! - **Linear**: two knots; if the tempo changes between the two points it also gets
//!   knots in between, because the curve is linear in musical time, not in seconds.
//! - **Exponential, S-curve**: [`SAMPLES`] straight pieces along the curve's formula
//!   ([`model::CurveShape::ease`]), taken at equal musical distances. The largest error of a
//!   piece against the true curve is below 0.25 % of the span between the two values (the
//!   steepest end of the exponential: 0.15 dB of a 60 dB fade).
//!
//! Two knots at the same time are a jump: from that time on, the later one counts.

use model::{AutomationTarget, Score};
use timing::Rational;

use crate::tempo::TempoMap;
use crate::unroll::Occurrence;

/// Straight pieces a curved segment (or a linear one across a tempo change) is cut into.
pub const SAMPLES: i64 = 32;

/// What an [`AutomationCurve`] changes. Tracks are indices into [`Score::tracks`], which are
/// also the player's mixer channels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The master volume, in dB.
    MasterVolume,
    /// A track's volume in dB, added to the fader's.
    TrackVolume(usize),
    /// A track's pan, -1.0 to 1.0, replacing the fader's.
    TrackPan(usize),
    DrumVolume(usize, u8),
}

/// A value at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knot {
    /// Seconds from the start of the performance.
    pub seconds: f64,
    pub value: f32,
}

/// One lane in performance time.
#[derive(Clone, Debug, PartialEq)]
pub struct AutomationCurve {
    pub target: Target,
    /// Sorted by time (at equal times, in the order they hold in); never empty.
    pub knots: Vec<Knot>,
}

impl AutomationCurve {
    /// The value at `seconds`: the first knot's before it, the last one's after the last, a
    /// straight line between two knots. At a jump (two knots at one time) the later one.
    pub fn value_at(&self, seconds: f64) -> f32 {
        value_at(&self.knots, seconds)
    }
}

/// [`AutomationCurve::value_at`] for any sorted knots.
pub fn value_at(knots: &[Knot], seconds: f64) -> f32 {
    let after = knots.partition_point(|k| k.seconds <= seconds);
    match (after.checked_sub(1).map(|i| knots[i]), knots.get(after)) {
        (None, Some(first)) => first.value,
        (Some(last), None) => last.value,
        (Some(a), Some(b)) => {
            // b.seconds > seconds >= a.seconds, so the span is positive.
            let u = (seconds - a.seconds) / (b.seconds - a.seconds);
            (f64::from(a.value) + (f64::from(b.value) - f64::from(a.value)) * u) as f32
        }
        (None, None) => 0.0,
    }
}

/// The value as the curve approaches `seconds` from before: at a jump, the value it had just
/// before it (the earlier one), otherwise the same as [`value_at`].
pub fn value_before(knots: &[Knot], seconds: f64) -> f32 {
    let after = knots.partition_point(|k| k.seconds < seconds);
    match (after.checked_sub(1).map(|i| knots[i]), knots.get(after)) {
        (None, Some(first)) => first.value,
        (Some(last), None) => last.value,
        (Some(a), Some(b)) => {
            // b.seconds >= seconds > a.seconds, so the span is positive.
            let u = (seconds - a.seconds) / (b.seconds - a.seconds);
            (f64::from(a.value) + (f64::from(b.value) - f64::from(a.value)) * u) as f32
        }
        (None, None) => 0.0,
    }
}

/// The knots of `knots` from `from` seconds on, as a curve that starts at `from` with the
/// value it has there (`to`: and ends at that time with the value it approaches there, if
/// given: the one before a jump). Straight lines stay straight, so cutting is exact.
pub fn window(knots: &[Knot], from: f64, to: Option<f64>) -> Vec<Knot> {
    let mut out = vec![Knot {
        seconds: from,
        value: value_at(knots, from),
    }];
    out.extend(
        knots
            .iter()
            .filter(|k| k.seconds > from && to.is_none_or(|to| k.seconds < to)),
    );
    if let Some(to) = to {
        out.push(Knot {
            seconds: to,
            value: value_before(knots, to),
        });
    }
    out
}

/// A point of a lane placed on the performance timeline.
struct Placed {
    position: Rational,
    value: f32,
    shape: model::CurveShape,
}

/// Compiles the lanes of `score` for the bars as played (`bars`) with their tempo map.
pub fn compile(score: &Score, bars: &[Occurrence], tempo: &TempoMap) -> Vec<AutomationCurve> {
    let mut curves = Vec::new();
    for lane in &score.automation {
        let target = match lane.target {
            AutomationTarget::MasterVolume => Target::MasterVolume,
            AutomationTarget::TrackVolume(id)
            | AutomationTarget::TrackPan(id)
            | AutomationTarget::DrumVolume(id, _) => {
                let Some(track) = score.tracks.iter().position(|t| t.id == id) else {
                    continue;
                };
                if let AutomationTarget::DrumVolume(_, key) = lane.target {
                    Target::DrumVolume(track, key)
                } else if lane.target.is_volume() {
                    Target::TrackVolume(track)
                } else {
                    Target::TrackPan(track)
                }
            }
        };
        let mut placed = Vec::new();
        for occurrence in bars {
            for point in lane.points.iter().filter(|p| p.bar == occurrence.bar) {
                // A point behind the end of a bar that was shortened sits at the bar line.
                placed.push(Placed {
                    position: occurrence.start + point.offset.min(occurrence.length),
                    value: point.value,
                    shape: point.shape,
                });
            }
        }
        if placed.is_empty() {
            continue;
        }
        curves.push(AutomationCurve {
            target,
            knots: knots(&placed, tempo),
        });
    }
    curves
}

fn knots(points: &[Placed], tempo: &TempoMap) -> Vec<Knot> {
    let mut out = Vec::with_capacity(points.len() * 2);
    for (i, point) in points.iter().enumerate() {
        let start = tempo.seconds(point.position);
        out.push(Knot {
            seconds: start,
            value: point.value,
        });
        let Some(next) = points.get(i + 1) else {
            break;
        };
        let end = tempo.seconds(next.position);
        let span = next.position - point.position;
        let along = |k: i64| tempo.seconds(point.position + span * Rational::new(k, SAMPLES));
        use model::CurveShape::*;
        match point.shape {
            Step => out.push(Knot {
                seconds: end,
                value: point.value,
            }),
            Linear => {
                // Straight in seconds only if the tempo is the same all along.
                let middle = tempo.seconds(point.position + span * Rational::new(1, 2));
                if (middle - (start + end) / 2.0).abs() > 1e-9 * (1.0 + end - start) {
                    sample(&mut out, point, next, &along);
                }
            }
            Exponential | SCurve => sample(&mut out, point, next, &along),
        }
    }
    out
}

/// The inner knots of a segment along its curve, at equal musical distances.
fn sample(out: &mut Vec<Knot>, from: &Placed, to: &Placed, along: &impl Fn(i64) -> f64) {
    for k in 1..SAMPLES {
        out.push(Knot {
            seconds: along(k),
            value: from
                .shape
                .interpolate(from.value, to.value, k as f64 / SAMPLES as f64),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn knot(seconds: f64, value: f32) -> Knot {
        Knot { seconds, value }
    }

    #[test]
    fn values_hold_before_and_after_and_run_straight_between() {
        let knots = [
            knot(1.0, -6.0),
            knot(3.0, 0.0),
            knot(3.0, -12.0),
            knot(4.0, -6.0),
        ];
        assert_eq!(value_at(&knots, 0.0), -6.0);
        assert_eq!(value_at(&knots, 1.0), -6.0);
        assert_eq!(value_at(&knots, 2.0), -3.0);
        // At a jump, from that time on the later value counts.
        assert_eq!(value_at(&knots, 3.0), -12.0);
        assert!((value_at(&knots, 2.999999) - 0.0).abs() < 1e-4);
        assert_eq!(value_at(&knots, 3.5), -9.0);
        assert_eq!(value_at(&knots, 99.0), -6.0);
        assert_eq!(value_at(&[], 1.0), 0.0);
    }

    #[test]
    fn a_window_starts_and_ends_with_the_values_there() {
        let knots = [knot(0.0, 0.0), knot(2.0, -10.0), knot(4.0, 0.0)];
        let cut = window(&knots, 1.0, Some(3.0));
        assert_eq!(cut, [knot(1.0, -5.0), knot(2.0, -10.0), knot(3.0, -5.0)]);
        let tail = window(&knots, 3.0, None);
        assert_eq!(tail, [knot(3.0, -5.0), knot(4.0, 0.0)]);
        // Ending at a jump keeps the value before it, starting at one the value after it.
        let jump = [
            knot(0.0, -20.0),
            knot(2.0, -20.0),
            knot(2.0, 0.0),
            knot(4.0, -8.0),
        ];
        assert_eq!(
            window(&jump, 0.0, Some(2.0)).last(),
            Some(&knot(2.0, -20.0))
        );
        assert_eq!(window(&jump, 2.0, None)[0], knot(2.0, 0.0));
        assert_eq!(value_before(&jump, 2.0), -20.0);
        assert_eq!(value_before(&jump, 3.0), -4.0);
        assert_eq!(value_before(&jump, 9.0), -8.0);
        // Cutting changes no value inside the window.
        for t in [1.0, 1.5, 2.0, 2.5, 2.999] {
            assert!((value_at(&cut, t) - value_at(&knots, t)).abs() < 1e-5);
        }
    }
}

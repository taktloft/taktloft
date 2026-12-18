// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tempo map (plan §10.2): performance time (whole notes on the unrolled timeline) ↔
//! seconds, exactly and in both directions.
//!
//! Tempo is piecewise constant or ramps linearly from one change to the next. A ramp is linear
//! in musical time (the tempo rises by the same amount every beat), which makes both
//! directions closed-form: the time spent over a span is the integral of 1/tempo, a
//! logarithm. A fermata holds the music by a factor over its span ([`TempoMap::held`]).

use timing::Rational;

/// Seconds per whole note at one quarter per minute.
const WHOLE_AT_ONE_QPM: f64 = 240.0;

/// Tempo before the first change, as Guitar Pro assumes.
pub const DEFAULT_QPM: f64 = 120.0;

/// A tempo point on the performance timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoPoint {
    pub position: Rational,
    /// Quarter notes per minute.
    pub qpm: f64,
    /// The tempo changes linearly from here to the next point.
    pub ramp: bool,
}

#[derive(Clone, Copy, Debug)]
struct Segment {
    start: Rational,
    /// Length in whole notes; infinite for the last segment.
    length: f64,
    seconds: f64,
    from_qpm: f64,
    to_qpm: f64,
    /// How many times as long as the tempo says it lasts: 1 except under a fermata.
    stretch: f64,
}

impl Segment {
    fn ramps(&self) -> bool {
        self.length.is_finite() && (self.to_qpm - self.from_qpm).abs() > 1e-9
    }

    /// The two parts of the segment before and after `x` whole notes into it; the second one's
    /// start in seconds is set later.
    fn split(self, x: Rational) -> (Segment, Segment) {
        let at = x.to_f64();
        let qpm = self.written_qpm_at(at);
        let before = Segment {
            length: at,
            to_qpm: qpm,
            ..self
        };
        let after = Segment {
            start: self.start + x,
            length: self.length - at,
            from_qpm: qpm,
            ..self
        };
        (before, after)
    }

    /// Seconds from the segment start to `x` whole notes into it. Before the start (a
    /// count-in before the first segment) the tempo is the segment's first: a ramp doesn't
    /// reach back (#636: extending it gave no time, or not a number).
    fn seconds_at(&self, x: f64) -> f64 {
        // A fermata doesn't reach back either.
        let before = x.min(0.0) * WHOLE_AT_ONE_QPM / self.from_qpm;
        before + self.stretch * self.unheld_seconds_at(x.max(0.0))
    }

    fn unheld_seconds_at(&self, x: f64) -> f64 {
        if !self.ramps() {
            return x * WHOLE_AT_ONE_QPM / self.from_qpm;
        }
        let slope = (self.to_qpm - self.from_qpm) / self.length;
        let qpm = self.from_qpm + slope * x;
        WHOLE_AT_ONE_QPM / slope * (qpm / self.from_qpm).ln()
    }

    /// Whole notes from the segment start after `t` seconds (inverse of `seconds_at`).
    fn position_at(&self, t: f64) -> f64 {
        let before = t.min(0.0) * self.from_qpm / WHOLE_AT_ONE_QPM;
        before + self.unheld_position_at(t.max(0.0) / self.stretch)
    }

    fn unheld_position_at(&self, t: f64) -> f64 {
        if !self.ramps() {
            return t * self.from_qpm / WHOLE_AT_ONE_QPM;
        }
        let slope = (self.to_qpm - self.from_qpm) / self.length;
        let qpm = self.from_qpm * (t * slope / WHOLE_AT_ONE_QPM).exp();
        (qpm - self.from_qpm) / slope
    }

    fn written_qpm_at(&self, x: f64) -> f64 {
        if !self.ramps() {
            return self.from_qpm;
        }
        self.from_qpm + (self.to_qpm - self.from_qpm) * x / self.length
    }
}

/// A stretch of the performance timeline that a fermata holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub start: Rational,
    pub end: Rational,
    /// How many times as long as the tempo says it lasts.
    pub stretch: f64,
}

/// Converts between performance time and seconds.
#[derive(Clone, Debug)]
pub struct TempoMap {
    segments: Vec<Segment>,
}

impl TempoMap {
    /// A map from tempo points (in any order; at equal positions the last one wins). Before
    /// the first point the tempo is that point's, or [`DEFAULT_QPM`] without points.
    pub fn new(points: &[TempoPoint]) -> TempoMap {
        let mut points: Vec<TempoPoint> = points
            .iter()
            .copied()
            .filter(|p| p.qpm.is_finite() && p.qpm > 0.0)
            .collect();
        points.sort_by_key(|p| p.position);
        // Keep the last of several points at one position.
        let mut merged: Vec<TempoPoint> = Vec::with_capacity(points.len() + 1);
        for p in points {
            match merged.last_mut() {
                Some(last) if last.position == p.position => *last = p,
                _ => merged.push(p),
            }
        }
        if merged.first().is_none_or(|p| p.position > Rational::ZERO) {
            let qpm = merged.first().map_or(DEFAULT_QPM, |p| p.qpm);
            merged.insert(
                0,
                TempoPoint {
                    position: Rational::ZERO,
                    qpm,
                    ramp: false,
                },
            );
        }
        let mut segments: Vec<Segment> = Vec::with_capacity(merged.len());
        let mut seconds = 0.0;
        for (i, p) in merged.iter().enumerate() {
            let next = merged.get(i + 1);
            let length = next.map_or(f64::INFINITY, |n| (n.position - p.position).to_f64());
            let to_qpm = match next {
                Some(n) if p.ramp => n.qpm,
                _ => p.qpm,
            };
            let segment = Segment {
                start: p.position,
                length,
                seconds,
                from_qpm: p.qpm,
                to_qpm,
                stretch: 1.0,
            };
            if length.is_finite() {
                seconds += segment.seconds_at(length);
            }
            segments.push(segment);
        }
        TempoMap { segments }
    }

    /// The map with the music held in these places (in order, without overlaps): there it
    /// takes longer than its tempo says.
    pub fn held(self, holds: &[Held]) -> TempoMap {
        if holds.is_empty() {
            return self;
        }
        let mut segments = Vec::with_capacity(self.segments.len() + 2 * holds.len());
        for mut segment in self.segments {
            for hold in holds {
                let end = segment.start.to_f64() + segment.length;
                if hold.end <= segment.start || hold.start.to_f64() >= end {
                    continue;
                }
                if hold.start > segment.start {
                    let (before, rest) = segment.split(hold.start - segment.start);
                    segments.push(before);
                    segment = rest;
                }
                let held = Segment {
                    stretch: hold.stretch,
                    ..segment
                };
                if hold.end.to_f64() >= end {
                    segment = held;
                    break;
                }
                let (inside, _) = held.split(hold.end - segment.start);
                let (_, rest) = segment.split(hold.end - segment.start);
                segments.push(inside);
                segment = rest;
            }
            segments.push(segment);
        }
        let mut seconds = 0.0;
        for segment in &mut segments {
            segment.seconds = seconds;
            if segment.length.is_finite() {
                seconds += segment.seconds_at(segment.length);
            }
        }
        TempoMap { segments }
    }

    fn segment_at(&self, position: Rational) -> &Segment {
        let i = self.segments.partition_point(|s| s.start <= position);
        &self.segments[i.max(1) - 1]
    }

    /// Seconds at `position` (whole notes from the performance start; negative positions,
    /// such as a count-in, use the first tempo).
    pub fn seconds(&self, position: Rational) -> f64 {
        let s = self.segment_at(position);
        s.seconds + s.seconds_at((position - s.start).to_f64())
    }

    /// The position in whole notes at `seconds`, as a float (for the cursor).
    pub fn position(&self, seconds: f64) -> f64 {
        let i = self.segments.partition_point(|s| s.seconds <= seconds);
        let s = &self.segments[i.max(1) - 1];
        s.start.to_f64() + s.position_at(seconds - s.seconds)
    }

    /// Quarter notes per minute at `seconds` as they sound (see [`TempoMap::qpm`]).
    pub fn qpm_at_seconds(&self, seconds: f64) -> f64 {
        let i = self.segments.partition_point(|s| s.seconds <= seconds);
        let s = &self.segments[i.max(1) - 1];
        s.written_qpm_at(s.position_at((seconds - s.seconds).max(0.0))) / s.stretch
    }

    /// Quarter notes per minute at `position` as written, whether or not a fermata holds the
    /// music there.
    pub fn written_qpm(&self, position: Rational) -> f64 {
        let s = self.segment_at(position);
        s.written_qpm_at((position - s.start).to_f64())
    }

    /// Quarter notes per minute at `position` as they sound: under a fermata fewer than
    /// written.
    pub fn qpm(&self, position: Rational) -> f64 {
        let s = self.segment_at(position);
        let stretch = if position < s.start { 1.0 } else { s.stretch };
        self.written_qpm(position) / stretch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(position: Rational, qpm: f64, ramp: bool) -> TempoPoint {
        TempoPoint {
            position,
            qpm,
            ramp,
        }
    }

    #[test]
    fn default_tempo_is_120() {
        let map = TempoMap::new(&[]);
        // A whole note at 120 quarters per minute lasts two seconds.
        assert!((map.seconds(Rational::ONE) - 2.0).abs() < 1e-12);
        assert!((map.position(3.0) - 1.5).abs() < 1e-12);
    }

    #[test]
    fn constant_changes() {
        let map = TempoMap::new(&[
            point(Rational::integer(2), 60.0, false),
            point(Rational::ZERO, 120.0, false),
        ]);
        assert!((map.seconds(Rational::integer(2)) - 4.0).abs() < 1e-12);
        // One whole note at 60 lasts four seconds.
        assert!((map.seconds(Rational::integer(3)) - 8.0).abs() < 1e-12);
        assert!((map.position(6.0) - 2.5).abs() < 1e-12);
        assert_eq!(map.qpm(Rational::new(5, 2)), 60.0);
    }

    #[test]
    fn first_point_tempo_applies_before_it() {
        let map = TempoMap::new(&[point(Rational::ONE, 60.0, false)]);
        assert!((map.seconds(Rational::ONE) - 4.0).abs() < 1e-12);
    }

    #[test]
    fn ramp_matches_numeric_integral_and_inverts() {
        let map = TempoMap::new(&[
            point(Rational::ZERO, 60.0, true),
            point(Rational::integer(4), 180.0, false),
        ]);
        // Midpoint sum of 240 / qpm over the ramp.
        let steps = 100_000;
        let dx = 4.0 / steps as f64;
        let numeric: f64 = (0..steps)
            .map(|k| {
                let x = (k as f64 + 0.5) * dx;
                240.0 / (60.0 + 30.0 * x) * dx
            })
            .sum();
        let exact = map.seconds(Rational::integer(4));
        assert!((exact - numeric).abs() < 1e-6, "{exact} vs {numeric}");
        assert!((map.qpm(Rational::integer(2)) - 120.0).abs() < 1e-9);
        for x in [0.3, 1.0, 2.7, 4.0, 5.5] {
            let pos = Rational::new((x * 10.0) as i64, 10);
            let t = map.seconds(pos);
            assert!((map.position(t) - pos.to_f64()).abs() < 1e-9);
        }
        // After the ramp the tempo stays at 180.
        let after = map.seconds(Rational::integer(5)) - map.seconds(Rational::integer(4));
        assert!((after - 240.0 / 180.0).abs() < 1e-9);
    }

    #[test]
    fn a_hold_splits_a_segment_only_where_it_begins_or_ends_inside() {
        let map = TempoMap::new(&[
            point(Rational::ZERO, 120.0, false),
            point(Rational::integer(2), 60.0, false),
        ]);
        let hold = |start, end| Held {
            start,
            end,
            stretch: 2.0,
        };
        let starts = |map: &TempoMap| map.segments.iter().map(|s| s.start).collect::<Vec<_>>();
        let (one, two, half) = (Rational::ONE, Rational::integer(2), Rational::new(1, 2));
        let held = map.clone().held(&[hold(Rational::ZERO, one)]);
        assert_eq!(starts(&held), [Rational::ZERO, one, two]);
        let held = map.clone().held(&[hold(half, one)]);
        assert_eq!(starts(&held), [Rational::ZERO, half, one, two]);
        let held = map.held(&[hold(one, two)]);
        assert_eq!(starts(&held), [Rational::ZERO, one, two]);
    }

    #[test]
    fn last_ramp_has_nothing_to_ramp_to() {
        let map = TempoMap::new(&[point(Rational::ZERO, 100.0, true)]);
        assert!((map.seconds(Rational::ONE) - 2.4).abs() < 1e-12);
    }
}

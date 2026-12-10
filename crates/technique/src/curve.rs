// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Continuous per-note curves (plan §12.2): how a note's pitch and loudness change while it
//! sounds. Bends, whammy bar, slides, vibrato and fades are all turned into one
//! [`NoteCurve`] per note, which the player samples into pitch-bend and expression events.

/// Vibrato as a finger plays it: ±¼ semitone at 5.5 Hz, setting in after a short delay.
pub const VIBRATO_DEPTH: f64 = 0.25;
pub const VIBRATO_RATE: f64 = 5.5;
const VIBRATO_DELAY: f64 = 0.15;
const VIBRATO_RAMP: f64 = 0.2;

/// Vibrato on a note, in seconds from the note's start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vibrato {
    /// When the vibrato starts (its delay counts from here); may be before the note when
    /// the curve belongs to a later part of a trill or tremolo.
    pub start: f64,
    /// When it stops.
    pub until: f64,
}

/// A note's pitch and volume over time. Points are (seconds from the note's start, value),
/// linear in between, holding the first value before and the last after.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoteCurve {
    /// Semitones above the note's key. Empty: the key.
    pub pitch: Vec<(f64, f64)>,
    /// Factor on the note's loudness, 0–1. Empty: 1.
    pub volume: Vec<(f64, f64)>,
    pub vibrato: Option<Vibrato>,
}

/// The value of piecewise-linear `points` at `t`.
pub fn eval(points: &[(f64, f64)], t: f64) -> f64 {
    let Some(&(t0, v0)) = points.first() else {
        return 0.0;
    };
    if t <= t0 {
        return v0;
    }
    let i = points.partition_point(|p| p.0 <= t);
    let Some(&(t1, v1)) = points.get(i) else {
        return points.last().map_or(v0, |p| p.1);
    };
    let (ta, va) = points[i - 1];
    if t1 <= ta {
        return v1;
    }
    va + (v1 - va) * (t - ta) / (t1 - ta)
}

/// Makes the times of `points` strictly rising, so a jump becomes a very steep ramp.
pub fn strictly_rising(points: &mut [(f64, f64)]) {
    for i in 1..points.len() {
        if points[i].0 <= points[i - 1].0 {
            points[i].0 = points[i - 1].0 + 1e-3;
        }
    }
}

/// Combines piecewise-linear functions, each held at its ends, at all their breakpoints.
/// Empty parts are skipped; `None` if all are.
pub fn combine(parts: &[Vec<(f64, f64)>], op: impl Fn(f64, f64) -> f64) -> Option<Vec<(f64, f64)>> {
    let parts: Vec<&Vec<(f64, f64)>> = parts.iter().filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return None;
    }
    let mut times: Vec<f64> = parts.iter().flat_map(|p| p.iter().map(|q| q.0)).collect();
    times.sort_by(f64::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let first = parts[0];
    Some(
        times
            .into_iter()
            .map(|t| {
                let v = parts[1..]
                    .iter()
                    .fold(eval(first, t), |acc, p| op(acc, eval(p, t)));
                (t, v)
            })
            .collect(),
    )
}

impl NoteCurve {
    /// Whether the curve changes nothing.
    pub fn is_empty(&self) -> bool {
        self.pitch.is_empty() && self.volume.is_empty() && self.vibrato.is_none()
    }

    /// Whether the pitch moves at all (bend, slide or vibrato).
    pub fn bends(&self) -> bool {
        !self.pitch.is_empty() || self.vibrato.is_some()
    }

    /// Whether the volume changes.
    pub fn fades(&self) -> bool {
        !self.volume.is_empty()
    }

    /// Semitones above the note's key at `t` seconds after its start, vibrato included.
    pub fn pitch_at(&self, t: f64) -> f64 {
        let base = if self.pitch.is_empty() {
            0.0
        } else {
            eval(&self.pitch, t)
        };
        base + self.vibrato.map_or(0.0, |v| {
            if t >= v.until {
                return 0.0;
            }
            let since = t - v.start - VIBRATO_DELAY;
            if since <= 0.0 {
                return 0.0;
            }
            let ramp = (since / VIBRATO_RAMP).min(1.0);
            VIBRATO_DEPTH * ramp * (std::f64::consts::TAU * VIBRATO_RATE * since).sin()
        })
    }

    /// The loudness factor at `t`.
    pub fn volume_at(&self, t: f64) -> f64 {
        if self.volume.is_empty() {
            1.0
        } else {
            eval(&self.volume, t).clamp(0.0, 1.0)
        }
    }

    /// The same curve for a part of the note that starts `dt` seconds later (one note of a
    /// trill or of tremolo picking): times count from there.
    pub fn shifted(&self, dt: f64) -> NoteCurve {
        let shift = |points: &[(f64, f64)]| -> Vec<(f64, f64)> {
            if points.is_empty() || dt <= 0.0 {
                return points.to_vec();
            }
            let mut out = vec![(0.0, eval(points, dt))];
            out.extend(points.iter().filter(|p| p.0 > dt).map(|p| (p.0 - dt, p.1)));
            out
        };
        NoteCurve {
            pitch: shift(&self.pitch),
            volume: shift(&self.volume),
            vibrato: self.vibrato.map(|v| Vibrato {
                start: v.start - dt,
                until: v.until - dt,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_between_points_and_held_outside() {
        let p = [(0.0, 0.0), (1.0, 2.0)];
        assert_eq!(eval(&p, -1.0), 0.0);
        assert_eq!(eval(&p, 0.5), 1.0);
        assert_eq!(eval(&p, 3.0), 2.0);
    }

    #[test]
    fn shifting_keeps_the_value_at_the_cut() {
        let c = NoteCurve {
            pitch: vec![(0.0, 0.0), (1.0, 2.0)],
            ..NoteCurve::default()
        };
        let s = c.shifted(0.5);
        assert!((s.pitch_at(0.0) - 1.0).abs() < 1e-9);
        assert!((s.pitch_at(0.5) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn vibrato_is_silent_during_its_delay_and_then_swings() {
        let c = NoteCurve {
            vibrato: Some(Vibrato {
                start: 0.0,
                until: 2.0,
            }),
            ..NoteCurve::default()
        };
        assert_eq!(c.pitch_at(0.1), 0.0);
        let peak = (0..200)
            .map(|i| c.pitch_at(0.5 + f64::from(i) * 0.005).abs())
            .fold(0.0, f64::max);
        assert!(peak > 0.2 && peak <= VIBRATO_DEPTH + 1e-9, "{peak}");
        assert_eq!(c.pitch_at(2.5), 0.0);
    }
}

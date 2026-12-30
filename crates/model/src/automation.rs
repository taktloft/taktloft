// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Automation lanes (plan §5.3, ADR 0008): breakpoints that change a track's volume or pan,
//! or the master volume, while the song plays.
//!
//! A lane belongs to one [`AutomationTarget`]; its points sit at a place in the song (master
//! bar and offset, like tempo changes and sections) and each says which curve leads from it to
//! the next point. The tempo is not a lane here: it stays in [`crate::Score::tempo_changes`]
//! because the tempo map is only exact in closed form for steps and linear ramps (plan §10.2).

use timing::Rational;

use crate::Id;

/// What a lane changes. New targets (plugin parameters) are added at the end; the codec stores
/// them by position, so never reorder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AutomationTarget {
    /// The master volume, in dB.
    MasterVolume,
    /// A track's volume, in dB, added to the fader's.
    TrackVolume(Id),
    /// A track's pan, -1.0 (left) to 1.0 (right), replacing the fader's while it plays.
    TrackPan(Id),
    /// Per-articulation drum fader trim in dB, before the kit sum.
    DrumVolume(Id, u8),
}

/// Lowest volume a lane can hold; at this value (and below) the channel is silent.
pub const VOLUME_MIN_DB: f32 = -100.0;
/// Highest volume a lane can hold.
pub const VOLUME_MAX_DB: f32 = 10.0;

impl AutomationTarget {
    /// The track a lane belongs to; `None` for the master.
    pub fn track(&self) -> Option<Id> {
        match self {
            AutomationTarget::MasterVolume => None,
            AutomationTarget::TrackVolume(track)
            | AutomationTarget::TrackPan(track)
            | AutomationTarget::DrumVolume(track, _) => Some(*track),
        }
    }

    /// Whether the value is a volume in dB (else a pan).
    pub fn is_volume(&self) -> bool {
        !matches!(self, AutomationTarget::TrackPan(_))
    }

    /// The smallest and largest value a point can have.
    pub fn range(&self) -> (f32, f32) {
        if self.is_volume() {
            (VOLUME_MIN_DB, VOLUME_MAX_DB)
        } else {
            (-1.0, 1.0)
        }
    }

    /// The value that changes nothing: 0 dB, or a pan in the middle.
    pub fn neutral(&self) -> f32 {
        0.0
    }

    /// Whether `value` is a number a point may hold.
    pub fn accepts(&self, value: f32) -> bool {
        let (low, high) = self.range();
        value.is_finite() && (low..=high).contains(&value)
    }
}

/// Where Guitar Pro's fader is at unity gain: 13 of 16, 0.8.
const GP_UNITY: f32 = 0.8;

/// Decibels of a Guitar Pro fader position (0.0-1.0): the square-law taper of a MIDI volume
/// controller, 0 dB at 0.8, held to the range of a volume (`VOLUME_MIN_DB` to
/// `VOLUME_MAX_DB`). Unverified: Guitar Pro doesn't document its taper. Importers and the
/// player share it (knowledge/gp-rse-sound.md, "Mixer start values").
pub fn db_from_gp_fader(fader: f32) -> f32 {
    if fader.is_nan() || fader <= 0.0 {
        return VOLUME_MIN_DB;
    }
    (40.0 * (fader / GP_UNITY).log10()).clamp(VOLUME_MIN_DB, VOLUME_MAX_DB)
}

/// The way back of [`db_from_gp_fader`]: where Guitar Pro's fader is for a volume, to six
/// decimals. Its end, 1.0, is almost 4 dB.
pub fn gp_fader_from_db(db: f32) -> f32 {
    if db.is_nan() || db <= VOLUME_MIN_DB {
        return 0.0;
    }
    let fader = f64::from(GP_UNITY) * 10f64.powf(f64::from(db) / 40.0);
    ((fader * 1e6).round() / 1e6).min(1.0) as f32
}

/// The curve from a point to the next one.
///
/// With `u` running from 0 at the point to 1 at the next point (in musical time; ADR 0008
/// says how playback keeps it so across tempo changes), the value is
/// `from + (to - from) * ease(u)` in the lane's own unit (dB for volumes). The last point's
/// shape has no effect: its value holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CurveShape {
    /// Holds this point's value until the next point, then jumps: `ease(u) = 0` for `u < 1`.
    Step,
    /// `ease(u) = u`. For a volume lane this is a constant number of dB per second, i.e. an
    /// exponential fade of the amplitude, which sounds even.
    Linear,
    /// Slow start, fast end: `ease(u) = (e^(4u) - 1) / (e^4 - 1)`. At the middle it has
    /// travelled 11.9 % of the way.
    Exponential,
    /// Smooth start and end: smoothstep, `ease(u) = 3u^2 - 2u^3`; half way at the middle.
    SCurve,
}

/// How steep [`CurveShape::Exponential`] is: `ease(u) = (e^(k u) - 1) / (e^k - 1)`.
pub const EXPONENTIAL_STEEPNESS: f64 = 4.0;

impl CurveShape {
    /// Every shape with its name (for tools and the JSON API), in the order the codec stores
    /// them.
    pub const ALL: [(&'static str, CurveShape); 4] = [
        ("step", CurveShape::Step),
        ("linear", CurveShape::Linear),
        ("exponential", CurveShape::Exponential),
        ("sCurve", CurveShape::SCurve),
    ];

    pub fn name(&self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, shape)| shape == self)
            .map_or("linear", |(name, _)| name)
    }

    pub fn from_name(name: &str) -> Option<CurveShape> {
        Self::ALL
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, shape)| *shape)
    }

    /// How far along the way from one value to the next a point in time is: 0 to 1 for `u`
    /// from 0 to 1 (`u` is clamped).
    pub fn ease(&self, u: f64) -> f64 {
        let u = u.clamp(0.0, 1.0);
        match self {
            CurveShape::Step => {
                if u >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            CurveShape::Linear => u,
            CurveShape::Exponential => {
                let k = EXPONENTIAL_STEEPNESS;
                ((k * u).exp() - 1.0) / (k.exp() - 1.0)
            }
            CurveShape::SCurve => u * u * (3.0 - 2.0 * u),
        }
    }

    /// The value `u` of the way from `from` to `to`.
    pub fn interpolate(&self, from: f32, to: f32, u: f64) -> f32 {
        (f64::from(from) + (f64::from(to) - f64::from(from)) * self.ease(u)) as f32
    }
}

/// One breakpoint of a lane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutomationPoint {
    pub id: Id,
    /// Index into [`crate::Score::master_bars`].
    pub bar: usize,
    /// Where in the bar, from the bar start, in whole notes.
    pub offset: Rational,
    /// dB for volumes, -1.0 to 1.0 for pans.
    pub value: f32,
    /// The curve from this point to the next one.
    pub shape: CurveShape,
}

/// The breakpoints of one target. One lane per target.
#[derive(Clone, Debug, PartialEq)]
pub struct AutomationLane {
    pub id: Id,
    pub target: AutomationTarget,
    /// Ordered by position (bar, offset, then ID).
    pub points: Vec<AutomationPoint>,
}

impl AutomationLane {
    /// Puts the points in order: by position, at the same position by ID.
    pub fn sort(&mut self) {
        self.points.sort_by_key(|p| (p.bar, p.offset, p.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_starts_at_zero_and_ends_at_one() {
        for (_, shape) in CurveShape::ALL {
            assert_eq!(shape.ease(1.0), 1.0, "{shape:?}");
            assert_eq!(shape.ease(0.0), 0.0, "{shape:?}");
            assert_eq!(shape.ease(-3.0), 0.0, "{shape:?}");
            assert_eq!(shape.ease(7.0), 1.0, "{shape:?}");
        }
    }

    #[test]
    fn a_gp_fader_comes_back_from_its_decibels() {
        assert_eq!(gp_fader_from_db(0.0), 0.8);
        assert_eq!(gp_fader_from_db(-10.0), 0.449_873);
        assert_eq!(gp_fader_from_db(6.0), 1.0);
        assert_eq!(gp_fader_from_db(-59.9), 0.025_444);
        for silent in [VOLUME_MIN_DB, VOLUME_MIN_DB - 1.0, f32::NAN] {
            assert_eq!(gp_fader_from_db(silent), 0.0);
        }
        for hundredth in 10u8..=100 {
            let fader = f32::from(hundredth) / 100.0;
            assert_eq!(gp_fader_from_db(db_from_gp_fader(fader)), fader);
        }
    }

    #[test]
    fn the_formulas_give_these_values() {
        assert_eq!(CurveShape::Step.ease(0.999), 0.0);
        assert_eq!(CurveShape::Linear.ease(0.25), 0.25);
        // 3 * 0.25^2 - 2 * 0.25^3
        assert_eq!(CurveShape::SCurve.ease(0.25), 0.15625);
        assert_eq!(CurveShape::SCurve.ease(0.5), 0.5);
        // 1 / (1 + e^2)
        let middle = 1.0 / (1.0 + 2.0f64.exp());
        assert!((CurveShape::Exponential.ease(0.5) - middle).abs() < 1e-12);
        assert!((middle - 0.1192).abs() < 1e-4);
        // Slow start: below the straight line everywhere inside.
        assert!(CurveShape::Exponential.ease(0.9) < 0.9);
    }

    #[test]
    fn interpolation_works_in_the_lanes_own_unit() {
        // A fade from 0 dB to -60 dB: half way is -30 dB (not half the amplitude).
        assert_eq!(CurveShape::Linear.interpolate(0.0, -60.0, 0.5), -30.0);
        assert_eq!(CurveShape::Step.interpolate(-6.0, 0.0, 0.5), -6.0);
        assert_eq!(CurveShape::SCurve.interpolate(-1.0, 1.0, 0.5), 0.0);
    }

    #[test]
    fn names_round_trip() {
        for (name, shape) in CurveShape::ALL {
            assert_eq!(CurveShape::from_name(name), Some(shape));
            assert_eq!(shape.name(), name);
        }
        assert_eq!(CurveShape::from_name("wobble"), None);
    }

    #[test]
    fn targets_know_their_range() {
        let track = Id {
            origin: 1,
            counter: 2,
        };
        assert!(AutomationTarget::MasterVolume.accepts(10.0));
        assert!(!AutomationTarget::MasterVolume.accepts(10.1));
        assert!(AutomationTarget::TrackVolume(track).accepts(-60.0));
        assert!(!AutomationTarget::TrackVolume(track).accepts(f32::NAN));
        assert!(AutomationTarget::TrackPan(track).accepts(-1.0));
        assert!(!AutomationTarget::TrackPan(track).accepts(1.5));
        assert_eq!(AutomationTarget::TrackPan(track).track(), Some(track));
        assert_eq!(AutomationTarget::MasterVolume.track(), None);
    }
}

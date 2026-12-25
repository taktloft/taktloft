// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bend and whammy-bar presets: the common shapes the inspector offers, as the curves Guitar
//! Pro stores (four points, values 100 = a whole tone), and the other way round: which preset
//! a curve is (or that it is a custom one, e.g. imported).

use model::Bend;
use serde::Deserialize;
use ts_rs::TS;

use crate::api::{CurvePoint, CurvePreset};

/// The amounts of a bend, in hundredths of a whole tone: ¼, ½, 1, 1½, 2 and 3 tones.
pub const BEND_AMOUNTS: [u32; 6] = [25, 50, 100, 150, 200, 300];
/// The amounts of the whammy bar's presets: ¼ to 2½ tones.
pub const WHAMMY_AMOUNTS: [u32; 6] = [25, 50, 100, 150, 200, 250];

/// The bend presets (also the UI's list, through `crate::typescript`).
pub const BEND_KINDS: [&str; 5] = [
    "bend",
    "bendRelease",
    "preBend",
    "preBendRelease",
    "release",
];
/// The whammy-bar presets.
pub const WHAMMY_KINDS: [&str; 4] = ["dive", "dip", "hold", "release"];

/// A preset as the API names it.
#[derive(Clone, Debug, Deserialize, TS)]
pub struct PresetJson {
    pub kind: String,
    /// Hundredths of a whole tone (the size, positive also for the whammy bar's dives).
    pub amount: u32,
}

fn point(offset: f32, value: f32) -> (f32, f32) {
    (offset, value)
}

/// The curve of bend preset `kind` of `amount`, `None` if either is not one.
pub fn bend_preset(kind: &str, amount: u32) -> Option<Bend> {
    if !BEND_AMOUNTS.contains(&amount) {
        return None;
    }
    let a = amount as f32;
    // origin, the middle point (twice) and the destination. Offsets are percent of the note.
    let (origin, middle1, middle2, destination) = match kind {
        // Up, reached at 30 %, held.
        "bend" => (
            point(0.0, 0.0),
            point(30.0, a),
            point(30.0, a),
            point(60.0, a),
        ),
        // Up, held, back down at the end.
        "bendRelease" => (
            point(0.0, 0.0),
            point(30.0, a),
            point(60.0, a),
            point(100.0, 0.0),
        ),
        // Already bent when the note is struck, held.
        "preBend" => (
            point(0.0, a),
            point(50.0, a),
            point(50.0, a),
            point(100.0, a),
        ),
        // Struck bent, held, then let down.
        "preBendRelease" => (
            point(0.0, a),
            point(50.0, a),
            point(50.0, a),
            point(100.0, 0.0),
        ),
        // Struck bent and let down at once.
        "release" => (
            point(0.0, a),
            point(30.0, 0.0),
            point(30.0, 0.0),
            point(60.0, 0.0),
        ),
        _ => return None,
    };
    Some(Bend {
        origin,
        middle1,
        middle2,
        destination,
    })
}

/// The curve of whammy preset `kind` of `amount`: dives and dips go down.
pub fn whammy_preset(kind: &str, amount: u32) -> Option<Bend> {
    if !WHAMMY_AMOUNTS.contains(&amount) {
        return None;
    }
    let a = amount as f32;
    let (origin, middle1, middle2, destination) = match kind {
        // Down to the amount by the end of the beat.
        "dive" => (
            point(0.0, 0.0),
            point(50.0, -a / 2.0),
            point(50.0, -a / 2.0),
            point(100.0, -a),
        ),
        // Down and back to rest.
        "dip" => (
            point(0.0, 0.0),
            point(50.0, -a),
            point(50.0, -a),
            point(100.0, 0.0),
        ),
        // Held down.
        "hold" => (
            point(0.0, -a),
            point(50.0, -a),
            point(50.0, -a),
            point(100.0, -a),
        ),
        // From down back up to rest.
        "release" => (
            point(0.0, -a),
            point(50.0, -a / 2.0),
            point(50.0, -a / 2.0),
            point(100.0, 0.0),
        ),
        _ => return None,
    };
    Some(Bend {
        origin,
        middle1,
        middle2,
        destination,
    })
}

/// A curve's values rounded to quarter tones.
fn values(bend: &Bend) -> [i32; 4] {
    [bend.origin, bend.middle1, bend.middle2, bend.destination]
        .map(|(_, v)| ((v / 25.0).round() as i32) * 25)
}

/// Which bend preset `bend` is, by the shape of its values (how long a bend takes doesn't
/// matter): `None` for a custom curve.
pub fn bend_kind(bend: &Bend) -> Option<(&'static str, u32)> {
    let v = values(bend);
    let mut shape: Vec<i32> = Vec::with_capacity(4);
    for x in v {
        if shape.last() != Some(&x) {
            shape.push(x);
        }
    }
    let amount = |a: i32| u32::try_from(a).ok().filter(|a| BEND_AMOUNTS.contains(a));
    match shape[..] {
        [0, a] if a > 0 => amount(a).map(|a| ("bend", a)),
        [0, a, 0] if a > 0 => amount(a).map(|a| ("bendRelease", a)),
        [a] if a > 0 => amount(a).map(|a| ("preBend", a)),
        // Held at the amount first, or let down at once.
        [a, 0] if a > 0 && v[1] == a => amount(a).map(|a| ("preBendRelease", a)),
        [a, 0] if a > 0 => amount(a).map(|a| ("release", a)),
        _ => None,
    }
}

/// Which whammy preset `bend` is: `None` for a custom curve.
pub fn whammy_kind(bend: &Bend) -> Option<(&'static str, u32)> {
    let v = values(bend);
    let (first, last) = (v[0], v[3]);
    let deepest = v.into_iter().min().unwrap_or(0);
    let amount = u32::try_from(-deepest)
        .ok()
        .filter(|a| WHAMMY_AMOUNTS.contains(a))?;
    if v.iter().any(|&x| x > 0) || deepest >= 0 {
        return None;
    }
    if first == 0 && last == deepest {
        Some(("dive", amount))
    } else if first == 0 && last == 0 {
        Some(("dip", amount))
    } else if first == deepest && last == deepest {
        Some(("hold", amount))
    } else if first == deepest && last == 0 {
        Some(("release", amount))
    } else {
        None
    }
}

/// A curve for the inspector: `null` for none, else its preset and amount, or `custom`.
pub fn preset_json(
    curve: Option<&Bend>,
    kind: fn(&Bend) -> Option<(&'static str, u32)>,
) -> Option<CurvePreset> {
    curve.map(|b| match kind(b) {
        Some((kind, amount)) => CurvePreset::Preset { kind, amount },
        None => CurvePreset::Custom { kind: "custom" },
    })
}

/// The most points a curve holds: Guitar Pro's origin, two middle points and destination.
pub const MAX_CURVE_POINTS: usize = 4;
/// The highest bend, in hundredths of a whole tone (3 tones, as in Guitar Pro).
pub const MAX_BEND: f32 = 300.0;
/// How far the whammy bar goes either way, in hundredths of a whole tone.
pub const MAX_WHAMMY: f32 = 400.0;

/// A curve's points as the bend editor shows them: (percent of the note, hundredths of a
/// whole tone), rising, without repeats ([`Bend::points`]).
pub fn curve_points(curve: &Bend) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(MAX_CURVE_POINTS);
    for p in curve.points() {
        if out.last().is_none_or(|last| p.0 > last.0) {
            out.push(p);
        }
    }
    out
}

/// The points as JSON: `[[offset, value], …]`, rounded to hundredths.
pub fn points_json(curve: Option<&Bend>) -> Option<Vec<CurvePoint>> {
    let round = |x: f32| (f64::from(x) * 100.0).round() / 100.0;
    curve.map(|c| {
        curve_points(c)
            .into_iter()
            .map(|(o, v)| [round(o), round(v)])
            .collect()
    })
}

/// The curve through `points` (percent of the note, hundredths of a whole tone): two to
/// [`MAX_CURVE_POINTS`] points with rising offsets from 0 to 100 and values from `low` to
/// `high`. A curve of two or three points keeps its middle points on the others, so
/// [`curve_points`] gives the same points back.
pub fn curve_from_points(points: &[[f32; 2]], low: f32, high: f32) -> Result<Bend, String> {
    if !(2..=MAX_CURVE_POINTS).contains(&points.len()) {
        return Err(format!(
            "a curve has 2 to {MAX_CURVE_POINTS} points, not {}",
            points.len()
        ));
    }
    for (i, &[offset, value]) in points.iter().enumerate() {
        if !(0.0..=100.0).contains(&offset) || !(low..=high).contains(&value) {
            return Err(format!("point {i} out of range: {offset} {value}"));
        }
        if i > 0 && offset < points[i - 1][0] + 1.0 {
            return Err(format!(
                "point {i} must come at least 1 % after the one before"
            ));
        }
    }
    let p = |i: usize| (points[i][0], points[i][1]);
    let last = points.len() - 1;
    let (middle1, middle2) = if points.len() == MAX_CURVE_POINTS {
        (p(1), p(2))
    } else {
        (p(1), p(1))
    };
    Ok(Bend {
        origin: p(0),
        middle1,
        middle2,
        destination: p(last),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_is_recognised() {
        for kind in BEND_KINDS {
            for amount in BEND_AMOUNTS {
                let bend = bend_preset(kind, amount).unwrap();
                assert_eq!(bend_kind(&bend), Some((kind, amount)), "{kind} {amount}");
            }
        }
        for kind in WHAMMY_KINDS {
            for amount in WHAMMY_AMOUNTS {
                let bend = whammy_preset(kind, amount).unwrap();
                assert_eq!(whammy_kind(&bend), Some((kind, amount)), "{kind} {amount}");
            }
        }
    }

    #[test]
    fn the_full_bend_of_the_b_key_is_the_bend_preset() {
        // What the palette's B key writes.
        let full = Bend {
            origin: (0.0, 0.0),
            middle1: (30.0, 100.0),
            middle2: (30.0, 100.0),
            destination: (60.0, 100.0),
        };
        assert_eq!(bend_kind(&full), Some(("bend", 100)));
        assert_eq!(bend_preset("bend", 100), Some(full));
    }

    #[test]
    fn odd_curves_are_custom_and_bad_requests_are_none() {
        let odd = Bend {
            origin: (0.0, 0.0),
            middle1: (30.0, 75.0),
            middle2: (30.0, 75.0),
            destination: (60.0, 75.0),
        };
        assert_eq!(bend_kind(&odd), None);
        assert_eq!(bend_preset("bend", 75), None);
        assert_eq!(bend_preset("wobble", 100), None);
        assert_eq!(whammy_preset("dive", 75), None);
    }

    #[test]
    fn presets_draw_as_their_arrows() {
        // The layout reads the same points (`layout::notation::bend_shape`).
        let shape =
            |kind: &str| layout::notation::bend_shape(&bend_preset(kind, 100).unwrap()).unwrap();
        assert_eq!((shape("bend").start, shape("bend").steps), (0, vec![100]));
        assert_eq!(shape("bendRelease").steps, vec![100, 0]);
        assert_eq!(
            (shape("preBend").start, shape("preBend").steps),
            (100, vec![])
        );
        assert_eq!(shape("preBendRelease").start, 100);
        assert_eq!(shape("preBendRelease").steps, vec![0]);
        assert_eq!(shape("release").start, 100);
    }

    #[test]
    fn curves_round_trip_through_their_points() {
        for points in [
            vec![[0.0, 0.0], [50.0, 100.0]],
            vec![[0.0, 100.0], [100.0, 0.0]],
            vec![[0.0, 0.0], [25.0, 150.0], [75.0, 150.0]],
            // Bend, release and bend again: the middle points differ.
            vec![[0.0, 0.0], [25.0, 100.0], [50.0, 0.0], [75.0, 100.0]],
        ] {
            let curve = curve_from_points(&points, 0.0, MAX_BEND).unwrap();
            let back: Vec<[f32; 2]> = curve_points(&curve)
                .into_iter()
                .map(|(o, v)| [o, v])
                .collect();
            assert_eq!(back, points);
        }
        // Every preset reads back as the points it is made of.
        let bend = bend_preset("bend", 100).unwrap();
        assert_eq!(
            curve_points(&bend),
            vec![(0.0, 0.0), (30.0, 100.0), (60.0, 100.0)]
        );
        // Bend, release, bend draws three arrows.
        let brb = curve_from_points(
            &[[0.0, 0.0], [25.0, 100.0], [50.0, 0.0], [75.0, 100.0]],
            0.0,
            MAX_BEND,
        )
        .unwrap();
        assert_eq!(
            layout::notation::bend_shape(&brb).unwrap().steps,
            vec![100, 0, 100]
        );
    }

    #[test]
    fn bad_curves_are_refused() {
        let refused = |points: &[[f32; 2]]| curve_from_points(points, 0.0, MAX_BEND).is_err();
        assert!(refused(&[[0.0, 0.0]]));
        assert!(refused(&[
            [0.0, 0.0],
            [10.0, 0.0],
            [20.0, 0.0],
            [30.0, 0.0],
            [40.0, 0.0]
        ]));
        assert!(refused(&[[0.0, 0.0], [0.0, 100.0]]), "offsets must rise");
        assert!(refused(&[[0.0, 0.0], [50.0, 325.0]]), "more than 3 tones");
        assert!(
            refused(&[[0.0, 0.0], [50.0, -25.0]]),
            "a bend doesn't go down"
        );
        assert!(refused(&[[0.0, 0.0], [120.0, 100.0]]));
        assert!(curve_from_points(&[[0.0, 0.0], [50.0, -200.0]], -MAX_WHAMMY, MAX_WHAMMY).is_ok());
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bend and whammy-bar presets: the common shapes the inspector offers, as the curves Guitar
//! Pro stores (four points, values 100 = a whole tone), and the other way round: which preset
//! a curve is (or that it is a custom one, e.g. imported).

use model::Bend;
use serde::Deserialize;
use serde_json::{Value, json};

/// The amounts of a bend, in hundredths of a whole tone: ¼, ½, 1, 1½, 2 and 3 tones.
pub const BEND_AMOUNTS: [u32; 6] = [25, 50, 100, 150, 200, 300];
/// The amounts of the whammy bar's presets: ½ to 2½ tones.
pub const WHAMMY_AMOUNTS: [u32; 5] = [50, 100, 150, 200, 250];

#[cfg(test)]
pub const BEND_KINDS: [&str; 5] = [
    "bend",
    "bendRelease",
    "preBend",
    "preBendRelease",
    "release",
];
#[cfg(test)]
pub const WHAMMY_KINDS: [&str; 4] = ["dive", "dip", "hold", "release"];

/// A preset as the API names it.
#[derive(Clone, Debug, Deserialize)]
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
pub fn preset_json(curve: Option<&Bend>, kind: fn(&Bend) -> Option<(&'static str, u32)>) -> Value {
    match curve {
        None => Value::Null,
        Some(b) => match kind(b) {
            Some((kind, amount)) => json!({"kind": kind, "amount": amount}),
            None => json!({"kind": "custom"}),
        },
    }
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
        assert_eq!(whammy_preset("dive", 25), None);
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
}

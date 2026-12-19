// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Property tests (#636): the tempo map's conversions between musical time and seconds are
//! monotonic and invert each other, for any tempo changes, constant or ramped.

use playback::tempo::{TempoMap, TempoPoint};
use proptest::collection::vec;
use proptest::prelude::*;
use timing::Rational;

/// A tempo point on the first 16 bars of 4/4, at an eighth, 20 to 400 quarters per minute.
fn point() -> impl Strategy<Value = TempoPoint> {
    (0i64..128, 200u32..=4000, any::<bool>()).prop_map(|(eighths, tenths, ramp)| TempoPoint {
        position: Rational::new(eighths, 8),
        qpm: f64::from(tenths) / 10.0,
        ramp,
    })
}

/// A position from two bars before the start (a count-in) to past the last point, in
/// 1/96 whole notes (sixteenth-note triplets and 64ths fit).
fn position() -> impl Strategy<Value = Rational> {
    (-192i64..2400).prop_map(|k| Rational::new(k, 96))
}

/// Close enough for floats: the conversions go through logarithms and exponentials.
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * (1.0 + a.abs().max(b.abs()))
}

/// The example the properties found (#636): before a ramp that starts at 0, a count-in had no
/// time (not a number).
#[test]
fn a_count_in_before_a_ramp_has_the_first_tempo() {
    let point = |position, qpm, ramp| TempoPoint {
        position,
        qpm,
        ramp,
    };
    let map = TempoMap::new(&[
        point(Rational::ZERO, 60.0, true),
        point(Rational::integer(4), 180.0, false),
    ]);
    // A whole note at 60 lasts four seconds.
    assert!((map.seconds(Rational::integer(-1)) + 4.0).abs() < 1e-12);
    assert!((map.position(-2.0) + 0.5).abs() < 1e-12);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn later_positions_are_later_in_seconds(
        points in vec(point(), 0..=6),
        mut positions in vec(position(), 2..=8),
    ) {
        let map = TempoMap::new(&points);
        positions.sort();
        positions.dedup();
        for pair in positions.windows(2) {
            let (a, b) = (map.seconds(pair[0]), map.seconds(pair[1]));
            prop_assert!(a < b, "{} at {a} s, {} at {b} s", pair[0], pair[1]);
            prop_assert!(map.position(a) < map.position(b));
        }
    }

    #[test]
    fn seconds_and_positions_invert_each_other(
        points in vec(point(), 0..=6),
        position in position(),
        tenths in 0u32..6000,
    ) {
        let map = TempoMap::new(&points);
        let seconds = map.seconds(position);
        let back = map.position(seconds);
        prop_assert!(close(back, position.to_f64()), "{position} → {seconds} s → {back}");

        let seconds = f64::from(tenths) / 10.0;
        let position = map.position(seconds);
        let exact = Rational::new((position * 1e6).round() as i64, 1_000_000);
        let again = map.seconds(exact);
        // The rounding to a millionth of a whole note costs at most this much time.
        let slack = 240.0 / 20.0 * 1e-6;
        prop_assert!((again - seconds).abs() <= slack, "{seconds} s → {position} → {again} s");
    }
}

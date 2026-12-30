// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Property tests (#636): the tempo map's conversions between musical time and seconds are
//! monotonic and invert each other, for any tempo changes, constant or ramped.

use playback::tempo::{Held, TempoMap, TempoPoint};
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

/// Fermatas on the first bars, in order and without overlaps.
fn holds() -> impl Strategy<Value = Vec<Held>> {
    let hold = (0i64..24, 1i64..24, 2u32..=6);
    vec(hold, 0..=4).prop_map(|holds| {
        let mut at = 0;
        let place = |(gap, length, halves)| {
            let start = at + gap;
            at = start + length;
            Held {
                start: Rational::new(start, 24),
                end: Rational::new(at, 24),
                stretch: f64::from(halves) / 2.0,
            }
        };
        holds.into_iter().map(place).collect()
    })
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

/// The tempo under a fermata holds from its very first moment, and not before it; the property
/// below meets that position only now and then.
#[test]
fn a_fermata_slows_the_music_from_its_start() {
    let hold = Held {
        start: Rational::ZERO,
        end: Rational::ONE,
        stretch: 2.0,
    };
    let map = TempoMap::new(&[]).held(&[hold]);
    let qpm = [-1, 0, 1].map(|at| map.qpm(Rational::integer(at)));
    assert_eq!(qpm, [120.0, 60.0, 120.0]);
}

/// Plugins get the tempo of the moment (`qpm_at_seconds`): halfway up a ramp, and under a
/// fermata on it.
#[test]
fn the_tempo_of_a_moment_follows_ramps_and_fermatas() {
    let point = |position, qpm, ramp| TempoPoint {
        position: Rational::integer(position),
        qpm,
        ramp,
    };
    let hold = Held {
        start: Rational::integer(4),
        end: Rational::integer(5),
        stretch: 3.0,
    };
    let map = TempoMap::new(&[
        point(0, 120.0, false),
        point(2, 60.0, true),
        point(6, 180.0, false),
    ])
    .held(&[hold]);
    for (at, qpm) in [(1, 120.0), (3, 90.0), (4, 40.0), (5, 150.0), (7, 180.0)] {
        let found = map.qpm_at_seconds(map.seconds(Rational::integer(at)));
        assert!(close(found, qpm), "{found} instead of {qpm} at {at}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn later_positions_are_later_in_seconds(
        points in vec(point(), 0..=6),
        holds in holds(),
        mut positions in vec(position(), 2..=8),
    ) {
        let map = TempoMap::new(&points).held(&holds);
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
        holds in holds(),
        position in position(),
        tenths in 0u32..6000,
    ) {
        let map = TempoMap::new(&points).held(&holds);
        let seconds = map.seconds(position);
        let back = map.position(seconds);
        prop_assert!(close(back, position.to_f64()), "{position} → {seconds} s → {back}");

        let seconds = f64::from(tenths) / 10.0;
        let position = map.position(seconds);
        let exact = Rational::new((position * 1e6).round() as i64, 1_000_000);
        let again = map.seconds(exact);
        // The rounding to a millionth of a whole note costs at most this much time, at the
        // slowest tempo under the longest fermata.
        let slack = 240.0 / 20.0 * 3.0 * 1e-6;
        prop_assert!((again - seconds).abs() <= slack, "{seconds} s → {position} → {again} s");
    }

    /// The tempo of a moment is the tempo of the place the music is at then.
    #[test]
    fn a_moment_has_the_tempo_of_its_place(
        points in vec(point(), 0..=6),
        holds in holds(),
        position in (0i64..2400).prop_map(|k| Rational::new(k, 96)),
    ) {
        let map = TempoMap::new(&points).held(&holds);
        let found = map.qpm_at_seconds(map.seconds(position));
        prop_assert!(close(found, map.qpm(position)), "{found} at {position}");
    }

    /// A fermata adds its share of the time written under it, and moves what follows by that;
    /// the written tempo stays.
    #[test]
    fn a_fermata_adds_time_only_where_it_is(
        points in vec(point(), 0..=6),
        holds in holds(),
        position in position(),
    ) {
        let plain = TempoMap::new(&points);
        let map = plain.clone().held(&holds);
        let added: f64 = holds
            .iter()
            .filter(|h| h.start < position)
            .map(|h| {
                let written = plain.seconds(h.end.min(position)) - plain.seconds(h.start);
                (h.stretch - 1.0) * written
            })
            .sum();
        prop_assert!(close(map.seconds(position), plain.seconds(position) + added));
        prop_assert!(close(map.written_qpm(position), plain.qpm(position)));
        let inside = holds.iter().find(|h| h.start <= position && position < h.end);
        let stretch = inside.map_or(1.0, |h| h.stretch);
        prop_assert!(close(map.qpm(position) * stretch, plain.qpm(position)));
    }
}

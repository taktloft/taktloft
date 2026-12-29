// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Total-fit line breaking: what it prefers, its fixed points, and that breaking again after
//! an edit gives what a fresh start gives.

use proptest::collection::vec;
use proptest::prelude::*;

use super::*;

fn bar(width: f32) -> Part {
    Part {
        fixed: 1.0,
        elastic: width - 1.0,
        start: 0.0,
        rule: BreakRule::Free,
    }
}

fn bars(widths: &[f32]) -> Vec<Part> {
    widths.iter().map(|&w| bar(w)).collect()
}

fn lengths(parts: Vec<Part>, width: f32) -> Vec<usize> {
    let breaker = Breaker::new(parts, width, false);
    breaker.lines().iter().map(|line| line.len()).collect()
}

/// The badness of breaking into systems of these lengths.
fn cost(parts: &[Part], width: f32, lengths: &[usize]) -> i64 {
    let mut at = 0;
    let mut total = 0;
    for length in lengths {
        let line = &parts[at..at + length];
        at += length;
        let fixed = line[0].start + line.iter().map(|p| p.fixed).sum::<f32>();
        let elastic = line.iter().map(|p| p.elastic).sum();
        total += line_cost(fixed, elastic, width, at == parts.len());
    }
    assert_eq!(at, parts.len());
    total
}

#[test]
fn a_lonely_last_bar_gets_company_from_the_systems_before_it() {
    // Greedy: 5, 5, 1. The last bar would stand alone.
    assert_eq!(lengths(bars(&[20.0; 11]), 100.0), [4, 4, 3]);
    // A last system that is reasonably full stays: 5, 5, 4, not 5, 5, 5 with one missing.
    assert_eq!(lengths(bars(&[20.0; 14]), 100.0), [5, 5, 4]);
}

#[test]
fn a_loose_system_before_a_tight_one_is_evened_out() {
    // Greedy puts 50 + 30 + 15 in the first system and leaves 60 alone in the second (the 45
    // after it doesn't fit), stretched to 1.7 times its width.
    let parts = bars(&[50.0, 30.0, 15.0, 60.0, 45.0, 50.0]);
    let even = cost(&parts, 100.0, &[2, 2, 2]);
    assert!(even < cost(&parts, 100.0, &[3, 1, 2]));
    assert_eq!(lengths(parts, 100.0), [2, 2, 2]);
}

#[test]
fn an_edit_breaks_again_only_until_the_breaks_line_up() {
    // Bars of irregular widths, as in a song (a linear congruence, so always the same).
    let mut state = 1u32;
    let widths: Vec<f32> = (0..400)
        .map(|_| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            15.0 + (state >> 16) as f32 % 23.0
        })
        .collect();
    let mut parts = bars(&widths);
    let mut breaker = Breaker::new(parts.clone(), 120.0, false);
    // How many systems each of these edits changes.
    let mut counts = Vec::new();
    for at in (10..300).step_by(10) {
        parts[at] = bar(40.0);
        let before = breaker.lines();
        let stopped = breaker.update(at..at + 1, |k| parts[k]);
        assert!(
            stopped > at && stopped < at + 250,
            "bar {at}: went on to {stopped}"
        );
        let after = breaker.lines();
        counts.push(after.iter().filter(|l| !before.contains(l)).count());
        assert_eq!(
            breaker.lines(),
            Breaker::new(parts.clone(), 120.0, false).lines()
        );
    }
    counts.sort_unstable();
    assert!(
        counts[counts.len() / 3] == 0 && counts[counts.len() / 2] < 6,
        "{counts:?}"
    );
    // An edit that leaves the bar as wide as it was is over at once.
    assert!(breaker.update(200..201, |k| parts[k]) <= 202);
}

#[test]
fn the_best_way_is_found() {
    // Every way to break eight bars, tried by hand.
    let widths = [23.0, 41.0, 17.0, 30.0, 52.0, 12.0, 38.0, 25.0];
    let parts = bars(&widths);
    let best = (0u32..128)
        .map(|cuts| {
            let mut lengths = vec![1];
            for k in 0..7 {
                if cuts & 1 << k != 0 {
                    lengths.push(1);
                } else {
                    *lengths.last_mut().unwrap() += 1;
                }
            }
            cost(&parts, 100.0, &lengths)
        })
        .min()
        .unwrap();
    let found = lengths(parts.clone(), 100.0);
    assert_eq!(cost(&parts, 100.0, &found), best, "{found:?}");
}

#[test]
fn a_bar_wider_than_the_view_gets_a_system_of_its_own() {
    assert_eq!(
        lengths(bars(&[30.0, 30.0, 250.0, 30.0, 30.0]), 100.0),
        [2, 1, 2]
    );
    assert_eq!(lengths(bars(&[250.0]), 100.0), [1]);
    assert_eq!(lengths(Vec::new(), 100.0), [0usize; 0]);
}

#[test]
fn fixed_points_are_kept() {
    let mut parts = bars(&[20.0; 12]);
    parts[2].rule = BreakRule::Always;
    let lines = lengths(parts.clone(), 100.0);
    assert_eq!(lines[0], 2);
    // A bar kept with the one before it, though the system gets too wide.
    for part in &mut parts[3..9] {
        part.rule = BreakRule::Never;
    }
    let lines = lengths(parts, 100.0);
    assert_eq!(lines[..2], [2, 7]);
}

#[test]
fn a_number_of_bars_per_system_is_forced_breaks_with_none_in_between() {
    let mut parts = bars(&[20.0; 11]);
    for (k, part) in parts.iter_mut().enumerate() {
        part.rule = if k % 3 == 0 {
            BreakRule::Always
        } else {
            BreakRule::Never
        };
    }
    assert_eq!(lengths(parts, 100.0), [3, 3, 3, 2]);
}

#[test]
fn the_last_system_is_neither_stretched_nor_cramped() {
    let breaker = Breaker::new(bars(&[20.0; 14]), 100.0, false);
    let lines = breaker.lines();
    let (_, scale, width) = breaker.measure(lines.last().unwrap());
    assert!(scale <= MAX_SCALE_LAST && width <= 100.0);
    // The others fill the width.
    let (_, _, width) = breaker.measure(&lines[0]);
    assert!((width - 100.0).abs() < 0.01);
}

/// Bars so narrow that every system in between costs the same, however wide its start is: only
/// the last one, from the edited column on, shows the edit.
#[test]
fn an_edit_counts_for_every_system_it_is_in() {
    let narrow = Part {
        fixed: 0.5,
        ..Part::default()
    };
    let mut parts = vec![narrow; 4];
    let mut breaker = Breaker::new(parts.clone(), 60.0, false);
    parts[0].start = 2.0;
    breaker.update(0..1, |index| parts[index]);
    let costs = |b: &Breaker| -> Vec<i64> { b.nodes.iter().map(|n| n.cost).collect() };
    assert_eq!(costs(&breaker), costs(&Breaker::new(parts, 60.0, false)));
}

fn part() -> impl Strategy<Value = Part> {
    let rule = prop_oneof![
        12 => Just(BreakRule::Free),
        1 => Just(BreakRule::Always),
        1 => Just(BreakRule::Never),
    ];
    // Now and then a bar wider than the view, or one without any elastic space.
    let elastic = prop_oneof![1 => Just(0.0f32), 12 => 5.0f32..40.0, 1 => 80.0f32..150.0];
    (0.5f32..12.0, elastic, 0.0f32..9.0, rule).prop_map(|(fixed, elastic, start, rule)| Part {
        fixed,
        elastic,
        start,
        rule,
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, ..ProptestConfig::default() })]

    /// Breaking again after edits is the same as breaking the edited song from scratch: the
    /// systems, and all the totals behind them (the next edit goes on from those).
    #[test]
    fn breaking_again_agrees_with_a_fresh_start(
        song in vec(part(), 1..80),
        edits in vec((0usize..80, vec(part(), 1..5)), 1..6),
        width in 60.0f32..140.0,
    ) {
        let mut parts = song;
        let mut breaker = Breaker::new(parts.clone(), width, false);
        for (at, new) in edits {
            let start = at % parts.len();
            let end = (start + new.len()).min(parts.len());
            parts[start..end].copy_from_slice(&new[..end - start]);
            breaker.update(start..end, |index| parts[index]);
            let fresh = Breaker::new(parts.clone(), width, false);
            prop_assert_eq!(breaker.lines(), fresh.lines());
            for (j, (a, b)) in breaker.nodes.iter().zip(&fresh.nodes).enumerate() {
                prop_assert_eq!((a.cost, a.from), (b.cost, b.from), "boundary {}", j);
            }
        }
    }

    /// No system is wider than the view unless it has to be, and every column is in one.
    #[test]
    fn systems_fit_and_cover_the_song(song in vec(part(), 1..60), width in 60.0f32..140.0) {
        let breaker = Breaker::new(song.clone(), width, false);
        let mut at = 0;
        for line in breaker.lines() {
            prop_assert_eq!(line.start, at);
            at = line.end;
            let must = song[line.start + 1..line.end].iter().all(|p| p.rule == BreakRule::Never);
            let (_, scale, reached) = breaker.measure(&line);
            prop_assert!(scale >= 1.0);
            prop_assert!(reached <= width + 0.01 || must, "{:?} is {} wide", line, reached);
            for (k, p) in song.iter().enumerate().take(line.end).skip(line.start + 1) {
                prop_assert!(p.rule != BreakRule::Always, "column {} has to start a system", k);
            }
            prop_assert!(line.start == 0 || song[line.start].rule != BreakRule::Never);
        }
        prop_assert_eq!(at, song.len());
    }
}

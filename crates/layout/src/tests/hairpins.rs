// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hairpins (crescendo and decrescendo lines).

use super::dynamics::set_dynamics;
use super::*;

/// Gives beats `beats` of bar `bar` of the first staff a hairpin.
fn set_hairpin(
    score: &mut Score,
    bar: usize,
    beats: std::ops::Range<usize>,
    hairpin: Option<model::Hairpin>,
) {
    for beat in &mut score.tracks[0].staves[0].bars[bar].voices[0].beats[beats] {
        beat.marks.hairpin = hairpin;
    }
}

/// The hairpins' lines of a column (drawn 0.11 thick): pairs of (x1, half the opening at x1,
/// x2, half the opening at x2), from the two lines of each hairpin.
fn hairpin_parts(column: &crate::Column) -> Vec<(f32, f32, f32, f32)> {
    let lines: Vec<_> = column
        .display
        .quads
        .iter()
        .filter(|q| q.kind == quad_kind::LINE && (q.thickness - 0.11).abs() < 1e-4)
        .collect();
    assert_eq!(lines.len() % 2, 0, "two lines per hairpin");
    lines
        .chunks(2)
        .map(|pair| {
            let (upper, lower) = (pair[0], pair[1]);
            assert_eq!((upper.x1, upper.x2), (lower.x1, lower.x2));
            (
                upper.x1,
                (lower.y1 - upper.y1) / 2.0,
                upper.x2,
                (lower.y2 - upper.y2) / 2.0,
            )
        })
        .collect()
}

#[test]
fn a_crescendo_opens_from_its_first_beat_to_the_target_dynamic() {
    let mut score = guitar_score(1);
    set_hairpin(&mut score, 0, 0..2, Some(model::Hairpin::Crescendo));
    set_dynamics(
        &mut score,
        0,
        &[Dynamic::P, Dynamic::P, Dynamic::F, Dynamic::F],
    );
    let layout = all_columns(&score);
    let baseline = layout.lanes()[0].dynamics.expect("a dynamics lane");
    let column = layout.column(0).unwrap();
    let parts = hairpin_parts(column);
    assert_eq!(parts.len(), 1);
    let (x1, open1, x2, open2) = parts[0];
    assert!(
        open1.abs() < 1e-4 && (open2 - 0.45).abs() < 1e-4,
        "{parts:?}"
    );
    // It starts after the p under its first beat and stops before the f.
    let x_of = |glyph: Smufl| {
        column
            .display
            .glyphs
            .iter()
            .find(|g| g.glyph == glyph.into())
            .map(|g| g.x)
            .unwrap()
    };
    assert!(x1 > x_of(Smufl::DynamicPiano));
    assert!(x2 < x_of(Smufl::DynamicForte));
    let middle = column
        .display
        .quads
        .iter()
        .find(|q| (q.thickness - 0.11).abs() < 1e-4)
        .map(|q| q.y1)
        .unwrap();
    assert!((middle - (baseline - 0.45)).abs() < 1e-4);
}

#[test]
fn a_hairpin_over_a_bar_line_is_drawn_in_parts_that_meet() {
    let mut score = guitar_score(3);
    set_hairpin(&mut score, 0, 2..4, Some(model::Hairpin::Decrescendo));
    set_hairpin(&mut score, 1, 0..4, Some(model::Hairpin::Decrescendo));
    set_hairpin(&mut score, 2, 0..2, Some(model::Hairpin::Decrescendo));
    let layout = all_columns(&score);
    // Eight quarters: two in bar 1, four in bar 2, two in bar 3.
    let first = hairpin_parts(layout.column(0).unwrap());
    let middle = hairpin_parts(layout.column(1).unwrap());
    let last = hairpin_parts(layout.column(2).unwrap());
    assert_eq!((first.len(), middle.len(), last.len()), (1, 1, 1));
    let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
    assert!(
        near(first[0].1, 0.45) && near(first[0].3, 0.45 * 0.75),
        "{first:?}"
    );
    assert!(
        near(first[0].2, layout.column(0).unwrap().width),
        "to the bar line"
    );
    assert!(near(middle[0].0, 0.0) && near(middle[0].2, layout.column(1).unwrap().width));
    assert!(near(middle[0].1, 0.45 * 0.75) && near(middle[0].3, 0.45 * 0.25));
    assert!(near(last[0].0, 0.0) && near(last[0].1, 0.45 * 0.25) && near(last[0].3, 0.0));

    // Taking the hairpin from the last bar lays out the first again: its part opens less
    // steeply now.
    let mut layout = layout;
    set_hairpin(&mut score, 2, 0..2, None);
    let bar = score.master_bars[2].id;
    let changed = layout.relayout_bar(&score, bar);
    assert!(changed.contains(&0), "{changed:?}");
    let first = hairpin_parts(layout.column(0).unwrap());
    assert!(near(first[0].3, 0.45 * (1.0 - 2.0 / 6.0)), "{first:?}");
}

#[test]
fn hide_dynamics_hides_hairpins_and_a_first_hairpin_needs_new_lanes() {
    let plain = guitar_score(1);
    let layout = Layout::new(&plain, Options::default());
    let mut score = plain;
    set_hairpin(&mut score, 0, 1..3, Some(model::Hairpin::Crescendo));
    let (staff, bar) = (score.tracks[0].staves[0].id, score.master_bars[0].id);
    assert!(layout.bar_needs_new_lanes(&score, staff, bar));
    assert_eq!(
        hairpin_parts(all_columns(&score).column(0).unwrap()).len(),
        1
    );

    score
        .stylesheet
        .set_switch(model::Switch::HideDynamics, true);
    let hidden = all_columns(&score);
    assert!(hidden.lanes().iter().all(|l| l.dynamics.is_none()));
    assert!(hairpin_parts(hidden.column(0).unwrap()).is_empty());
}

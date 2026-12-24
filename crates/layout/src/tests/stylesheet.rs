// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the song's stylesheet hides.

use model::{Amount, Choice, Switch};

use super::*;

/// How many items of a column are drawn in `role`.
fn items_in(column: &crate::Column, role: u8) -> usize {
    column
        .display
        .glyphs
        .iter()
        .filter(|g| g.color == role)
        .count()
        + column
            .display
            .quads
            .iter()
            .filter(|q| q.color == role)
            .count()
}

#[test]
fn the_stylesheet_hides_the_tab_rhythm_under_standard_notation() {
    let mut score = guitar_score(2);
    let layout = all_columns(&score);
    assert!(items_in(layout.column(0).unwrap(), color::TAB_RHYTHM) > 0);
    let height = layout.height();

    score
        .stylesheet
        .set_switch(model::Switch::HideTabRhythm, true);
    let layout = all_columns(&score);
    assert_eq!(items_in(layout.column(0).unwrap(), color::TAB_RHYTHM), 0);
    assert!(layout.height() < height, "no room kept below the tab");

    // Tab alone keeps its rhythm: it is the only one there is.
    score.tracks[0].notation = Notation::TAB_ONLY;
    let mut layout = Layout::new(&score, Options::default());
    layout.lay_out(&score, 0..2);
    assert!(items_in(layout.column(0).unwrap(), color::TAB_RHYTHM) > 0);
}

#[test]
fn the_stylesheet_switches_bar_numbers_off() {
    let mut score = guitar_score(2);
    let layout = all_columns(&score);
    assert_eq!(items_in(layout.column(1).unwrap(), color::BAR_NUMBER), 1);
    score
        .stylesheet
        .set_switch(model::Switch::BarNumbers, false);
    let layout = all_columns(&score);
    assert_eq!(items_in(layout.column(1).unwrap(), color::BAR_NUMBER), 0);
}

/// The demo-like bar the switches are tried on: how many glyphs bar `index` has with `style`.
fn with(score: &Score, change: impl FnOnce(&mut model::Stylesheet)) -> Layout {
    let mut score = score.clone();
    change(&mut score.stylesheet);
    all_columns(&score)
}

#[test]
fn time_signatures_can_be_signs() {
    let mut score = guitar_score(2);
    score.master_bars[1].time_signature = ts(2, 2);
    let layout = with(&score, |s| s.set_switch(Switch::CommonTime, true));
    let signs = |glyph| [0, 1].map(|i| glyph_count(layout.column(i).unwrap(), glyph));
    // On the staff and on the tab.
    assert_eq!(signs(Smufl::TimeSigCommon), [2, 0]);
    assert_eq!(signs(Smufl::TimeSigCutCommon), [0, 2]);
    assert_eq!(signs(Smufl::TimeSig4), [0, 0]);
}

#[test]
fn bar_numbers_come_every_five_bars_or_at_the_start_of_a_system() {
    let score = guitar_score(30);
    let numbers = |layout: &Layout| -> Vec<usize> {
        (0..30)
            .filter(|&i| items_in(&layout.placed_column(i).unwrap(), color::BAR_NUMBER) > 0)
            .collect()
    };
    let paged = |value| {
        let mut score = score.clone();
        score.stylesheet.set_choice(Choice::BarNumbering, value);
        let mut layout = all_columns(&score);
        layout.set_page(&score, 120.0);
        layout.ensure_shown(&score, &(0..30).collect::<Vec<_>>());
        layout
    };
    assert_eq!(numbers(&paged("every")).len(), 30);
    assert_eq!(numbers(&paged("five")), [0, 4, 9, 14, 19, 24, 29]);
    let layout = paged("system");
    let starts: Vec<usize> = layout.systems().iter().map(|s| s.first).collect();
    assert_eq!(numbers(&layout), starts);
}

#[test]
fn staves_keep_the_distance_the_stylesheet_says() {
    let mut score = guitar_score(2);
    let copy = score.tracks[0].clone();
    score.tracks.push(copy);
    let tops = |staff: f32, track: f32| {
        let mut score = score.clone();
        score.stylesheet.set_amount(Amount::StaffDistance, staff);
        score.stylesheet.set_amount(Amount::TrackDistance, track);
        let mut layout = Layout::new(&score, Options::default());
        layout.set_page(&score, 120.0);
        layout.placement(0).unwrap().staff_tops().to_vec()
    };
    let near = tops(15.0, 15.0);
    let far = tops(18.0, 20.0);
    let gaps = |tops: &[f32]| [tops[1] - tops[0], tops[2] - tops[1], tops[3] - tops[2]];
    let (near, far) = (gaps(&near), gaps(&far));
    let moved = [0, 1, 2].map(|k| far[k] - near[k]);
    for (moved, expected) in moved.into_iter().zip([3.0, 5.0, 3.0]) {
        assert!((moved - expected).abs() < 1e-3, "{moved} for {expected}");
    }
}

#[test]
fn the_tab_does_without_its_clef_and_rests() {
    let mut score = guitar_score(1);
    score.tracks[0].staves[0].bars[0].voices[0].beats[1]
        .notes
        .clear();
    let count = |layout: &Layout, glyph| glyph_count(layout.column(0).unwrap(), glyph);
    let usual = all_columns(&score);
    assert_eq!(count(&usual, Smufl::RestQuarter), 2);
    assert_eq!(count(&usual, Smufl::SixStringTabClef), 1);
    let layout = with(&score, |s| {
        s.set_switch(Switch::TabRests, false);
        s.set_switch(Switch::TabClef, false);
    });
    assert_eq!(count(&layout, Smufl::RestQuarter), 1);
    assert_eq!(count(&layout, Smufl::SixStringTabClef), 0);
}

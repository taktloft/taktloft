// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the song's stylesheet hides.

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

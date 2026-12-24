// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fermatas (#175) stand over their beat on every staff.

use model::{Fermata, FermataKind};

use super::*;

fn at(quarter: i64, kind: FermataKind) -> Fermata {
    Fermata::new(Rational::new(quarter, 4), kind)
}

/// The x of each glyph of this kind in a column.
fn places(column: &Column, glyph: Smufl) -> Vec<f32> {
    let glyph = GlyphId::from(glyph);
    let found = column.display.glyphs.iter().filter(|g| g.glyph == glyph);
    found.map(|g| g.x).collect()
}

#[test]
fn each_kind_has_its_sign_over_its_beat_on_every_staff() {
    let mut score = guitar_score(2);
    let second = score.tracks[0].clone();
    score.tracks.push(second);
    score.master_bars[0].fermatas = vec![
        at(0, FermataKind::Short),
        at(1, FermataKind::Medium),
        at(3, FermataKind::Long),
        // After the bar: not drawn.
        at(4, FermataKind::Long),
    ];
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    let signs = [
        Smufl::FermataShortAbove,
        Smufl::FermataAbove,
        Smufl::FermataLongAbove,
    ];
    let x: Vec<Vec<f32>> = signs.iter().map(|&s| places(column, s)).collect();
    for places in &x {
        assert_eq!(places.len(), 2, "one per track, not per drawn staff");
        assert_eq!(places[0], places[1]);
    }
    assert!(x[0][0] < x[1][0] && x[1][0] < x[2][0]);
    let next = layout.column(1).unwrap();
    assert!(signs.iter().all(|&s| places(next, s).is_empty()));
}

#[test]
fn a_fermata_between_the_beats_gets_a_place_of_its_own() {
    let mut score = guitar_score(1);
    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    beats.truncate(1);
    beats[0].duration.value = NoteValue::Whole;
    score.master_bars[0].fermatas = vec![at(0, FermataKind::Medium), at(2, FermataKind::Medium)];
    let x = places(all_columns(&score).column(0).unwrap(), Smufl::FermataAbove);
    assert!(x[1] > x[0] + 2.0, "{x:?}");
}

#[test]
fn the_first_fermata_of_a_song_makes_room() {
    let mut score = guitar_score(1);
    let layout = all_columns(&score);
    score.master_bars[0].fermatas = vec![at(0, FermataKind::Medium)];
    assert!(layout.system_lanes_outdated(&score));
    let held = all_columns(&score);
    assert!(!held.system_lanes_outdated(&score));
    assert!(held.height() > layout.height());
}

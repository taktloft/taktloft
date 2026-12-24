// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pickup bar (#399): narrower than a full bar, and not counted.

use super::*;

/// Three bars of four quarters; the first keeps only `quarters` and is a pickup.
fn song(quarters: usize) -> Score {
    let mut score = guitar_score(3);
    score.master_bars[0].pickup = true;
    let voice = &mut score.tracks[0].staves[0].bars[0].voices[0];
    voice.beats.truncate(quarters);
    score
}

#[test]
fn a_pickup_bar_takes_only_the_room_of_its_beats() {
    let (short, long) = (all_columns(&song(1)), all_columns(&song(4)));
    let width = |layout: &Layout, k: usize| {
        let offsets = layout.offsets();
        offsets[k + 1] - offsets[k]
    };
    assert!(width(&short, 0) < width(&long, 0));
    // No rests fill it up, and it isn't marked as too short.
    let column = short.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::RestQuarter), 0);
    assert_eq!(glyph_count(column, Smufl::RestHalf), 0);
}

#[test]
fn a_pickup_bar_can_take_more_beats_until_its_meter_is_full() {
    let full = |quarters| {
        let layout = all_columns(&song(quarters));
        layout.column(0).unwrap().bars[0].full
    };
    assert_eq!((full(1), full(3), full(4)), (0, 0, 1));
}

#[test]
fn eighths_of_a_pickup_are_beamed_like_those_at_the_end_of_a_bar() {
    let mut score = guitar_score(2);
    score.master_bars[0].pickup = true;
    let mut ids = IdGen::new(9);
    // "and 4 and": the first eighth belongs to beat 3.
    let beats = (0..3).map(|k| beat(&mut ids, NoteValue::Eighth, &[fretted(2, k)]));
    score.tracks[0].staves[0].bars[0] = bar(beats.collect());
    let layout = all_columns(&score);
    let quads = &layout.column(0).unwrap().display.quads;
    let beams = quads.iter().filter(|q| q.kind == quad_kind::BEAM).count();
    assert_eq!(beams, 2, "one pair in standard notation and in tab");
}

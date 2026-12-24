// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tempo marks above the system.

use super::*;

fn tempo(
    ids: &mut IdGen,
    bar: usize,
    offset: timing::Rational,
    bpm: f64,
    unit: timing::Rational,
) -> model::TempoChange {
    model::TempoChange {
        id: ids.next_id(),
        bar,
        offset,
        quarters_per_minute: bpm * unit.to_f64() * 4.0,
        beats_per_minute: bpm,
        beat_unit: unit,
        ramp_to_next: false,
        text: String::new(),
    }
}

/// Three bars: "Moderate ♩ = 120" ramping at bar 1, "♩. = 60" in the middle of bar 3.
fn tempo_score() -> Score {
    use timing::Rational;
    let mut score = guitar_score(3);
    let mut ids = IdGen::new(7);
    let mut first = tempo(&mut ids, 0, Rational::ZERO, 120.0, Rational::new(1, 4));
    first.text = "Moderate".into();
    first.ramp_to_next = true;
    let second = tempo(&mut ids, 2, Rational::new(1, 2), 60.0, Rational::new(3, 8));
    score.tempo_changes = vec![first, second];
    score
}

fn texts(column: &crate::Column, text: &str) -> usize {
    glyph_count(column, text_glyph(text.chars().next().unwrap()))
}

#[test]
fn tempo_marks_are_drawn_above_the_system_at_their_beat() {
    let plain = Layout::new(&guitar_score(3), Options::default());
    assert!(plain.system_lanes().tempo.is_none());

    let score = tempo_score();
    let layout = all_columns(&score);
    let baseline = layout.system_lanes().tempo.expect("a tempo lane");
    assert!(baseline < layout.staves()[0].top);
    assert!(baseline < layout.system_lanes().bar_number);

    // Bar 1: text, quarter note, count, and "rit." (the next tempo is slower).
    let first = layout.column(0).unwrap();
    assert_eq!(glyph_count(first, Smufl::MetNoteQuarterUp), 1);
    assert_eq!(glyph_count(first, Smufl::MetAugmentationDot), 0);
    assert_eq!(texts(first, "M"), 1);
    assert_eq!(texts(first, "="), 1);
    assert!(texts(first, "r") >= 2, "Moderate and rit.");
    let note = first
        .display
        .glyphs
        .iter()
        .find(|g| g.glyph == Smufl::MetNoteQuarterUp.into())
        .unwrap();
    assert_eq!(note.y, baseline);
    // Bar 2 has none.
    let second = layout.column(1).unwrap();
    assert_eq!(glyph_count(second, Smufl::MetNoteQuarterUp), 0);
    assert_eq!(texts(second, "="), 0);
    // Bar 3: a dotted quarter at its third beat, right of the bar's second beat.
    let third = layout.column(2).unwrap();
    assert_eq!(glyph_count(third, Smufl::MetNoteQuarterUp), 1);
    assert_eq!(glyph_count(third, Smufl::MetAugmentationDot), 1);
    let note = third
        .display
        .glyphs
        .iter()
        .find(|g| g.glyph == Smufl::MetNoteQuarterUp.into())
        .unwrap();
    let beats: Vec<f32> = third
        .beats
        .iter()
        .filter(|b| b.staff == 0)
        .map(|b| b.x)
        .collect();
    assert!(
        note.x > beats[1] && note.x < beats[3],
        "{} {beats:?}",
        note.x
    );
}

#[test]
fn a_ramp_to_a_faster_tempo_says_accel() {
    let mut score = tempo_score();
    score.tempo_changes[1].beats_per_minute = 160.0;
    score.tempo_changes[1].quarters_per_minute = 240.0;
    let layout = all_columns(&score);
    let first = layout.column(0).unwrap();
    assert_eq!(texts(first, "a"), 2, "Moderate and accel.");
    assert_eq!(texts(first, "c"), 2);
}

#[test]
fn the_stylesheet_hides_tempo_marks() {
    let mut score = tempo_score();
    score.stylesheet.set_switch(model::Switch::HideTempo, true);
    let hidden = all_columns(&score);
    assert!(hidden.system_lanes().tempo.is_none());
    assert_eq!(
        glyph_count(hidden.column(0).unwrap(), Smufl::MetNoteQuarterUp),
        0
    );
    assert_eq!(
        hidden.staves(),
        Layout::new(&guitar_score(3), Options::default()).staves()
    );
}

/// "Moderate ♩ = 120 rit." and "Free time" after it: one part begins where the one before ends.
#[test]
fn the_parts_of_the_row_stand_side_by_side() {
    let mut score = tempo_score();
    score.master_bars[0].free_time = true;
    let layout = all_columns(&score);
    let baseline = layout.system_lanes().tempo.unwrap();
    let glyphs = &layout.column(0).unwrap().display.glyphs;
    let row: Vec<_> = glyphs.iter().filter(|g| g.y == baseline).collect();
    let written = "Moderate♩ = 120rit.Free time";
    assert_eq!(row.len(), written.chars().count());
    for pair in row.windows(2) {
        assert!(pair[1].x > pair[0].x, "{} after {}", pair[1].x, pair[0].x);
    }
}

#[test]
fn tempo_edits_lay_out_the_bars_with_tempo_marks_again() {
    let mut score = tempo_score();
    let mut layout = all_columns(&score);
    let before = layout.column(2).unwrap().clone();
    score.tempo_changes[1].text = "Half time feel".into();
    assert!(!layout.system_lanes_outdated(&score));
    let changed = layout.relayout_tempo(&score);
    assert!(changed.contains(&2), "{changed:?}");
    assert_ne!(layout.column(2).unwrap(), &before);
    assert_eq!(texts(layout.column(2).unwrap(), "H"), 1);
    // The marks fit in the bar.
    let column = layout.column(2).unwrap();
    let right = column
        .display
        .glyphs
        .iter()
        .filter(|g| g.y == layout.system_lanes().tempo.unwrap())
        .map(|g| g.x)
        .fold(f32::MIN, f32::max);
    assert!(right < column.width, "{right} {}", column.width);

    // Removing the only tempo removes the lane: the layout must be made again.
    score.tempo_changes.clear();
    assert!(layout.system_lanes_outdated(&score));
}

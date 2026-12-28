// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Standard notation and tab: beams, repeats, ties and tuplets.

use super::*;

#[test]
fn eighths_are_beamed_in_quarter_note_groups() {
    let mut ids = IdGen::default();
    let master_bars = vec![master_bar(&mut ids, ts(4, 4))];
    let eighths = bar((0..8)
        .map(|i| beat(&mut ids, NoteValue::Eighth, &[fretted(2, i)]))
        .collect());
    let score = Score {
        master_bars,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, vec![eighths])],
        ..Score::default()
    };
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    let beams = column
        .display
        .quads
        .iter()
        .filter(|q| q.kind == quad_kind::BEAM)
        .count();
    assert_eq!(beams, 8, "four groups in standard notation and four in tab");
}

#[test]
fn repeat_signs_endings_and_the_repeat_count() {
    let mut score = guitar_score(3);
    score.master_bars[0].repeat_start = true;
    score.master_bars[1].repeat_end = Some(3);
    score.master_bars[1].alternate_endings = 0b1;
    score.master_bars[2].alternate_endings = 0b10;
    let layout = all_columns(&score);
    let lanes = layout.system_lanes();
    let volta = lanes.volta.expect("a lane for the endings");
    assert!(lanes.direction.is_some(), "a lane for the repeat count");
    assert!(volta < layout.staves()[0].top);

    let dot = Smufl::RepeatDot;
    let (first, second, third) = (
        layout.column(0).unwrap(),
        layout.column(1).unwrap(),
        layout.column(2).unwrap(),
    );
    // Two dots per staff (standard notation and tab) for the start and the end sign.
    assert_eq!(glyph_count(first, dot), 4);
    assert_eq!(glyph_count(second, dot), 4);
    assert_eq!(glyph_count(third, dot), 0);
    let thick = |column: &crate::Column| {
        column
            .display
            .quads
            .iter()
            .filter(|q| (q.thickness - 0.5).abs() < 1e-4)
            .count()
    };
    assert_eq!(thick(first), 2, "start sign");
    assert_eq!(thick(second), 2, "end sign");
    assert_eq!(thick(third), 2, "final bar line");
    // The start sign comes after the time signature, before the first note.
    let first_beat = first.beats.iter().map(|b| b.x0).fold(f32::MAX, f32::min);
    let dots_x = first
        .display
        .glyphs
        .iter()
        .filter(|g| g.glyph == dot.into())
        .map(|g| g.x)
        .fold(0.0, f32::max);
    assert!(dots_x < first_beat);
    // The repeat count, and the volta brackets with their labels.
    assert_eq!(glyph_count(second, text_glyph('\u{d7}')), 1);
    let volta_lines = |column: &crate::Column| {
        column
            .display
            .quads
            .iter()
            .filter(|q| q.y1 == volta && q.y2 == volta)
            .count()
    };
    assert_eq!(volta_lines(second), 1);
    assert_eq!(volta_lines(third), 1);
    // The labels "1." and "2.", next to a fret number with the same digit.
    assert_eq!(glyph_count(second, text_glyph('1')), 1 + 1);
    assert_eq!(glyph_count(third, text_glyph('2')), 1 + 1);
}

#[test]
fn a_tie_across_a_bar_line_is_drawn_half_in_each_column() {
    let mut score = guitar_score(2);
    // The last beat of bar 1 is tied to the first beat of bar 2 (same string and fret).
    let last = score.tracks[0].staves[0].bars[0].voices[0].beats[3].notes[0].pitch;
    let next = &mut score.tracks[0].staves[0].bars[1].voices[0].beats[0].notes[0];
    next.pitch = last;
    next.tied = true;
    let layout = all_columns(&score);
    let standard = layout.staves()[0];
    let (first, second) = (layout.column(0).unwrap(), layout.column(1).unwrap());
    let in_staff = |q: &&crate::display::QuadItem| {
        q.kind == quad_kind::LINE
            && q.y1 > standard.top - 3.0
            && q.y1 < standard.bottom() + 3.0
            && q.thickness < 0.25
            && q.y1 != q.y2
    };
    // The first half ends at the right edge, the second starts at the left edge, and they
    // meet at the same height.
    let end = first
        .display
        .quads
        .iter()
        .filter(in_staff)
        .max_by(|a, b| a.x2.total_cmp(&b.x2))
        .unwrap();
    assert!(
        (end.x2 - first.width).abs() < 1e-3,
        "{} vs {}",
        end.x2,
        first.width
    );
    let start = second
        .display
        .quads
        .iter()
        .filter(in_staff)
        .min_by(|a, b| a.x1.total_cmp(&b.x1))
        .unwrap();
    assert!(start.x1.abs() < 1e-3);
    assert!((start.y1 - end.y2).abs() < 1e-3);
    // In tab the tied note starts its bar, so it is shown in parentheses.
    assert_eq!(glyph_count(second, text_glyph('(')), 1);
}

#[test]
fn a_tied_note_inside_a_bar_is_left_out_of_the_tab() {
    let mut score = guitar_score(1);
    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    beats[1].notes[0].pitch = beats[0].notes[0].pitch;
    beats[1].notes[0].tied = true;
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    let numbers = column
        .display
        .glyphs
        .iter()
        .filter(|g| g.color == color::TAB_NUMBER || g.color == color::SECONDARY)
        .count();
    assert_eq!(numbers, 3, "four notes, one of them left out");
    assert_eq!(glyph_count(column, text_glyph('(')), 0);
}

#[test]
fn unbeamed_tuplets_get_a_bracket() {
    let mut ids = IdGen::default();
    let master_bars = vec![master_bar(&mut ids, ts(4, 4))];
    let triplet = Some(Tuplet::new(3, 2));
    let mut beats: Vec<Beat> = (0..3)
        .map(|i| beat(&mut ids, NoteValue::Quarter, &[fretted(2, i)]))
        .collect();
    for beat in &mut beats {
        beat.duration.tuplet = triplet;
    }
    beats.push(beat(&mut ids, NoteValue::Half, &[fretted(2, 5)]));
    let score = Score {
        master_bars,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, vec![bar(beats)])],
        ..Score::default()
    };
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    assert_eq!(
        glyph_count(column, Smufl::Tuplet3),
        2,
        "standard notation and tab"
    );
    // A horizontal bracket from the first triplet to the third, in two pieces around the
    // number, on each staff.
    let (x0, x2) = (column.beats[0].x, column.beats[2].x);
    let pieces = column
        .display
        .quads
        .iter()
        .filter(|q| q.y1 == q.y2 && (q.thickness - 0.12).abs() < 1e-4)
        .filter(|q| q.x1 < x0 || q.x2 > x2)
        .count();
    assert_eq!(pieces, 4);
}

/// #553: every instrument has strings, but only guitars and basses are written an octave above
/// their sound: a piano with tab has a plain treble clef.
#[test]
fn only_guitars_and_basses_are_written_an_octave_up() {
    let mut ids = IdGen::default();
    let master_bars = vec![master_bar(&mut ids, ts(4, 4))];
    let notes = bar(vec![beat(&mut ids, NoteValue::Whole, &[fretted(5, 0)])]);
    let mut score = Score {
        master_bars,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, vec![notes])],
        ..Score::default()
    };
    score
        .stylesheet
        .set_switch(model::Switch::GuitarClefEight, true);
    let guitar = all_columns(&score);
    let column = guitar.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::GClef8vb), 1);
    assert_eq!(glyph_count(column, Smufl::GClef), 0);

    score.tracks[0].instrument.midi_program = 0;
    score.tracks[0].instrument.gp_type = "piano".into();
    let piano = all_columns(&score);
    let column = piano.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::GClef8vb), 0);
    assert_eq!(glyph_count(column, Smufl::GClef), 1);

    // Guitar Pro's type says guitar even on another program.
    score.tracks[0].instrument.gp_type = "electricGuitar".into();
    let typed = all_columns(&score);
    assert_eq!(glyph_count(typed.column(0).unwrap(), Smufl::GClef8vb), 1);
}

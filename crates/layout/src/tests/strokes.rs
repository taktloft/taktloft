// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stroke marks (#140): brushes, arpeggios and pick strokes.

use super::*;

/// A 4/4 bar of a guitar: a chord over three strings with `stroke`, then three single notes.
fn stroked_chord(stroke: Option<model::Stroke>) -> Score {
    let mut ids = IdGen::default();
    let master = vec![master_bar(&mut ids, ts(4, 4))];
    let mut beats = vec![beat(
        &mut ids,
        NoteValue::Quarter,
        &[fretted(0, 3), fretted(2, 2), fretted(4, 1)],
    )];
    beats[0].stroke = stroke;
    for _ in 0..3 {
        beats.push(beat(&mut ids, NoteValue::Quarter, &[fretted(2, 2)]));
    }
    Score {
        master_bars: master,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, vec![bar(beats)])],
        ..Score::default()
    }
}

fn stroke(direction: model::StrokeDirection, kind: model::StrokeKind) -> Option<model::Stroke> {
    Some(model::Stroke { direction, kind })
}

/// The vertical lines of a column left of its first beat's x, on staff `staff` (between its
/// top and bottom, a little beyond), with their colour.
fn arrow_lines(layout: &Layout, staff: usize) -> Vec<crate::display::QuadItem> {
    let column = layout.column(0).unwrap();
    let beat_x = column.beats[0].x;
    let s = layout.staves()[staff];
    column
        .display
        .quads
        .iter()
        .filter(|q| q.kind == quad_kind::LINE && (q.thickness - 0.12).abs() < 0.001)
        .filter(|q| q.x1.min(q.x2) > beat_x - 3.0 && q.x1.max(q.x2) < beat_x - 0.5)
        .filter(|q| q.y1.min(q.y2) > s.top - 5.0 && q.y1.max(q.y2) < s.bottom() + 5.0)
        .filter(|q| (q.y2 - q.y1).abs() > 0.1)
        .copied()
        .collect()
}

#[test]
fn a_brush_is_an_arrow_left_of_the_chord_on_both_staves() {
    use model::{StrokeDirection, StrokeKind};
    let plain = all_columns(&stroked_chord(None));
    assert!(arrow_lines(&plain, 0).is_empty() && arrow_lines(&plain, 1).is_empty());
    assert_eq!(
        glyph_count(plain.column(0).unwrap(), Smufl::ArrowheadBlackUp),
        0
    );

    let brush = StrokeKind::Brush {
        length: timing::Rational::new(1, 32),
        early: 0,
    };
    let down = all_columns(&stroked_chord(stroke(StrokeDirection::Down, brush)));
    let column = down.column(0).unwrap();
    // A down-stroke goes from the low strings to the high ones: the arrows point up.
    assert_eq!(glyph_count(column, Smufl::ArrowheadBlackUp), 2);
    assert_eq!(glyph_count(column, Smufl::ArrowheadBlackDown), 0);
    for staff in [0, 1] {
        let lines = arrow_lines(&down, staff);
        assert_eq!(
            lines.len(),
            1,
            "one straight line on staff {staff}: {lines:?}"
        );
        assert!((lines[0].x1 - lines[0].x2).abs() < 0.001);
    }
    // The tab's arrow spans the strings of the chord: string 4 (line 1) to string 0 (line 5).
    let tab = down.staves()[1];
    let line = arrow_lines(&down, 1)[0];
    let (top, bottom) = (line.y1.min(line.y2), line.y1.max(line.y2));
    assert!(top < tab.top + tab.line_spacing && bottom > tab.top + 4.0 * tab.line_spacing);
    assert_eq!(line.color, color::TAB_NUMBER);
    // The chord's beat gets wider for it.
    assert!(column.width > plain.column(0).unwrap().width);

    let up = all_columns(&stroked_chord(stroke(StrokeDirection::Up, brush)));
    let column = up.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::ArrowheadBlackDown), 2);
    assert_eq!(glyph_count(column, Smufl::ArrowheadBlackUp), 0);
}

#[test]
fn an_arpeggio_is_a_wavy_arrow() {
    use model::{StrokeDirection, StrokeKind};
    let layout = all_columns(&stroked_chord(stroke(
        StrokeDirection::Up,
        StrokeKind::Arpeggio,
    )));
    assert_eq!(
        glyph_count(layout.column(0).unwrap(), Smufl::ArrowheadBlackDown),
        2
    );
    for staff in [0, 1] {
        let lines = arrow_lines(&layout, staff);
        assert!(lines.len() > 3, "a wave of short lines on staff {staff}");
        assert!(lines.iter().any(|q| (q.x1 - q.x2).abs() > 0.1));
    }
}

#[test]
fn pick_strokes_are_bow_signs_in_the_marks_lane() {
    use model::{StrokeDirection, StrokeKind};
    let plain = Layout::new(&stroked_chord(None), Options::default());
    assert!(plain.lanes()[1].marks.is_none());

    let mut score = stroked_chord(stroke(StrokeDirection::Down, StrokeKind::Pick));
    score.tracks[0].staves[0].bars[0].voices[0].beats[1].stroke =
        stroke(StrokeDirection::Up, StrokeKind::Pick);
    let layout = all_columns(&score);
    let marks = layout.lanes()[1].marks.expect("a marks lane above the tab");
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::StringsDownBow), 1);
    assert_eq!(glyph_count(column, Smufl::StringsUpBow), 1);
    let sign = column
        .display
        .glyphs
        .iter()
        .find(|g| g.glyph == Smufl::StringsDownBow.into())
        .unwrap();
    assert_eq!(sign.y, marks);
    // No arrows for a pick stroke.
    assert_eq!(glyph_count(column, Smufl::ArrowheadBlackUp), 0);
    assert!(arrow_lines(&layout, 1).is_empty());
}

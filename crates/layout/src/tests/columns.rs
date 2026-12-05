// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns: widths, spacing by time, targets, and laying out again after an edit.

use super::*;

#[test]
fn every_column_gets_a_width_items_and_targets() {
    let score = guitar_score(3);
    let layout = all_columns(&score);
    assert_eq!(layout.staves().len(), 2, "standard notation and tab");
    assert_eq!(layout.staves()[0].kind, StaffKind::Standard);
    assert_eq!(layout.staves()[1].kind, StaffKind::Tab);
    for index in 0..3 {
        let column = layout.column(index).unwrap();
        assert!(column.width > 8.0, "column {index}: {}", column.width);
        assert!(!column.display.glyphs.is_empty());
        assert_eq!(column.beats.len(), 4);
        assert_eq!(column.notes.len(), 4);
        // Beats from left to right, inside the column.
        for pair in column.beats.windows(2) {
            assert!(pair[0].x < pair[1].x);
        }
        let last = column.beats.last().unwrap();
        assert!(last.x1 < column.width);
        for note in &column.notes {
            assert!(!note.y_standard.is_nan() && !note.y_tab.is_nan());
        }
    }
    let offsets = layout.offsets();
    assert_eq!(offsets.len(), 4);
    assert!(offsets.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn staves_line_up_by_time() {
    let mut ids = IdGen::default();
    let master_bars = vec![master_bar(&mut ids, ts(4, 4))];
    let quarters = bar((0..4)
        .map(|i| beat(&mut ids, NoteValue::Quarter, &[fretted(0, i)]))
        .collect());
    let eighths = bar((0..8)
        .map(|_| beat(&mut ids, NoteValue::Eighth, &[NotePitch::Drum { piece: 0 }]))
        .collect());
    let score = Score {
        master_bars,
        tracks: vec![
            track(&mut ids, InstrumentKind::Fretted, vec![quarters]),
            track(&mut ids, InstrumentKind::Drums, vec![eighths]),
        ],
        ..Score::default()
    };
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    let guitar: Vec<f32> = column
        .beats
        .iter()
        .filter(|b| b.staff == 0)
        .map(|b| b.x)
        .collect();
    let drums: Vec<f32> = column
        .beats
        .iter()
        .filter(|b| b.staff == 1)
        .map(|b| b.x)
        .collect();
    assert_eq!(guitar.len(), 4);
    assert_eq!(drums.len(), 8);
    for (k, x) in guitar.iter().enumerate() {
        assert_eq!(*x, drums[2 * k], "quarter {k} and eighth {}", 2 * k);
    }
}

#[test]
fn an_edit_lays_out_only_its_column_again() {
    let mut score = guitar_score(4);
    let mut layout = all_columns(&score);
    let before: Vec<_> = (0..4).map(|i| layout.column(i).unwrap().clone()).collect();
    let offsets_before = layout.offsets();

    // A two-digit fret makes the beat wider.
    let note = &mut score.tracks[0].staves[0].bars[1].voices[0].beats[0].notes[0];
    note.pitch = fretted(0, 12);
    let bar_id = score.master_bars[1].id;
    let changed = layout.relayout_bar(&score, bar_id);
    assert_eq!(changed, vec![1]);
    assert_eq!(layout.column(0), Some(&before[0]));
    assert_eq!(layout.column(2), Some(&before[2]));
    assert_ne!(layout.column(1), Some(&before[1]));
    // The columns after it only move, by the change in width.
    let offsets = layout.offsets();
    let change = layout.column(1).unwrap().width - before[1].width;
    assert_eq!(offsets[1], offsets_before[1]);
    assert!((offsets[3] - offsets_before[3] - change).abs() < 1e-4);
}

#[test]
fn items_are_sorted_into_staff_bands() {
    let score = guitar_score(2);
    let layout = all_columns(&score);
    let staves = layout.staves();
    for index in 0..2 {
        let column = layout.column(index).unwrap();
        assert_eq!(column.glyph_bands.len(), staves.len() + 1);
        assert_eq!(
            *column.glyph_bands.last().unwrap() as usize,
            column.display.glyphs.len()
        );
        assert_eq!(
            *column.quad_bands.last().unwrap() as usize,
            column.display.quads.len()
        );
        // Tab numbers are in the tab staff's band.
        let tab = staves
            .iter()
            .position(|s| s.kind == StaffKind::Tab)
            .unwrap();
        let range = column.glyph_bands[tab] as usize..column.glyph_bands[tab + 1] as usize;
        assert!(
            column.display.glyphs[range]
                .iter()
                .any(|g| g.color == color::TAB_NUMBER)
        );
    }
}

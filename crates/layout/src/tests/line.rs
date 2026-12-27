// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The vertical layout of the horizontal view (#791).

use proptest::prelude::*;

use super::placement::{boxes, crowded, overlaps};
use super::*;
use crate::rows::{self, ROWS, Row};

/// The horizontal view of `score`, all of it stacked.
fn line(score: &Score) -> Layout {
    let mut layout = all_columns(score);
    layout.fit_line(0..layout.column_count(), true);
    layout
}

/// What overlaps in the line, over bar lines too.
fn overlaps_in(layout: &Layout) -> Vec<String> {
    let mut items = Vec::new();
    for index in 0..layout.column_count() {
        let column = layout.placed_column(index).unwrap();
        items.extend(boxes(&column, layout.column_offset(index)));
    }
    overlaps(&items)
}

/// The lowest y of row `row` of staff `staff` in bar `index`, from the staff's top line
/// upwards; `None` without such an item.
fn above(layout: &Layout, index: usize, staff: usize, row: Row) -> Option<f32> {
    let column = layout.placed_column(index).unwrap();
    let top = layout.placement(0).unwrap().staff_tops()[staff];
    boxes(&column, 0.0)
        .iter()
        .filter(|(r, _)| *r == rows::index(staff, row))
        .map(|(_, b)| top - b[3])
        .min_by(f32::total_cmp)
}

#[test]
fn nothing_touches_in_the_line() {
    assert_eq!(overlaps_in(&line(&crowded())), Vec::<String>::new());
}

#[test]
fn nothing_touches_in_the_line_of_the_test_files() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../io-gp/tests/alphatab");
    let mut count = 0;
    for folder in std::fs::read_dir(root).unwrap().flatten() {
        let Ok(files) = std::fs::read_dir(folder.path()) else {
            continue;
        };
        for file in files.flatten() {
            let bytes = std::fs::read(file.path()).unwrap();
            let Ok(imported) = io_gp::import(&bytes) else {
                continue;
            };
            count += 1;
            let found = overlaps_in(&line(&imported.score));
            assert_eq!(found, Vec::<String>::new(), "{:?}", file.path());
        }
    }
    assert!(count > 50, "{count}");
}

#[test]
fn a_mark_is_close_to_its_staff_whatever_other_bars_have() {
    let mut score = guitar_score(12);
    let bars = &mut score.tracks[0].staves[0].bars;
    for note in &mut bars[1].voices[0].beats[0].notes {
        note.effects.vibrato = Some(model::Vibrato::Slight);
        note.effects.palm_mute = true;
        note.effects.let_ring = true;
    }
    for note in &mut bars[8].voices[0].beats[0].notes {
        note.effects.let_ring = true;
    }
    let layout = line(&score);
    let tab = layout.model_staves()[0].tab.unwrap();
    let near = above(&layout, 8, tab, Row::LetRing).unwrap();
    let far = above(&layout, 1, tab, Row::LetRing).unwrap();
    assert!(near < 2.5, "{near}");
    assert!(far > near + 1.0, "{far} {near}");
}

#[test]
fn a_dashed_line_keeps_one_height_over_its_bars() {
    let mut score = guitar_score(8);
    let bars = &mut score.tracks[0].staves[0].bars;
    for bar in &mut bars[2..6] {
        for note in bar.voices[0].beats.iter_mut().flat_map(|b| &mut b.notes) {
            note.effects.let_ring = true;
        }
    }
    // In the way in the middle of it.
    for note in &mut bars[4].voices[0].beats[1].notes {
        note.effects.palm_mute = true;
        note.effects.vibrato = Some(model::Vibrato::Slight);
    }
    let layout = line(&score);
    let tab = layout.model_staves()[0].tab.unwrap();
    let shift = |k: usize| layout.line_placement(k).shifts[rows::index(tab, Row::LetRing)];
    assert_eq!([shift(2), shift(3), shift(5)], [shift(4); 3]);
    assert!(above(&layout, 2, tab, Row::LetRing).unwrap() > 2.5);
}

#[test]
fn the_staves_keep_their_distance_once_there_is_room() {
    let score = crowded();
    let count = score.master_bars.len();
    let mut layout = all_columns(&score);
    layout.fit_line(0..count, false);
    let before = layout.placement(0).unwrap().clone();
    assert!(layout.spread_line(), "high notes need more than the least");
    let after = layout.placement(0).unwrap().clone();
    // By whole staff spaces, so that it doesn't happen for every note.
    for (a, b) in before.staff_tops().iter().zip(after.staff_tops()) {
        assert!(a <= b && (b - a).fract().abs() < 1e-3, "{a} {b}");
    }
    assert!(!layout.spread_line());
    assert_eq!(layout.fit_line(0..count, true), crate::Fitted::default());

    // Laid out from scratch (a bar was added), the staves stay where they are.
    let mut calm = guitar_score(14);
    calm.tracks[0].staves[0].id = score.tracks[0].staves[0].id;
    let own = line(&calm).placement(0).cloned();
    let mut again = all_columns(&calm);
    again.keep_line(&layout);
    assert_eq!(again.placement(0).unwrap().staff_tops(), after.staff_tops());
    // With other staves, or another stylesheet, there is nothing to keep.
    calm.tracks[0].staves[0].id = model::IdGen::default().next_id();
    let mut other = line(&calm);
    other.keep_line(&layout);
    assert_eq!(other.placement(0).cloned(), own);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Stacking only the bars around an edit gives what stacking all of them gives.
    #[test]
    fn an_edit_stacks_all_that_depends_on_it(
        edits in prop::collection::vec((1usize..14, 0usize..14, 0usize..4, any::<[bool; 5]>()), 1..6)
    ) {
        let mut score = crowded();
        // The first bar always has every kind of mark, so that the lanes stay the same.
        for beat in &mut score.tracks[0].staves[0].bars[0].voices[0].beats[..2] {
            beat.text = "all".into();
            for note in &mut beat.notes {
                note.effects.let_ring = true;
                note.effects.palm_mute = true;
                note.effects.vibrato = Some(model::Vibrato::Slight);
            }
        }
        let mut layout = line(&score);
        for (to, from, beat, [text, ring, mute, vibrato, high]) in edits {
            let from = score.tracks[0].staves[0].bars[from].voices[0].beats.clone();
            let bar = &mut score.tracks[0].staves[0].bars[to];
            for (own, other) in bar.voices[0].beats.iter_mut().zip(from) {
                own.lyrics = other.lyrics;
                own.dynamic = other.dynamic;
            }
            let count = bar.voices[0].beats.len();
            let beat = &mut bar.voices[0].beats[beat % count];
            beat.text = if text { "a text that goes on into other bars".into() } else { String::new() };
            for note in &mut beat.notes {
                note.effects.let_ring = ring;
                note.effects.palm_mute = mute;
                note.effects.vibrato = vibrato.then_some(model::Vibrato::Slight);
                if high {
                    note.pitch = fretted(5, 22);
                }
            }
            let id = score.master_bars[to].id;
            let changed = layout.relayout_bar(&score, id);
            let fitted = layout.fit_line(changed.iter().copied(), true);
            prop_assert!(fitted.columns.iter().all(|c| !changed.contains(c)));
            let fresh = line(&score);
            // Where every item is, from the top line of its staff.
            let items = |l: &Layout, index: usize| -> Vec<(usize, f32)> {
                let tops = l.placement(0).unwrap().staff_tops();
                boxes(&l.placed_column(index).unwrap(), 0.0)
                    .into_iter()
                    .filter(|(row, _)| row % ROWS < Row::JoinedBarLine as usize)
                    .map(|(row, b)| (row, b[1] - tops[row / ROWS]))
                    .collect()
            };
            for index in 0..layout.column_count() {
                for (a, b) in items(&layout, index).into_iter().zip(items(&fresh, index)) {
                    prop_assert!(a.0 == b.0 && (a.1 - b.1).abs() < 1e-2, "bar {index}: {a:?} {b:?}");
                }
            }
            prop_assert_eq!(overlaps_in(&layout), Vec::<String>::new());
        }
    }
}

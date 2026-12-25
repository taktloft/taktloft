// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The vertical layout of systems (#167).

use model::DirectionTarget;

use super::page::paged;
use super::*;
use crate::Column;
use crate::rows::{self, ROWS, Row};

/// The boxes of a column's items: its row, and left, top, right, bottom.
fn boxes(column: &Column, left: f32) -> Vec<(usize, [f32; 4])> {
    let list = &column.display;
    let mut out = Vec::new();
    for (k, run) in column.runs.iter().enumerate() {
        let row = run.row as usize;
        let (glyphs, quads) = rows::items(&column.runs, k, list);
        for g in &list.glyphs[glyphs] {
            let [x0, y0, x1, y1] = g.glyph.metrics().bbox;
            if x1 > x0 {
                let (x, y, s) = (left + g.x, g.y, g.size);
                out.push((row, [x + x0 * s, y - y1 * s, x + x1 * s, y - y0 * s]));
            }
        }
        for q in &list.quads[quads] {
            // Slanted lines reach through their box only in part: their ends are enough here.
            if q.color != crate::display::color::BACKGROUND {
                let half = q.thickness / 2.0;
                for (x, y) in [(q.x1, q.y1), (q.x2, q.y2)] {
                    let x = left + x;
                    out.push((row, [x - half, y - half, x + half, y + half]));
                }
            }
        }
    }
    out
}

/// Items of different rows that overlap, except bar lines and braces, which join staves.
fn overlaps(boxes: &[(usize, [f32; 4])]) -> Vec<String> {
    let joins = |row: usize| row % ROWS >= Row::JoinedBarLine as usize;
    let mut sorted: Vec<_> = boxes.iter().filter(|b| !joins(b.0)).collect();
    sorted.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    let mut out = Vec::new();
    for (k, (row, a)) in sorted.iter().enumerate() {
        for (other, b) in sorted[k + 1..].iter().take_while(|(_, b)| b[0] < a[2]) {
            if row != other && a[1] < b[3] && b[1] < a[3] {
                out.push(format!("rows {row} and {other}: {a:?} {b:?}"));
            }
        }
    }
    out
}

/// A guitar song with something in every row that is in the way of the next.
fn crowded() -> Score {
    let mut score = guitar_score(14);
    let staff = &mut score.tracks[0].staves[0];
    for (k, bar) in staff.bars.iter_mut().enumerate() {
        for (b, beat) in bar.voices[0].beats.iter_mut().enumerate() {
            let (string, fret) = if (k + b) % 5 == 2 {
                (5, 24)
            } else {
                ((k % 2) as u8, 0)
            };
            for note in &mut beat.notes {
                note.pitch = NotePitch::Fretted { string, fret };
                note.effects.palm_mute = k % 3 == 0;
                note.effects.vibrato = (k % 4 == 1).then_some(model::Vibrato::Slight);
                note.effects.let_ring = k % 4 == 2;
            }
            beat.dynamic = if b == k % 4 { Dynamic::FF } else { Dynamic::P };
            beat.lyrics = vec!["syllable".into(), "two".into()];
        }
    }
    score.master_bars[2].targets.push(DirectionTarget::Coda);
    score.master_bars[4].alternate_endings = 1;
    score
}

/// What overlaps in the page view of `score`, in systems of `width`.
fn overlaps_on_page(score: &Score, width: f32) -> Vec<String> {
    let mut layout = paged(score, width);
    let all: Vec<usize> = (0..layout.column_count()).collect();
    layout.ensure_shown(score, &all);
    let mut out = Vec::new();
    for system in layout.systems() {
        let mut items = Vec::new();
        if let Some(start) = layout.placed_start(system.first) {
            items.extend(boxes(&start, 0.0));
        }
        for index in system.first..system.end {
            let column = layout.placed_column(index).unwrap();
            items.extend(boxes(&column, layout.column_offset(index)));
        }
        out.extend(overlaps(&items));
    }
    out
}

#[test]
fn nothing_in_a_row_of_its_own_touches_another_row() {
    let score = crowded();
    // The check finds what overlaps.
    let (note, chord) = ((0, [0.0, 0.0, 2.0, 2.0]), (8, [1.0, 1.0, 3.0, 3.0]));
    assert_eq!(overlaps(&[note, chord]).len(), 1);
    // Different widths stretch the systems differently.
    for width in [50.0, 75.0, 110.0, 160.0] {
        assert_eq!(
            overlaps_on_page(&score, width),
            Vec::<String>::new(),
            "{width}"
        );
    }
}

/// The same for every test file of alphaTab, in every kind of notation Taktloft draws.
#[test]
fn nothing_touches_in_the_test_files() {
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
            for width in [90.0, 140.0] {
                let found = overlaps_on_page(&imported.score, width);
                assert_eq!(found, Vec::<String>::new(), "{:?}, {width}", file.path());
            }
        }
    }
    assert!(count > 50, "{count}");
}

#[test]
fn a_calm_system_needs_less_room_than_a_crowded_one() {
    let mut score = crowded();
    let calm = guitar_score(14).tracks[0].staves[0].bars[7..].to_vec();
    score.tracks[0].staves[0].bars[7..].clone_from_slice(&calm);
    let layout = paged(&score, 75.0);
    let last = layout.systems().len() - 1;
    let height = |k: usize| layout.placement(k).unwrap().height();
    assert!(
        height(last) + 5.0 < height(0),
        "{} {}",
        height(last),
        height(0)
    );
}

#[test]
fn a_track_gets_the_room_its_header_needs_in_every_system() {
    let score = guitar_score(12);
    let options = Options {
        track_room: 40,
        ..Options::default()
    };
    let mut layout = Layout::new(&score, options);
    layout.set_page(&score, 75.0);
    for k in 0..layout.systems().len() {
        assert!(layout.placement(k).unwrap().height() >= 40.0);
    }
}

#[test]
fn the_line_makes_room_once_and_then_stays() {
    let score = crowded();
    let mut layout = all_columns(&score);
    let before = layout.placement(0).unwrap().clone();
    let count = layout.column_count();
    assert!(
        layout.fit_line(0..count),
        "high and low notes need more than the lanes"
    );
    let after = layout.placement(0).unwrap().clone();
    // By whole staff spaces, so that it doesn't happen for every note.
    for (a, b) in before.staff_tops().iter().zip(after.staff_tops()) {
        assert!(a <= b && (b - a).fract().abs() < 1e-3, "{a} {b}");
    }
    assert!(!layout.fit_line(0..count));
    for index in 0..count {
        let items = boxes(&layout.placed_column(index).unwrap(), 0.0);
        assert_eq!(overlaps(&items), Vec::<String>::new(), "column {index}");
    }

    // Laid out from scratch (a bar was added), the staves stay where they are.
    let mut again = all_columns(&score);
    again.keep_line(&layout);
    assert_eq!(again.placement(0), layout.placement(0));
    // With other staves there is nothing to keep.
    let mut two = guitar_score(3);
    two.tracks.push(two.tracks[0].clone());
    two.tracks[1].staves[0].id = model::IdGen::default().next_id();
    let mut other = all_columns(&two);
    let own = other.placement(0).cloned();
    other.keep_line(&layout);
    assert_eq!(other.placement(0).cloned(), own);
}

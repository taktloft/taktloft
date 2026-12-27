// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages: paper, margins, and which system stands where.

use model::{Amount, Choice, NoteValue, Paper, Switch};

use super::*;
use crate::tests::guitar_score;
use crate::{Layout, Options};

fn on_paper(score: &Score) -> Layout {
    let mut layout = Layout::new(score, Options::default());
    layout.set_paper(score);
    layout
}

/// Every system once and in order, and each between the margins of its page.
fn check(layout: &Layout, score: &Score) {
    let mut next = 0;
    let space = layout.space_mm();
    let bottom = layout.page_size()[1] - score.stylesheet.margins[1] / space;
    for (page, sheet) in layout.pages().iter().enumerate() {
        assert_eq!(sheet.systems.start, next, "page {page}");
        assert_eq!(sheet.systems.len(), sheet.tops.len());
        next = sheet.systems.end;
        let mut above = score.stylesheet.margins[0] / space;
        for (index, &top) in sheet.systems.clone().zip(&sheet.tops) {
            assert!(top >= above - 1e-3, "system {index} is on what is above it");
            above = top + layout.placement(index).unwrap().height();
            assert!(above <= bottom + 1e-2, "system {index} leaves its page");
            let (found, at) = layout.system_on_page(index).unwrap();
            assert_eq!((found, at[1]), (page, top));
        }
    }
    assert_eq!(next, layout.systems().len());
}

#[test]
fn the_pages_have_every_system_once_between_their_margins() {
    let score = guitar_score(200);
    let layout = on_paper(&score);
    check(&layout, &score);
    assert!(layout.pages().len() > 1, "{} pages", layout.pages().len());
    // A4 with a staff of the usual height.
    let space = score.stylesheet.staff_size / 4.0;
    assert_eq!(layout.space_mm(), space);
    assert_eq!(layout.page_size(), [210.0 / space, 297.0 / space]);
    let widest = layout.systems().iter().map(|s| s.width).fold(0.0, f32::max);
    let [.., left, right] = score.stylesheet.margins;
    assert!((widest - (210.0 - left - right) / space).abs() < 0.01);
}

#[test]
fn the_view_without_paper_has_no_pages() {
    let score = guitar_score(10);
    let mut layout = on_paper(&score);
    layout.set_page(&score, 100.0);
    assert!(layout.pages().is_empty());
    assert_eq!(layout.system_on_page(0), None);
    assert!(layout.page_text(&score, 0).glyphs.is_empty());
}

#[test]
fn smaller_paper_and_wider_gaps_take_more_pages() {
    let mut score = guitar_score(200);
    let usual = on_paper(&score).pages().len();
    score.stylesheet.set_amount(Amount::SystemGap, 15.0);
    let gaps = on_paper(&score);
    check(&gaps, &score);
    assert!(gaps.pages().len() > usual);
    let first = &gaps.pages()[0];
    let height = gaps.placement(0).unwrap().height();
    assert!((first.tops[1] - first.tops[0] - height - 15.0).abs() < 1e-3);
    score.stylesheet.paper = Paper::A5;
    let small = on_paper(&score);
    check(&small, &score);
    assert!(small.pages().len() > gaps.pages().len());
}

#[test]
fn music_higher_than_a_page_gets_smaller() {
    let mut score = guitar_score(30);
    for _ in 0..4 {
        let copy = score.tracks.clone();
        score.tracks.extend(copy);
    }
    for style in [Paper::A4, Paper::A5] {
        score.stylesheet.paper = style;
        let mut layout = Layout::new(&score, Options::default());
        layout.set_paper(&score);
        assert!(layout.space_mm() < score.stylesheet.staff_size / 4.0);
        check(&layout, &score);
    }
}

#[test]
fn spread_systems_end_at_the_bottom_margin_except_on_the_last_page() {
    let mut score = guitar_score(200);
    score.stylesheet.set_switch(Switch::SpreadSystems, true);
    let layout = on_paper(&score);
    check(&layout, &score);
    let bottom = layout.page_size()[1] - score.stylesheet.margins[1] / layout.space_mm();
    let end = |page: usize| {
        let sheet = &layout.pages()[page];
        let last = sheet.systems.end - 1;
        sheet.tops.last().unwrap() + layout.placement(last).unwrap().height()
    };
    assert!((end(0) - bottom).abs() < 0.01, "{} {bottom}", end(0));
    score.stylesheet.set_switch(Switch::SpreadSystems, false);
    let close = on_paper(&score);
    let last = layout.pages().len() - 1;
    assert_eq!(layout.pages()[last], close.pages()[last]);
}

#[test]
fn the_last_system_fills_the_width_if_asked() {
    let mut score = guitar_score(9);
    let width = |score: &Score| on_paper(score).systems().last().unwrap().width;
    let short = width(&score);
    score.stylesheet.set_switch(Switch::StretchLast, true);
    let full = on_paper(&score);
    let content = score.stylesheet.content_width();
    assert!(short < content - 1.0, "{short} of {content}");
    assert!((full.systems().last().unwrap().width - content).abs() < 0.01);
}

#[test]
fn an_edit_moves_systems_to_the_pages_a_new_layout_has() {
    let mut score = guitar_score(120);
    let mut layout = on_paper(&score);
    let quarter = score.tracks[0].staves[0].bars[0].voices[0].beats[0].clone();
    for index in [3, 60, 118] {
        let beats = &mut score.tracks[0].staves[0].bars[index].voices[0].beats;
        *beats = (0..16).map(|_| quarter.clone()).collect();
        for beat in beats {
            beat.duration.value = NoteValue::Sixteenth;
        }
        let bar = score.master_bars[index].id;
        let changed = layout.relayout_bar(&score, bar);
        let (first, last) = (changed[0], changed[changed.len() - 1]);
        layout.rebreak(&score, first..last + 1);
        check(&layout, &score);
        let fresh = on_paper(&score);
        assert_eq!(layout.pages(), fresh.pages(), "bar {index}");
    }
}

#[test]
fn a_header_at_a_narrow_margin_pushes_the_music_down() {
    let mut score = guitar_score(200);
    score.stylesheet.margins = [2.0, 2.0, 10.0, 10.0];
    score.stylesheet.header = Default::default();
    let tops = |score: &Score| {
        let layout = on_paper(score);
        [0, 1].map(|page| layout.pages()[page].tops[0] * layout.space_mm())
    };
    let without = tops(&score);
    assert!((without[1] - 2.0).abs() < 1e-3);
    score.stylesheet.header[1] = "Header".into();
    let with = tops(&score);
    assert_eq!(with[0], without[0], "none on the first page");
    assert!(with[1] > without[1] + 1.0);
    score.stylesheet.set_switch(Switch::HeaderFirstPage, true);
    assert!(tops(&score)[0] > without[0] + 1.0);
}

#[test]
fn track_names_move_the_staves_in() {
    let mut score = guitar_score(60);
    let copy = score.tracks[0].clone();
    score.tracks.push(copy);
    score.tracks[0].name = "Lead guitar".into();
    score.tracks[0].short_name = "LG".into();
    let indents = |score: &Score| {
        let mut layout = Layout::new(score, Options::default());
        layout.set_paper(score);
        check(&layout, score);
        [0, 1].map(|system| layout.systems()[system].indent)
    };
    // A song that doesn't say otherwise has them before every system (#809).
    let every = indents(&score);
    assert!(
        every[0] > 5.0 && every[1] > 1.0 && every[1] < every[0],
        "{every:?}"
    );
    score.stylesheet.set_choice(Choice::TrackNames, "first");
    assert_eq!(indents(&score), [every[0], 0.0]);
    score.stylesheet.set_choice(Choice::TrackNames, "never");
    assert_eq!(indents(&score), [0.0; 2]);
}

#[test]
fn strokes_stand_between_the_systems_of_a_page() {
    let mut score = guitar_score(200);
    let copy = score.tracks[0].clone();
    score.tracks.push(copy);
    score.stylesheet.set_amount(Amount::SystemGap, 1.0);
    let layout = on_paper(&score);
    let none = (0..layout.pages().len()).all(|k| layout.page_text(&score, k).quads.is_empty());
    assert!(none, "off by default");
    for spread in [false, true] {
        score.stylesheet.set_switch(Switch::DivideSystems, true);
        score.stylesheet.set_switch(Switch::SpreadSystems, spread);
        let layout = on_paper(&score);
        check(&layout, &score);
        assert!(layout.pages().len() > 1 && layout.pages()[0].tops.len() > 1);
        for (k, sheet) in layout.pages().iter().enumerate() {
            let list = layout.page_text(&score, k);
            // Two for each gap, none after the last system.
            let strokes = &list.quads;
            assert_eq!(strokes.len(), 2 * (sheet.tops.len() - 1));
            for (gap, pair) in strokes.chunks(2).enumerate() {
                let above = sheet.systems.start + gap;
                let room = [
                    sheet.tops[gap] + layout.placement(above).unwrap().height(),
                    sheet.tops[gap + 1],
                ];
                let staves =
                    layout.paper().unwrap().frame.left + layout.systems()[above + 1].indent;
                let half = pair[0].thickness / 2.0;
                let (highest, lowest) = (pair[0].y2 - half, pair[1].y1 + half);
                assert!(highest >= room[0] - 1e-3 && lowest <= room[1] + 1e-3);
                assert!(
                    (highest + lowest - room[0] - room[1]).abs() < 1e-3,
                    "in the middle"
                );
                assert!(
                    pair[0].y1 + half < pair[1].y1 - half,
                    "two strokes, not one"
                );
                assert!(pair[0].x1 < staves && staves < pair[0].x2);
                assert!((pair[0].x1 - staves + 1.2).abs() < 1e-3);
            }
        }
    }
}

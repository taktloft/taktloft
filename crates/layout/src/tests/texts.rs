// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Free text above a staff (#138), the marks for the feel (#139), and free time (#795).

use super::*;
use crate::rows::{self, Row};
use model::{Groove, GrooveTemplate, Section, SwingGrid, TripletFeel};
use timing::Rational;

/// Left and right edge of each text in the text row of drawn staff `staff`: letters next to
/// each other are one text.
fn texts(column: &crate::Column, staff: usize) -> Vec<(f32, f32)> {
    let wanted = rows::index(staff, Row::Text) as u32;
    let mut out: Vec<(f32, f32)> = Vec::new();
    for k in 0..column.runs.len() {
        if column.runs[k].row != wanted {
            continue;
        }
        let (glyphs, _) = rows::items(&column.runs, k, &column.display);
        for g in &column.display.glyphs[glyphs] {
            let right = g.x + g.glyph.metrics().advance * g.size;
            match out.last_mut() {
                Some(last) if (last.1 - g.x).abs() < 0.01 => last.1 = right,
                _ => out.push((g.x, right)),
            }
        }
    }
    out
}

fn with_texts(texts: &[(usize, &str)]) -> Score {
    let mut score = guitar_score(3);
    for &(beat, text) in texts {
        score.tracks[0].staves[0].bars[0].voices[0].beats[beat].text = text.into();
    }
    score
}

fn beat_x(column: &crate::Column, beat: usize) -> f32 {
    let mut x: Vec<f32> = column.beats.iter().map(|b| b.x).collect();
    x.sort_by(f32::total_cmp);
    x.dedup();
    x[beat]
}

#[test]
fn a_text_stands_above_its_beat_over_the_upper_staff() {
    let plain = all_columns(&guitar_score(3));
    assert!(plain.lanes().iter().all(|l| l.text.is_none()));
    let score = with_texts(&[(1, "clean")]);
    let staff = score.tracks[0].staves[0].id;
    assert!(plain.bar_needs_new_lanes(&score, staff, score.master_bars[0].id));
    let layout = all_columns(&score);
    let baseline = layout.lanes()[0].text.expect("a lane for the text");
    assert!(layout.lanes()[1].text.is_none(), "not above the tab too");
    assert!(baseline < layout.staves()[0].top);
    assert!(baseline > layout.system_lanes().bar_number);
    let column = layout.column(0).unwrap();
    let drawn = texts(column, 0);
    assert_eq!(drawn.len(), 1);
    assert!((drawn[0].0 - (beat_x(column, 1) - 0.5)).abs() < 0.01);
    // A short text doesn't make the bar wider.
    assert_eq!(column.width, plain.column(0).unwrap().width);
}

#[test]
fn texts_never_meet_and_stay_inside_their_bar() {
    let long = "a very long text that asks for room";
    for list in [
        &[(0, long), (1, long), (3, long)][..],
        &[(3, long)],
        &[(2, "short"), (3, long)],
    ] {
        let layout = all_columns(&with_texts(list));
        let column = layout.column(0).unwrap();
        let drawn = texts(column, 0);
        assert_eq!(drawn.len(), list.len());
        assert!(drawn[0].0 >= 0.29, "{drawn:?}");
        assert!(drawn.last().unwrap().1 <= column.width - 0.29);
        for pair in drawn.windows(2) {
            assert!(pair[1].0 - pair[0].1 > 0.7, "{drawn:?}");
        }
        for (&(beat, _), edges) in list.iter().zip(&drawn) {
            // At most half of it is left of its beat.
            let middle = (edges.0 + edges.1) / 2.0;
            assert!(middle >= beat_x(column, beat) - 0.01, "{drawn:?}");
        }
    }
}

fn section(score: &mut Score, first_bar: usize, groove: Option<Groove>) {
    score.sections.push(Section {
        id: IdGen::new(9 + first_bar as u64).next_id(),
        first_bar,
        letter: String::new(),
        name: "x".into(),
        groove,
    });
}

/// How many small notes stand in the tempo row of each bar.
fn small_notes(score: &Score) -> Vec<usize> {
    let layout = all_columns(score);
    (0..score.master_bars.len())
        .map(|bar| {
            let column = layout.column(bar).unwrap();
            glyph_count(column, Smufl::MetNoteQuarterUp) + glyph_count(column, Smufl::MetNote8thUp)
        })
        .collect()
}

#[test]
fn a_feel_is_written_where_it_changes_and_so_is_the_way_back() {
    let mut score = guitar_score(5);
    assert_eq!(small_notes(&score), [0; 5]);
    for bar in &mut score.master_bars[1..3] {
        bar.triplet_feel = TripletFeel::Triplet8th;
    }
    assert_eq!(small_notes(&score), [0, 4, 0, 4, 0]);
    // A groove goes before the bars' own feel; the triplet's swing is the same feel.
    let groove = Groove {
        swing: Groove::triplet(),
        ..Groove::default()
    };
    section(&mut score, 2, Some(groove));
    assert_eq!(small_notes(&score), [0, 4, 0, 0, 0]);
    // Another swing has one pair and its percentage.
    score.sections[0].groove = Some(Groove {
        swing: Rational::new(6, 10),
        grid: SwingGrid::Sixteenth,
        ..groove
    });
    assert_eq!(small_notes(&score), [0, 4, 2, 0, 0]);
    // A template without amount changes nothing, so the way back is written.
    score.sections[0].groove = Some(Groove {
        swing: Groove::straight(),
        template: Some(GrooveTemplate::Shuffle),
        amount: 0,
        ..groove
    });
    assert_eq!(small_notes(&score), [0, 4, 4, 0, 0]);
}

/// The heights of the letters F, R and E in ink in a bar, from the top.
fn free(layout: &Layout, bar: usize) -> Vec<f32> {
    let letters: Vec<_> = "FRE".chars().map(text_glyph).collect();
    let glyphs = &layout.column(bar).unwrap().display.glyphs;
    let mut heights: Vec<f32> = glyphs
        .iter()
        .filter(|g| letters.contains(&g.glyph) && g.color == color::INK)
        .map(|g| g.y)
        .collect();
    heights.sort_by(f32::total_cmp);
    heights
}

#[test]
fn free_time_is_written_once_and_the_meter_again_after_it() {
    let mut score = guitar_score(5);
    for bar in &mut score.master_bars[1..3] {
        bar.free_time = true;
    }
    // Another length within free time isn't a meter either.
    score.master_bars[2].time_signature.numerator = 3;
    let layout = all_columns(&score);
    // Nothing above the staves.
    assert!(layout.system_lanes().tempo.is_none());
    // On notation and tab four letters each, from the top line to the bottom line.
    assert_eq!([0, 2, 3, 4].map(|bar| free(&layout, bar).len()), [0; 4]);
    let heights = free(&layout, 1);
    assert_eq!(heights.len(), 8);
    for (staff, letters) in layout.staves().iter().zip(heights.chunks(4)) {
        assert!(letters[0] > staff.top + 0.5 && letters[0] < staff.middle());
        assert!(letters[3] > staff.middle() && letters[3] <= staff.bottom() + 0.5);
        assert!(letters.windows(2).all(|w| w[1] - w[0] >= 1.0));
        let above = letters[0] - staff.top;
        assert!(staff.bottom() - letters[3] < above);
    }
    let meters = [0, 1, 2, 3, 4].map(|bar| {
        let four = glyph_count(layout.column(bar).unwrap(), Smufl::TimeSig4);
        four + glyph_count(layout.column(bar).unwrap(), Smufl::TimeSig3)
    });
    assert_eq!(meters, [4, 0, 0, 4, 0]);
    // The first note stands behind the letters.
    let plain = all_columns(&guitar_score(5));
    let first = |layout: &Layout, bar: usize| layout.column(bar).unwrap().beats[0].x;
    assert!(first(&layout, 1) > first(&plain, 1) + 1.0);
    assert_eq!(first(&layout, 2), first(&plain, 2));
}

/// A bass and a guitar with seven strings: as high as their tab, one letter after the other.
#[test]
fn free_time_fits_every_staff() {
    for strings in [4, 6, 7] {
        let mut score = guitar_score(2);
        score.tracks[0].staves[0].tuning = (0..strings).map(|s| 40 + 5 * s).collect();
        score.master_bars[1].free_time = true;
        let layout = all_columns(&score);
        let tab = layout.staves()[1];
        let height = tab.bottom() - tab.top;
        let letters = free(&layout, 1).split_off(4);
        let step = letters[1] - letters[0];
        assert!((step - height / 4.0).abs() < 0.2, "{strings}: {letters:?}");
        assert!(letters[0] > tab.top && letters[3] <= tab.bottom() + 0.5);
    }
}

#[test]
fn free_time_in_the_first_bar_hides_its_meter() {
    let mut score = guitar_score(3);
    score.master_bars[0].free_time = true;
    let layout = all_columns(&score);
    let four = Smufl::TimeSig4;
    let meters = [0, 1, 2].map(|bar| glyph_count(layout.column(bar).unwrap(), four));
    // Notation and tab, two digits each.
    assert_eq!(meters, [0, 4, 0]);
    assert_eq!([0, 1, 2].map(|bar| free(&layout, bar).len()), [8, 0, 0]);
}

/// Hiding the tempo marks leaves the marks for the feel.
#[test]
fn the_feel_stays_when_the_tempo_is_hidden() {
    let mut score = guitar_score(2);
    score.master_bars[0].triplet_feel = TripletFeel::Dotted8th;
    let style = &mut score.stylesheet;
    style.set_switch(model::Switch::HideTempo, true);
    assert_eq!(small_notes(&score), [4, 4]);
}

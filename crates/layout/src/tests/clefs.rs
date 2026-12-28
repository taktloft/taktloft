// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Clef changes (#177) and octave signs (#178).

use model::OctaveSign::{self, Down8, Down15, Up8, Up15};
use model::{BarClef, Choice, Clef, Switch};

use crate::notation::clef_info;

use super::*;

/// The glyphs of a kind in a column.
fn found(column: &Column, glyph: Smufl) -> Vec<&crate::display::GlyphItem> {
    let glyph = GlyphId::from(glyph);
    let all = column.display.glyphs.iter();
    all.filter(|g| g.glyph == glyph).collect()
}

fn set(score: &mut Score, bar: usize, clef: Clef, octave: Option<OctaveSign>) {
    score.tracks[0].staves[0].bars[bar].set_bar_clef(BarClef { clef, octave });
}

fn sign(score: &mut Score, bar: usize, beats: std::ops::Range<usize>, sign: Option<OctaveSign>) {
    let beats = &mut score.tracks[0].staves[0].bars[bar].voices[0].beats[beats];
    beats.iter_mut().for_each(|b| b.marks.octave = sign);
}

/// The y of the black note heads, by x.
fn heads(column: &Column) -> Vec<f32> {
    let mut heads = found(column, Smufl::NoteheadBlack);
    heads.sort_by(|a, b| a.x.total_cmp(&b.x));
    heads.iter().map(|g| g.y).collect()
}

#[test]
fn a_change_is_announced_smaller_in_front_of_the_bar_line() {
    let mut score = guitar_score(3);
    score.stylesheet.set_switch(Switch::GuitarClefEight, true);
    let plain = all_columns(&score);
    set(&mut score, 1, Clef::Bass, None);
    let layout = all_columns(&score);
    let columns: Vec<_> = (0..3).map(|i| layout.column(i).unwrap()).collect();
    let bass = found(columns[0], Smufl::FClef8vb);
    let full = found(columns[0], Smufl::GClef8vb);
    assert_eq!((bass.len(), full.len()), (1, 1));
    assert!(bass[0].size < full[0].size);
    let last = columns[0].beats.iter().map(|b| b.x).fold(0.0, f32::max);
    assert!(bass[0].x > last + 1.0 && bass[0].x < columns[0].width);
    // And back; nothing at the end of the song.
    assert_eq!(found(columns[1], Smufl::GClef8vb).len(), 1);
    assert_eq!(found(columns[2], Smufl::GClef8vb).len(), 0);
    // The same note is twelve steps further up than in the treble clef.
    let top = |l: &Layout| l.staves()[0].top;
    let (now, before) = (heads(columns[1]), heads(plain.column(1).unwrap()));
    assert!(
        ((before[0] - top(&plain)) - (now[0] - top(&layout)) - 6.0).abs() < 1e-3,
        "{now:?} {before:?}"
    );
}

/// After an edit the bar before the changed one shows the new clef too.
#[test]
fn a_change_lays_out_the_bar_before_it_again() {
    let mut score = guitar_score(4);
    score.stylesheet.set_switch(Switch::GuitarClefEight, true);
    let mut layout = all_columns(&score);
    set(&mut score, 2, Clef::Tenor, None);
    let bar = score.master_bars[2].id;
    layout.relayout_bar(&score, bar);
    layout.lay_out(&score, 0..4);
    let c = |i: usize| found(layout.column(i).unwrap(), Smufl::CClef).len();
    assert_eq!([c(0), c(1), c(2), c(3)], [0, 1, 0, 0]);
    // An 8 below the C clef, as at the other clefs.
    assert_eq!(found(layout.column(1).unwrap(), Smufl::Clef8).len(), 1);
    assert_eq!(glyph_count(layout.column(2).unwrap(), Smufl::GClef8vb), 1);
}

#[test]
fn each_octave_clef_has_its_glyph() {
    let glyph = |clef, octave, up| clef_info(BarClef { clef, octave }, up).glyph;
    let expected = [
        (Down15, Smufl::GClef15mb, Smufl::FClef15mb),
        (Down8, Smufl::GClef8vb, Smufl::FClef8vb),
        (Up8, Smufl::GClef8va, Smufl::FClef8va),
        (Up15, Smufl::GClef15ma, Smufl::FClef15ma),
    ];
    for (octave, treble, bass) in expected {
        assert_eq!(glyph(Clef::Treble, Some(octave), false), treble);
        assert_eq!(glyph(Clef::Bass, Some(octave), false), bass);
    }
    assert_eq!(glyph(Clef::Treble, Some(Up8), true), Smufl::GClef);
    assert_eq!(glyph(Clef::Bass, Some(Up8), true), Smufl::FClef);
    assert_eq!(glyph(Clef::Bass, None, true), Smufl::FClef8vb);
    let plain = clef_info(Clef::Alto, false).top_line;
    let up = BarClef {
        clef: Clef::Alto,
        octave: Some(Up15),
    };
    assert_eq!(clef_info(up, false).top_line, plain + 14);
}

#[test]
fn an_octave_sign_moves_the_notes_and_has_a_bracket() {
    let mut score = guitar_score(3);
    let plain = all_columns(&score);
    sign(&mut score, 0, 2..4, Some(Up8));
    sign(&mut score, 1, 0..1, Some(Up8));
    sign(&mut score, 1, 2..3, Some(Down15));
    let layout = all_columns(&score);
    let column = |i: usize| layout.column(i).unwrap();
    let moved = |i: usize| -> Vec<f32> {
        let staff = |l: &Layout| l.staves()[0].top;
        let (now, was) = (heads(column(i)), heads(plain.column(i).unwrap()));
        let by = |(n, w): (&f32, &f32)| (n - staff(&layout)) - (w - staff(&plain));
        now.iter().zip(&was).map(by).collect()
    };
    let near = |a: Vec<f32>, b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3);
    // An octave is 7 half spaces.
    assert!(near(moved(0), [0.0, 0.0, 3.5, 3.5]), "{:?}", moved(0));
    assert!(near(moved(1), [3.5, 0.0, -7.0, 0.0]), "{:?}", moved(1));
    // One sign for both bars; the bracket goes on over the bar line and ends in a hook.
    let up = [0, 1].map(|i| found(column(i), Smufl::OttavaAlta).len());
    assert_eq!(up, [1, 0]);
    let hooks = |i: usize, down: bool| {
        let lines = column(i).display.quads.iter();
        let hook = |q: &&crate::display::QuadItem| {
            (q.thickness - 0.12).abs() < 1e-4
                && q.x1 == q.x2
                && ((q.y2 - q.y1) - if down { 0.8 } else { -0.8 }).abs() < 1e-3
        };
        lines.filter(hook).count()
    };
    assert_eq!((hooks(0, true), hooks(1, true)), (0, 1));
    assert_eq!(found(column(1), Smufl::QuindicesimaBassaMb).len(), 1);
    // The tab shows the frets that are played, and no signs.
    let lanes = layout.lanes();
    assert!(lanes[0].octave_above.is_some() && lanes[0].octave_below.is_some());
    assert!(lanes[1].octave_above.is_none() && lanes[1].octave_below.is_none());
}

/// A system that starts inside a bracket repeats the sign.
#[test]
fn a_sign_goes_on_in_the_next_system() {
    let mut score = guitar_score(2);
    sign(&mut score, 0, 3..4, Some(Up8));
    sign(&mut score, 1, 0..1, Some(Up8));
    // What a system starts with is a column of its own, before the bar's.
    let signs = |score: &Score| {
        let mut layout = Layout::new(score, Options::default());
        layout.set_page(score, 30.0);
        assert_eq!(layout.systems().len(), 2);
        layout.ensure_shown(score, &[0, 1]);
        let start = layout.start_column(1).unwrap();
        (found(start, Smufl::OttavaAlta).len(), start.width)
    };
    let (count, width) = signs(&score);
    assert_eq!(count, 1);
    sign(&mut score, 0, 3..4, None);
    assert_eq!(signs(&score), (0, width));
}

#[test]
fn the_first_sign_of_a_song_makes_room() {
    let mut score = guitar_score(1);
    let mut layout = all_columns(&score);
    for (sign, first) in [(Up8, 0..1), (Down8, 1..2)] {
        self::sign(&mut score, 0, first, Some(sign));
        let (staff, bar) = (score.tracks[0].staves[0].id, score.master_bars[0].id);
        assert!(layout.bar_needs_new_lanes(&score, staff, bar));
        layout = all_columns(&score);
        assert!(!layout.bar_needs_new_lanes(&score, staff, bar));
    }
}

/// #823: usual guitar notation has no 8 at the clef; one written as it sounds has it above.
#[test]
fn a_guitars_clef_has_no_eight_unless_the_page_says_so() {
    let mut score = guitar_score(3);
    set(&mut score, 1, Clef::Treble, Some(Up8));
    set(&mut score, 2, Clef::Tenor, None);
    let count = |score: &Score, glyph| {
        let layout = all_columns(score);
        let columns = (0..3).map(|i| found(layout.column(i).unwrap(), glyph).len());
        columns.sum::<usize>()
    };
    let clefs = [Smufl::GClef, Smufl::GClef8va, Smufl::GClef8vb, Smufl::Clef8];
    assert_eq!(clefs.map(|glyph| count(&score, glyph)), [1, 1, 0, 0]);
    let without = all_columns(&score);
    score.stylesheet.set_switch(Switch::GuitarClefEight, true);
    assert_eq!(clefs.map(|glyph| count(&score, glyph)), [1, 0, 1, 1]);
    // The notes stay where they are.
    let with = all_columns(&score);
    let on_staff = |layout: &Layout, i: usize| heads(layout.column(i).unwrap());
    assert!((0..3).all(|i| on_staff(&with, i) == on_staff(&without, i)));
}

fn after(score: &mut Score) {
    score.stylesheet.set_choice(Choice::ClefChanges, "after");
}

#[test]
fn a_change_can_stand_after_the_bar_line() {
    let mut score = guitar_score(3);
    set(&mut score, 1, Clef::Bass, None);
    score.master_bars[1].key_signature.accidentals = 2;
    let before = all_columns(&score);
    after(&mut score);
    let layout = all_columns(&score);
    let column = |i: usize| layout.column(i).unwrap();
    assert_eq!(found(column(0), Smufl::FClef).len(), 0);
    let clef = found(column(1), Smufl::FClef);
    let sharps = found(column(1), Smufl::AccidentalSharp);
    assert!(clef[0].size < found(column(0), Smufl::GClef)[0].size);
    let right = clef[0].x + clef[0].glyph.width() * clef[0].size;
    assert!(clef[0].x > 0.0 && right < sharps[0].x, "{right}");
    // Its room moves from the end of one bar to the start of the next.
    let width = |l: &Layout, i: usize| l.column(i).unwrap().width;
    assert!(width(&layout, 0) <= width(&before, 0));
    assert!(column(1).beats[0].x > before.column(1).unwrap().beats[0].x + 1.0);
    // Without a signature, the first note comes after the clef.
    let last = found(column(2), Smufl::GClef)[0];
    assert!(last.x + last.glyph.width() * last.size < column(2).beats[0].x0);
}

/// A system that starts with the new clef has only that, in full size.
#[test]
fn a_change_after_the_bar_line_is_not_announced() {
    let mut score = guitar_score(2);
    set(&mut score, 1, Clef::Bass, None);
    let paged = |score: &Score, width: f32| {
        let mut layout = Layout::new(score, Options::default());
        layout.set_page(score, width);
        layout.ensure_shown(score, &[0, 1]);
        layout
    };
    let clefs =
        |layout: &Layout, i: usize| found(&layout.placed_column(i).unwrap(), Smufl::FClef).len();
    let narrow = paged(&score, 30.0);
    assert_eq!([clefs(&narrow, 0), clefs(&narrow, 1)], [1, 0]);
    after(&mut score);
    let narrow = paged(&score, 30.0);
    assert_eq!(narrow.systems().len(), 2);
    assert_eq!([clefs(&narrow, 0), clefs(&narrow, 1)], [0, 0]);
    let start = narrow.placed_start(1).unwrap();
    assert_eq!(found(&start, Smufl::FClef).len(), 1);
    // The first note is as far from it as with the usual place, also for the playhead.
    let first = |layout: &Layout| {
        let system = layout.systems()[1];
        let x = layout.placed_column(1).unwrap().beats[0].x;
        let start = layout.start_column(1).unwrap().width;
        assert!((start - system.start_width).abs() < 1e-4);
        let natural = layout.column(1).unwrap();
        let natural = natural.fixed + (natural.beats[0].x - natural.fixed) * system.scale;
        assert!((layout.natural_offset(1) + natural - layout.column_offset(1) - x).abs() < 1e-3);
        layout.column_offset(1) + x
    };
    let changed = first(&narrow);
    score.stylesheet.set_choice(Choice::ClefChanges, "before");
    let same = first(&paged(&score, 30.0));
    assert!((changed - same).abs() < 1e-3, "{changed} {same}");
    // In one system the small clef is there.
    after(&mut score);
    let wide = paged(&score, 500.0);
    assert_eq!(wide.systems().len(), 1);
    assert_eq!([clefs(&wide, 0), clefs(&wide, 1)], [0, 1]);
}

/// A repeat sign stays at the bar line, before the clef; where a system starts, no gap is left.
#[test]
fn a_repeat_sign_stands_before_the_clef() {
    let mut score = guitar_score(2);
    set(&mut score, 1, Clef::Bass, None);
    score.master_bars[1].repeat_start = true;
    after(&mut score);
    let layout = all_columns(&score);
    let column = layout.column(1).unwrap();
    let dots = found(column, Smufl::RepeatDot);
    let clef = found(column, Smufl::FClef)[0].x;
    assert!(dots.iter().all(|dot| dot.x < clef));
    let first = |score: &Score| {
        let mut layout = Layout::new(score, Options::default());
        layout.set_page(score, 30.0);
        layout.ensure_shown(score, &[1]);
        layout.column_offset(1) + layout.placed_column(1).unwrap().beats[0].x
    };
    let after = first(&score);
    score.stylesheet.set_choice(Choice::ClefChanges, "before");
    assert!((after - first(&score)).abs() < 1e-3);
}

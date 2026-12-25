// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Slash notation (#176) and the marks of guitar techniques (#185).

use super::*;
use model::{Golpe, Rasgueado, Vibrato, slide};

fn notes(score: &mut Score) -> &mut Vec<Beat> {
    &mut score.tracks[0].staves[0].bars[0].voices[0].beats
}

fn first(score: &Score) -> crate::Column {
    all_columns(score).column(0).unwrap().clone()
}

/// The x of each drawing of a glyph.
fn places(column: &crate::Column, glyph: Smufl) -> Vec<(f32, f32)> {
    let glyph = crate::glyphs::GlyphId::from(glyph);
    let glyphs = column.display.glyphs.iter().filter(|g| g.glyph == glyph);
    glyphs.map(|g| (g.x, g.y)).collect()
}

/// A staff of slashes goes above the standard notation, or stands alone.
#[test]
fn a_slash_staff_is_above_the_other_staves() {
    let mut score = guitar_score(1);
    let of = |score: &Score| {
        let layout = all_columns(score);
        let kinds: Vec<StaffKind> = layout.staves().iter().map(|s| s.kind).collect();
        (kinds, layout.model_staves()[0].clone())
    };
    score.tracks[0].notation.slash = true;
    let (kinds, model) = of(&score);
    assert_eq!(
        kinds,
        [StaffKind::Slash, StaffKind::Standard, StaffKind::Tab]
    );
    assert_eq!(
        (model.slash, model.standard, model.tab, model.on_lines()),
        (Some(0), Some(1), Some(2), Some(1))
    );
    score.tracks[0].notation.standard = false;
    let (kinds, model) = of(&score);
    assert_eq!(kinds, [StaffKind::Slash, StaffKind::Tab]);
    assert_eq!(model.on_lines(), None);
    score.tracks[0].notation.tab = false;
    let (kinds, model) = of(&score);
    assert_eq!(kinds, [StaffKind::Slash]);
    assert_eq!(model.on_lines(), Some(0));
    // One line of the five is drawn.
    assert_eq!(all_columns(&score).staves()[0].drawn_lines(), 2..3);
}

/// Every beat is a slash on the middle line, whatever its notes are.
#[test]
fn slashes_show_the_rhythm_only() {
    let mut score = guitar_score(1);
    score.tracks[0].notation = Notation {
        standard: false,
        tab: false,
        slash: true,
    };
    let beats = notes(&mut score);
    for (beat, value) in
        beats
            .iter_mut()
            .zip([NoteValue::Whole, NoteValue::Half, NoteValue::Quarter])
    {
        beat.duration = duration(value);
    }
    beats[3].notes.clear();
    let middle = all_columns(&score).staves()[0].middle();
    let column = first(&score);
    for glyph in [
        Smufl::NoteheadSlashWhole,
        Smufl::NoteheadSlashHalf,
        Smufl::NoteheadSlash,
    ] {
        let places = places(&column, glyph);
        assert_eq!(places.len(), 1, "{glyph:?}");
        assert_eq!(places[0].1, middle);
    }
    assert_eq!(glyph_count(&column, Smufl::RestQuarter), 1);
    assert_eq!(glyph_count(&column, Smufl::NoteheadBlack), 0);
}

/// A slashed beat has a slash in the standard notation and in the tab, no heads and frets.
#[test]
fn a_slashed_beat_is_a_slash_on_every_staff() {
    let mut score = guitar_score(1);
    let plain = first(&score);
    assert_eq!(glyph_count(&plain, Smufl::NoteheadSlash), 0);
    let heads = glyph_count(&plain, Smufl::NoteheadBlack);
    notes(&mut score)[1].marks.slashed = true;
    let column = first(&score);
    let slashes = places(&column, Smufl::NoteheadSlash);
    assert_eq!(slashes.len(), 2);
    assert_eq!(glyph_count(&column, Smufl::NoteheadBlack), heads - 1);
    let layout = all_columns(&score);
    let mut middles: Vec<f32> = layout
        .staves()
        .iter()
        .map(crate::StaffLayout::middle)
        .collect();
    middles.sort_by(f32::total_cmp);
    let mut ys: Vec<f32> = slashes.iter().map(|s| s.1).collect();
    ys.sort_by(f32::total_cmp);
    assert_eq!(ys, middles);
    // It is still there to click on, with its note.
    assert!(column.beats.iter().all(|b| b.note_count == 1));
}

/// The rests of a second voice keep clear of the slashes of the first.
#[test]
fn rests_beside_slashes_move_further_away() {
    let mut score = guitar_score(1);
    score.tracks[0].notation = Notation::STANDARD_ONLY;
    let mut second = notes(&mut score).clone();
    let mut ids = IdGen::new(77);
    for beat in &mut second {
        beat.id = ids.next_id();
        beat.notes.clear();
    }
    score.tracks[0].staves[0].bars[0].voices.push(Voice {
        slot: 1,
        beats: second,
    });
    let y = |score: &Score| places(&first(score), Smufl::RestQuarter)[0].1;
    let before = y(&score);
    notes(&mut score)[0].marks.slashed = true;
    assert_eq!(y(&score), before + 1.0);
    // A slashed rest is only a rest.
    notes(&mut score)[0].notes.clear();
    let rests = places(&first(&score), Smufl::RestQuarter);
    assert!(rests.iter().all(|r| r.1 <= before));
}

#[test]
fn a_golpe_is_an_asterisk_or_a_letter_also_on_rests() {
    let mut score = guitar_score(1);
    let beats = notes(&mut score);
    beats[0].marks.golpe = Some(Golpe::Finger);
    beats[1].marks.golpe = Some(Golpe::Thumb);
    beats[2].marks.golpe = Some(Golpe::Finger);
    beats[2].notes.clear();
    let column = first(&score);
    let fingers = places(&column, Smufl::GuitarGolpe);
    assert_eq!(fingers.len(), 2);
    assert_eq!(glyph_count(&column, text_glyph('p')), 1);
    let layout = all_columns(&score);
    let tab = layout.staves()[1];
    assert!(fingers.iter().all(|f| f.1 < tab.top));
    assert!((fingers[0].0 - column.beats[0].x).abs() < 1.0);
}

#[test]
fn a_rasgueado_names_its_fingers_once_per_run() {
    let mut score = guitar_score(1);
    let beats = notes(&mut score);
    beats[0].marks.rasgueado = Some(Rasgueado::AmiTriplet);
    beats[1].marks.rasgueado = Some(Rasgueado::AmiAnapaest);
    let same = first(&score);
    // The same fingers in another rhythm look the same.
    let one = glyph_count(&same, text_glyph('g'));
    assert_eq!(one, 1);
    notes(&mut score)[1].marks.rasgueado = Some(Rasgueado::Ii);
    // Its label is there, though without "rasg." where that has no room.
    let other = first(&score);
    assert_eq!(glyph_count(&other, text_glyph('i')), 1 + 2);
}

/// The lines over the tab: wide by hand is another glyph, with the bar another line.
#[test]
fn each_vibrato_has_its_own_line() {
    let mut score = guitar_score(1);
    let plain = first(&score);
    let wide = |c: &crate::Column| glyph_count(c, Smufl::GuitarWideVibratoStroke);
    notes(&mut score)[0].notes[0].effects.vibrato = Some(Vibrato::Slight);
    let slight = first(&score);
    assert_eq!(wide(&slight), 0);
    notes(&mut score)[0].notes[0].effects.vibrato = Some(Vibrato::Wide);
    assert!(wide(&first(&score)) > 1);
    notes(&mut score)[0].notes[0].effects.vibrato = None;
    let height = |score: &Score| {
        let column = first(score);
        let lines = &column.display.quads[..];
        let extra = lines.len() - plain.display.quads.len();
        assert!(extra > 4, "{extra}");
        let tab = all_columns(score).staves()[1].top;
        let saw = lines.iter().filter(|q| {
            q.kind == quad_kind::LINE && q.y1 < tab && q.y2 < tab && q.y1 != q.y2 && q.x1 != q.x2
        });
        let ends = saw.flat_map(|q| [q.y1, q.y2]);
        let (low, high) = ends.fold((f32::MIN, f32::MAX), |(l, h), y| (l.max(y), h.min(y)));
        low - high
    };
    notes(&mut score)[0].marks.bar_vibrato = Some(Vibrato::Slight);
    let slight = height(&score);
    notes(&mut score)[0].marks.bar_vibrato = Some(Vibrato::Wide);
    assert!(height(&score) > slight);
}

/// A legato slur is one curve over all its beats and goes on over the bar line.
#[test]
fn a_legato_slur_is_drawn_over_the_beats_it_joins() {
    let quads = |marked: &[(usize, usize)], bar: usize| {
        let mut score = guitar_score(2);
        score.tracks[0].notation = Notation::STANDARD_ONLY;
        let plain = all_columns(&score).column(bar).unwrap().display.quads.len();
        for &(bar, beat) in marked {
            let bar = &mut score.tracks[0].staves[0].bars[bar];
            bar.voices[0].beats[beat].marks.legato = true;
        }
        let column = all_columns(&score).column(bar).unwrap().clone();
        column.display.quads.len() - plain
    };
    assert!(quads(&[(0, 0)], 0) > 3);
    // Three beats have one slur, two pairs have two.
    assert!(quads(&[(0, 0), (0, 1)], 0) < quads(&[(0, 0), (0, 2)], 0) + 20);
    assert_eq!(quads(&[(0, 0)], 1), 0);
    assert!(quads(&[(0, 3)], 0) > 3);
    assert!(quads(&[(0, 3)], 1) > 3);
    // The last beat of the song has nothing to go to.
    assert_eq!(quads(&[(1, 3)], 1), 0);
}

#[test]
fn a_pick_scrape_is_a_jagged_line_behind_the_note() {
    let ends = |flags: u8| -> Option<(f32, f32)> {
        let mut score = guitar_score(1);
        score.tracks[0].notation = Notation::TAB_ONLY;
        let plain = first(&score).display.quads.len();
        notes(&mut score)[0].notes[0].effects.slide_flags = flags;
        let column = first(&score);
        if column.display.quads.len() == plain {
            return None;
        }
        let x = column.beats[0].x;
        let tab = all_columns(&score).staves()[0];
        let lines = column.display.quads.iter();
        let mut lines = lines.filter(|q| {
            q.kind == quad_kind::LINE
                && q.x1 > x
                && q.x2 < x + 4.0
                && q.x2 > q.x1
                && q.y2 != q.y1
                && q.y1 > tab.top
        });
        let from = lines.next().unwrap().y1;
        Some((from, lines.next_back().unwrap().y2))
    };
    let (from, to) = ends(slide::SCRAPE_DOWN).unwrap();
    assert!(to > from);
    let (from, to) = ends(slide::SCRAPE_UP).unwrap();
    assert!(to < from);
}

/// The parts of a legato slur, one per bar, as the quads of its curve from left to right.
fn slur_parts(score: &Score, plain: &Score) -> Vec<Vec<crate::display::QuadItem>> {
    let (with, without) = (all_columns(score), all_columns(plain));
    (0..score.master_bars.len())
        .map(|bar| {
            let of = |layout: &crate::Layout| layout.column(bar).unwrap().display.quads.clone();
            let plain = of(&without);
            of(&with)
                .into_iter()
                .filter(|q| !plain.contains(q))
                .collect()
        })
        .collect()
}

/// Checks that the parts of the slur over the beats of `marked` (bar, beat) meet at each bar line,
/// as high, as steep and as thick, and returns them.
fn meeting(
    notation: Notation,
    bars: usize,
    marked: &[(usize, usize)],
    change: impl Fn(&mut Score),
) -> Vec<Vec<crate::display::QuadItem>> {
    let mut plain = guitar_score(bars);
    plain.tracks[0].notation = notation;
    change(&mut plain);
    let mut score = plain.clone();
    for &(bar, beat) in marked {
        let bar = &mut score.tracks[0].staves[0].bars[bar];
        bar.voices[0].beats[beat].marks.legato = true;
    }
    let parts = slur_parts(&score, &plain);
    let layout = all_columns(&score);
    // Of short straight pieces of a curve, so not quite equal.
    let angle = |q: &crate::display::QuadItem| (q.y2 - q.y1).atan2(q.x2 - q.x1);
    for bar in 0..bars - 1 {
        let (Some(last), Some(first)) = (parts[bar].last(), parts[bar + 1].first()) else {
            continue;
        };
        assert!((last.x2 - layout.column(bar).unwrap().width).abs() < 1e-3);
        assert!(first.x1.abs() < 1e-3);
        assert!((last.y2 - first.y1).abs() < 1e-3, "{last:?} {first:?}");
        assert!(
            (angle(last) - angle(first)).abs() < 0.2,
            "{last:?} {first:?}"
        );
        assert!(
            (last.thickness - first.thickness).abs() < 0.03,
            "{last:?} {first:?}"
        );
    }
    parts
}

fn raise(score: &mut Score, bar: usize, beat: usize, string: u8, fret: u8) {
    let bar = &mut score.tracks[0].staves[0].bars[bar];
    bar.voices[0].beats[beat].notes[0].pitch = NotePitch::Fretted { string, fret };
}

/// A slur over a bar line looks like one arch, on the staff and in the tab.
#[test]
fn the_parts_of_a_legato_slur_meet_at_the_bar_line() {
    let whole: Vec<_> = (0..4).map(|beat| (0, beat)).collect();
    for notation in [Notation::STANDARD_ONLY, Notation::TAB_ONLY] {
        // From a low note over a high one to one in between.
        let parts = meeting(notation, 2, &whole, |score| {
            raise(score, 0, 1, 5, 3);
            raise(score, 1, 0, 3, 2);
        });
        assert!(!parts[0].is_empty() && !parts[1].is_empty());
        // It rises, and it is on its way down at the bar line.
        let top = parts[0].iter().map(|q| q.y2).fold(f32::MAX, f32::min);
        assert!(parts[0][0].y1 > top + 0.5);
        assert!(parts[0].last().unwrap().y2 > top + 0.1);
        assert!(parts[1].iter().all(|q| q.y2 > q.y1));
    }
}

#[test]
fn a_legato_slur_over_three_and_more_bars_is_one_arch() {
    for bars in [3, 5] {
        let last = bars - 1;
        let marked: Vec<_> = (0..last)
            .flat_map(|bar| (0..4).map(move |beat| (bar, beat)))
            .chain([(last, 0)])
            .collect();
        for notation in [Notation::STANDARD_ONLY, Notation::TAB_ONLY] {
            let parts = meeting(notation, bars, &marked, |_| {});
            assert!(parts.iter().all(|p| p.len() > 3));
            // Up at first, down at last.
            assert!(parts[0][0].y2 < parts[0][0].y1);
            let end = parts[last].last().unwrap();
            assert!(end.y2 > end.y1);
        }
    }
}

/// Every part depends on the whole slur, so an edit in one of its bars moves them all.
#[test]
fn an_edit_under_a_long_legato_slur_lays_out_all_its_bars() {
    let mut score = guitar_score(5);
    score.tracks[0].notation = Notation::STANDARD_ONLY;
    for bar in score.tracks[0].staves[0].bars.iter_mut().take(4) {
        for beat in &mut bar.voices[0].beats {
            beat.marks.legato = true;
        }
    }
    let mut layout = all_columns(&score);
    raise(&mut score, 0, 0, 3, 2);
    let changed = layout.relayout_bar(&score, score.master_bars[0].id);
    let fresh = all_columns(&score);
    for bar in 0..5 {
        assert!(layout.column(bar) == fresh.column(bar), "bar {bar}");
    }
    assert_eq!(changed, [0, 1, 2, 3, 4]);
}

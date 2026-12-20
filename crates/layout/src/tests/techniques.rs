// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Technique marks: hammer-ons, tremolo picking, trills, slaps, fades and the whammy bar.

use super::*;

#[test]
fn hammer_ons_and_pull_offs_are_marked_over_the_tab() {
    let mut score = guitar_score(1);
    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    for (beat, fret) in beats.iter_mut().zip([5, 7, 5, 3]) {
        beat.notes[0].pitch = fretted(3, fret);
    }
    beats[0].notes[0].effects.hammer_pull = true;
    beats[1].notes[0].effects.hammer_pull = true;
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, text_glyph('H')), 1);
    assert_eq!(glyph_count(column, text_glyph('P')), 1);
}

#[test]
fn tremolo_picking_draws_slashes_on_the_standard_and_the_tab_stem() {
    let mut score = guitar_score(1);
    let plain = all_columns(&score);
    assert_eq!(glyph_count(plain.column(0).unwrap(), Smufl::Tremolo2), 0);
    first_beat(&mut score).marks.tremolo_picking = 2;
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    // One on the stem in standard notation, one on the tab's rhythm stem.
    assert_eq!(glyph_count(column, Smufl::Tremolo2), 2);
    assert_eq!(glyph_count(column, Smufl::Tremolo1), 0);
    let (standard, tab) = (layout.staves()[0], layout.staves()[1]);
    let slashes: Vec<_> = column
        .display
        .glyphs
        .iter()
        .filter(|g| g.glyph == crate::glyphs::GlyphId::from(Smufl::Tremolo2))
        .collect();
    assert!(slashes[0].y > standard.top - 4.0 && slashes[0].y < standard.bottom() + 5.0);
    assert!(slashes[1].y > tab.bottom() && slashes[1].y < tab.bottom() + 4.5);
}

#[test]
fn tremolo_picking_goes_on_the_notes_side_of_a_beam() {
    let mut ids = IdGen::default();
    let master = vec![master_bar(&mut ids, ts(4, 4))];
    let mut beats: Vec<Beat> = (0..8)
        .map(|_| beat(&mut ids, NoteValue::Eighth, &[fretted(3, 5)]))
        .collect();
    beats[0].marks.tremolo_picking = 3;
    let score = Score {
        master_bars: master,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, vec![bar(beats)])],
        ..Score::default()
    };
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    let slash = column
        .display
        .glyphs
        .iter()
        .filter(|g| g.glyph == crate::glyphs::GlyphId::from(Smufl::Tremolo3))
        .min_by(|a, b| a.y.total_cmp(&b.y))
        .expect("a slash glyph");
    let beam = column
        .display
        .quads
        .iter()
        .find(|q| q.kind == quad_kind::BEAM && q.color == color::INK)
        .expect("a beam");
    let staff = layout.staves()[0];
    // The tab's slash (below the staves) is the other one; this is the standard staff's.
    assert!(slash.y < staff.bottom() + 6.0);
    if beam.y1 > staff.middle() {
        assert!(slash.y < beam.y1, "above the beam of a down stem");
    } else {
        assert!(slash.y > beam.y1, "below the beam of an up stem");
    }
}

#[test]
fn trills_slaps_fades_and_the_whammy_bar_get_their_lanes() {
    let plain = Layout::new(&guitar_score(1), Options::default());
    let tab = 1;
    assert_eq!(plain.lanes()[tab], crate::Lanes::default());

    let mut score = guitar_score(1);
    first_beat(&mut score).notes[0].effects.trill = Some(3);
    first_beat(&mut score).marks.slap = Some(model::Slap::Pop);
    first_beat(&mut score).marks.fade = Some(model::Fade::In);
    score.tracks[0].staves[0].bars[0].voices[0].beats[1]
        .marks
        .whammy = Some(model::Bend {
        origin: (0.0, 0.0),
        middle1: (50.0, -100.0),
        middle2: (50.0, -100.0),
        destination: (100.0, 0.0),
    });
    let layout = all_columns(&score);
    let lanes = layout.lanes()[tab];
    let marks = lanes.marks.expect("a marks lane");
    let whammy = lanes.whammy.expect("a whammy lane");
    assert!(marks < whammy, "the text lanes lie above the whammy lane");
    assert!(marks < layout.staves()[tab].top);
    assert!(lanes.palm_mute.is_none() && lanes.bend.is_none());
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::OrnamentTrill), 1);
    assert_eq!(glyph_count(column, text_glyph('P')), 1, "pop");
    // The label "-full" is drawn below the curve's resting line.
    assert!(
        column
            .display
            .glyphs
            .iter()
            .any(|g| g.glyph == text_glyph('f') && g.y > whammy)
    );
}

#[test]
fn a_ring_break_splits_the_let_ring_line_and_starts_a_new_label() {
    let mut score = guitar_score(1);
    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    for beat in beats.iter_mut() {
        beat.notes[0].effects.let_ring = true;
    }
    // "let ring" has one g: one label for one line.
    let label = |score: &Score| {
        let layout = all_columns(score);
        glyph_count(layout.column(0).unwrap(), text_glyph('g'))
    };
    assert_eq!(label(&score), 1);
    score.tracks[0].staves[0].bars[0].voices[0].beats[2]
        .marks
        .ring_break = true;
    assert_eq!(label(&score), 2);
    // A break on a beat that doesn't ring ends the line there without a second label.
    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    beats[2].marks.ring_break = false;
    beats[2].notes[0].effects.let_ring = false;
    beats[3].notes[0].effects.let_ring = false;
    beats[2].marks.ring_break = true;
    assert_eq!(label(&score), 1);
}

#[test]
fn a_let_ring_run_too_short_for_its_label_is_drawn_without_it() {
    let mut score = guitar_score(1);
    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    for beat in beats.iter_mut() {
        beat.duration.value = NoteValue::ThirtySecond;
        beat.notes[0].effects.let_ring = true;
    }
    beats[1].marks.ring_break = true;
    let layout = all_columns(&score);
    // The first run is one narrow beat: its label would run into the second one's.
    assert_eq!(glyph_count(layout.column(0).unwrap(), text_glyph('g')), 1);
}

#[test]
fn tremolo_picking_is_drawn_on_a_whole_note_without_a_stem() {
    let mut ids = IdGen::default();
    let master = vec![master_bar(&mut ids, ts(4, 4))];
    let mut beats = vec![beat(&mut ids, NoteValue::Whole, &[fretted(3, 5)])];
    beats[0].marks.tremolo_picking = 3;
    let score = Score {
        master_bars: master,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, vec![bar(beats)])],
        ..Score::default()
    };
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    // One set of slashes beside the notehead in standard notation, one under the tab.
    assert_eq!(glyph_count(column, Smufl::Tremolo3), 2);
    let (standard, tab) = (layout.staves()[0], layout.staves()[1]);
    let slashes: Vec<_> = column
        .display
        .glyphs
        .iter()
        .filter(|g| g.glyph == crate::glyphs::GlyphId::from(Smufl::Tremolo3))
        .collect();
    assert!(slashes[0].y > standard.top - 4.0 && slashes[0].y < standard.bottom() + 4.0);
    assert!(slashes[1].y > tab.bottom() && slashes[1].y < tab.bottom() + 4.5);
}

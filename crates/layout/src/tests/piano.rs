// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sustain pedal under a piano's staves and the fingers of its notes (#238).

use model::Pedal::{self, Change, Down, Up};

use super::*;

/// How thick the pedal's line is.
const LINE: f32 = 0.13;

/// Bars of quarters E5 in both hands.
fn piano(bars: usize) -> Score {
    let mut ids = IdGen::default();
    let master_bars = (0..bars).map(|_| master_bar(&mut ids, ts(4, 4))).collect();
    let mut hand = || -> Vec<Bar> {
        let quarter = |ids: &mut IdGen| {
            let note = NotePitch::Pitched { midi: 76 };
            beat(ids, NoteValue::Quarter, &[note])
        };
        let content = (0..bars).map(|_| bar((0..4).map(|_| quarter(&mut ids)).collect()));
        content.collect()
    };
    let (right, left) = (hand(), hand());
    let mut track = track(&mut ids, InstrumentKind::Pitched, right);
    let lower = Staff {
        id: ids.next_id(),
        bars: left,
        ..track.staves[0].clone()
    };
    track.staves.push(lower);
    Score {
        master_bars,
        tracks: vec![track],
        ..Score::default()
    }
}

fn mark(score: &mut Score, (staff, bar, beat): (usize, usize, usize), mark: Option<Pedal>) {
    let bar = &mut score.tracks[0].staves[staff].bars[bar];
    bar.voices[0].beats[beat].marks.pedal = mark;
}

/// The lines of the pedal in a column.
fn lines(layout: &Layout, bar: usize) -> Vec<[f32; 4]> {
    let quads = layout.column(bar).unwrap().display.quads.iter();
    quads
        .filter(|q| q.kind == quad_kind::LINE && (q.thickness - LINE).abs() < 1e-4)
        .map(|q| [q.x1, q.y1, q.x2, q.y2])
        .collect()
}

/// Whether the level part of the line covers `x`.
fn covers(lines: &[[f32; 4]], x: f32, y: f32) -> bool {
    let mut level = lines.iter().filter(|l| l[1] == y && l[3] == y);
    level.any(|l| l[0] <= x && x <= l[2])
}

#[test]
fn a_line_runs_from_the_press_to_the_lift_below_the_lowest_staff() {
    let mut score = piano(3);
    let plain = all_columns(&score);
    assert!(plain.lanes().iter().all(|lanes| lanes.pedal.is_none()));
    assert!((0..3).all(|bar| lines(&plain, bar).is_empty()));
    mark(&mut score, (0, 0, 1), Some(Down));
    mark(&mut score, (1, 1, 2), Some(Change));
    mark(&mut score, (1, 2, 1), Some(Up));
    let layout = all_columns(&score);
    assert_eq!(layout.lanes()[0].pedal, None);
    let y = layout.lanes()[1].pedal.expect("a lane under the left hand");
    assert!(y > layout.staves()[1].bottom());
    assert!(layout.height() > plain.height());

    let widths = [0, 1, 2].map(|bar| layout.column(bar).unwrap().width);
    let drawn = [0, 1, 2].map(|bar| lines(&layout, bar));
    // From the second beat, with a hook, to the end of the bar.
    let start = drawn[0].iter().map(|l| l[0]).fold(f32::MAX, f32::min);
    assert!(
        start > widths[0] / 4.0 && start < widths[0] / 2.0,
        "{drawn:?}"
    );
    assert!(covers(&drawn[0], widths[0], y));
    let hooks = |lines: &[[f32; 4]]| lines.iter().filter(|l| l[0] == l[2]).count();
    assert_eq!(drawn.each_ref().map(|lines| hooks(lines)), [1, 0, 1]);
    // Through the second bar, with a notch.
    assert!(covers(&drawn[1], 0.0, y) && covers(&drawn[1], widths[1], y));
    let slanted = drawn[1].iter().filter(|l| l[1] != l[3]);
    assert_eq!(slanted.count(), 2);
    // It ends at the lift.
    let end = drawn[2].iter().map(|l| l[2]).fold(0.0, f32::max);
    assert!(covers(&drawn[2], 0.0, y) && end < widths[2] / 2.0);
}

#[test]
fn a_pedal_that_is_never_lifted_ends_with_the_song() {
    let mut score = piano(2);
    mark(&mut score, (1, 0, 0), Some(Down));
    // Means nothing: the pedal is up in no other way.
    let layout = all_columns(&score);
    let last = lines(&layout, 1);
    let width = layout.column(1).unwrap().width;
    let end = last.iter().map(|l| l[2]).fold(0.0, f32::max);
    assert!(end < width && end > width - 1.0, "{last:?}");
    assert!(last.iter().any(|l| l[0] == l[2]), "a hook");
    // Lifting what isn't down draws nothing.
    let mut score = piano(1);
    mark(&mut score, (1, 0, 0), Some(Up));
    assert!(lines(&all_columns(&score), 0).is_empty());
}

#[test]
fn the_classic_signs_take_the_place_of_the_line() {
    let mut score = piano(2);
    mark(&mut score, (1, 0, 0), Some(Down));
    mark(&mut score, (1, 0, 2), Some(Change));
    mark(&mut score, (1, 1, 1), Some(Up));
    score
        .stylesheet
        .set_choice(model::Choice::PedalMarks, "classic");
    let layout = all_columns(&score);
    let signs = |bar: usize| {
        let y = layout.lanes()[1].pedal.unwrap();
        let glyphs = layout.column(bar).unwrap().display.glyphs.iter();
        let of = |glyph: Smufl| GlyphId::from(glyph);
        let mut signs: Vec<(f32, bool)> = glyphs
            .filter(|g| g.y == y)
            .filter_map(|g| match g.glyph {
                glyph if glyph == of(Smufl::KeyboardPedalPed) => Some((g.x, true)),
                glyph if glyph == of(Smufl::KeyboardPedalUp) => Some((g.x, false)),
                _ => None,
            })
            .collect();
        signs.sort_by(|a, b| a.0.total_cmp(&b.0));
        signs.into_iter().map(|s| s.1).collect::<Vec<_>>()
    };
    assert_eq!(signs(0), [true, false, true]);
    assert_eq!(signs(1), [false]);
    assert!(lines(&layout, 0).is_empty() && lines(&layout, 1).is_empty());
}

#[test]
fn a_change_lays_out_every_bar_the_pedal_reaches() {
    let mut score = piano(5);
    mark(&mut score, (1, 0, 0), Some(Down));
    mark(&mut score, (1, 3, 1), Some(Up));
    let mut layout = all_columns(&score);
    let bars: Vec<_> = score.master_bars.iter().map(|bar| bar.id).collect();
    // Lifted in bar 2 already: bars 3 and 4 have no line any more.
    mark(&mut score, (1, 1, 2), Some(Up));
    let changed = layout.relayout_bar(&score, bars[1]);
    assert_eq!(changed, [1, 2, 3]);
    let fresh = all_columns(&score);
    for bar in 0..5 {
        assert_eq!(lines(&layout, bar), lines(&fresh, bar), "bar {bar}");
    }
    assert!(lines(&layout, 3).is_empty());
    // A mark that changes nothing after it leaves the other bars alone.
    mark(&mut score, (0, 1, 1), Some(Change));
    assert_eq!(layout.relayout_bar(&score, bars[1]), [1]);
}

#[test]
fn guitars_and_drums_show_neither() {
    let mut score = guitar_score(1);
    first_beat(&mut score).marks.pedal = Some(Down);
    first_beat(&mut score).notes[0].effects.finger = Some(1);
    let layout = all_columns(&score);
    assert!(layout.lanes().iter().all(|lanes| lanes.pedal.is_none()));
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::Fingering1), 0);
    // A piano on tab staves shows them, the pedal under the tab.
    score.tracks[0].instrument.midi_program = 0;
    let layout = all_columns(&score);
    assert!(layout.lanes()[1].pedal.is_some());
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::Fingering1), 1);
}

/// Where the fingers of a column are, from the top: their number and height.
fn fingers(layout: &Layout) -> Vec<(u8, f32)> {
    let all = [
        Smufl::Fingering1,
        Smufl::Fingering2,
        Smufl::Fingering3,
        Smufl::Fingering4,
        Smufl::Fingering5,
    ];
    let glyphs = layout.column(0).unwrap().display.glyphs.iter();
    let mut found: Vec<(u8, f32)> = glyphs
        .filter_map(|g| {
            let index = all.iter().position(|&f| g.glyph == GlyphId::from(f))?;
            Some((index as u8 + 1, g.y))
        })
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found
}

#[test]
fn fingers_go_above_the_right_hand_and_below_the_left() {
    let mut score = piano(1);
    let chord = [(60, 1), (64, 3), (67, 5)];
    for staff in &mut score.tracks[0].staves {
        let beat = &mut staff.bars[0].voices[0].beats[0];
        let note = beat.notes[0].clone();
        beat.notes = chord
            .iter()
            .map(|&(midi, finger)| Note {
                pitch: NotePitch::Pitched { midi },
                effects: NoteEffects {
                    finger: Some(finger),
                    ..note.effects.clone()
                },
                ..note.clone()
            })
            .collect();
    }
    let layout = all_columns(&score);
    let (upper, lower) = (layout.staves()[0], layout.staves()[1]);
    let found = fingers(&layout);
    // The highest note's finger is on top in both hands.
    let numbers: Vec<u8> = found.iter().map(|f| f.0).collect();
    assert_eq!(numbers, [5, 3, 1, 5, 3, 1]);
    assert!(found[..3].iter().all(|f| f.1 <= upper.top));
    assert!(found[3..].iter().all(|f| f.1 > lower.bottom()));
}

#[test]
fn the_fingers_of_two_voices_go_to_the_outside() {
    let mut score = piano(1);
    let bar = &mut score.tracks[0].staves[1].bars[0];
    let mut lower = bar.voices[0].clone();
    lower.slot = 1;
    bar.voices[0].beats[0].notes[0].effects.finger = Some(4);
    lower.beats[0].notes[0].pitch = NotePitch::Pitched { midi: 65 };
    lower.beats[0].notes[0].effects.finger = Some(2);
    bar.voices.push(lower);
    let layout = all_columns(&score);
    let staff = layout.staves()[1];
    let found = fingers(&layout);
    assert_eq!(found.iter().map(|f| f.0).collect::<Vec<_>>(), [4, 2]);
    assert!(found[0].1 <= staff.top && found[1].1 > staff.bottom());
}

#[test]
fn a_grace_notes_finger_is_small() {
    let mut score = piano(1);
    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    let mut grace = beats[0].clone();
    grace.grace = Some(model::Grace::BeforeBeat);
    grace.notes[0].effects.finger = Some(2);
    beats[0].notes[0].effects.finger = Some(3);
    beats.insert(0, grace);
    let layout = all_columns(&score);
    let glyphs = &layout.column(0).unwrap().display.glyphs;
    let size = |finger: Smufl| {
        let mut found = glyphs.iter().filter(|g| g.glyph == GlyphId::from(finger));
        found.next().unwrap().size
    };
    assert!(size(Smufl::Fingering2) < size(Smufl::Fingering3));
}

#[test]
fn classic_signs_on_quick_notes_stand_side_by_side() {
    let mut score = piano(1);
    let mut ids = IdGen::new(77);
    let quick = |ids: &mut IdGen| {
        let note = NotePitch::Pitched { midi: 76 };
        beat(ids, NoteValue::ThirtySecond, &[note])
    };
    let beats = (0..32).map(|_| quick(&mut ids)).collect();
    score.tracks[0].staves[1].bars[0].voices[0].beats = beats;
    for (beat, pedal) in [Down, Up, Down, Change, Up].into_iter().enumerate() {
        mark(&mut score, (1, 0, beat), Some(pedal));
    }
    let choice = model::Choice::PedalMarks;
    score.stylesheet.set_choice(choice, "classic");
    let layout = all_columns(&score);
    let y = layout.lanes()[1].pedal.unwrap();
    let glyphs = layout.column(0).unwrap().display.glyphs.iter();
    let signs: Vec<_> = glyphs.filter(|g| g.y == y).collect();
    assert_eq!(signs.len(), 5);
    for pair in signs.windows(2) {
        let right = pair[0].x + pair[0].glyph.metrics().bbox[2] * pair[0].size;
        let left = pair[1].x + pair[1].glyph.metrics().bbox[0] * pair[1].size;
        assert!(right < left, "{right} {left}");
    }
}

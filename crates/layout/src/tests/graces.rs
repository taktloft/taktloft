// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Grace notes (#797): where they are drawn and clicked, and what connects them.

use model::{Grace, Id};

use super::*;
use crate::display::color;
use crate::glyphs::Smufl;

/// A guitar in 4/4; `true`: a grace beat.
fn song(bars: &[&[(bool, NoteValue, &[NotePitch])]]) -> Score {
    let mut ids = IdGen::default();
    let master_bars = bars.iter().map(|_| master_bar(&mut ids, ts(4, 4)));
    let master_bars = master_bars.collect();
    let content = bars
        .iter()
        .map(|beats| {
            let beats = beats.iter().map(|&(grace, value, notes)| {
                let mut beat = beat(&mut ids, value, notes);
                beat.grace = grace.then_some(Grace::BeforeBeat);
                beat
            });
            bar(beats.collect())
        })
        .collect();
    Score {
        master_bars,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, content)],
        ..Score::default()
    }
}

const FIVE: &[NotePitch] = &[NotePitch::Fretted { string: 4, fret: 5 }];
const EIGHT: &[NotePitch] = &[NotePitch::Fretted { string: 4, fret: 8 }];
const LOW: &[NotePitch] = &[NotePitch::Fretted { string: 1, fret: 3 }];

fn beats_of(score: &mut Score, bar: usize) -> &mut Vec<Beat> {
    &mut score.tracks[0].staves[0].bars[bar].voices[0].beats
}

#[test]
fn a_grace_beat_is_clicked_in_front_of_its_beat() {
    use NoteValue::{Half, Sixteenth};
    let mut score = song(&[&[
        (false, Half, LOW),
        (true, Sixteenth, FIVE),
        (true, Sixteenth, &[]),
        (false, Half, EIGHT),
    ]]);
    let ids: Vec<Id> = beats_of(&mut score, 0).iter().map(|b| b.id).collect();
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    let mut beats = column.beats.clone();
    beats.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(beats.iter().map(|b| b.beat).collect::<Vec<_>>(), ids);
    // None covers another one's place.
    for pair in beats.windows(2) {
        assert!(pair[0].x1 <= pair[1].x, "{pair:?}");
    }
    assert!(beats[2].rest && !beats[1].rest);
    let notes = |k: usize| {
        let from = beats[k].first_note as usize;
        &column.notes[from..from + usize::from(beats[k].note_count)]
    };
    let ([grace], [note]) = (notes(1), notes(3)) else {
        panic!("one note each");
    };
    assert_eq!((grace.string, grace.fret), (4, 5));
    assert_eq!(grace.y_tab, note.y_tab);
    // Three frets are two steps lower.
    assert_eq!(grace.y_standard, note.y_standard + 1.0);
}

#[test]
fn a_grace_beat_after_the_last_beat_is_in_front_of_the_bar_line() {
    use NoteValue::{Sixteenth, Whole};
    let plain = song(&[&[(false, Whole, LOW)], &[(false, Whole, LOW)]]);
    let mut score = song(&[
        &[(false, Whole, LOW), (true, Sixteenth, FIVE)],
        &[(false, Whole, EIGHT)],
    ]);
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    let grace = &column.beats[1];
    assert!(grace.x > column.beats[0].x1);
    assert!(grace.x1 < column.width - 0.4 && grace.x1 > column.width - 1.5);
    let without = all_columns(&plain);
    assert!(column.width >= without.column(0).unwrap().width);

    // Its hammer-on goes over the bar line: a half of the slur in each bar.
    let quads = |layout: &Layout, bar: usize| layout.column(bar).unwrap().display.quads.len();
    let before = (quads(&layout, 0), quads(&layout, 1));
    beats_of(&mut score, 0)[1].notes[0].effects.hammer_pull = true;
    let slurred = all_columns(&score);
    assert!(quads(&slurred, 0) > before.0);
    assert!(quads(&slurred, 1) > before.1);
}

/// A note is played to the grace note on its string, not over it to the next beat.
#[test]
fn a_hammer_on_goes_to_the_grace_note_on_its_string() {
    use NoteValue::{Half, Sixteenth};
    let bar = |grace: &'static [NotePitch]| {
        let mut score = song(&[&[
            (false, Half, FIVE),
            (true, Sixteenth, grace),
            (false, Half, EIGHT),
        ]]);
        beats_of(&mut score, 0)[0].notes[0].effects.hammer_pull = true;
        let layout = all_columns(&score);
        let column = layout.column(0).unwrap();
        // How far right the tab's slur reaches.
        let slur = column.display.quads.iter();
        let slur = slur.filter(|q| q.color == color::TAB_NUMBER);
        let right = slur.map(|q| q.x1.max(q.x2)).fold(0.0, f32::max);
        let x: Vec<f32> = column.beats.iter().map(|b| b.x).collect();
        (right, x)
    };
    let (right, x) = bar(&[NotePitch::Fretted { string: 4, fret: 7 }]);
    let (first, last) = (x[0].min(x[1]), x[0].max(x[1]));
    assert!(right > first && right < last, "{right} {x:?}");
    let (right, x) = bar(LOW);
    let next = x.iter().copied().fold(0.0, f32::max);
    assert!((right - next).abs() < 1.0, "{right} {x:?}");
}

#[test]
fn flags_show_the_value_and_a_slash_that_it_is_before_the_beat() {
    use NoteValue::{Eighth, Half, Sixteenth};
    for (value, flag) in [(Eighth, Smufl::Flag8thUp), (Sixteenth, Smufl::Flag16thUp)] {
        let mut score = song(&[&[(true, value, FIVE), (false, Half, EIGHT)]]);
        let before = all_columns(&score);
        beats_of(&mut score, 0)[0].grace = Some(Grace::OnBeat);
        let on = all_columns(&score);
        let (before, on) = (before.column(0).unwrap(), on.column(0).unwrap());
        assert_eq!(glyph_count(before, flag), 1);
        assert_eq!(glyph_count(on, flag), 1);
        let lines = |c: &crate::Column| c.display.quads.len();
        assert_eq!(lines(before), lines(on) + 1);
    }
}

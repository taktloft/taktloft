// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the score marks as probably wrong (#203), and that it can be switched off.

use super::*;
use crate::Checks;

fn columns(score: &Score, checks: Checks) -> Layout {
    let options = Options {
        checks,
        ..Options::default()
    };
    let mut layout = Layout::new(score, options);
    let count = layout.column_count();
    layout.lay_out(score, 0..count);
    layout
}

/// The columns with a red bar line.
fn red_bars(score: &Score, checks: Checks) -> Vec<usize> {
    let layout = columns(score, checks);
    let red = |i: &usize| {
        let quads = &layout.column(*i).unwrap().display.quads;
        quads.iter().any(|q| q.color == color::ERROR)
    };
    (0..layout.column_count()).filter(red).collect()
}

/// How many red glyphs (noteheads and digits) the first column has.
fn red_glyphs(score: &Score, checks: Checks) -> usize {
    let layout = columns(score, checks);
    let glyphs = &layout.column(0).unwrap().display.glyphs;
    glyphs.iter().filter(|g| g.color == color::ERROR).count()
}

const BARS: Checks = Checks {
    bars: true,
    notes: false,
};
const NOTES: Checks = Checks {
    bars: false,
    notes: true,
};

/// A guitar track in 4/4 whose bars have this many quarter notes.
fn quarters(counts: &[usize]) -> Score {
    let mut ids = IdGen::default();
    let master_bars = counts.iter().map(|_| master_bar(&mut ids, ts(4, 4)));
    let master_bars = master_bars.collect();
    let bars = counts.iter().map(|&n| {
        let note = |_| beat(&mut ids, NoteValue::Quarter, &[fretted(1, 3)]);
        bar((0..n).map(note).collect())
    });
    let bars = bars.collect();
    Score {
        master_bars,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, bars)],
        ..Score::default()
    }
}

#[test]
fn a_bar_with_too_many_or_too_few_beats_has_a_red_bar_line() {
    let score = quarters(&[4, 5, 4, 3, 0]);
    assert_eq!(red_bars(&score, BARS), [1, 3]);
    assert_eq!(red_bars(&score, NOTES), [0_usize; 0]);
    assert_eq!(red_bars(&score, Checks::NONE), [0_usize; 0]);
}

#[test]
fn a_pickup_a_rest_and_free_time_may_be_short() {
    // A first bar may be short as a pickup bar only, and then not too full either.
    assert_eq!(red_bars(&quarters(&[1, 4]), BARS), [0]);
    let pickup = |beats| {
        let mut score = quarters(&[beats, 4]);
        score.master_bars[0].pickup = true;
        score
    };
    assert_eq!(red_bars(&pickup(1), BARS), [0_usize; 0]);
    assert_eq!(red_bars(&pickup(5), BARS), [0]);
    // A track that stops before the longest one is fine.
    let mut two = pickup(1);
    let mut longer = pickup(2).tracks.remove(0);
    let mut ids = IdGen::new(7);
    longer.id = ids.next_id();
    longer.staves[0].id = ids.next_id();
    two.tracks.push(longer);
    assert_eq!(red_bars(&two, BARS), [0_usize; 0]);

    let mut score = quarters(&[4, 3, 3, 5]);
    score.tracks[0].staves[0].bars[1].voices[0]
        .beats
        .iter_mut()
        .for_each(|b| b.notes.clear());
    score.master_bars[2].free_time = true;
    score.master_bars[3].free_time = true;
    assert_eq!(red_bars(&score, BARS), [3]);
}

#[test]
fn simile_signs_and_whole_tuplets_are_not_marked() {
    let mut score = quarters(&[4, 0, 0, 0, 6, 5]);
    let bars = &mut score.tracks[0].staves[0].bars;
    bars[1].simile = Some(model::Simile::Single);
    bars[2].simile = Some(model::Simile::DoubleFirst);
    bars[3].simile = Some(model::Simile::DoubleSecond);
    // Six quarters in the time of four fill the bar, five don't.
    for bar in &mut bars[4..] {
        for beat in &mut bar.voices[0].beats {
            beat.duration.tuplet = Some(model::Tuplet {
                actual: 3,
                normal: 2,
            });
        }
    }
    assert_eq!(red_bars(&score, BARS), [5]);
}

#[test]
fn a_second_voice_may_stop_early_but_not_run_over() {
    let mut score = quarters(&[4, 4, 4, 3]);
    let voice = |slot, from: &Score, bar: usize| model::Voice {
        slot,
        ..from.tracks[0].staves[0].bars[bar].voices[0].clone()
    };
    let (short, long) = (quarters(&[2]), quarters(&[5]));
    let (short, long) = (voice(1, &short, 0), voice(1, &long, 0));
    let bars = &mut score.tracks[0].staves[0].bars;
    bars[1].voices.push(short.clone());
    bars[2].voices.push(long);
    bars[3].voices.push(short);
    assert_eq!(red_bars(&score, BARS), [2, 3]);
}

#[test]
fn a_note_the_instrument_cannot_play_is_red() {
    let mut ids = IdGen::default();
    let master_bars = vec![master_bar(&mut ids, ts(1, 4))];
    let notes = [fretted(1, 24), fretted(3, 25)];
    let mut grace = beat(&mut ids, NoteValue::Eighth, &notes);
    grace.grace = Some(model::Grace::BeforeBeat);
    let content = vec![grace, beat(&mut ids, NoteValue::Quarter, &notes)];
    let mut guitar = track(&mut ids, InstrumentKind::Fretted, vec![bar(content)]);
    guitar.instrument.midi_program = 25;
    let mut score = Score {
        master_bars,
        tracks: vec![guitar],
        ..Score::default()
    };
    // The notehead and the two digits, of the grace note and of the note.
    assert_eq!(red_glyphs(&score, NOTES), 2 * (1 + 2));
    assert_eq!(red_glyphs(&score, BARS), 0);
    score.tracks[0].staves[0].capo_fret = 1;
    assert_eq!(red_glyphs(&score, NOTES), 4 * (1 + 2));
    // A synth plays anything.
    score.tracks[0].instrument.midi_program = 81;
    score.tracks[0].instrument.gp_type = String::new();
    assert_eq!(red_glyphs(&score, NOTES), 0);
}

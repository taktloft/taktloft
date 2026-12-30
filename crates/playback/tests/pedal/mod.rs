// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sustain pedal of a track as it is played (#238).

use model::{BeatMarks, IdGen, InstrumentKind, Pedal, Score, Simile};
use playback::Performance;

use super::common::{beat, score_on};

const D: Option<Pedal> = Some(Pedal::Down);
const C: Option<Pedal> = Some(Pedal::Change);
const U: Option<Pedal> = Some(Pedal::Up);
const N: Option<Pedal> = None;

/// Bars of four quarters (half a second each) with these marks, for a piano.
fn piano(bars: &[[Option<Pedal>; 4]]) -> Score {
    let mut ids = IdGen::default();
    let bars = bars.iter().map(|marks| {
        let quarter = |&pedal: &Option<Pedal>| {
            let marks = BeatMarks {
                pedal,
                ..BeatMarks::default()
            };
            beat(&mut ids, model::NoteValue::Quarter, marks, Vec::new())
        };
        marks.iter().map(quarter).collect()
    });
    let mut score = score_on(InstrumentKind::Pitched, Vec::new(), bars.collect());
    score.tracks[0].instrument.midi_program = 0;
    score
}

/// When the pedal goes down and comes up, in milliseconds.
fn moves(score: &Score) -> Vec<(i64, bool)> {
    let part = Performance::compile(score).parts.remove(0);
    let moves = part.pedal.iter();
    moves
        .map(|m| ((m.seconds * 1000.0).round() as i64, m.down))
        .collect()
}

#[test]
fn both_hands_have_one_pedal() {
    let mut score = piano(&[[D, N, N, N], [N, U, N, N]]);
    let left = piano(&[[N, N, C, N], [N, N, N, N]]).tracks[0].staves[0].clone();
    score.tracks[0].staves.push(left);
    let expected = [(0, true), (1000, false), (1050, true), (2500, false)];
    assert_eq!(moves(&score), expected);
}

#[test]
fn a_repeat_goes_back_to_what_is_written() {
    // Held over the end of the repeated bar, which begins without it.
    let mut score = piano(&[[N, D, N, N], [N, U, N, N]]);
    score.master_bars[0].repeat_start = true;
    score.master_bars[0].repeat_end = Some(2);
    let expected = [(500, true), (2000, false), (2500, true), (4500, false)];
    assert_eq!(moves(&score), expected);
    // Back into a bar where it is down already, from one where it has come up.
    let mut score = piano(&[[D, N, N, N], [N, N, N, U]]);
    score.master_bars[1].repeat_start = true;
    score.master_bars[1].repeat_end = Some(2);
    let expected = [(0, true), (3500, false), (4000, true), (5500, false)];
    assert_eq!(moves(&score), expected);
}

#[test]
fn a_bar_with_a_simile_sign_repeats_the_pedal() {
    let mut score = piano(&[[D, N, U, N], [N, N, N, N]]);
    score.tracks[0].staves[0].bars[1].voices.clear();
    score.tracks[0].staves[0].bars[1].simile = Some(Simile::Single);
    let expected = [(0, true), (1000, false), (2000, true), (3000, false)];
    assert_eq!(moves(&score), expected);
}

#[test]
fn guitars_and_drums_have_none() {
    // Down where the repeated bar begins: a guitar with the marks of a piano has it nowhere.
    let mut score = piano(&[[D, N, N, N], [N, N, U, N]]);
    score.master_bars[1].repeat_start = true;
    score.master_bars[1].repeat_end = Some(2);
    assert_eq!(moves(&score).len(), 4);
    for (kind, program) in [
        (InstrumentKind::Pitched, 29),
        (InstrumentKind::Fretted, 33),
        (InstrumentKind::Drums, 0),
    ] {
        let instrument = &mut score.tracks[0].instrument;
        (instrument.kind, instrument.midi_program) = (kind, program);
        assert_eq!(moves(&score), [], "{kind:?}");
    }
    // A piano on tab staves has one.
    let instrument = &mut score.tracks[0].instrument;
    (instrument.kind, instrument.midi_program) = (InstrumentKind::Fretted, 0);
    assert_eq!(moves(&score).len(), 4);
}

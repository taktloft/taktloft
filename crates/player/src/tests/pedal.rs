// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sustain pedal on its way to the sounds (#238): with the notes, from the middle of the
//! song and in a loop.

use super::*;
use model::{InstrumentKind, NotePitch, Pedal};

/// Four bars of 4/4 at 120 quarters per minute for a piano: bar `k` has quarters on key
/// 60 + k; the pedal goes down in bar 1, is renewed in bar 2 and comes up in bar 4.
fn piano() -> Score {
    let mut score = score("gp5/repeat-close.gp5");
    let mut ids = model::IdGen::new(238);
    score.tracks.truncate(1);
    score.sections.clear();
    let track = &mut score.tracks[0];
    track.instrument.midi_program = 0;
    track.instrument.kind = InstrumentKind::Pitched;
    track.staves.truncate(1);
    let staff = &mut track.staves[0];
    staff.regions.clear();
    staff.tuning.clear();
    let (master, bar) = (score.master_bars[0].clone(), staff.bars[0].clone());
    let marks = [
        Some(Pedal::Down),
        Some(Pedal::Change),
        None,
        Some(Pedal::Up),
    ];
    score.master_bars = (0..4)
        .map(|_| model::MasterBar {
            id: ids.next_id(),
            repeat_start: false,
            repeat_end: None,
            ..master.clone()
        })
        .collect();
    staff.bars = (60..)
        .zip(marks)
        .map(|(midi, mark)| {
            let mut beats: Vec<model::Beat> = (0..4)
                .map(|_| {
                    let mut beat = bar.voices[0].beats[0].clone();
                    beat.id = ids.next_id();
                    beat.duration = model::Duration {
                        value: model::NoteValue::Quarter,
                        dots: 0,
                        tuplet: None,
                    };
                    beat.marks = Default::default();
                    beat.notes.truncate(1);
                    beat.notes[0].id = ids.next_id();
                    beat.notes[0].pitch = NotePitch::Pitched { midi };
                    beat.notes[0].tied = false;
                    beat.notes[0].effects = Default::default();
                    beat
                })
                .collect();
            beats[0].marks.pedal = mark;
            model::Bar {
                voices: vec![model::Voice { slot: 0, beats }],
                ..bar.clone()
            }
        })
        .collect();
    score
}

/// By frame, a millisecond.
type Timed<T> = Vec<(u32, T)>;

/// The moves of the pedal and the keys of the note-ons in the first `frames` milliseconds.
fn events(mut sequence: Sequence, frames: u32) -> (Timed<bool>, Timed<u8>) {
    let notes = note_ons(&mut sequence, frames);
    let mut out = Vec::with_capacity(4096);
    sequence.seek(0);
    sequence.collect(0, frames, &mut out);
    let moves = out.iter().filter_map(|e| match e.kind {
        EventKind::Sustain { on, .. } => Some((e.frame, on)),
        _ => None,
    });
    (moves.collect(), notes)
}

#[test]
fn the_pedal_is_played_with_the_notes() {
    let score = piano();
    let plan = Plan::new(&score, 0, &soundfont()).unwrap();
    let (moves, notes) = events(plan.sequences(&score, RATE, &[])[0].clone(), 9000);
    let expected = [(0, true), (2000, false), (2050, true), (6000, false)];
    assert_eq!(moves, expected);
    assert_eq!(notes.len(), 16);
}

#[test]
fn from_the_middle_the_pedal_is_down_and_what_it_holds_sounds() {
    let score = piano();
    let plan = Plan::new(&score, 2, &soundfont()).unwrap();
    let (moves, notes) = events(plan.sequences(&score, RATE, &[])[0].clone(), 9000);
    assert_eq!(moves, [(0, true), (2000, false)]);
    // Key 61 of the bar before is held; key 60 stopped where the pedal was renewed.
    assert_eq!(notes[..2].iter().map(|n| n.0).collect::<Vec<_>>(), [0, 0]);
    let mut keys = [notes[0].1, notes[1].1];
    keys.sort_unstable();
    assert_eq!(keys, [61, 62]);
    assert!(notes.iter().all(|n| n.1 != 60));
    // Where it is up nothing is.
    let plan = Plan::new(&score, 3, &soundfont()).unwrap();
    let (moves, notes) = events(plan.sequences(&score, RATE, &[])[0].clone(), 9000);
    assert_eq!(moves, []);
    assert_eq!(notes[0], (0, 63));
    assert_eq!(notes.len(), 4);
}

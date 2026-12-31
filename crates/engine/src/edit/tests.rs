// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the editing commands, on the demo song.

mod automation_clips;
mod codec;
mod copy_paste;
mod graces;
mod lyric_clips;
mod musicxml_clips;
mod paste_convert;
mod paste_drums;
mod paste_fill;
mod paste_special;
mod replays;
mod sections;
mod shifting;
mod single_notes;
mod texts;
mod typing;

use model::{Beat, Duration, Id, NotePitch, NoteValue, Score, Voice};
use timing::Rational;

use super::*;
use crate::protocol::{FLAG_CURSOR, FLAG_DIRTY, FLAG_PROBLEM, FLAG_SELECTION};
use crate::{Engine, Error};

fn engine() -> Engine {
    Engine::demo()
}

fn score(engine: &Engine) -> &Score {
    engine.document().score()
}

fn staff(engine: &Engine, track: usize) -> Id {
    score(engine).tracks[track].staves[0].id
}

fn bar(engine: &Engine, index: usize) -> Id {
    score(engine).master_bars[index].id
}

fn beat_id(engine: &Engine, track: usize, bar: usize, voice: u8, index: usize) -> Id {
    score(engine).tracks[track].staves[0].bars[bar]
        .voices
        .iter()
        .find(|v| v.slot == voice)
        .unwrap()
        .beats[index]
        .id
}

fn beats(engine: &Engine, track: usize, bar: usize, voice: u8) -> &[Beat] {
    score(engine).tracks[track].staves[0].bars[bar]
        .voices
        .iter()
        .find(|v| v.slot == voice)
        .map_or(&[][..], |v| &v.beats)
}

/// A cursor on a beat (by index) of a track's bar, or at the end slot.
fn cursor(
    engine: &Engine,
    track: usize,
    bar_index: usize,
    voice: u8,
    beat: Option<usize>,
    string: u8,
) -> CursorRef {
    CursorRef {
        staff: staff(engine, track),
        bar: bar(engine, bar_index),
        voice,
        beat: beat.map(|i| beat_id(engine, track, bar_index, voice, i)),
        string,
    }
}

fn run(engine: &mut Engine, command: &EditCommand) -> Outcome {
    engine.edit_v2_outcome(command).unwrap().1
}

fn fret_command(cursor: CursorRef, fret: u8) -> EditCommand {
    EditCommand {
        a: fret,
        ..EditCommand::new(EditCode::SetFret, cursor)
    }
}

/// A bar for every staff with nothing in it, after bar 31: the end slot of all voices.
fn with_empty_bar(engine: &mut Engine) -> usize {
    let last = bar(engine, 31);
    let command = EditCommand {
        flags: FLAG_AFTER,
        ..EditCommand::new(
            EditCode::InsertBars,
            CursorRef {
                staff: staff(engine, 0),
                bar: last,
                voice: 0,
                beat: None,
                string: 0,
            },
        )
    };
    run(engine, &command);
    32
}

/// The content of a score without the IDs of beats and notes, for comparing copies.
fn strip(beats: &[Beat]) -> Vec<Beat> {
    beats
        .iter()
        .map(|b| {
            let mut b = b.clone();
            b.id = Id {
                origin: 0,
                counter: 0,
            };
            for note in &mut b.notes {
                note.id = b.id;
            }
            b
        })
        .collect()
}

fn selection(
    engine: &Engine,
    tracks: &[usize],
    first: usize,
    last: usize,
    voices: u8,
) -> Selection {
    Selection {
        start_bar: bar(engine, first),
        start_beat: None,
        end_bar: bar(engine, last),
        end_beat: None,
        staves: tracks.iter().map(|&t| staff(engine, t)).collect(),
        voices,
        pieces: None,
        notes: None,
        whole_bars: true,
        whole_tracks: false,
    }
}

// ---- The binary form ------------------------------------------------------------------------

fn sample_id(n: u32) -> Id {
    Id {
        origin: 0x1234_5678_9abc_def0,
        counter: n,
    }
}

fn sample_selection() -> Selection {
    Selection {
        start_bar: sample_id(1),
        start_beat: None,
        end_bar: sample_id(2),
        end_beat: Some(sample_id(3)),
        staves: vec![sample_id(4), sample_id(5), sample_id(6)],
        voices: 0b0101,
        pieces: Some(vec![1, 3, 7]),
        notes: Some(vec![sample_id(8), sample_id(9)]),
        whole_bars: true,
        whole_tracks: true,
    }
}

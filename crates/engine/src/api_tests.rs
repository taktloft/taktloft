// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The inspector, the track operations and the drum grid (the JSON API of [`crate::api`]).

mod automation;
mod bars;
mod change_instrument;
mod chords;
mod clefs;
mod drum_grid;
mod drum_stale;
mod effects;
mod fermatas;
mod guitar_marks;
mod inspect;
mod instrument_panel;
mod instruments;
mod keyboard;
mod lyrics;
mod pickup;
mod restring;
mod similes;
mod status;
mod staves;
mod strings;
mod stylesheet;
mod texts;
mod tracks;

use model::{Clef, InstrumentKind, NotePitch, Score};
use serde_json::{Value, json};
use timing::Rational;

use crate::edit::{EditCode, EditCommand, encode_edit};
use crate::protocol::FLAG_RESET;
use crate::{Engine, Error};

fn score(engine: &Engine) -> Score {
    engine.document().score().clone()
}

/// A cursor target on the first beat of a bar of the first staff.
fn cursor_on(engine: &Engine, bar: usize) -> Value {
    let score = engine.document().score();
    let staff = &score.tracks[0].staves[0];
    let beat = staff.bars[bar].voices[0].beats[0].id;
    json!({"cursor": {
        "staff": staff.id.to_string(),
        "bar": score.master_bars[bar].id.to_string(),
        "voice": 0,
        "beat": beat.to_string(),
        "string": 255,
    }})
}

/// A selection of whole bars `first..=last` on the first staff.
fn bars_selection(engine: &Engine, first: usize, last: usize) -> Value {
    let score = engine.document().score();
    json!({"selection": {
        "startBar": score.master_bars[first].id.to_string(),
        "startBeat": null,
        "endBar": score.master_bars[last].id.to_string(),
        "endBeat": null,
        "staves": [score.tracks[0].staves[0].id.to_string()],
        "voices": 15,
        "pieces": null,
        "wholeBars": true,
    }})
}

fn set(engine: &mut Engine, target: Value, changes: Value) -> Result<Vec<u8>, Error> {
    engine.inspect_set(&json!({"target": target, "set": changes}).to_string())
}

fn inspect(engine: &Engine, target: Value) -> Value {
    serde_json::from_str(&engine.inspect(&target.to_string()).unwrap()).unwrap()
}

fn undo(engine: &mut Engine) {
    let cursor = crate::edit::CursorRef {
        staff: engine.document().score().tracks[0].staves[0].id,
        bar: engine.document().score().master_bars[0].id,
        voice: 0,
        beat: None,
        string: 255,
    };
    let command = EditCommand::new(EditCode::Undo, cursor);
    engine.edit(&encode_edit(&command)).unwrap();
}

fn redo(engine: &mut Engine) {
    let cursor = crate::edit::CursorRef {
        staff: engine.document().score().tracks[0].staves[0].id,
        bar: engine.document().score().master_bars[0].id,
        voice: 0,
        beat: None,
        string: 255,
    };
    let command = EditCommand::new(EditCode::Redo, cursor);
    engine.edit(&encode_edit(&command)).unwrap();
}

fn flags(update: &[u8]) -> u32 {
    u32::from_le_bytes(update[8..12].try_into().unwrap())
}

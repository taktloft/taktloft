// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use model::NotePitch;

use crate::protocol::{
    COMMAND_BYTES, Command, CommandKind, FLAG_CAN_UNDO, FLAG_OFFSETS, FLAG_RESET, decode_command,
    encode_command,
};
use crate::{Engine, Error};

fn u32_at(message: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(message[offset..offset + 4].try_into().unwrap())
}

/// The first note of the first beat of the first guitar's bar `bar`, as a fret command.
fn first_note_command(engine: &Engine, bar: usize, fret: u8) -> Command {
    let score = engine.document().score();
    let staff = &score.tracks[0].staves[0];
    let beat = &staff.bars[bar].voices[0].beats[0];
    let note = &beat.notes[0];
    let NotePitch::Fretted { string, .. } = note.pitch else {
        panic!("the demo's first track is a guitar");
    };
    Command {
        kind: CommandKind::SetFret,
        voice: 0,
        string,
        fret,
        staff: staff.id,
        bar: score.master_bars[bar].id,
        beat: beat.id,
        note: Some(note.id),
    }
}

#[test]
fn engine_can_move_to_another_thread() {
    fn is_send<T: Send>() {}
    is_send::<Engine>();
}

#[test]
fn a_view_starts_with_the_system_and_the_first_columns() {
    let mut engine = Engine::demo();
    let message = engine.view(200.0);
    assert_eq!(&message[0..4], b"TKLU");
    assert_eq!(u32_at(&message, 4), 1);
    let flags = u32_at(&message, 8);
    assert_eq!(
        flags & (FLAG_RESET | FLAG_OFFSETS),
        FLAG_RESET | FLAG_OFFSETS
    );
    assert_eq!(message.len() % 4, 0);
    let laid_out = (0..engine.layout().column_count())
        .filter(|&i| engine.layout().column(i).is_some())
        .count();
    assert!(laid_out >= 4 && laid_out < engine.layout().column_count());
    let offsets = engine.layout().offsets();
    assert!(offsets[laid_out] >= 200.0);
}

#[test]
fn changing_a_fret_lays_out_its_bar_again_and_undo_takes_it_back() {
    let mut engine = Engine::demo();
    engine.view(100.0);
    let command = first_note_command(&engine, 2, 9);
    let message = engine.edit(&encode_command(&command)).unwrap();
    assert!(u32_at(&message, 8) & FLAG_CAN_UNDO != 0);
    let note = &engine.document().score().tracks[0].staves[0].bars[2].voices[0].beats[0].notes[0];
    assert_eq!(
        note.pitch,
        NotePitch::Fretted {
            string: command.string,
            fret: 9
        }
    );
    let column = engine
        .layout()
        .column(2)
        .expect("the edited column is laid out");
    assert!(
        column
            .notes
            .iter()
            .any(|n| n.note == note.id && n.fret == 9)
    );

    let undo = Command {
        kind: CommandKind::Undo,
        ..command
    };
    engine.edit(&encode_command(&undo)).unwrap();
    let note = &engine.document().score().tracks[0].staves[0].bars[2].voices[0].beats[0].notes[0];
    assert_ne!(
        note.pitch,
        NotePitch::Fretted {
            string: command.string,
            fret: 9
        }
    );
}

#[test]
fn a_fret_on_an_empty_string_adds_a_note() {
    let mut engine = Engine::demo();
    let mut command = first_note_command(&engine, 0, 7);
    command.string = 5;
    command.note = None;
    engine.edit(&encode_command(&command)).unwrap();
    let beat = &engine.document().score().tracks[0].staves[0].bars[0].voices[0].beats[0];
    assert!(
        beat.notes
            .iter()
            .any(|n| n.pitch == NotePitch::Fretted { string: 5, fret: 7 })
    );
}

#[test]
fn commands_round_trip_and_bad_ones_are_refused() {
    let engine = Engine::demo();
    let command = first_note_command(&engine, 1, 12);
    let bytes = encode_command(&command);
    assert_eq!(bytes.len(), COMMAND_BYTES);
    assert_eq!(decode_command(&bytes), Some(command));
    let mut engine = engine;
    assert!(matches!(
        engine.edit(&bytes[..10]),
        Err(Error::InvalidCommand(10))
    ));
}

#[test]
fn the_playhead_moves_right_and_lands_on_beats() {
    let mut engine = Engine::demo();
    let _ = engine.view(400.0);
    let offsets = engine.layout().offsets();
    let mut last = -1.0;
    for bar in 0..4 {
        let length = engine.document().score().master_bars[bar]
            .time_signature
            .bar_length()
            .to_f64();
        for k in 0..=16 {
            let x = engine
                .playhead_x(bar, length * f64::from(k) / 16.0)
                .unwrap();
            assert!(x >= last, "bar {bar}, step {k}: {x} < {last}");
            assert!(x >= offsets[bar] && x <= offsets[bar + 1]);
            last = x;
        }
    }
    // At the first beat's onset the playhead is at that beat.
    let column = engine.layout().column(0).unwrap();
    let first = column.beats.iter().map(|b| b.x).fold(f32::MAX, f32::min);
    assert_eq!(engine.playhead_x(0, 0.0), Some(first));
    assert_eq!(engine.playhead_x(10_000, 0.0), None);
}

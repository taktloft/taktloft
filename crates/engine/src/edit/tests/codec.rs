// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the binary form of the commands and of the updates.

use super::*;

#[test]
fn every_command_round_trips_with_and_without_its_tails() {
    let cursor = CursorRef {
        staff: sample_id(10),
        bar: sample_id(11),
        voice: 2,
        beat: Some(sample_id(12)),
        string: 5,
    };
    for code in 1..=27u8 {
        let code = EditCode::from_u8(code).unwrap();
        let mut command = EditCommand {
            a: 3,
            b: 2,
            c: 7,
            flags: FLAG_KEEP_FRET | FLAG_AFTER,
            ..EditCommand::new(code, cursor)
        };
        // These codes always carry their tail.
        if code == EditCode::MoveNote {
            command.target = Some(MoveTarget {
                bar: sample_id(21),
                beat: Some(sample_id(22)),
                voice: 0,
                string: 1,
                fret: 3,
            });
        }
        if code.has_section() {
            command.section = Some(SectionTail {
                section: sample_id(32),
                before: None,
            });
        }
        let bytes = encode_edit(&command);
        let plain_length = HEADER_BYTES
            + match code {
                EditCode::MoveNote => 28,
                c if c.has_section() => 24,
                _ => 0,
            };
        assert_eq!(bytes.len(), plain_length, "{code:?}");
        assert_eq!(decode_edit(&bytes).as_ref(), Some(&command), "{code:?}");

        command.cursor.beat = None;
        command.selection = Some(sample_selection());
        command.text = Some("taktloft ♯ text".to_string());
        if code == EditCode::MoveNote {
            command.target = Some(MoveTarget {
                bar: sample_id(20),
                beat: None,
                voice: 1,
                string: 2,
                fret: 9,
            });
        }
        if code.has_section() {
            command.section = Some(SectionTail {
                section: sample_id(30),
                before: Some(sample_id(31)),
            });
        }
        let bytes = encode_edit(&command);
        assert_eq!(decode_edit(&bytes).as_ref(), Some(&command), "{code:?}");
        // Cut short anywhere, or with something appended: refused (a text tail takes
        // everything that is left).
        for length in [0, 1, 20, HEADER_BYTES - 1, bytes.len() - 1] {
            assert!(
                decode_edit(&bytes[..length]).is_none()
                    || command.text.is_some() && length >= HEADER_BYTES,
                "{code:?} {length}"
            );
        }
    }
    let selection = sample_selection();
    let mut bytes = Vec::new();
    encode_selection(&selection, &mut bytes);
    assert_eq!(bytes.len() % 4, 0);
    assert_eq!(decode_selection(&bytes), Some(selection));
}

#[test]
fn garbage_is_an_invalid_command_and_the_legacy_command_still_works() {
    let mut engine = engine();
    assert!(matches!(
        engine.edit(&[MARKER, 99, 0, 0]),
        Err(Error::InvalidCommand(4))
    ));
    let mut bytes = vec![0u8; HEADER_BYTES];
    bytes[0] = MARKER;
    bytes[1] = 0; // no such code
    assert!(matches!(
        engine.edit(&bytes),
        Err(Error::InvalidCommand(52))
    ));
    // A v2 command with a wrong tail length.
    let command = fret_command(cursor(&engine, 0, 0, 0, Some(0), 0), 5);
    let mut good = encode_edit(&command);
    good.push(0);
    assert!(decode_edit(&good).is_none());

    // The legacy command (the 52-byte one) is untouched.
    let score = score(&engine);
    let staff = &score.tracks[0].staves[0];
    let beat = &staff.bars[0].voices[0].beats[0];
    let legacy = crate::protocol::Command {
        kind: crate::protocol::CommandKind::SetFret,
        voice: 0,
        string: 0,
        fret: 9,
        staff: staff.id,
        bar: score.master_bars[0].id,
        beat: beat.id,
        note: Some(beat.notes[0].id),
    };
    engine
        .edit(&crate::protocol::encode_command(&legacy))
        .unwrap();
    assert_eq!(
        score_pitch(&engine, 0, 0, 0, 0, 0),
        NotePitch::Fretted { string: 0, fret: 9 }
    );
}

pub(super) fn score_pitch(
    engine: &Engine,
    track: usize,
    bar: usize,
    voice: u8,
    beat: usize,
    note: usize,
) -> NotePitch {
    beats(engine, track, bar, voice)[beat].notes[note].pitch
}

#[test]
fn a_v2_update_carries_the_cursor_and_the_dirty_mark() {
    let mut engine = engine();
    let at = cursor(&engine, 0, 3, 0, Some(1), 0);
    let (message, outcome) = engine.edit_v2_outcome(&fret_command(at, 7)).unwrap();
    let flags = u32::from_le_bytes(message[8..12].try_into().unwrap());
    assert_eq!(
        u32::from_le_bytes(message[4..8].try_into().unwrap()),
        crate::protocol::VERSION
    );
    assert_eq!(flags & FLAG_CURSOR, FLAG_CURSOR);
    assert_eq!(flags & FLAG_DIRTY, FLAG_DIRTY);
    assert_eq!(flags & (FLAG_PROBLEM | FLAG_SELECTION), 0);
    assert_eq!(outcome.cursor, Some(at));
    // Only the cursor follows the columns: its last 44 bytes.
    let tail = &message[message.len() - 44..];
    let word = |k: usize| u32::from_le_bytes(tail[4 * k..4 * k + 4].try_into().unwrap());
    assert_eq!(word(0), at.staff.origin as u32);
    assert_eq!(word(2), at.staff.counter);
    assert_eq!(word(8), at.beat.unwrap().counter);
    assert_eq!(tail[36], 0, "voice");
    assert_eq!(word(10), 3, "the column of the cursor's bar");
}

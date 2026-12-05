// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The drum kit of a file: its keys and the default kit.

use model::DrumPiece;

/// Guitar Pro 5 also offers some Roland GS drum sounds outside General MIDI's 35–81; this maps
/// them to the nearest General MIDI sound (as alphaTab does).
pub(super) fn gs_drum(midi: u8) -> u8 {
    match midi {
        27 => 42,
        28 => 60,
        32 => 31,
        other => other,
    }
}

/// Guitar Pro 7's default drum kit ([`model::drums::gm_kit`]) with a last piece for sounds the
/// kit doesn't know, on the snare line.
pub(super) fn default_drum_kit() -> Vec<DrumPiece> {
    let mut kit = model::drums::gm_kit();
    kit.push(DrumPiece {
        name: "Other".to_string(),
        staff_line: 3,
        midi_note: 38,
    });
    kit
}

/// The piece of [`default_drum_kit`] that plays `midi`.
pub(super) fn drum_piece(midi: u8) -> u16 {
    let index = model::drums::gm_piece_for(midi).unwrap_or(model::drums::gm_kit().len());
    index as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drum_kit_lookup() {
        let kit = default_drum_kit();
        assert_eq!(kit[usize::from(drum_piece(38))].name, "Snare (hit)");
        assert_eq!(kit[usize::from(drum_piece(gs_drum(27)))].midi_note, 42);
        assert_eq!(kit[usize::from(drum_piece(100))].name, "Other");
        // Key 51 is the ride's middle, not its edge (the kit tells them apart).
        assert_eq!(kit[usize::from(drum_piece(51))].name, "Ride (middle)");
    }
}

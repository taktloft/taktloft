// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The drum kit of a part: which sound a drum note is, and how it is written.

use std::collections::HashMap;

use model::DrumPiece;
use model::drums::{import_kit, import_piece};

/// The most pieces a file adds to the kit.
const MAX_OWN: usize = 256;

pub(crate) struct Kit {
    /// The usual kit, then what the file has besides.
    pub pieces: Vec<DrumPiece>,
    /// The MIDI notes of the file's sounds by their `id`, and their names.
    sounds: HashMap<String, u8>,
    names: HashMap<String, String>,
}

impl Kit {
    pub fn new(sounds: HashMap<String, u8>, names: HashMap<String, String>) -> Kit {
        Kit {
            pieces: import_kit(),
            sounds,
            names,
        }
    }

    /// The piece of a drum note by its `id`, its place on the staff and its note head, and
    /// whether the file says what it sounds like. A sound with a name or a place of its own
    /// becomes a piece of its own.
    pub fn piece(&mut self, id: Option<&str>, step: Option<i32>, cross: bool) -> (u16, bool) {
        let (note, sure) = self.note(id, step, cross);
        let (usual, known) = import_piece(note);
        if !sure || self.pieces.len() >= MAX_OWN {
            return (usual, sure && known);
        }
        let as_usual = self.pieces.get(usize::from(usual)).cloned();
        let named = id
            .and_then(|id| self.names.get(id))
            .filter(|n| !n.is_empty());
        let usual_name = as_usual.as_ref().map(|p| p.name.clone());
        let piece = DrumPiece {
            name: named.cloned().or(usual_name).unwrap_or_default(),
            // Line 0 is the top one, F5.
            staff_line: step
                .and_then(|s| i8::try_from(38 - s).ok())
                .or(as_usual.map(|p| p.staff_line))
                .unwrap_or(3),
            midi_note: note,
        };
        if let Some(index) = self.pieces.iter().position(|p| *p == piece) {
            return (index as u16, true);
        }
        self.pieces.push(piece);
        (self.pieces.len() as u16 - 1, true)
    }

    /// The MIDI note of a drum sound, and whether the file says it.
    fn note(&self, id: Option<&str>, step: Option<i32>, cross: bool) -> (u8, bool) {
        if let Some(&note) = id.and_then(|id| self.sounds.get(id)) {
            return (note, true);
        }
        if let Some(note) = id
            .and_then(|id| self.names.get(id))
            .and_then(|n| by_name(n))
        {
            return (note, true);
        }
        // By its place on the staff, as most drum music is written: 38 is the top line, F5.
        let note = match (step.unwrap_or(33), cross) {
            (..=30, true) => 44,
            (..=31, _) => 36,
            (32, _) => 43,
            (33, _) => 41,
            (34, _) => 45,
            (35, true) => 37,
            (35, false) => 38,
            (36, _) => 47,
            (37, true) => 51,
            (37, false) => 48,
            (38, true) => 51,
            (38, false) => 50,
            (39, _) => 42,
            (40, _) => 49,
            (41, _) => 57,
            (42.., _) => 55,
        };
        (note, false)
    }
}

/// The MIDI note of a drum by its name.
fn by_name(name: &str) -> Option<u8> {
    let name = name.to_lowercase();
    let known = [
        ("side stick", 37),
        ("snare", 38),
        ("bass drum", 36),
        ("kick", 36),
        ("open hi", 46),
        ("hi-hat (open)", 46),
        ("pedal hi", 44),
        ("hi-hat", 42),
        ("hihat", 42),
        ("ride bell", 53),
        ("ride", 51),
        ("crash", 49),
        ("china", 52),
        ("splash", 55),
        ("floor tom", 41),
        ("low tom", 45),
        ("mid tom", 47),
        ("high tom", 48),
        ("cowbell", 56),
        ("tambourine", 54),
        ("clap", 39),
    ];
    known
        .iter()
        .find(|(word, _)| name.contains(word))
        .map(|(_, note)| *note)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drums_by_name_and_place() {
        let names = HashMap::from([("a".to_string(), "Open Hi-Hat".to_string())]);
        let mut kit = Kit::new(HashMap::from([("b".to_string(), 60)]), names);
        assert_eq!(kit.note(Some("a"), Some(39), true), (46, true));
        assert_eq!(kit.note(Some("b"), None, false), (60, true));
        assert_eq!(kit.note(None, Some(39), true), (42, false));
        assert_eq!(kit.note(Some("c"), Some(35), false), (38, false));
        let usual = kit.pieces.len();
        let (piece, sure) = kit.piece(None, Some(35), false);
        assert_eq!(
            (kit.pieces[usize::from(piece)].midi_note, sure),
            (38, false)
        );
        assert_eq!(kit.pieces.len(), usual);
        // A hi-hat of the file's own, at its place, once.
        let (piece, sure) = kit.piece(Some("a"), Some(40), true);
        let own = &kit.pieces[usize::from(piece)];
        assert_eq!(
            (own.name.as_str(), own.staff_line, sure),
            ("Open Hi-Hat", -2, true)
        );
        assert_eq!(kit.piece(Some("a"), Some(40), true).0, piece);
        assert_eq!(kit.pieces.len(), usual + 1);
    }
}

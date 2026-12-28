// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keys drum sounds are played with (ADR 0006).
//!
//! A drum piece plays a General MIDI note ([`model::DrumPiece::midi_note`]), but Guitar Pro
//! knows more articulations than General MIDI has notes: a rim shot, a half-open hi-hat, a
//! choked cymbal. Guitar Pro 7 numbers them (the `InputMidiNumbers` of its articulations: 91
//! rim shot, 92 half-open hi-hat, 93 ride edge, 94-98 and 29 chokes, 126 and 127 on the second
//! ride, ...). The drum kit of Taktloft (`crates/sampler`) uses those numbers as its keys, so
//! it can tell a choke from a hit. Everything that only knows General MIDI (the SoundFont,
//! plugins) plays the piece's own note and leaves the chokes out ([`is_choke`]).

use model::DrumPiece;

/// Stable mixer keys for kit pieces. A second piece playing the same sound
/// still gets a distinct fader. Reserve GM kit keys for "Add lane".
pub fn mixer_keys(pieces: &[DrumPiece]) -> Vec<u8> {
    let mut reserved = [false; 128];
    let mut used = [false; 128];
    for p in pieces.iter().chain(model::drums::gm_kit().iter()) {
        reserved[usize::from(drum_key(p) & 127)] = true;
    }
    pieces
        .iter()
        .map(|p| {
            let natural = usize::from(drum_key(p) & 127);
            let lane = if !used[natural] {
                natural
            } else {
                (0..128)
                    .find(|i| !reserved[*i] && !used[*i])
                    .or_else(|| used.iter().position(|v| !*v))
                    .unwrap_or(natural)
            };
            used[lane] = true;
            lane as u8
        })
        .collect()
}

/// The kit key of `piece`: Guitar Pro 7's articulation number (a superset of General MIDI),
/// derived from the piece's General MIDI note and the technique in its name ("Hi-Hat
/// (half)"): the text inside the last parentheses, in lower case. Pieces without a known
/// technique play their own note.
///
/// Until the document model stores the articulation number itself, the name decides; a
/// localized name falls back to the plain note.
pub fn drum_key(piece: &DrumPiece) -> u8 {
    let technique = piece
        .name
        .rsplit_once('(')
        .and_then(|(_, rest)| rest.strip_suffix(')'))
        .map(|t| t.trim().to_lowercase())
        .unwrap_or_default();
    match (piece.midi_note, technique.as_str()) {
        (38, "rim shot") => 91,
        (40, "side stick") => 31,
        (46, "half") => 92,
        (51, "edge") => 93,
        (51, "choke") => 94,
        (55, "choke") => 95,
        (52, "choke") => 96,
        (49, "choke") => 97,
        (57, "choke") => 98,
        (59, "middle") => 126,
        (59, "bell") => 127,
        (59, "choke") => 29,
        (note, _) => note,
    }
}

/// Whether `key` (a kit key) stops cymbals instead of striking one. General MIDI has no such
/// note, so SoundFonts and plugins must not play it.
pub fn is_choke(key: u8) -> bool {
    matches!(key, 29 | 94..=98)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(name: &str, midi_note: u8) -> DrumPiece {
        DrumPiece {
            name: name.into(),
            staff_line: 0,
            midi_note,
        }
    }

    #[test]
    fn identical_midi_hits_have_independent_faders() {
        let keys = mixer_keys(&[piece("Kick L", 36), piece("Kick R", 36), piece("Snare", 38)]);
        assert_eq!(keys[0], 36);
        assert_ne!(keys[1], 36);
        assert_ne!(keys[1], 38);
        assert_eq!(keys[2], 38);
    }

    /// A doubled drum takes the first key that no piece and no General MIDI drum has.
    #[test]
    fn a_doubled_drum_leaves_the_other_drums_their_keys() {
        let keys = mixer_keys(&[
            piece("Kick L", 36),
            piece("Kick R", 36),
            piece("Kick C", 36),
            piece("Lowest", 0),
        ]);
        assert_eq!(keys, [36, 1, 2, 0]);
    }

    #[test]
    fn every_key_is_used_before_two_drums_share_one() {
        let mut keys = mixer_keys(&vec![piece("Kick", 36); 129]);
        assert_eq!(keys.pop(), Some(36));
        keys.sort_unstable();
        assert_eq!(keys, (0..128).collect::<Vec<u8>>());
    }

    #[test]
    fn techniques_map_to_guitar_pros_articulation_numbers() {
        for (name, note, key) in [
            ("Snare (hit)", 38, 38),
            ("Snare (rim shot)", 38, 91),
            ("Snare (side stick)", 37, 37),
            ("Snare (side stick)", 40, 31),
            ("Hi-Hat (half)", 46, 92),
            ("Hi-Hat (open)", 46, 46),
            ("Ride (edge)", 51, 93),
            ("Ride (middle)", 51, 51),
            ("Ride (choke)", 51, 94),
            ("Splash (choke)", 55, 95),
            ("China (choke)", 52, 96),
            ("Crash high (choke)", 49, 97),
            ("Crash medium (choke)", 57, 98),
            // On the second ride, "edge" is the plain note.
            ("Ride (edge)", 59, 59),
            ("Ride (middle)", 59, 126),
            ("Ride (bell)", 59, 127),
            ("Ride (choke)", 59, 29),
            ("Something else", 60, 60),
        ] {
            assert_eq!(drum_key(&piece(name, note)), key, "{name} on {note}");
        }
    }

    #[test]
    fn only_chokes_are_chokes() {
        let chokes: Vec<u8> = (0..=127).filter(|&k| is_choke(k)).collect();
        assert_eq!(chokes, [29, 94, 95, 96, 97, 98]);
    }
}

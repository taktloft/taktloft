// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What joins a note to a later one. Taktloft marks one of the two notes, Guitar Pro both.

use std::collections::{HashMap, HashSet};

use model::{Bar, NotePitch};

/// A note by its place: the indices of its bar, voice, beat and in the beat.
pub(super) type Place = (usize, usize, usize, usize);

#[derive(Default)]
pub(super) struct Links {
    /// Notes that a later one continues with a tie.
    pub tied_on: HashSet<Place>,
    /// Notes that are hammered on or pulled off to.
    pub hammered: HashSet<Place>,
}

/// Where a note is played: on a string, or by its pitch or drum.
fn key(pitch: NotePitch) -> (u8, u16) {
    match pitch {
        NotePitch::Fretted { string, .. } => (0, string.into()),
        NotePitch::Pitched { midi } => (1, midi.into()),
        NotePitch::Drum { piece } => (2, piece),
    }
}

pub(super) fn links(bars: &[Bar]) -> Links {
    let mut links = Links::default();
    for slot in 0..4 {
        // Per string the last note, and whether it is hammered on from.
        let mut last: HashMap<(u8, u16), (Place, bool)> = HashMap::new();
        for (b, bar) in bars.iter().enumerate() {
            let voices = bar.voices.iter().enumerate();
            for (v, voice) in voices.filter(|(_, voice)| voice.slot == slot) {
                for (t, beat) in voice.beats.iter().enumerate() {
                    for (n, note) in beat.notes.iter().enumerate() {
                        let place = (b, v, t, n);
                        let own = (place, note.effects.hammer_pull);
                        let Some((before, hammer)) = last.insert(key(note.pitch), own) else {
                            continue;
                        };
                        if note.tied {
                            links.tied_on.insert(before);
                        }
                        if hammer {
                            links.hammered.insert(place);
                        }
                    }
                }
            }
        }
    }
    links
}

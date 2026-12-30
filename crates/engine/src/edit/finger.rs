// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fingers of a keyboard's notes, 1 (thumb) to 5 (#238). One key per finger, typed from the
//! lowest note of a chord to the highest.

use model::Note;

/// Which notes of a beat change when `finger` is typed, and what they get. If a note has that
/// finger it goes; otherwise the lowest note without a finger gets it, and when all have one, the
/// lowest starts anew and the others lose theirs.
pub(super) fn typed<'a>(
    notes: &[&'a Note],
    pitch: impl Fn(&Note) -> Option<i32>,
    finger: u8,
) -> Vec<(&'a Note, Option<u8>)> {
    let mut chord = notes.to_vec();
    chord.sort_by_key(|note| pitch(note));
    let mut chord = chord.into_iter();
    if let Some(note) = chord.clone().find(|n| n.effects.finger == Some(finger)) {
        return vec![(note, None)];
    }
    if let Some(note) = chord.clone().find(|n| n.effects.finger.is_none()) {
        return vec![(note, Some(finger))];
    }
    let lowest = chord.next().map(|note| (note, Some(finger)));
    lowest
        .into_iter()
        .chain(chord.map(|note| (note, None)))
        .collect()
}

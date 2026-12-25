// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Slashes instead of notes (#176): on a staff of their own, or for single beats on the other
//! staves. A slash stands for all notes of its beat, on the middle line, with their rhythm.

use model::{Beat, NoteValue};

use super::{Builder, Head};
use crate::StaffKind;
use crate::display::color;
use crate::glyphs::Smufl;
use crate::notation::slash_notehead;

/// The staff position of a slash: the middle line of five.
const MIDDLE: i32 = 4;
/// How far a slash reaches up and down from there.
pub(super) const REACH: f32 = 1.0;

/// Whether the notes of `beat` are drawn as a slash on a staff of `kind`.
pub(super) fn slashed(beat: &Beat, kind: StaffKind) -> bool {
    !beat.is_rest() && (beat.marks.slashed || kind == StaffKind::Slash)
}

/// The slash as the only notehead of its beat.
pub(super) fn head(value: NoteValue) -> Head {
    Head {
        position: MIDDLE,
        glyph: slash_notehead(value),
        accidental: None,
        note: 0,
        role: color::INK,
        x: 0.0,
        width: 0.0,
    }
}

/// Whether a notehead is a slash.
pub(super) fn is_slash(head: &Head) -> bool {
    use Smufl::{NoteheadSlash, NoteheadSlashDoubleWhole, NoteheadSlashHalf, NoteheadSlashWhole};
    matches!(
        head.glyph,
        NoteheadSlash | NoteheadSlashHalf | NoteheadSlashWhole | NoteheadSlashDoubleWhole
    )
}

impl Builder<'_, '_> {
    /// Whether another voice of the bar, on the same staff of the score, has beats written as
    /// slashes.
    pub(super) fn beside_slashes(&self, slot: usize) -> bool {
        let own = &self.slots[slot];
        self.slots.iter().any(|s| {
            (s.model, s.bar) == (own.model, own.bar)
                && s.voice != own.voice
                && s.beat.marks.slashed
                && !s.beat.is_rest()
        })
    }

    /// Whether a shape is a slash.
    pub(super) fn is_slash(&self, shape: usize) -> bool {
        let shape = &self.shapes[shape];
        let staff = self.cx.layout.staves[shape.staff];
        slashed(self.slots[shape.slot].beat, staff.kind)
    }
}

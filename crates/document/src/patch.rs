// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Values of several settings, compared and set one by one: taking back a palm mute leaves the
//! vibrato that the note got after it (#865).

use model::{BeatMarks, BeatProperties, MasterBarProperties, NoteEffects};

pub(crate) trait Settings {
    /// Sets every setting that differs between `from` and `to` to what it is in `to`, and
    /// returns which these are, by number.
    fn patch(&mut self, from: &Self, to: &Self) -> Vec<u8>;
}

/// Settings to change: those that differ between `from` and `to`, to what they are in `to`.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Patch<T> {
    pub from: T,
    pub to: T,
}

impl<T: Settings + Clone> Patch<T> {
    /// Makes the change to `value` and returns the one that takes it back.
    pub fn apply(&self, value: &mut T) -> Patch<T> {
        let before = value.clone();
        value.patch(&self.from, &self.to);
        Patch {
            from: value.clone(),
            to: before,
        }
    }

    pub fn settings(&self) -> Vec<u8> {
        self.to.clone().patch(&self.from, &self.to)
    }
}

/// Goes through the fields named; one that is missing doesn't compile.
macro_rules! settings {
    ($type:ident, $first:literal, $($field:ident),+ $(; $nested:ident)?) => {
        impl Settings for $type {
            fn patch(&mut self, from: &Self, to: &Self) -> Vec<u8> {
                let $type { $($field,)+ $($nested)? } = self;
                let mut changed = Vec::new();
                let mut number: u8 = $first;
                $(
                    if from.$field != to.$field {
                        $field.clone_from(&to.$field);
                        changed.push(number);
                    }
                    number += 1;
                )+
                let _ = number;
                $(changed.extend($nested.patch(&from.$nested, &to.$nested));)?
                changed
            }
        }
    };
}

settings!(
    NoteEffects,
    0,
    palm_mute,
    let_ring,
    dead,
    ghost,
    vibrato,
    accent_flags,
    hammer_pull,
    tapped,
    slide_flags,
    harmonic,
    bend,
    trill,
    dynamic,
    finger
);
// The duration is number 0: `SetDuration` sets it as well.
settings!(BeatProperties, 0, duration, grace, dynamic, stroke, chord, lyrics, text; marks);
settings!(
    BeatMarks,
    100,
    tremolo_picking,
    fade,
    slap,
    whammy,
    hairpin,
    octave,
    ring_break,
    pedal,
    slashed,
    bar_vibrato,
    rasgueado,
    golpe,
    legato,
    grace_by_value
);
// The time signature is number 0: `SetTimeSignature` sets it as well.
settings!(
    MasterBarProperties,
    0,
    time_signature,
    key_signature,
    repeat_start,
    repeat_end,
    alternate_endings,
    targets,
    jumps,
    triplet_feel,
    double_bar,
    free_time,
    pickup,
    fermatas
);

/// A setting that `SetDuration` and `SetTimeSignature` set alone.
pub(crate) const FIRST: u8 = 0;
/// The number of `MasterBarProperties::pickup`, which with the time signature makes the length
/// of a bar.
pub(crate) const PICKUP: u8 = 10;

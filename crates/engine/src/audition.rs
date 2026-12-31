// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an edit is heard by (#768): the one place whose sound it changed, told to the host,
//! which plays it once. An edit that changes what sounds in more places than one (a paste, a
//! selection, beats that move) names none, and neither does one that leaves the place silent.

use std::collections::BTreeMap;

use model::{
    Beat, BeatMarks, BeatPlace, Dynamic, Grace, Id, NoteEffects, NotePitch, Score, Stroke,
};
use timing::Rational;

use crate::Engine;

/// What of a beat with notes can be heard: not its length (that only moves what comes after
/// it), not its texts.
#[derive(PartialEq)]
struct Heard {
    grace: Option<Grace>,
    dynamic: Dynamic,
    stroke: Option<Stroke>,
    marks: BeatMarks,
    notes: Vec<(NotePitch, bool, NoteEffects)>,
}

/// The beats with notes of a voice, by where they start in the bar (grace beats share their
/// main beat's place).
fn places(beats: &[Beat]) -> BTreeMap<Rational, Vec<Heard>> {
    let mut places: BTreeMap<Rational, Vec<Heard>> = BTreeMap::new();
    let mut offset = Rational::ZERO;
    for beat in beats {
        if !beat.notes.is_empty() {
            let mut marks = beat.marks.clone();
            marks.slashed = false;
            marks.grace_by_value = false;
            let notes = beat.notes.iter().map(|note| {
                let mut effects = note.effects.clone();
                effects.finger = None;
                (note.pitch, note.tied, effects)
            });
            places.entry(offset).or_default().push(Heard {
                grace: beat.grace,
                dynamic: beat.dynamic,
                stroke: beat.stroke,
                marks,
                notes: notes.collect(),
            });
        }
        offset += beat.bar_fill();
    }
    places
}

/// The voices of bar `bar` (a master bar's or a local bar's ID) of staff `staff`.
fn voices(score: &Score, staff: Id, bar: Id) -> &[model::Voice] {
    let Some(staff) = score
        .tracks
        .iter()
        .flat_map(|t| &t.staves)
        .find(|s| s.id == staff)
    else {
        return &[];
    };
    let found = match score.master_bar_index(bar) {
        Some(index) => staff.bars.get(index),
        None => staff
            .regions
            .iter()
            .flat_map(|r| &r.bars)
            .find(|local| local.id == bar)
            .map(|local| &local.bar),
    };
    found.map_or(&[], |bar| &bar.voices)
}

/// The one place where what sounds differs between the voices `before` (by staff, bar and
/// voice, as they were) and `score`, if something still sounds there.
pub(crate) fn changed_place(
    score: &Score,
    before: BTreeMap<(Id, Id, u8), Vec<Beat>>,
) -> Option<BeatPlace> {
    let mut found: Option<BeatPlace> = None;
    for ((staff, bar, slot), old) in before {
        let now = voices(score, staff, bar)
            .iter()
            .find(|v| v.slot == slot)
            .map_or(&[][..], |v| &v.beats);
        let (old, now) = (places(&old), places(now));
        for &offset in old.keys().chain(now.keys()) {
            if old.get(&offset) == now.get(&offset) {
                continue;
            }
            let place = BeatPlace { staff, bar, offset };
            if found.is_some_and(|f| f != place) {
                return None;
            }
            found = Some(place);
        }
    }
    found.filter(|place| {
        voices(score, place.staff, place.bar)
            .iter()
            .any(|v| places(&v.beats).contains_key(&place.offset))
    })
}

impl Engine {
    /// Where the last edit is heard, if it is one that is (see the module), once.
    pub fn take_audition(&mut self) -> Option<BeatPlace> {
        self.audition.take()
    }
}

#[cfg(test)]
mod tests;

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading one bar of a staff.

use loro::{LoroDoc, LoroMap};
use model::{Bar, BarClef, Id, Voice};

use super::{CLEF_KEY, VOICES_PER_BAR, bar_key, binary, read_voice, staff_name, voice_key};
use crate::Error;
use crate::codec::{self, BarProperties};

/// The staff's default clef, for bars that store none; treble if the staff names none.
pub(crate) fn read_default_clef(map: &LoroMap) -> Result<BarClef, Error> {
    match map.get(CLEF_KEY) {
        Some(value) => Ok(codec::decode_bar_properties(binary(&value, "clef")?)?.clef),
        None => Ok(BarClef::default()),
    }
}

/// What a staff stores about a bar; the staff's default clef if it stores nothing.
pub(crate) fn read_bar_properties(
    doc: &LoroDoc,
    staff: Id,
    bar: Id,
) -> Result<BarProperties, Error> {
    let map = doc.get_map(staff_name(staff));
    match map.get(&bar_key(bar)) {
        Some(value) => Ok(codec::decode_bar_properties(binary(&value, "bar")?)?),
        None => Ok(read_default_clef(&map)?.into()),
    }
}

/// One bar of a staff: its clef, its simile sign and every voice that has beats.
pub(crate) fn read_bar(doc: &LoroDoc, staff: Id, bar: Id) -> Result<Bar, Error> {
    let stored = read_bar_properties(doc, staff, bar)?;
    Ok(Bar {
        clef: stored.clef.clef,
        clef_octave: stored.clef.octave,
        simile: stored.simile,
        voices: read_voices(doc, staff, bar)?,
    })
}

pub(super) fn read_voices(doc: &LoroDoc, staff: Id, bar: Id) -> Result<Vec<Voice>, Error> {
    let map = doc.get_map(staff_name(staff));
    let mut voices = Vec::new();
    for slot in 0..VOICES_PER_BAR {
        if map.get(&voice_key(bar, slot)).is_none() {
            continue;
        }
        let beats = read_voice(doc, staff, bar, slot)?;
        if !beats.is_empty() {
            voices.push(Voice { slot, beats });
        }
    }
    Ok(voices)
}

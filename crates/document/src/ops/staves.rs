// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Operations on staves: adding and removing them, tuning, capo and chords.

use model::{BarClef, Id};

use super::{Action, Op};
use crate::codec::{self};
use crate::schema;
use crate::{Document, Error};

impl Document {
    pub(super) fn perform_staves(&mut self, op: Op) -> Result<(Option<Id>, Action), Error> {
        match op {
            Op::AddStaff { track, staff: new } => {
                let mut staves = self.staff_list(track)?;
                let id = self.new_id();
                let map = self.staff_map(id);
                map.insert("tuning", codec::encode_tuning(&new.tuning))?;
                map.insert("capo", i64::from(new.capo_fret))?;
                map.insert(schema::CLEF_KEY, codec::encode_bar_properties(new.clef))?;
                staves.push(id);
                self.store
                    .get_map(schema::track_name(track))
                    .insert("staves", codec::encode_ids(&staves))?;
                Ok((Some(id), Action::Op(Op::RemoveStaff { track, staff: id })))
            }
            Op::RemoveStaff { track, staff } => {
                let mut staves = self.staff_list(track)?;
                let position = staves
                    .iter()
                    .position(|&s| s == staff)
                    .ok_or(Error::NotFound("staff", staff))?;
                if staves.len() == 1 {
                    return Err(Error::LastStaff);
                }
                staves.remove(position);
                self.store
                    .get_map(schema::track_name(track))
                    .insert("staves", codec::encode_ids(&staves))?;
                Ok((
                    None,
                    Action::PutStaff {
                        track,
                        staff,
                        position,
                    },
                ))
            }
            Op::SetTuning { staff, tuning } => {
                let old = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .tuning
                    .clone();
                self.staff_map(staff)
                    .insert("tuning", codec::encode_tuning(&tuning))?;
                Ok((None, Action::Op(Op::SetTuning { staff, tuning: old })))
            }
            Op::SetCapo { staff, fret } => {
                let old = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .capo_fret;
                self.staff_map(staff).insert("capo", i64::from(fret))?;
                Ok((None, Action::Op(Op::SetCapo { staff, fret: old })))
            }
            Op::SetClef { staff, clef } => {
                let clef = BarClef::from(clef);
                let bars: Vec<(Id, BarClef)> = self
                    .score
                    .master_bars
                    .iter()
                    .map(|bar| (bar.id, clef))
                    .collect();
                // The same as taking the old clefs back, with the new ones.
                self.perform(Action::PutClefs {
                    staff,
                    default: clef,
                    bars,
                })
            }
            Op::SetBarClef { staff, bar, clef } => {
                let of = self.staff(staff).ok_or(Error::NotFound("staff", staff))?;
                let (key, value, old) = if self.bar_index.contains_key(&bar) {
                    let old = schema::read_bar_properties(&self.store, staff, bar)?;
                    let new = codec::BarProperties { clef, ..old };
                    let value = codec::encode_bar_properties(new);
                    (schema::bar_key(bar), value, old.clef)
                } else {
                    // The clefs of a meter region's bars are part of the region.
                    let mut found = of.regions.iter().find_map(|region| {
                        let k = region.bars.iter().position(|local| local.id == bar)?;
                        Some((region.clone(), k))
                    });
                    let (region, local) = found
                        .as_mut()
                        .and_then(|(region, k)| {
                            let id = region.id;
                            region.bars.get_mut(*k).map(|local| (id, local))
                        })
                        .ok_or(Error::NotFound("bar", bar))?;
                    let old = local.bar.bar_clef();
                    local.bar.set_bar_clef(clef);
                    let value = found.map(|(region, _)| codec::encode_region(&region));
                    (schema::region_key(region), value.unwrap_or_default(), old)
                };
                self.staff_map(staff).insert(&key, value)?;
                let undo = Op::SetBarClef {
                    staff,
                    bar,
                    clef: old,
                };
                Ok((None, Action::Op(undo)))
            }
            Op::SetSimile { staff, bar, simile } => {
                self.staff(staff).ok_or(Error::NotFound("staff", staff))?;
                if !self.bar_index.contains_key(&bar) {
                    return Err(Error::NotFound("master bar", bar));
                }
                let old = schema::read_bar_properties(&self.store, staff, bar)?;
                let new = codec::BarProperties { simile, ..old };
                self.staff_map(staff)
                    .insert(&schema::bar_key(bar), codec::encode_bar_properties(new))?;
                let simile = old.simile;
                Ok((None, Action::Op(Op::SetSimile { staff, bar, simile })))
            }
            Op::AddChord { staff, mut chord } => {
                self.staff(staff).ok_or(Error::NotFound("staff", staff))?;
                crate::check_chord(&chord)?;
                chord.id = self.new_id();
                self.staff_map(staff)
                    .insert(&schema::chord_key(chord.id), codec::encode_chord(&chord))?;
                let undo = Action::Op(Op::RemoveChord {
                    staff,
                    chord: chord.id,
                });
                Ok((Some(chord.id), undo))
            }
            Op::SetChord { staff, chord } => {
                let old = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .chords
                    .iter()
                    .find(|candidate| candidate.id == chord.id)
                    .ok_or(Error::NotFound("chord", chord.id))?
                    .clone();
                crate::check_chord(&chord)?;
                self.staff_map(staff)
                    .insert(&schema::chord_key(chord.id), codec::encode_chord(&chord))?;
                Ok((None, Action::Op(Op::SetChord { staff, chord: old })))
            }
            Op::RemoveChord { staff, chord } => {
                let removed = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .chords
                    .iter()
                    .find(|candidate| candidate.id == chord)
                    .ok_or(Error::NotFound("chord", chord))?
                    .clone();
                self.staff_map(staff).delete(&schema::chord_key(chord))?;
                Ok((
                    None,
                    Action::PutChord {
                        staff,
                        chord: removed,
                    },
                ))
            }
            _ => unreachable!("`perform_op` sends only staves operations here"),
        }
    }

    /// The IDs of a track's staves as the store has them.
    pub(super) fn staff_list(&self, track: Id) -> Result<Vec<Id>, Error> {
        if !self.score.tracks.iter().any(|t| t.id == track) {
            return Err(Error::NotFound("track", track));
        }
        Ok(schema::read_track_properties(&self.store, track)?.1)
    }
}

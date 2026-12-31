// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Operations on master bars, their time signatures and meter regions.

use model::{Bar, BarClef, Id, LocalBar, MasterBar, MasterBarProperties, MeterRegion};
use model::{KeySignature, TripletFeel};
use timing::TimeSignature;

use super::{Action, Op};
use crate::codec::{self};
use crate::order::List;
use crate::patch::Patch;
use crate::schema;
use crate::{Document, Error};

impl Document {
    pub(super) fn perform_bars(&mut self, op: Op) -> Result<(Option<Id>, Action), Error> {
        match op {
            Op::InsertMasterBar {
                before,
                time_signature,
            } => {
                let bar = self.insert_master_bar(before, time_signature)?;
                Ok((Some(bar), Action::Op(Op::DeleteMasterBar { bar })))
            }
            Op::InsertMasterBars { before, bars } => {
                let ids = self.insert_master_bars(before, bars)?;
                let undo = ids
                    .iter()
                    .map(|&bar| Action::Op(Op::DeleteMasterBar { bar }))
                    .collect();
                Ok((ids.first().copied(), Action::Several(undo)))
            }
            Op::DeleteMasterBar { bar } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let index = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                let undo = Action::PutMasterBar {
                    bar,
                    stored: schema::stored_master_bar(&list, index)?,
                    before: schema::master_bar_id_at(&list, index + 1)?,
                };
                let now: Vec<Id> = self.score.master_bars.iter().map(|b| b.id).collect();
                self.orders.note(List::MasterBars, &now);
                list.delete(index, 1)?;
                Ok((None, undo))
            }
            Op::MoveMasterBar { bar, before } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let from = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                let target = match before {
                    Some(before) => schema::find_master_bar(&list, before)?
                        .ok_or(Error::NotFound("master bar", before))?,
                    None => list.len(),
                };
                let back = Op::MoveMasterBar {
                    bar,
                    before: schema::master_bar_id_at(&list, from + 1)?,
                };
                let arrangement = self.orders.rearrange(List::MasterBars, None);
                // `mov` takes the position the bar has afterwards; taking it out first shifts
                // everything behind it one to the left.
                let to = if from < target { target - 1 } else { target };
                if from != to {
                    list.mov(from, to)?;
                }
                Ok((None, Action::MoveBack { back, arrangement }))
            }
            Op::SetTimeSignature {
                bar,
                time_signature,
            } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let index = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                // The stored value keeps the section mark, which the read model holds
                // separately.
                let stored = schema::stored_master_bar(&list, index)?;
                let (mut master, section) = codec::decode_master_bar(&stored)?;
                let undo = Action::Op(Op::SetTimeSignature {
                    bar,
                    time_signature: master.time_signature,
                });
                master.time_signature = time_signature;
                list.set(index, codec::encode_master_bar(&master, section.as_ref()))?;
                Ok((None, undo))
            }
            Op::SetMasterBarProperties { bar, properties } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let index = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                let stored = schema::stored_master_bar(&list, index)?;
                let (mut master, section) = codec::decode_master_bar(&stored)?;
                let old = master.properties();
                master.set_properties(properties.clone());
                list.set(index, codec::encode_master_bar(&master, section.as_ref()))?;
                let patch = Box::new(Patch {
                    from: properties,
                    to: old,
                });
                Ok((None, Action::PatchMasterBar { bar, patch }))
            }
            Op::AddMeterRegion {
                staff,
                first_bar,
                last_bar,
                time_signatures,
            } => {
                let first_index = *self
                    .bar_index
                    .get(&first_bar)
                    .ok_or(Error::NotFound("master bar", first_bar))?;
                if !self.bar_index.contains_key(&last_bar) {
                    return Err(Error::NotFound("master bar", last_bar));
                }
                if time_signatures.len() > usize::from(u16::MAX) {
                    return Err(Error::InvalidScore(
                        "a meter region can't have more than 65,535 bars".to_string(),
                    ));
                }
                // The local bars start with the clef the staff has where the region begins.
                let clef = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .bars
                    .get(first_index)
                    .map(Bar::bar_clef)
                    .unwrap_or_default();
                let id = self.new_id();
                let bars = time_signatures
                    .into_iter()
                    .map(|time_signature| LocalBar {
                        id: self.new_id(),
                        time_signature,
                        bar: Bar {
                            simile: None,
                            clef: clef.clef,
                            clef_octave: clef.octave,
                            voices: Vec::new(),
                        },
                    })
                    .collect();
                let region = MeterRegion {
                    id,
                    first_bar,
                    last_bar,
                    bars,
                };
                self.staff_map(staff)
                    .insert(&schema::region_key(id), codec::encode_region(&region))?;
                let undo = Action::Op(Op::RemoveMeterRegion { staff, region: id });
                Ok((Some(id), undo))
            }
            Op::RemoveMeterRegion { staff, region } => {
                let mut removed = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .regions
                    .iter()
                    .find(|candidate| candidate.id == region)
                    .ok_or(Error::NotFound("meter region", region))?
                    .clone();
                // The notes of the local bars stay in their voice lists; only the region
                // itself has to be remembered.
                for local in &mut removed.bars {
                    local.bar.voices.clear();
                }
                self.staff_map(staff).delete(&schema::region_key(region))?;
                Ok((
                    None,
                    Action::PutRegion {
                        staff,
                        region: removed,
                    },
                ))
            }
            _ => unreachable!("`perform_op` sends only bars operations here"),
        }
    }

    fn insert_master_bar(
        &mut self,
        before: Option<Id>,
        time_signature: TimeSignature,
    ) -> Result<Id, Error> {
        // The new bar takes over the key signature of the bar in front of it.
        let list = self.store.get_movable_list(schema::MASTER_BARS);
        let index = match before {
            Some(before) => schema::find_master_bar(&list, before)?
                .ok_or(Error::NotFound("master bar", before))?,
            None => list.len(),
        };
        let key_signature = if index > 0 {
            let stored = schema::stored_master_bar(&list, index - 1)?;
            codec::decode_master_bar(&stored)?.0.key_signature
        } else {
            KeySignature::default()
        };
        let properties = MasterBarProperties {
            time_signature,
            key_signature,
            repeat_start: false,
            repeat_end: None,
            alternate_endings: 0,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel: TripletFeel::None,
            double_bar: false,
            free_time: false,
            fermatas: Vec::new(),
            pickup: false,
        };
        Ok(self.insert_master_bars(before, vec![properties])?[0])
    }

    /// Inserts master bars in front of `before` (or at the end), in order, with a clef
    /// entry for every staff. Returns their IDs.
    fn insert_master_bars(
        &mut self,
        before: Option<Id>,
        bars: Vec<MasterBarProperties>,
    ) -> Result<Vec<Id>, Error> {
        let list = self.store.get_movable_list(schema::MASTER_BARS);
        let index = match before {
            Some(before) => schema::find_master_bar(&list, before)?
                .ok_or(Error::NotFound("master bar", before))?,
            None => list.len(),
        };
        // Every staff gets bars with the clef of its neighbour: the bar in front of the new
        // ones, or the one behind them at the very beginning. Found through `before`,
        // because positions in the stored list aren't always positions in the read model.
        let neighbour = match before.and_then(|before| self.bar_index.get(&before).copied()) {
            Some(0) => Some(0),
            Some(next) => Some(next - 1),
            None => self.score.master_bars.len().checked_sub(1),
        };
        let clefs: Vec<(Id, BarClef)> = self
            .score
            .tracks
            .iter()
            .flat_map(|track| track.staves.iter())
            .map(|staff| {
                let clef = neighbour
                    .and_then(|index| staff.bars.get(index))
                    .map(Bar::bar_clef)
                    .unwrap_or_default();
                (staff.id, clef)
            })
            .collect();
        let mut ids = Vec::with_capacity(bars.len());
        for (offset, properties) in bars.into_iter().enumerate() {
            let id = self.new_id();
            ids.push(id);
            for &(staff, clef) in &clefs {
                self.staff_map(staff)
                    .insert(&schema::bar_key(id), codec::encode_bar_properties(clef))?;
            }
            let master = MasterBar::with_properties(id, properties);
            list.insert(index + offset, codec::encode_master_bar(&master, None))?;
        }
        Ok(ids)
    }
}

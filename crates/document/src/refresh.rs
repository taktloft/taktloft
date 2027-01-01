// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keeping the read model up to date: what the store's change events dirty, and the
//! re-reading of it.

use std::collections::HashMap;

use crate::codec::BarProperties;
use crate::{Change, Document, Error, mixer, schema, style};
use loro::ContainerID;
use loro::event::{ContainerDiff, Diff};
use model::{Bar, Id, Section, Simile, Staff};

/// A part of the store that changed and has to be read again. The variants are in the order
/// they must be handled in: tracks before their staves, bars before their voices.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Dirty {
    Tracks,
    Track(Id),
    MasterBars,
    Tempo,
    Automation,
    Meta,
    Mixer,
    Style,
    StaffProperties(Id),
    Regions(Id),
    Chords(Id),
    DefaultClef(Id),
    BarProperties { staff: Id, bar: Id },
    Voice { staff: Id, bar: Id, voice: u8 },
}

/// Translates one change event of the store into the parts of the read model to re-read.
pub(super) fn collect_dirty(diff: &ContainerDiff, dirty: &mut Vec<Dirty>) {
    let ContainerID::Root { name, .. } = diff.target else {
        return;
    };
    let Some(container) = schema::parse_container_name(name) else {
        return;
    };
    match container {
        schema::Container::Meta => dirty.push(Dirty::Meta),
        schema::Container::MasterBars => dirty.push(Dirty::MasterBars),
        schema::Container::Tempo => dirty.push(Dirty::Tempo),
        schema::Container::Automation => dirty.push(Dirty::Automation),
        schema::Container::Tracks => dirty.push(Dirty::Tracks),
        // The format level is read when a document is opened and written by `perform`.
        schema::Container::Format => {}
        schema::Container::Mixer => dirty.push(Dirty::Mixer),
        schema::Container::Style => dirty.push(Dirty::Style),
        schema::Container::Track(track) => dirty.push(Dirty::Track(track)),
        schema::Container::Voice { staff, bar, voice } => {
            dirty.push(Dirty::Voice { staff, bar, voice });
        }
        schema::Container::Staff(staff) => {
            let Diff::Map(delta) = &diff.diff else {
                return;
            };
            for key in delta.updated.keys() {
                match schema::parse_staff_key(key) {
                    Some(schema::StaffKey::Tuning | schema::StaffKey::Capo) => {
                        dirty.push(Dirty::StaffProperties(staff));
                    }
                    Some(schema::StaffKey::Bar(bar)) => {
                        dirty.push(Dirty::BarProperties { staff, bar })
                    }
                    Some(schema::StaffKey::Voice { bar, voice }) => {
                        dirty.push(Dirty::Voice { staff, bar, voice });
                    }
                    Some(schema::StaffKey::Region(_)) => dirty.push(Dirty::Regions(staff)),
                    Some(schema::StaffKey::Chord(_)) => dirty.push(Dirty::Chords(staff)),
                    Some(schema::StaffKey::DefaultClef) => dirty.push(Dirty::DefaultClef(staff)),
                    None => {}
                }
            }
        }
    }
}

impl Document {
    // ---- Keeping the read model up to date ------------------------------------------------

    /// Re-reads from the store whatever its change events reported since the last call.
    pub(super) fn refresh(&mut self) -> Result<(), Error> {
        let mut dirty = match self.dirty.lock() {
            Ok(mut dirty) => std::mem::take(&mut *dirty),
            Err(_) => return Err(Error::Store("the change list is poisoned".to_string())),
        };
        // Sorting puts the entries in the order they must be handled in (see `Dirty`).
        dirty.sort();
        dirty.dedup();
        for entry in dirty {
            match entry {
                Dirty::Tracks => self.reload_track_list()?,
                Dirty::Track(track) => self.reload_track(track)?,
                Dirty::MasterBars => self.reload_master_bars()?,
                Dirty::Tempo => self.reload_tempo()?,
                Dirty::Automation => self.reload_automation()?,
                Dirty::Meta => {
                    self.score.meta = schema::read_meta(&self.store)?;
                    self.changes.push(Change::Meta);
                }
                Dirty::Mixer => {
                    self.score.mixer = mixer::read_mixer(&self.store);
                    self.changes.push(Change::Mixer);
                }
                Dirty::Style => {
                    self.score.stylesheet = style::read_stylesheet(&self.store);
                    self.changes.push(Change::Style);
                }
                Dirty::StaffProperties(staff) => {
                    let (tuning, capo_fret) = schema::read_staff_properties(&self.store, staff)?;
                    if let Some(target) = self.staff_mut(staff) {
                        target.tuning = tuning;
                        target.capo_fret = capo_fret;
                        self.changes.push(Change::Staff { staff });
                    }
                }
                Dirty::Regions(staff) => {
                    let regions = schema::read_regions(&self.store, staff)?;
                    if let Some(target) = self.staff_mut(staff) {
                        target.regions = regions;
                        self.changes.push(Change::Staff { staff });
                    }
                }
                Dirty::Chords(staff) => {
                    let chords = schema::read_chords(&self.store, staff)?;
                    if let Some(target) = self.staff_mut(staff) {
                        target.chords = chords;
                        self.changes.push(Change::Staff { staff });
                    }
                }
                // The bars without an entry of their own follow it.
                Dirty::DefaultClef(staff) => {
                    let Some(target) = self.staff(staff) else {
                        continue;
                    };
                    let bars = self.score.master_bars.iter().zip(&target.bars);
                    let known: Vec<_> = bars.map(|(m, bar)| (m.id, bar.bar_clef())).collect();
                    for (bar, clef) in known {
                        let stored = schema::read_bar_properties(&self.store, staff, bar)?;
                        if stored.clef != clef {
                            self.update_bar(staff, bar, stored);
                        }
                    }
                }
                Dirty::BarProperties { staff, bar } => {
                    let stored = schema::read_bar_properties(&self.store, staff, bar)?;
                    self.update_bar(staff, bar, stored);
                }
                Dirty::Voice { staff, bar, voice } => {
                    let beats = schema::read_voice(&self.store, staff, bar, voice)?;
                    if let Some(target) = self.bar_mut(staff, bar) {
                        let old = target.voices.iter().find(|v| v.slot == voice);
                        let old = old.map(|v| v.beats.clone()).unwrap_or_default();
                        schema::set_voice(target, voice, beats);
                        let simile = target.simile;
                        self.replaced.entry((staff, bar, voice)).or_insert(old);
                        self.changes.push(Change::Bar { staff, bar });
                        self.other_half_changed(staff, bar, simile);
                    }
                }
            }
        }
        Ok(())
    }

    /// The clef and simile sign of a master-grid bar. Local bars keep their clef in their
    /// region, which is re-read as a whole.
    fn update_bar(&mut self, staff: Id, bar: Id, new: BarProperties) {
        let Some(&index) = self.bar_index.get(&bar) else {
            return;
        };
        if let Some(target) = self.staff_mut(staff) {
            let target = &mut target.bars[index];
            let old = std::mem::replace(&mut target.simile, new.simile);
            target.set_bar_clef(new.clef);
            self.changes.push(Change::Bar { staff, bar });
            self.other_half_changed(staff, bar, old);
            self.other_half_changed(staff, bar, new.simile);
        }
    }

    /// Half a double simile sign counts only with its other half (#179), so that bar changed too.
    fn other_half_changed(&mut self, staff: Id, bar: Id, simile: Option<Simile>) {
        let index = self.bar_index.get(&bar).copied();
        let other = index.and_then(|index| match simile? {
            Simile::Single => None,
            Simile::DoubleFirst => index.checked_add(1),
            Simile::DoubleSecond => index.checked_sub(1),
        });
        if let Some(other) = other.and_then(|index| self.score.master_bars.get(index)) {
            let bar = other.id;
            self.changes.push(Change::Bar { staff, bar });
        }
    }

    /// The list of tracks changed: keep the tracks we have, read the new ones.
    fn reload_track_list(&mut self) -> Result<(), Error> {
        let ids = schema::read_track_ids(&self.store)?;
        let mut known: HashMap<Id, model::Track> = std::mem::take(&mut self.score.tracks)
            .into_iter()
            .map(|track| (track.id, track))
            .collect();
        for id in ids {
            let track = match known.remove(&id) {
                Some(track) => track,
                None => {
                    schema::read_track(&self.store, id, &self.score.master_bars, &self.bar_index)?
                }
            };
            self.score.tracks.push(track);
        }
        self.changes.push(Change::Tracks);
        // Lanes of removed tracks are hidden, and back with the track (undo).
        self.reload_automation()
    }

    /// A track's properties or its list of staves changed.
    fn reload_track(&mut self, id: Id) -> Result<(), Error> {
        let Some(position) = self.score.tracks.iter().position(|track| track.id == id) else {
            // Not in the track list (deleted, or not listed yet): nothing to show.
            return Ok(());
        };
        let (mut track, staff_ids) = schema::read_track_properties(&self.store, id)?;
        let mut known: HashMap<Id, Staff> = std::mem::take(&mut self.score.tracks[position].staves)
            .into_iter()
            .map(|staff| (staff.id, staff))
            .collect();
        for staff_id in staff_ids {
            let staff = match known.remove(&staff_id) {
                Some(staff) => staff,
                None => schema::read_staff(
                    &self.store,
                    staff_id,
                    &self.score.master_bars,
                    &self.bar_index,
                )?,
            };
            track.staves.push(staff);
        }
        self.score.tracks[position] = track;
        self.changes.push(Change::Tracks);
        Ok(())
    }

    /// The list of master bars changed. Every staff keeps the bars it has, in the new order,
    /// and reads the ones that are new (inserted, or back after an undo).
    fn reload_master_bars(&mut self) -> Result<(), Error> {
        let (master_bars, sections) = schema::read_master_bars(&self.store)?;
        let same_bars = master_bars.len() == self.score.master_bars.len()
            && master_bars
                .iter()
                .zip(&self.score.master_bars)
                .all(|(new, old)| new.id == old.id);
        if !same_bars {
            let old_ids: Vec<Id> = self.score.master_bars.iter().map(|bar| bar.id).collect();
            for track in &mut self.score.tracks {
                for staff in &mut track.staves {
                    let mut known: HashMap<Id, Bar> = old_ids
                        .iter()
                        .copied()
                        .zip(std::mem::take(&mut staff.bars))
                        .collect();
                    for master in &master_bars {
                        let bar = match known.remove(&master.id) {
                            Some(bar) => bar,
                            None => schema::read_bar(&self.store, staff.id, master.id)?,
                        };
                        staff.bars.push(bar);
                    }
                }
            }
            self.bar_index = schema::index_master_bars(&master_bars);
        }
        if same_bars {
            self.report_master_bar_changes(&master_bars, &sections);
        } else {
            self.changes.push(Change::MasterBars);
        }
        self.score.master_bars = master_bars;
        self.score.sections = sections;
        // Tempo changes and automation points are anchored to master bars by ID; their bar
        // indices follow.
        self.reload_tempo()?;
        self.reload_automation()
    }

    /// The master bars are the same ones as before: a changed time or key signature or a pickup
    /// bar moves everything ([`Change::MasterBars`]); any other change concerns its own bar only.
    fn report_master_bar_changes(
        &mut self,
        master_bars: &[model::MasterBar],
        sections: &[Section],
    ) {
        // A pickup bar more or less moves every bar and its number.
        let pickup = |bars: &[model::MasterBar]| bars.first().is_some_and(|b| b.pickup);
        let mut reset = pickup(master_bars) != pickup(&self.score.master_bars);
        let mut changed = Vec::new();
        for (new, old) in master_bars.iter().zip(&self.score.master_bars) {
            if new.time_signature != old.time_signature || new.key_signature != old.key_signature {
                reset = true;
            } else if new != old {
                changed.push(new.id);
            }
        }
        // A section that differs from the one at the same bar, in either list.
        for (list, other) in [
            (sections, &self.score.sections[..]),
            (&self.score.sections[..], sections),
        ] {
            for section in list {
                if !other.contains(section)
                    && let Some(bar) = master_bars.get(section.first_bar)
                {
                    changed.push(bar.id);
                }
            }
        }
        if reset {
            self.changes.push(Change::MasterBars);
        } else {
            self.changes
                .extend(changed.into_iter().map(|bar| Change::MasterBar { bar }));
        }
    }

    fn reload_tempo(&mut self) -> Result<(), Error> {
        self.score.tempo_changes = schema::read_tempo(&self.store, &self.bar_index)?;
        self.changes.push(Change::Tempo);
        Ok(())
    }

    fn reload_automation(&mut self) -> Result<(), Error> {
        let tracks: Vec<Id> = self.score.tracks.iter().map(|track| track.id).collect();
        let lanes = schema::read_automation(&self.store, &self.bar_index, &tracks)?;
        if lanes != self.score.automation {
            self.score.automation = lanes;
            self.changes.push(Change::Automation);
        }
        Ok(())
    }
}

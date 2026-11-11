// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding the changes a merge threw away (ADR 0003, decision 14).
//!
//! A beat is one value in the store (decision 2). When two replicas change the same beat
//! without having seen each other's change, one change replaces the other, and when one
//! changes a beat that the other deletes, the change is gone with the beat. The CRDT does
//! this silently; [`Document::apply_updates`] reports it instead, as a list of [`Override`]s,
//! so the app can say "your change in bar 12 was replaced by Alex's".
//!
//! How: before the updates are merged, the document notes what it has seen. Afterwards it
//! knows which changes are new (the updates) and which of its own the sender hadn't seen
//! (concurrent with the updates). Only if both exist can anything have been overridden. It
//! then reads the beat values both sides wrote (Loro's operation log, as JSON), and compares
//! them with the merged result. Costs nothing when the sender had seen everything here, which
//! is the normal case for live editing with a connection.

use std::collections::{HashMap, HashSet};

use loro::{ContainerID, Frontiers, ID, IdSpan, JsonMovableListOp, JsonOpContent, LoroValue};
use model::{Beat, Id};

use crate::{Document, Error, codec, schema};

/// A change that a merge threw away.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Override {
    /// The beat that was changed.
    pub beat: Id,
    /// Where the beat is (or was, if it was deleted): its staff, its bar (a master bar ID or
    /// a local bar ID) and its voice.
    pub staff: Id,
    pub bar: Id,
    pub voice: u8,
    /// The session whose change is gone. IDs created in a session have it as their origin
    /// (ADR 0003, decision 5); which person a session belongs to is for the app to know.
    pub lost: u64,
    /// The session of the change that took its place, or `None` if the beat was deleted.
    pub replaced_by: Option<u64>,
    /// Whether the lost change was made on this replica (or reached it before the updates),
    /// as opposed to coming with the updates.
    pub lost_here: bool,
}

/// The beat values one side of a merge wrote, by beat.
#[derive(Default)]
struct Writes {
    /// The latest value written to each beat with `set`: (Lamport time, session, location,
    /// beat).
    set: HashMap<Id, (u32, u64, Location, Beat)>,
    /// Beats this side created (inserted), which the other side can't have changed.
    inserted: HashSet<Id>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Location {
    staff: Id,
    bar: Id,
    voice: u8,
}

/// What the document notes before it merges updates.
pub(crate) struct Before {
    version: loro::VersionVector,
}

impl Document {
    pub(crate) fn before_merge(&self) -> Before {
        Before {
            version: self.store.oplog_vv(),
        }
    }

    /// Called after the updates are in the store but before the read model is refreshed:
    /// `self.score` still shows the state before the merge. Returns the overrides whose
    /// outcome can only be judged after the refresh, as candidates.
    pub(crate) fn find_conflicts(&self, before: &Before) -> Result<Candidates, Error> {
        let after = self.store.oplog_vv();
        let new: Vec<IdSpan> = after.sub_iter(&before.version).collect();
        if new.is_empty() {
            return Ok(Candidates::default());
        }
        // Everything the sender had seen when it made the newest of these changes.
        let heads: Frontiers = new
            .iter()
            .map(|span| ID::new(span.peer, span.counter.end - 1))
            .collect();
        let Some(sender) = self.store.frontiers_to_vv(&heads) else {
            return Ok(Candidates::default());
        };
        // Changes here that the sender hadn't seen: only these can collide with the updates.
        let concurrent: Vec<IdSpan> = before.version.sub_iter(&sender).collect();
        if concurrent.is_empty() {
            return Ok(Candidates::default());
        }
        let here = self.read_writes(&concurrent)?;
        let there = self.read_writes(&new)?;

        let mut candidates = Candidates::default();
        for (beat, (lamport, session, location, value)) in &here.set {
            match there.set.get(beat) {
                Some((their_lamport, their_session, _, their_value)) => {
                    if value != their_value {
                        candidates.both_changed.push(BothChanged {
                            beat: *beat,
                            location: *location,
                            here: (*lamport, *session, value.clone()),
                            there: (*their_lamport, *their_session, their_value.clone()),
                        });
                    }
                }
                // Changed here; if it existed before the merge and is gone after, the
                // updates deleted it.
                None if self.read_model_beat(*location, *beat).is_some() => {
                    candidates
                        .maybe_deleted_there
                        .push((*beat, *location, *session));
                }
                None => {}
            }
        }
        for (beat, (_, session, location, _)) in &there.set {
            if here.set.contains_key(beat) || there.inserted.contains(beat) {
                continue;
            }
            // Changed there, but not here before the merge: deleted here.
            if self.read_model_beat(*location, *beat).is_none() {
                candidates.deleted_here.push((*beat, *location, *session));
            }
        }
        Ok(candidates)
    }

    /// Reads the beat values written in the given parts of the history.
    fn read_writes(&self, spans: &[IdSpan]) -> Result<Writes, Error> {
        let mut writes = Writes::default();
        for span in spans {
            for change in self.store.export_json_in_id_span(*span) {
                for op in &change.ops {
                    if !span.counter.contains(op.counter) {
                        continue;
                    }
                    let Some(location) = voice_location(&op.container) else {
                        continue;
                    };
                    let lamport = change.lamport + (op.counter - change.id.counter) as u32;
                    match &op.content {
                        JsonOpContent::MovableList(JsonMovableListOp::Set { value, .. }) => {
                            let beat = codec::decode_beat(binary(value)?)?;
                            let newer = writes
                                .set
                                .get(&beat.id)
                                .is_none_or(|(known, ..)| *known < lamport);
                            if newer {
                                writes
                                    .set
                                    .insert(beat.id, (lamport, change.id.peer, location, beat));
                            }
                        }
                        JsonOpContent::MovableList(JsonMovableListOp::Insert { value, .. }) => {
                            for value in value {
                                writes.inserted.insert(codec::beat_id(binary(value)?)?);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(writes)
    }

    /// Judges the candidates against the merged read model.
    pub(crate) fn judge(&self, candidates: Candidates) -> Vec<Override> {
        let mut overrides = Vec::new();
        for conflict in candidates.both_changed {
            let BothChanged {
                beat,
                location,
                here,
                there,
            } = conflict;
            let make = |lost, replaced_by, lost_here| Override {
                beat,
                staff: location.staff,
                bar: location.bar,
                voice: location.voice,
                lost,
                replaced_by,
                lost_here,
            };
            match self.read_model_beat(location, beat) {
                Some(merged) if *merged == there.2 => {
                    overrides.push(make(here.1, Some(there.1), true))
                }
                Some(merged) if *merged == here.2 => {
                    overrides.push(make(there.1, Some(here.1), false))
                }
                // Neither version survived: a third replica's change or deletion that came
                // with the updates. Both changes are gone.
                _ => {
                    overrides.push(make(here.1, None, true));
                    overrides.push(make(there.1, None, false));
                }
            }
        }
        for (beat, location, session) in candidates.maybe_deleted_there {
            if self.read_model_beat(location, beat).is_none() {
                overrides.push(Override {
                    beat,
                    staff: location.staff,
                    bar: location.bar,
                    voice: location.voice,
                    lost: session,
                    replaced_by: None,
                    lost_here: true,
                });
            }
        }
        for (beat, location, session) in candidates.deleted_here {
            overrides.push(Override {
                beat,
                staff: location.staff,
                bar: location.bar,
                voice: location.voice,
                lost: session,
                replaced_by: None,
                lost_here: false,
            });
        }
        // In the order of the score's IDs, not of hash maps, so every run reports the same.
        overrides.sort_by_key(|o| (o.staff, o.bar, o.voice, o.beat, !o.lost_here));
        overrides
    }
}

#[derive(Default)]
pub(crate) struct Candidates {
    both_changed: Vec<BothChanged>,
    maybe_deleted_there: Vec<(Id, Location, u64)>,
    deleted_here: Vec<(Id, Location, u64)>,
}

struct BothChanged {
    beat: Id,
    location: Location,
    here: (u32, u64, Beat),
    there: (u32, u64, Beat),
}

fn voice_location(container: &ContainerID) -> Option<Location> {
    let ContainerID::Root { name, .. } = container else {
        return None;
    };
    match schema::parse_container_name(name)? {
        schema::Container::Voice { staff, bar, voice } => Some(Location { staff, bar, voice }),
        _ => None,
    }
}

fn binary(value: &LoroValue) -> Result<&[u8], Error> {
    match value {
        LoroValue::Binary(bytes) => Ok(bytes.as_slice()),
        _ => Err(Error::Damaged("beat")),
    }
}

impl Document {
    /// A beat of the read model, by its voice and ID.
    fn read_model_beat(&self, location: Location, beat: Id) -> Option<&Beat> {
        let staff = self.staff(location.staff)?;
        let bar = match self.bar_index.get(&location.bar) {
            Some(&index) => staff.bars.get(index)?,
            None => staff
                .regions
                .iter()
                .flat_map(|region| region.bars.iter())
                .find(|local| local.id == location.bar)
                .map(|local| &local.bar)?,
        };
        bar.voices
            .iter()
            .find(|voice| voice.slot == location.voice)?
            .beats
            .iter()
            .find(|b| b.id == beat)
    }
}

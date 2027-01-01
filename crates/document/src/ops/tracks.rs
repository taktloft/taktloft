// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Operations on tracks: adding, removing, moving and their properties.

use model::{Humanize, Id, Notation};

use super::{Action, Op, TrackProperty};
use crate::codec::{self};
use crate::order::List;
use crate::schema;
use crate::{Document, Error};

impl Document {
    pub(super) fn perform_tracks(&mut self, op: Op) -> Result<(Option<Id>, Action), Error> {
        match op {
            Op::AddTrack { before, track } => {
                let list = self.store.get_movable_list(schema::TRACKS);
                let index = match before {
                    Some(before) => schema::find_track(&list, before)?
                        .ok_or(Error::NotFound("track", before))?,
                    None => list.len(),
                };
                let id = self.new_id();
                let staves: Vec<Id> = track.staves.iter().map(|_| self.new_id()).collect();
                let map = self.store.get_map(schema::track_name(id));
                map.insert("name", track.name.as_str())?;
                map.insert("short_name", track.short_name.as_str())?;
                map.insert("color", codec::encode_color(track.color))?;
                map.insert("instrument", codec::encode_instrument(&track.instrument))?;
                map.insert("staves", codec::encode_ids(&staves))?;
                for (staff, new) in staves.iter().zip(&track.staves) {
                    let map = self.staff_map(*staff);
                    map.insert("tuning", codec::encode_tuning(&new.tuning))?;
                    map.insert("capo", i64::from(new.capo_fret))?;
                    // One entry instead of one per bar: O(1), and bars that others insert
                    // at the same time get the clef as well.
                    map.insert(schema::CLEF_KEY, codec::encode_bar_properties(new.clef))?;
                }
                list.insert(index, codec::encode_id(id))?;
                Ok((Some(id), Action::Op(Op::RemoveTrack { track: id })))
            }
            Op::RemoveTrack { track } => {
                let list = self.store.get_movable_list(schema::TRACKS);
                let index =
                    schema::find_track(&list, track)?.ok_or(Error::NotFound("track", track))?;
                let undo = Action::PutTrack {
                    track,
                    before: schema::track_id_at(&list, index + 1)?,
                };
                let now: Vec<Id> = self.score.tracks.iter().map(|t| t.id).collect();
                self.orders.note(List::Tracks, &now);
                list.delete(index, 1)?;
                Ok((None, undo))
            }
            Op::MoveTrack { track, before } => {
                let list = self.store.get_movable_list(schema::TRACKS);
                let from =
                    schema::find_track(&list, track)?.ok_or(Error::NotFound("track", track))?;
                let target = match before {
                    Some(before) => schema::find_track(&list, before)?
                        .ok_or(Error::NotFound("track", before))?,
                    None => list.len(),
                };
                let back = Op::MoveTrack {
                    track,
                    before: schema::track_id_at(&list, from + 1)?,
                };
                let arrangement = self.orders.rearrange(List::Tracks, None);
                let to = if from < target { target - 1 } else { target };
                if from != to {
                    list.mov(from, to)?;
                }
                Ok((None, Action::MoveBack { back, arrangement }))
            }
            Op::SetTrackProperty { track, property } => {
                if !self
                    .score
                    .tracks
                    .iter()
                    .any(|candidate| candidate.id == track)
                {
                    return Err(Error::NotFound("track", track));
                }
                let (old, _) = schema::read_track_properties(&self.store, track)?;
                let map = self.store.get_map(schema::track_name(track));
                let undo = match property {
                    TrackProperty::Name(name) => {
                        map.insert("name", name.as_str())?;
                        TrackProperty::Name(old.name)
                    }
                    TrackProperty::ShortName(name) => {
                        map.insert("short_name", name.as_str())?;
                        TrackProperty::ShortName(old.short_name)
                    }
                    TrackProperty::Color(color) => {
                        map.insert("color", codec::encode_color(color))?;
                        TrackProperty::Color(old.color)
                    }
                    TrackProperty::Instrument(instrument) => {
                        map.insert("instrument", codec::encode_instrument(&instrument))?;
                        TrackProperty::Instrument(old.instrument)
                    }
                    TrackProperty::Notation(notation) => {
                        if notation == Notation::default() {
                            if map.get(schema::NOTATION_KEY).is_some() {
                                map.delete(schema::NOTATION_KEY)?;
                            }
                        } else {
                            map.insert(schema::NOTATION_KEY, schema::encode_notation(notation))?;
                        }
                        TrackProperty::Notation(old.notation)
                    }
                    TrackProperty::Humanize(humanize) => {
                        if humanize.is_adrian() {
                            map.insert(schema::ADRIAN_KEY, true)?;
                        } else if map.get(schema::ADRIAN_KEY).is_some() {
                            map.delete(schema::ADRIAN_KEY)?;
                        }
                        if humanize.percent() == Humanize::DEFAULT.percent() {
                            if map.get(schema::HUMANIZE_KEY).is_some() {
                                map.delete(schema::HUMANIZE_KEY)?;
                            }
                        } else {
                            map.insert(schema::HUMANIZE_KEY, i64::from(humanize.percent()))?;
                        }
                        TrackProperty::Humanize(old.humanize)
                    }
                    TrackProperty::DrumLanes(lanes) => {
                        match &lanes {
                            Some(lanes) => {
                                map.insert(
                                    schema::DRUM_LANES_KEY,
                                    codec::encode_drum_lanes(&lanes.lanes),
                                )?;
                                if !lanes.collapsed.is_empty() {
                                    map.insert(
                                        schema::DRUM_COLLAPSED_KEY,
                                        codec::encode_drum_groups(&lanes.collapsed),
                                    )?;
                                } else if map.get(schema::DRUM_COLLAPSED_KEY).is_some() {
                                    map.delete(schema::DRUM_COLLAPSED_KEY)?;
                                }
                            }
                            None => {
                                for key in [schema::DRUM_LANES_KEY, schema::DRUM_COLLAPSED_KEY] {
                                    if map.get(key).is_some() {
                                        map.delete(key)?;
                                    }
                                }
                            }
                        }
                        TrackProperty::DrumLanes(old.drum_lanes)
                    }
                };
                Ok((
                    None,
                    Action::Op(Op::SetTrackProperty {
                        track,
                        property: undo,
                    }),
                ))
            }
            _ => unreachable!("`perform_op` sends only tracks operations here"),
        }
    }
}

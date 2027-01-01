// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Operations on a track's channel, effect chain, sound and amp.

use model::{ChannelMix, Id, InsertSpec};

use super::{Action, Knob, Op, SetKnob};
use crate::mixer;
use crate::order::{List, insert_id};
use crate::{Document, Error};

/// Names the master's channel in an error.
const NO_TRACK: Id = Id {
    origin: 0,
    counter: 0,
};

impl Document {
    pub(super) fn perform_sound(&mut self, op: Op) -> Result<(Option<Id>, Action), Error> {
        match op {
            // The inverse of a mixer setting is the setting it replaces. Written without an undo
            // step, they are never taken back; in the undo step of an edit
            // ([`Document::apply_to_latest_step`]) they are. A channel that had no entry has
            // nothing to go back to: its inverse writes the same again.
            Op::SetChannel { track, mix } => {
                let before = self.score.mixer.channel(track).copied().unwrap_or(mix);
                mixer::write_channel(&self.store, track, &mix)?;
                Ok((None, Action::Op(Op::SetChannel { track, mix: before })))
            }
            Op::SetLevels {
                track,
                volume_db,
                pan,
            } => {
                let Some(before) = self.score.mixer.channel(track).copied() else {
                    return Err(Error::NotFound("channel", track.unwrap_or(NO_TRACK)));
                };
                let mix = ChannelMix {
                    volume_db: volume_db.unwrap_or(before.volume_db),
                    pan: pan.unwrap_or(before.pan),
                    ..before
                };
                mixer::write_channel(&self.store, track, &mix)?;
                Ok((
                    None,
                    Action::Op(Op::SetLevels {
                        track,
                        volume_db: volume_db.map(|_| before.volume_db),
                        pan: pan.map(|_| before.pan),
                    }),
                ))
            }
            Op::SetChain { track, inserts } => {
                let before = self.score.mixer.chain(track).to_vec();
                mixer::write_chain(&self.store, track, &inserts)?;
                Ok((
                    None,
                    Action::Op(Op::SetChain {
                        track,
                        inserts: before,
                    }),
                ))
            }
            Op::SetRouting { entries } => {
                if crate::mixsteps::makes_a_loop(&self.score.mixer, &entries) {
                    return Err(Error::Occupied);
                }
                let mut before = Vec::with_capacity(entries.len());
                for (key, value) in entries {
                    let old = self.score.mixer.route(&key).map(str::to_string);
                    mixer::write_route(&self.store, &key, value.as_deref())?;
                    before.push((key, old));
                }
                Ok((None, Action::Op(Op::SetRouting { entries: before })))
            }
            Op::SetSound { track, sound } => {
                let before = self.score.mixer.sound(track).cloned();
                mixer::write_sound(&self.store, track, sound.as_ref())?;
                Ok((
                    None,
                    Action::Op(Op::SetSound {
                        track,
                        sound: before,
                    }),
                ))
            }
            Op::PutInsert {
                track,
                insert,
                before,
            } => {
                let mut chain = mixer::read_chain(&self.store, track);
                let id = insert.id;
                if chain.iter().any(|i| i.id == id) {
                    return Err(Error::AlreadyExists("insert", insert_id(id)));
                }
                // The place it left has been taken since.
                let strip = insert.bus();
                if chain.iter().filter(|i| i.bus() == strip).count() >= model::MAX_INSERTS {
                    return Err(Error::Occupied);
                }
                let at = self.place_in(
                    List::Chain(track),
                    insert_id(id),
                    &ids(&chain),
                    before.map(insert_id),
                );
                chain.insert(at, *insert);
                mixer::write_chain(&self.store, track, &chain)?;
                Ok((None, Action::Op(Op::RemoveInsert { track, insert: id })))
            }
            Op::RemoveInsert { track, insert } => {
                let (mut chain, at) = self.find_insert(track, insert)?;
                self.orders.note(List::Chain(track), &ids(&chain));
                let insert = Box::new(chain.remove(at));
                let before = chain.get(at).map(|next| next.id);
                mixer::write_chain(&self.store, track, &chain)?;
                let undo = Op::PutInsert {
                    track,
                    insert,
                    before,
                };
                Ok((None, Action::Op(undo)))
            }
            Op::MoveInsert {
                track,
                insert,
                before,
            } => {
                let (mut chain, from) = self.find_insert(track, insert)?;
                let moved = chain.remove(from);
                let back = Op::MoveInsert {
                    track,
                    insert,
                    before: chain.get(from).map(|next| next.id),
                };
                let to = before.and_then(|next| chain.iter().position(|i| i.id == next));
                chain.insert(to.unwrap_or(chain.len()), moved);
                let arrangement = self.orders.rearrange(List::Chain(track), None);
                mixer::write_chain(&self.store, track, &chain)?;
                Ok((None, Action::MoveBack { back, arrangement }))
            }
            Op::SetBypass {
                track,
                insert,
                bypass,
            } => {
                let (mut chain, at) = self.find_insert(track, insert)?;
                let old = std::mem::replace(&mut chain[at].bypass, bypass);
                mixer::write_chain(&self.store, track, &chain)?;
                let undo = Op::SetBypass {
                    track,
                    insert,
                    bypass: old,
                };
                Ok((None, Action::Op(undo)))
            }
            Op::SetAmp {
                track,
                insert,
                settings,
            } => {
                let (mut chain, at) = self.find_insert(track, insert)?;
                let amp = chain[at].amp.as_mut();
                let amp = amp.ok_or(Error::NotFound("amp", insert_id(insert)))?;
                let settings = std::mem::replace(amp, settings);
                mixer::write_chain(&self.store, track, &chain)?;
                let undo = Op::SetAmp {
                    track,
                    insert,
                    settings,
                };
                Ok((None, Action::Op(undo)))
            }
            Op::SetKnobs {
                track,
                insert,
                knobs,
            } => {
                let plugin = self.find_plugin(track, insert)?;
                let set = knobs.iter().map(|knob| SetKnob {
                    track,
                    insert,
                    plugin: plugin.clone(),
                    param: knob.param,
                    value: knob.to,
                });
                self.set_knobs.extend(set);
                self.changes.push(crate::Change::Mixer);
                let undo = Op::SetKnobs {
                    track,
                    insert,
                    knobs: back(knobs),
                };
                Ok((None, Action::Op(undo)))
            }
            _ => unreachable!("`perform_op` sends only sound operations here"),
        }
    }

    /// Notes knobs that the user turned in a plugin's own window as an undo step: the plugin has
    /// them already. `insert` is the insert, `None` the sound of `track`. Returns `false`, and
    /// notes nothing, without knobs or if the song doesn't have the plugin (any more).
    pub fn record_knobs(
        &mut self,
        track: Option<Id>,
        insert: Option<u64>,
        knobs: Vec<Knob>,
    ) -> bool {
        if knobs.is_empty() || self.find_plugin(track, insert).is_err() {
            return false;
        }
        self.record_back(Op::SetKnobs {
            track,
            insert,
            knobs: back(knobs),
        });
        true
    }

    /// The knobs that undo and redo set since the last call, in this order: for the player.
    pub fn take_set_knobs(&mut self) -> Vec<SetKnob> {
        std::mem::take(&mut self.set_knobs)
    }

    /// The key of a channel's plugin: of an insert, or the track's sound.
    fn find_plugin(&self, track: Option<Id>, insert: Option<u64>) -> Result<String, Error> {
        if let Some(insert) = insert {
            let (mut chain, at) = self.find_insert(track, insert)?;
            return Ok(chain.swap_remove(at).plugin_key);
        }
        let sound = track.and_then(|track| self.score.mixer.sound(track));
        let missing = Error::NotFound("sound", track.unwrap_or(NO_TRACK));
        let plugin = sound.map(|s| &s.plugin_key).filter(|key| !key.is_empty());
        plugin.cloned().ok_or(missing)
    }

    /// The chain of `track` and where `insert` is in it.
    fn find_insert(
        &self,
        track: Option<Id>,
        insert: u64,
    ) -> Result<(Vec<InsertSpec>, usize), Error> {
        let chain = mixer::read_chain(&self.store, track);
        let at = chain.iter().position(|i| i.id == insert);
        let at = at.ok_or(Error::NotFound("insert", insert_id(insert)))?;
        Ok((chain, at))
    }
}

/// What takes `knobs` back.
fn back(mut knobs: Vec<Knob>) -> Vec<Knob> {
    knobs.reverse();
    for knob in &mut knobs {
        std::mem::swap(&mut knob.from, &mut knob.to);
    }
    knobs
}

fn ids(chain: &[InsertSpec]) -> Vec<Id> {
    chain.iter().map(|i| insert_id(i.id)).collect()
}

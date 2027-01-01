// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Operations on a track's channel, effect chain, sound and amp.

use model::{ChannelMix, Id};

use super::{Action, Op};
use crate::mixer;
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
            Op::SetAmp {
                track,
                amp,
                settings,
            } => {
                let mut chain = mixer::read_chain(&self.store, track);
                let old = mixer::set_amp(&mut chain, usize::from(amp), settings.clone());
                let undo = match old {
                    Some(old) => {
                        mixer::write_chain(&self.store, track, &chain)?;
                        old
                    }
                    // No such amp (any more): nothing to change or to take back.
                    None => settings,
                };
                Ok((
                    None,
                    Action::Op(Op::SetAmp {
                        track,
                        amp,
                        settings: undo,
                    }),
                ))
            }
            _ => unreachable!("`perform_op` sends only sound operations here"),
        }
    }
}

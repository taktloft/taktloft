// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Operations on beats and voices, and the lookups they share.

use loro::{LoroMap, LoroMovableList};
use model::{Beat, Dynamic, Id};

use super::notes::check_note_count;
use super::{Action, BeatRef, Op, VoiceRef, ids_in};
use crate::codec::{self};
use crate::order::List;
use crate::patch::Patch;
use crate::schema;
use crate::{Document, Error};

impl Document {
    pub(super) fn perform_beats(&mut self, op: Op) -> Result<(Option<Id>, Action), Error> {
        match op {
            Op::InsertBeat {
                voice,
                before,
                duration,
            } => {
                self.check_voice(voice)?;
                let list = self.voice_list(voice);
                let index = match before {
                    Some(before) => {
                        schema::find_beat(&list, before)?
                            .ok_or(Error::NotFound("beat", before))?
                            .0
                    }
                    None => list.len(),
                };
                let id = self.new_id();
                let rest = Beat {
                    id,
                    duration,
                    grace: None,
                    dynamic: Dynamic::default(),
                    stroke: None,
                    marks: Default::default(),
                    chord: None,
                    lyrics: Vec::new(),
                    text: String::new(),
                    notes: Vec::new(),
                };
                self.mark_voice(voice)?;
                list.insert(index, codec::encode_beat(&rest))?;
                let undo = Action::Op(Op::DeleteBeat {
                    beat: BeatRef { voice, beat: id },
                });
                Ok((Some(id), undo))
            }
            Op::DeleteBeat { beat } => {
                let (list, index, content) = self.find_beat(beat)?;
                let now = ids_in(&list, schema::beat_id_at)?;
                self.orders.note(List::Voice(beat.voice), &now);
                let undo = Action::PutBeat {
                    voice: beat.voice,
                    beat: content,
                    before: schema::beat_id_at(&list, index + 1)?,
                };
                list.delete(index, 1)?;
                Ok((None, undo))
            }
            Op::SetVoice { voice, mut beats } => {
                // Not listed in `created`: a paste makes thousands of them.
                for beat in &mut beats {
                    beat.id = self.ids.next_id();
                    for note in &mut beat.notes {
                        note.id = self.ids.next_id();
                    }
                }
                self.perform(Action::PutVoice { voice, beats })
            }
            Op::SetBeatProperties {
                beat: target,
                properties,
            } => {
                crate::check_lyrics(&properties.lyrics)?;
                let (list, index, mut beat) = self.find_beat(target)?;
                let old = beat.properties();
                beat.set_properties(properties.clone());
                list.set(index, codec::encode_beat(&beat))?;
                let patch = Box::new(Patch {
                    from: properties,
                    to: old,
                });
                Ok((
                    None,
                    Action::PatchBeat {
                        beat: target,
                        patch,
                    },
                ))
            }
            Op::InsertBeats {
                voice,
                before,
                mut beats,
            } => {
                self.check_voice(voice)?;
                for beat in &beats {
                    check_note_count(beat.notes.len())?;
                    crate::check_lyrics(&beat.lyrics)?;
                }
                let list = self.voice_list(voice);
                let index = match before {
                    Some(before) => {
                        schema::find_beat(&list, before)?
                            .ok_or(Error::NotFound("beat", before))?
                            .0
                    }
                    None => list.len(),
                };
                for beat in &mut beats {
                    beat.id = self.new_id();
                }
                for beat in &mut beats {
                    for note in &mut beat.notes {
                        note.id = self.new_id();
                    }
                }
                self.mark_voice(voice)?;
                let mut undo = Vec::with_capacity(beats.len());
                for (offset, beat) in beats.iter().enumerate() {
                    list.insert(index + offset, codec::encode_beat(beat))?;
                    undo.push(Action::Op(Op::DeleteBeat {
                        beat: BeatRef {
                            voice,
                            beat: beat.id,
                        },
                    }));
                }
                undo.reverse();
                Ok((beats.first().map(|beat| beat.id), Action::Several(undo)))
            }
            _ => unreachable!("`perform_op` sends only beats operations here"),
        }
    }

    /// The staff and the bar must exist; the voice number must be valid.
    pub(super) fn check_voice(&self, voice: VoiceRef) -> Result<(), Error> {
        if voice.voice >= schema::VOICES_PER_BAR {
            return Err(Error::InvalidVoice(voice.voice));
        }
        let staff = self
            .staff(voice.staff)
            .ok_or(Error::NotFound("staff", voice.staff))?;
        let is_master_bar = self.bar_index.contains_key(&voice.bar);
        let is_local_bar = staff
            .regions
            .iter()
            .flat_map(|region| region.bars.iter())
            .any(|local| local.id == voice.bar);
        if is_master_bar || is_local_bar {
            Ok(())
        } else {
            Err(Error::NotFound("bar", voice.bar))
        }
    }

    pub(super) fn staff_map(&self, staff: Id) -> LoroMap {
        self.store.get_map(schema::staff_name(staff))
    }

    pub(super) fn voice_list(&self, voice: VoiceRef) -> LoroMovableList {
        self.store
            .get_movable_list(schema::voice_name(voice.staff, voice.bar, voice.voice))
    }

    /// Notes in the staff's map that this voice has a list, so that reading the staff finds
    /// it. Every replica writes the same value, so doing it twice at once is harmless.
    ///
    /// The marker is never removed, also not by undoing the operation that wrote it:
    /// somebody else may have put beats into the same voice in the meantime, and without
    /// the marker they would be invisible.
    pub(super) fn mark_voice(&self, voice: VoiceRef) -> Result<(), Error> {
        let map = self.staff_map(voice.staff);
        let key = schema::voice_key(voice.bar, voice.voice);
        if map.get(&key).is_none() {
            map.insert(&key, true)?;
        }
        Ok(())
    }

    /// The voice list a beat is in, its position there and its content.
    pub(super) fn find_beat(&self, beat: BeatRef) -> Result<(LoroMovableList, usize, Beat), Error> {
        self.check_voice(beat.voice)?;
        let list = self.voice_list(beat.voice);
        let (index, content) =
            schema::find_beat(&list, beat.beat)?.ok_or(Error::NotFound("beat", beat.beat))?;
        Ok((list, index, content))
    }
}

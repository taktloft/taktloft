// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Editing operations (plan §9, rule 5).
//!
//! An [`Op`] says what to change and names every object by ID. [`Document::apply`]
//! translates it into changes of the store; the read model follows through the store's
//! change events, the same way it does for changes from other replicas.
//!
//! **Undo** is built on the same mechanism. Performing an action returns the action that
//! takes it back, again by ID: "set the fret back to 5", "put this beat back in front of
//! that one". Undo performs those, so it is as fast as editing, only ever touches what this
//! replica changed itself, and leaves alone what others did in the meantime, even to the
//! same beat. Where the target of an undo no longer exists (someone deleted the bar), that
//! part of the undo is skipped. Loro's own undo manager is not used: it gets slower with
//! every step and with the size of the document (ADR 0003).
//!
//! This is the set spike S1 needs to measure editing, undo and merging. M2 adds the rest
//! (effects, ties, tracks, tempo, sections, song information).
//!
//! Operations don't judge the music: a bar may end up too full or too empty (rule 4), and a
//! meter region may stop fitting its master bars. The model reports such things; the store
//! never refuses them, because a merge could produce them anyway.

use loro::{LoroMap, LoroMovableList};
use model::{
    Bar, Beat, Clef, Duration, Dynamic, Id, KeySignature, LocalBar, MasterBar, MeterRegion, Note,
    NoteEffects, NotePitch, TripletFeel,
};
use timing::TimeSignature;

use crate::codec;
use crate::schema;
use crate::{Document, Error};

/// One voice of one bar of one staff. `bar` is a master bar ID, or a local bar ID inside a
/// meter region. The voice doesn't have to hold beats yet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VoiceRef {
    pub staff: Id,
    pub bar: Id,
    /// 0 to 3.
    pub voice: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BeatRef {
    pub voice: VoiceRef,
    pub beat: Id,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NoteRef {
    pub beat: BeatRef,
    pub note: Id,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Op {
    /// Changes what a note plays: another fret or string, pitch or drum piece.
    SetPitch {
        note: NoteRef,
        pitch: NotePitch,
    },
    /// Adds a note to a beat. Creates the note.
    AddNote {
        beat: BeatRef,
        pitch: NotePitch,
    },
    /// Removes a note from its beat; a beat without notes is a rest.
    RemoveNote {
        note: NoteRef,
    },
    SetDuration {
        beat: BeatRef,
        duration: Duration,
    },
    /// Inserts a rest in front of the beat `before`, or at the end of the voice. Creates the
    /// beat.
    InsertBeat {
        voice: VoiceRef,
        before: Option<Id>,
        duration: Duration,
    },
    DeleteBeat {
        beat: BeatRef,
    },
    /// Replaces the content of a voice (pasting over it). The beats and notes get new IDs:
    /// pasted content is a copy, never the same objects twice.
    SetVoice {
        voice: VoiceRef,
        beats: Vec<Beat>,
    },
    /// Inserts an empty bar for all tracks in front of the master bar `before`, or at the
    /// end. It takes over the key signature of the bar in front of it. Creates the master
    /// bar.
    InsertMasterBar {
        before: Option<Id>,
        time_signature: TimeSignature,
    },
    /// Removes a bar from all tracks. Its content stays in the store, so undo brings back
    /// everything, including what others wrote into the bar in the meantime.
    DeleteMasterBar {
        bar: Id,
    },
    /// Moves a bar, for all tracks, in front of the master bar `before`, or to the end.
    MoveMasterBar {
        bar: Id,
        before: Option<Id>,
    },
    SetTimeSignature {
        bar: Id,
        time_signature: TimeSignature,
    },
    /// Polymeter: gives a staff its own bars, one per entry of `time_signatures`, in place
    /// of the master bars `first_bar` to `last_bar`. Creates the region; its local bars are
    /// empty and appear in the read model with their IDs.
    AddMeterRegion {
        staff: Id,
        first_bar: Id,
        last_bar: Id,
        time_signatures: Vec<TimeSignature>,
    },
    /// Removes a meter region; the staff shows its master-grid bars again. The content of
    /// the local bars stays in the store for undo.
    RemoveMeterRegion {
        staff: Id,
        region: Id,
    },
}

/// Everything [`Document::perform`] can do: the public operations, and the actions that put
/// something back exactly as it was, with its IDs, which only undo and redo use.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Action {
    Op(Op),
    /// Puts a removed note back into its beat, at the position it had.
    PutNote {
        beat: BeatRef,
        note: Note,
        position: usize,
    },
    /// Puts a deleted beat back in front of the beat `before`, or at the end of the voice
    /// if that beat is gone.
    PutBeat {
        voice: VoiceRef,
        beat: Beat,
        before: Option<Id>,
    },
    /// Replaces the content of a voice with exactly these beats.
    PutVoice {
        voice: VoiceRef,
        beats: Vec<Beat>,
    },
    /// Puts a deleted master bar back, as it was stored (with its section mark), in front
    /// of the bar `before`, or at the end if that bar is gone.
    PutMasterBar {
        bar: Id,
        stored: Vec<u8>,
        before: Option<Id>,
    },
    /// Puts a removed meter region back.
    PutRegion {
        staff: Id,
        region: MeterRegion,
    },
}

impl Document {
    /// Writes an action into the store, without committing, and returns the ID of the
    /// object it created (if any) and the action that takes it back.
    ///
    /// Everything that can fail is checked before the first write, so a failed action
    /// leaves nothing behind.
    pub(crate) fn perform(&mut self, action: Action) -> Result<(Option<Id>, Action), Error> {
        match action {
            Action::Op(op) => self.perform_op(op),
            Action::PutNote {
                beat: target,
                note,
                position,
            } => {
                let (list, index, mut beat) = self.find_beat(target)?;
                if beat.notes.iter().any(|known| known.id == note.id) {
                    return Err(Error::AlreadyExists("note", note.id));
                }
                check_note_count(beat.notes.len() + 1)?;
                let undo = Action::Op(Op::RemoveNote {
                    note: NoteRef {
                        beat: target,
                        note: note.id,
                    },
                });
                beat.notes.insert(position.min(beat.notes.len()), note);
                list.set(index, codec::encode_beat(&beat))?;
                Ok((None, undo))
            }
            Action::PutBeat {
                voice,
                beat,
                before,
            } => {
                self.check_voice(voice)?;
                let list = self.voice_list(voice);
                if schema::find_beat(&list, beat.id)?.is_some() {
                    return Err(Error::AlreadyExists("beat", beat.id));
                }
                let index = match before {
                    Some(before) => schema::find_beat(&list, before)?.map(|found| found.0),
                    None => None,
                };
                self.mark_voice(voice)?;
                list.insert(index.unwrap_or(list.len()), codec::encode_beat(&beat))?;
                let undo = Action::Op(Op::DeleteBeat {
                    beat: BeatRef {
                        voice,
                        beat: beat.id,
                    },
                });
                Ok((None, undo))
            }
            Action::PutVoice { voice, beats } => {
                self.check_voice(voice)?;
                for beat in &beats {
                    check_note_count(beat.notes.len())?;
                }
                let previous =
                    schema::read_voice(&self.store, voice.staff, voice.bar, voice.voice)?;
                let list = self.voice_list(voice);
                self.mark_voice(voice)?;
                list.clear()?;
                for beat in &beats {
                    list.push(codec::encode_beat(beat))?;
                }
                Ok((
                    None,
                    Action::PutVoice {
                        voice,
                        beats: previous,
                    },
                ))
            }
            Action::PutMasterBar {
                bar,
                stored,
                before,
            } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                if schema::find_master_bar(&list, bar)?.is_some() {
                    return Err(Error::AlreadyExists("master bar", bar));
                }
                let index = match before {
                    Some(before) => schema::find_master_bar(&list, before)?,
                    None => None,
                };
                list.insert(index.unwrap_or(list.len()), stored)?;
                Ok((None, Action::Op(Op::DeleteMasterBar { bar })))
            }
            Action::PutRegion { staff, region } => {
                let known = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .regions
                    .iter()
                    .any(|candidate| candidate.id == region.id);
                if known {
                    return Err(Error::AlreadyExists("meter region", region.id));
                }
                self.staff_map(staff).insert(
                    &schema::region_key(region.id),
                    codec::encode_region(&region),
                )?;
                let undo = Action::Op(Op::RemoveMeterRegion {
                    staff,
                    region: region.id,
                });
                Ok((None, undo))
            }
        }
    }

    fn perform_op(&mut self, op: Op) -> Result<(Option<Id>, Action), Error> {
        match op {
            Op::SetPitch { note, pitch } => {
                let (list, index, mut beat) = self.find_beat(note.beat)?;
                let target = beat
                    .notes
                    .iter_mut()
                    .find(|candidate| candidate.id == note.note)
                    .ok_or(Error::NotFound("note", note.note))?;
                let undo = Action::Op(Op::SetPitch {
                    note,
                    pitch: target.pitch,
                });
                target.pitch = pitch;
                list.set(index, codec::encode_beat(&beat))?;
                Ok((None, undo))
            }
            Op::AddNote {
                beat: target,
                pitch,
            } => {
                let (list, index, mut beat) = self.find_beat(target)?;
                check_note_count(beat.notes.len() + 1)?;
                let id = self.ids.next_id();
                beat.notes.push(Note {
                    id,
                    pitch,
                    tied: false,
                    effects: NoteEffects::default(),
                });
                list.set(index, codec::encode_beat(&beat))?;
                let undo = Action::Op(Op::RemoveNote {
                    note: NoteRef {
                        beat: target,
                        note: id,
                    },
                });
                Ok((Some(id), undo))
            }
            Op::RemoveNote { note } => {
                let (list, index, mut beat) = self.find_beat(note.beat)?;
                let position = beat
                    .notes
                    .iter()
                    .position(|candidate| candidate.id == note.note)
                    .ok_or(Error::NotFound("note", note.note))?;
                let removed = beat.notes.remove(position);
                list.set(index, codec::encode_beat(&beat))?;
                let undo = Action::PutNote {
                    beat: note.beat,
                    note: removed,
                    position,
                };
                Ok((None, undo))
            }
            Op::SetDuration {
                beat: target,
                duration,
            } => {
                let (list, index, mut beat) = self.find_beat(target)?;
                let undo = Action::Op(Op::SetDuration {
                    beat: target,
                    duration: beat.duration,
                });
                beat.duration = duration;
                list.set(index, codec::encode_beat(&beat))?;
                Ok((None, undo))
            }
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
                let id = self.ids.next_id();
                let rest = Beat {
                    id,
                    duration,
                    grace: None,
                    dynamic: Dynamic::default(),
                    stroke: None,
                    marks: Default::default(),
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
                let undo = Action::PutBeat {
                    voice: beat.voice,
                    beat: content,
                    before: schema::beat_id_at(&list, index + 1)?,
                };
                list.delete(index, 1)?;
                Ok((None, undo))
            }
            Op::SetVoice { voice, mut beats } => {
                for beat in &mut beats {
                    beat.id = self.ids.next_id();
                    for note in &mut beat.notes {
                        note.id = self.ids.next_id();
                    }
                }
                self.perform(Action::PutVoice { voice, beats })
            }
            Op::InsertMasterBar {
                before,
                time_signature,
            } => {
                let bar = self.insert_master_bar(before, time_signature)?;
                Ok((Some(bar), Action::Op(Op::DeleteMasterBar { bar })))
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
                let undo = Action::Op(Op::MoveMasterBar {
                    bar,
                    before: schema::master_bar_id_at(&list, from + 1)?,
                });
                // `mov` takes the position the bar has afterwards; taking it out first shifts
                // everything behind it one to the left.
                let to = if from < target { target - 1 } else { target };
                if from != to {
                    list.mov(from, to)?;
                }
                Ok((None, undo))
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
                    .map(|bar| bar.clef)
                    .unwrap_or_default();
                let id = self.ids.next_id();
                let bars = time_signatures
                    .into_iter()
                    .map(|time_signature| LocalBar {
                        id: self.ids.next_id(),
                        time_signature,
                        bar: Bar {
                            clef,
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
        }
    }

    fn insert_master_bar(
        &mut self,
        before: Option<Id>,
        time_signature: TimeSignature,
    ) -> Result<Id, Error> {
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
        let id = self.ids.next_id();
        let master = MasterBar {
            id,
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
        };
        // Every staff gets a bar with the clef of its neighbour: the bar in front of the new
        // one, or the one behind it at the very beginning. Found through `before`, because
        // positions in the stored list aren't always positions in the read model.
        let neighbour = match before.and_then(|before| self.bar_index.get(&before).copied()) {
            Some(0) => Some(0),
            Some(next) => Some(next - 1),
            None => self.score.master_bars.len().checked_sub(1),
        };
        let clefs: Vec<(Id, Clef)> = self
            .score
            .tracks
            .iter()
            .flat_map(|track| track.staves.iter())
            .map(|staff| {
                let clef = neighbour
                    .and_then(|index| staff.bars.get(index))
                    .map(|bar| bar.clef)
                    .unwrap_or_default();
                (staff.id, clef)
            })
            .collect();
        for (staff, clef) in clefs {
            self.staff_map(staff)
                .insert(&schema::bar_key(id), codec::encode_bar_properties(clef))?;
        }
        list.insert(index, codec::encode_master_bar(&master, None))?;
        Ok(id)
    }

    /// The staff and the bar must exist; the voice number must be valid.
    fn check_voice(&self, voice: VoiceRef) -> Result<(), Error> {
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

    fn staff_map(&self, staff: Id) -> LoroMap {
        self.store.get_map(schema::staff_name(staff))
    }

    fn voice_list(&self, voice: VoiceRef) -> LoroMovableList {
        self.store
            .get_movable_list(schema::voice_name(voice.staff, voice.bar, voice.voice))
    }

    /// Notes in the staff's map that this voice has a list, so that reading the staff finds
    /// it. Every replica writes the same value, so doing it twice at once is harmless.
    ///
    /// The marker is never removed, also not by undoing the operation that wrote it:
    /// somebody else may have put beats into the same voice in the meantime, and without
    /// the marker they would be invisible.
    fn mark_voice(&self, voice: VoiceRef) -> Result<(), Error> {
        let map = self.staff_map(voice.staff);
        let key = schema::voice_key(voice.bar, voice.voice);
        if map.get(&key).is_none() {
            map.insert(&key, true)?;
        }
        Ok(())
    }

    /// The voice list a beat is in, its position there and its content.
    fn find_beat(&self, beat: BeatRef) -> Result<(LoroMovableList, usize, Beat), Error> {
        self.check_voice(beat.voice)?;
        let list = self.voice_list(beat.voice);
        let (index, content) =
            schema::find_beat(&list, beat.beat)?.ok_or(Error::NotFound("beat", beat.beat))?;
        Ok((list, index, content))
    }
}

/// The codec stores the number of notes of a beat in one byte.
fn check_note_count(count: usize) -> Result<(), Error> {
    if count > 255 {
        Err(Error::InvalidScore(
            "a beat can't have more than 255 notes".to_string(),
        ))
    } else {
        Ok(())
    }
}

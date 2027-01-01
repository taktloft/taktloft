// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Operations on notes: pitch, duration, effects, ties, moving, adding and removing.

use model::{Id, Note, NoteEffects, NotePitch};

use super::{Action, BeatRef, NoteRef, Op};
use crate::codec::{self};
use crate::patch::Patch;
use crate::{Document, Error};

impl Document {
    pub(super) fn perform_notes(&mut self, op: Op) -> Result<(Option<Id>, Action), Error> {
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
                let id = self.new_id();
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
            Op::SetNoteEffects { note, effects } => {
                let (list, index, mut beat) = self.find_beat(note.beat)?;
                let target = beat
                    .notes
                    .iter_mut()
                    .find(|candidate| candidate.id == note.note)
                    .ok_or(Error::NotFound("note", note.note))?;
                let old = std::mem::replace(&mut target.effects, effects.clone());
                list.set(index, codec::encode_beat(&beat))?;
                let patch = Box::new(Patch {
                    from: effects,
                    to: old,
                });
                Ok((None, Action::PatchNote { note, patch }))
            }
            Op::SetTie { note, tied } => {
                let (list, index, mut beat) = self.find_beat(note.beat)?;
                let target = beat
                    .notes
                    .iter_mut()
                    .find(|candidate| candidate.id == note.note)
                    .ok_or(Error::NotFound("note", note.note))?;
                let old = std::mem::replace(&mut target.tied, tied);
                list.set(index, codec::encode_beat(&beat))?;
                Ok((None, Action::Op(Op::SetTie { note, tied: old })))
            }
            Op::MoveNote { note, to, pitch } => self.move_note(note, to, pitch, None),
            Op::ClearNotes { beat: target } => {
                let (list, index, mut beat) = self.find_beat(target)?;
                let notes: Vec<(usize, Note)> = std::mem::take(&mut beat.notes)
                    .into_iter()
                    .enumerate()
                    .collect();
                if !notes.is_empty() {
                    list.set(index, codec::encode_beat(&beat))?;
                }
                Ok((
                    None,
                    Action::PutNotes {
                        beat: target,
                        notes,
                    },
                ))
            }
            _ => unreachable!("`perform_op` sends only notes operations here"),
        }
    }

    /// Moves a note to another beat, or to another string within its beat (`to` is the beat
    /// it is in then). `position` is where it goes in the target beat (the end if `None`).
    ///
    /// A move onto a taken place fails ([`Error::Occupied`]). Undo and redo (which give
    /// `position`) put a note back without that check: `AddNote` and `SetPitch` may have taken
    /// the place meanwhile, and refusing left the note in the wrong beat (#636).
    pub(super) fn move_note(
        &mut self,
        note: NoteRef,
        to: BeatRef,
        pitch: NotePitch,
        position: Option<usize>,
    ) -> Result<(Option<Id>, Action), Error> {
        let (source_list, source_index, mut source) = self.find_beat(note.beat)?;
        let old_position = source
            .notes
            .iter()
            .position(|candidate| candidate.id == note.note)
            .ok_or(Error::NotFound("note", note.note))?;
        let old_pitch = source.notes[old_position].pitch;
        let undo = |position| Action::MoveNoteBack {
            note: NoteRef {
                beat: to,
                note: note.note,
            },
            to: note.beat,
            pitch: old_pitch,
            position,
        };
        let check = position.is_none();
        if note.beat == to {
            if check
                && source
                    .notes
                    .iter()
                    .any(|other| other.id != note.note && same_place(other.pitch, pitch))
            {
                return Err(Error::Occupied);
            }
            let mut moved = source.notes.remove(old_position);
            moved.pitch = pitch;
            let target = position.unwrap_or(old_position).min(source.notes.len());
            source.notes.insert(target, moved);
            source_list.set(source_index, codec::encode_beat(&source))?;
            return Ok((None, undo(old_position)));
        }
        let (target_list, target_index, mut target) = self.find_beat(to)?;
        if check
            && target
                .notes
                .iter()
                .any(|other| same_place(other.pitch, pitch))
        {
            return Err(Error::Occupied);
        }
        check_note_count(target.notes.len() + 1)?;
        let mut moved = source.notes.remove(old_position);
        moved.pitch = pitch;
        let at = position
            .unwrap_or(target.notes.len())
            .min(target.notes.len());
        target.notes.insert(at, moved);
        source_list.set(source_index, codec::encode_beat(&source))?;
        target_list.set(target_index, codec::encode_beat(&target))?;
        Ok((None, undo(old_position)))
    }
}

/// Two pitches that can't sound in one beat: the same string, the same MIDI note, the same
/// drum piece.
fn same_place(a: NotePitch, b: NotePitch) -> bool {
    match (a, b) {
        (NotePitch::Fretted { string: a, .. }, NotePitch::Fretted { string: b, .. }) => a == b,
        (NotePitch::Pitched { midi: a }, NotePitch::Pitched { midi: b }) => a == b,
        (NotePitch::Drum { piece: a }, NotePitch::Drum { piece: b }) => a == b,
        _ => false,
    }
}

/// The codec stores the number of notes of a beat in one byte.
pub(super) fn check_note_count(count: usize) -> Result<(), Error> {
    if count > 255 {
        Err(Error::InvalidScore(
            "a beat can't have more than 255 notes".to_string(),
        ))
    } else {
        Ok(())
    }
}

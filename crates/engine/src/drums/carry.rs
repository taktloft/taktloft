// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a hit's note has besides its velocity goes along when the hit is moved or copied in the
//! drum grid (issue #879).

use document::{BeatRef, NoteRef, Op, VoiceRef};
use model::{Id, NoteEffects, Score};
use timing::Rational;

use super::{drum_staff, voice_beats};
use crate::Error;
use crate::api::HitFrom;

/// The beat and note of `piece` at `at` in a voice of a bar.
fn note_at(
    score: &Score,
    track: Id,
    bar: Id,
    voice: u8,
    (piece, at): (u16, Rational),
) -> Result<Option<(Id, model::Note)>, Error> {
    let staff = drum_staff(score, track)?;
    let Some(entry) = score
        .staff_timeline(staff)
        .into_iter()
        .find(|entry| entry.id == bar)
    else {
        return Ok(None);
    };
    Ok(voice_beats(entry.bar, voice)
        .into_iter()
        .filter(|(onset, beat)| *onset == at && beat.grace.is_none())
        .find_map(|(_, beat)| {
            let note = beat
                .notes
                .iter()
                .find(|n| matches!(n.pitch, model::NotePitch::Drum { piece: p } if p == piece))?;
            Some((beat.id, note.clone()))
        }))
}

/// What the note of a hit has; `None` if the hit is gone meanwhile.
pub(super) fn effects_of(
    score: &Score,
    track: Id,
    from: &HitFrom,
) -> Result<Option<NoteEffects>, Error> {
    if from.at[1] == 0 {
        return Err(Error::Request("a hit needs a time".into()));
    }
    let at = Rational::new(i64::from(from.at[0]), i64::from(from.at[1]));
    let hit = (from.piece, at);
    // Its voice first; quick edits name the voice before the grid has read it back.
    for voice in std::iter::once(from.voice).chain(0..4) {
        if let Some((_, note)) = note_at(score, track, from.bar.id()?, voice, hit)? {
            return Ok(Some(note.effects));
        }
    }
    Ok(None)
}

/// Gives the note of a hit that was just written `effects`.
pub(super) fn carry(
    doc: &mut document::Document,
    track: Id,
    voice: VoiceRef,
    hit: (u16, Rational),
    effects: NoteEffects,
) -> Result<(), Error> {
    if let Some((beat, note)) = note_at(doc.score(), track, voice.bar, voice.voice, hit)? {
        doc.apply(Op::SetNoteEffects {
            note: NoteRef {
                beat: BeatRef { voice, beat },
                note: note.id,
            },
            effects,
        })?;
    }
    Ok(())
}

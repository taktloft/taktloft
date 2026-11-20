// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the inspector's requests work on: the beats and notes of the cursor or the selection
//! (the same ones the keyboard commands use), and the duration a new beat would get.

use document::{BeatRef, NoteRef, VoiceRef};
use model::{Beat, Duration, Id, Note, NotePitch, Score};

use super::cursor::{entry_duration as entry_duration_at, locate};
use super::entry::{find_beat, note_at, targets};
use super::selection;
use super::{CursorRef, EditCode, EditCommand, EntryState, Selection};

/// The beats of the selection, else the cursor's beat.
pub(crate) fn beats(
    score: &Score,
    cursor: &CursorRef,
    selection: Option<&Selection>,
) -> Vec<(BeatRef, Beat)> {
    let mut command = EditCommand::new(EditCode::SetDynamic, *cursor);
    command.selection = selection.cloned();
    targets(score, &command)
}

/// The notes of the selection (drum pieces filtered), else the note on the cursor's string,
/// else every note of the cursor's beat.
pub(crate) fn notes(
    score: &Score,
    cursor: &CursorRef,
    selection: Option<&Selection>,
) -> Vec<(NoteRef, Note)> {
    let mut found = Vec::new();
    if let Some(selection) = selection {
        let Some(resolved) = selection::resolve(score, selection) else {
            return found;
        };
        for hit in selection::beats_in(score, &resolved) {
            let target = BeatRef {
                voice: VoiceRef {
                    staff: hit.staff,
                    bar: hit.bar,
                    voice: hit.voice,
                },
                beat: hit.beat.id,
            };
            for note in &hit.beat.notes {
                if let (Some(pieces), NotePitch::Drum { piece }) = (&resolved.pieces, note.pitch)
                    && !pieces.contains(&piece)
                {
                    continue;
                }
                found.push((
                    NoteRef {
                        beat: target,
                        note: note.id,
                    },
                    note.clone(),
                ));
            }
        }
        return found;
    }
    let (Some(id), Some(here)) = (cursor.beat, locate(score, cursor.staff, cursor.bar)) else {
        return found;
    };
    let target = BeatRef {
        voice: VoiceRef {
            staff: cursor.staff,
            bar: cursor.bar,
            voice: cursor.voice,
        },
        beat: id,
    };
    let Some(beat) = find_beat(score, target) else {
        return found;
    };
    let chosen: Vec<&Note> = match note_at(here.track, beat, cursor.string) {
        Some(note) => vec![note],
        None => beat.notes.iter().collect(),
    };
    for note in chosen {
        found.push((
            NoteRef {
                beat: target,
                note: note.id,
            },
            note.clone(),
        ));
    }
    found
}

/// The duration a beat typed at the cursor would get.
pub(crate) fn entry_duration(score: &Score, entry: &EntryState, cursor: &CursorRef) -> Duration {
    entry_duration_at(score, entry, cursor)
}

/// The index of the master bar a bar ID names (or whose region a local bar is in).
pub(crate) fn master_index(score: &Score, bar: Id) -> Option<usize> {
    selection::master_of(score, bar)
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Guitar Pro keyboard rules: what typing a fret, a note value, a rest, a tie, an effect
//! or a bar command does, and where the cursor goes.

mod bars;
mod effects;
mod moves;
mod notes;

use document::{BeatRef, Document, Error, VoiceRef};
use model::{
    Beat, BeatMarks, Duration, Dynamic, Id, InstrumentKind, Note, NoteEffects, NotePitch,
    NoteValue, Score,
};

use super::cursor::{beat_ref, locate, staff_of};
use super::selection::{self, Hit};
use super::{EditCode, EditCommand, EntryState, Outcome, Problem};

use bars::{delete_bars, insert_bars};
use effects::{toggle_beat_effect, toggle_note_effect};
use moves::{add_staff_position, move_note};
use notes::{
    delete_beats, insert_beat, remove, set_duration, set_dynamic, set_fret, toggle_rest, toggle_tie,
};

/// The note values in the order the format stores them (`NoteValue as usize`); the argument
/// of `SetNoteValue` is an index into this.
pub const NOTE_VALUES: [NoteValue; 11] = [
    NoteValue::Long,
    NoteValue::DoubleWhole,
    NoteValue::Whole,
    NoteValue::Half,
    NoteValue::Quarter,
    NoteValue::Eighth,
    NoteValue::Sixteenth,
    NoteValue::ThirtySecond,
    NoteValue::SixtyFourth,
    NoteValue::OneHundredTwentyEighth,
    NoteValue::TwoHundredFiftySixth,
];

/// The dynamics in the order the format stores them; the argument of `SetDynamic`.
pub const DYNAMICS: [Dynamic; 8] = [
    Dynamic::PPP,
    Dynamic::PP,
    Dynamic::P,
    Dynamic::MP,
    Dynamic::MF,
    Dynamic::F,
    Dynamic::FF,
    Dynamic::FFF,
];

const NONE_ID: Id = Id {
    origin: 0,
    counter: 0,
};

/// Undo or redo; the cursor goes to what changed, which is selected (#863). A change that isn't
/// in the score leaves the cursor where it was, unless its beat is gone.
pub(super) fn undo_redo(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    // The master bar the cursor is at, to find the bar again if a meter region appears or
    // goes away under it.
    let place = {
        let score = doc.score();
        selection::master_of(score, command.cursor.bar).map(|i| score.master_bar_starts()[i])
    };
    // One of the steps of the undo button's menu, or the next one.
    match (&command.text, command.code == EditCode::Undo) {
        (None, true) => doc.undo()?,
        (None, false) => doc.redo()?,
        // A step that is gone by now does nothing.
        (Some(step), undo) => match (step.parse(), undo) {
            (Ok(step), true) => doc.undo_step(step)?,
            (Ok(step), false) => doc.redo_step(step)?,
            (Err(_), _) => false,
        },
    };
    let mut cursor = command.cursor;
    if locate(doc.score(), cursor.staff, cursor.bar).is_none()
        && let Some(place) = place
    {
        let score = doc.score();
        let found = staff_of(score, cursor.staff).and_then(|(_, staff)| {
            let timeline = score.staff_timeline(staff);
            timeline
                .iter()
                .find(|b| b.start <= place && place < b.start + b.length)
                .map(|b| b.id)
        });
        if let Some(bar) = found {
            cursor.bar = bar;
            cursor.beat = None;
        }
    }
    if let Some(here) = locate(doc.score(), cursor.staff, cursor.bar)
        && let Some(beat) = cursor.beat
        && here.index_of(cursor.voice, beat).is_none()
    {
        cursor.beat = None;
    }
    let mut outcome = Outcome::at(cursor);
    if let Some(replay) = doc.take_replay() {
        let place = super::replay::place(doc.score(), &replay, &cursor);
        outcome.cursor = Some(place.cursor.unwrap_or(cursor));
        outcome.selection = place.selection.clone();
        outcome.replay = Some((replay, place));
    }
    Ok(outcome)
}

pub(super) fn perform(
    doc: &mut Document,
    entry: &mut EntryState,
    command: &EditCommand,
) -> Result<Outcome, Error> {
    doc.group(|doc| match command.code {
        EditCode::SetFret => set_fret(doc, entry, command),
        EditCode::RemoveNote | EditCode::ClearSelection => remove(doc, command),
        EditCode::SetNoteValue
        | EditCode::Longer
        | EditCode::Shorter
        | EditCode::ToggleDot
        | EditCode::ToggleDoubleDot
        | EditCode::ToggleTuplet => set_duration(doc, entry, command),
        EditCode::ToggleRest => toggle_rest(doc, entry, command),
        EditCode::ToggleTie => toggle_tie(doc, entry, command),
        EditCode::InsertBeat => insert_beat(doc, entry, command),
        EditCode::DeleteBeat => delete_beats(doc, command),
        EditCode::ToggleNoteEffect => toggle_note_effect(doc, command),
        EditCode::ToggleBeatEffect => toggle_beat_effect(doc, command),
        EditCode::SetDynamic => set_dynamic(doc, command),
        EditCode::InsertBars => insert_bars(doc, command),
        EditCode::DeleteBars => delete_bars(doc, command),
        EditCode::AddStaffPosition => add_staff_position(doc, entry, command),
        EditCode::MoveNote => move_note(doc, entry, command),
        // Not keyboard commands: dispatched elsewhere.
        EditCode::Undo
        | EditCode::Redo
        | EditCode::Paste
        | EditCode::SetLyric
        | EditCode::PasteLyrics
        | EditCode::Duplicate
        | EditCode::SectionMove
        | EditCode::SectionDelete
        | EditCode::SectionDuplicate
        | EditCode::ShiftString
        | EditCode::Transpose
        | EditCode::MoveToStaff
        | EditCode::SetText => Ok(Outcome::at(command.cursor)),
    })
}

// ---- Helpers --------------------------------------------------------------------------------

pub(crate) fn new_beat(duration: Duration, notes: Vec<Note>) -> Beat {
    Beat {
        id: NONE_ID,
        duration,
        grace: None,
        dynamic: Dynamic::default(),
        stroke: None,
        marks: BeatMarks::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes,
    }
}

fn new_note(pitch: NotePitch, tied: bool) -> Note {
    Note {
        id: NONE_ID,
        pitch,
        tied,
        effects: NoteEffects::default(),
    }
}

/// Two pitches that can't sound in one beat.
fn same_place(a: NotePitch, b: NotePitch) -> bool {
    match (a, b) {
        (NotePitch::Fretted { string: a, .. }, NotePitch::Fretted { string: b, .. }) => a == b,
        (NotePitch::Pitched { midi: a }, NotePitch::Pitched { midi: b }) => a == b,
        (NotePitch::Drum { piece: a }, NotePitch::Drum { piece: b }) => a == b,
        _ => false,
    }
}

pub(super) fn find_beat(score: &Score, target: BeatRef) -> Option<&Beat> {
    let here = locate(score, target.voice.staff, target.voice.bar)?;
    here.bar
        .voices
        .iter()
        .find(|v| v.slot == target.voice.voice)?
        .beats
        .iter()
        .find(|b| b.id == target.beat)
}

fn missing(command: &EditCommand) -> Error {
    Error::NotFound("bar", command.cursor.bar)
}

/// The note under the cursor's string in a beat: fretted: the note on that string; drums: the
/// k-th note counted from the top of the staff; pitched: the k-th note.
pub(crate) fn note_at<'a>(track: &model::Track, beat: &'a Beat, string: u8) -> Option<&'a Note> {
    match track.instrument.kind {
        InstrumentKind::Fretted => beat
            .notes
            .iter()
            .find(|n| matches!(n.pitch, NotePitch::Fretted { string: s, .. } if s == string)),
        InstrumentKind::Drums => {
            let mut notes: Vec<&Note> = beat.notes.iter().collect();
            notes.sort_by_key(|n| match n.pitch {
                NotePitch::Drum { piece } => track
                    .instrument
                    .drum_pieces
                    .get(usize::from(piece))
                    .map_or(i8::MAX, |p| p.staff_line),
                _ => i8::MAX,
            });
            notes.get(usize::from(string)).copied()
        }
        InstrumentKind::Pitched => beat.notes.get(usize::from(string)),
    }
}

/// The beats a command works on: those of the selection, else the cursor's beat.
pub(super) fn targets(score: &Score, command: &EditCommand) -> Vec<(BeatRef, Beat)> {
    if let Some(selection) = &command.selection {
        let Some(resolved) = selection::resolve(score, selection) else {
            return Vec::new();
        };
        return selection::beats_in(score, &resolved)
            .into_iter()
            .map(|hit: Hit| {
                (
                    BeatRef {
                        voice: VoiceRef {
                            staff: hit.staff,
                            bar: hit.bar,
                            voice: hit.voice,
                        },
                        beat: hit.beat.id,
                    },
                    hit.beat.clone(),
                )
            })
            .collect();
    }
    let cursor = &command.cursor;
    let Some(id) = cursor.beat else {
        return Vec::new();
    };
    let target = beat_ref(cursor, id);
    find_beat(score, target)
        .map(|beat| vec![(target, beat.clone())])
        .unwrap_or_default()
}

fn nothing_selected(command: &EditCommand) -> Outcome {
    Outcome::stopped(Problem::NothingSelected, "", command.cursor)
}

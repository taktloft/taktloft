// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Typing into beats and notes: frets, note values, rests, ties, dynamics, and inserting or
//! deleting beats.

use document::{BeatRef, Document, Error, NoteRef, Op, VoiceRef};
use model::{Duration, Id, InstrumentKind, NotePitch, NoteValue, Ratio, Score, Tuplet};

use crate::edit::cursor::{beat_ref, entry_duration, locate, previous_note_on_string, voice_ref};
use crate::edit::grace;
use crate::edit::selection::{self};
use crate::edit::{
    CursorRef, EditCode, EditCommand, EntryState, FLAG_AFTER, MAX_FRET, Outcome, Problem,
};

use super::{
    DYNAMICS, NOTE_VALUES, find_beat, missing, new_beat, new_note, note_at, nothing_selected,
    same_place, targets,
};

pub(super) fn set_fret(
    doc: &mut Document,
    entry: &mut EntryState,
    command: &EditCommand,
) -> Result<Outcome, Error> {
    if command.selection.is_some() {
        return set_fret_selected(doc, command);
    }
    let cursor = command.cursor;
    if command.b == 1 {
        crate::drums::add_to_kit(doc, cursor.staff, command.a)?;
    }
    let score = doc.score();
    let here = locate(score, cursor.staff, cursor.bar).ok_or_else(|| missing(command))?;
    let track = here.track;
    let pitch = match track.instrument.kind {
        InstrumentKind::Fretted => {
            if usize::from(cursor.string) >= here.staff.tuning.len() || command.a > MAX_FRET {
                return Ok(Outcome::stopped(
                    Problem::NoteOutOfRange,
                    command.a.to_string(),
                    cursor,
                ));
            }
            NotePitch::Fretted {
                string: cursor.string,
                fret: command.a,
            }
        }
        InstrumentKind::Pitched => {
            if command.a > 127 {
                return Ok(Outcome::stopped(
                    Problem::NoteOutOfRange,
                    command.a.to_string(),
                    cursor,
                ));
            }
            NotePitch::Pitched { midi: command.a }
        }
        InstrumentKind::Drums => {
            let Some(piece) = track
                .instrument
                .drum_pieces
                .iter()
                .position(|p| p.midi_note == command.a)
            else {
                return Ok(Outcome::stopped(
                    Problem::NotInKit,
                    command.a.to_string(),
                    cursor,
                ));
            };
            NotePitch::Drum {
                piece: piece as u16,
            }
        }
    };
    let kind = track.instrument.kind;
    match cursor.beat {
        Some(id) => {
            let target = beat_ref(&cursor, id);
            let beat = find_beat(score, target).ok_or(Error::NotFound("beat", id))?;
            let existing = beat.notes.iter().find(|n| same_place(n.pitch, pitch));
            if let Some(note) = existing {
                let note = NoteRef {
                    beat: target,
                    note: note.id,
                };
                match kind {
                    InstrumentKind::Fretted => {
                        doc.apply(Op::SetPitch { note, pitch })?;
                    }
                    // Typing a drum again takes the hit away.
                    InstrumentKind::Drums => {
                        doc.apply(Op::RemoveNote { note })?;
                    }
                    InstrumentKind::Pitched => {}
                }
            } else {
                if beat.notes.len() >= 255 {
                    return Ok(Outcome::stopped(Problem::TooManyNotes, "", cursor));
                }
                doc.apply(Op::AddNote {
                    beat: target,
                    pitch,
                })?;
            }
            Ok(Outcome::at(cursor))
        }
        None => {
            let duration = entry_duration(score, entry, &cursor);
            let beat = new_beat(duration, vec![new_note(pitch, false)]);
            doc.apply(Op::InsertBeats {
                voice: voice_ref(&cursor),
                before: None,
                beats: vec![beat],
            })?;
            entry.pending = None;
            let created = doc.created()[0];
            Ok(Outcome::at(CursorRef {
                beat: Some(created),
                ..cursor
            }))
        }
    }
}

/// A typed fret (or MIDI note, or drum number) with a selection: it is as if the cursor were
/// on every selected note at once, so each of them becomes that number (a fretted note stays
/// on its string; a drum hit changes its piece, unless the beat has that piece already).
fn set_fret_selected(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    if command.b == 1 {
        crate::drums::add_to_kit(doc, cursor.staff, command.a)?;
    }
    let score = doc.score();
    let Some(resolved) = command
        .selection
        .as_ref()
        .and_then(|s| selection::resolve(score, s))
    else {
        return Ok(nothing_selected(command));
    };
    let mut ops = Vec::new();
    let mut refused = None;
    for hit in selection::beats_in(score, &resolved) {
        let Some((track, _)) = crate::edit::cursor::staff_of(score, hit.staff) else {
            continue;
        };
        let target = BeatRef {
            voice: VoiceRef {
                staff: hit.staff,
                bar: hit.bar,
                voice: hit.voice,
            },
            beat: hit.beat.id,
        };
        for note in hit.beat.notes.iter().filter(|n| resolved.takes(n)) {
            let pitch = match (track.instrument.kind, note.pitch) {
                (InstrumentKind::Fretted, NotePitch::Fretted { string, .. }) => {
                    if command.a > MAX_FRET {
                        refused = Some(Problem::NoteOutOfRange);
                        continue;
                    }
                    NotePitch::Fretted {
                        string,
                        fret: command.a,
                    }
                }
                (InstrumentKind::Pitched, NotePitch::Pitched { .. }) => {
                    if command.a > 127 {
                        refused = Some(Problem::NoteOutOfRange);
                        continue;
                    }
                    NotePitch::Pitched { midi: command.a }
                }
                (InstrumentKind::Drums, NotePitch::Drum { .. }) => {
                    let Some(piece) = track
                        .instrument
                        .drum_pieces
                        .iter()
                        .position(|p| p.midi_note == command.a)
                    else {
                        refused = Some(Problem::NotInKit);
                        continue;
                    };
                    let pitch = NotePitch::Drum {
                        piece: piece as u16,
                    };
                    if hit
                        .beat
                        .notes
                        .iter()
                        .any(|n| n.id != note.id && same_place(n.pitch, pitch))
                    {
                        continue;
                    }
                    pitch
                }
                _ => continue,
            };
            ops.push(Op::SetPitch {
                note: NoteRef {
                    beat: target,
                    note: note.id,
                },
                pitch,
            });
        }
    }
    if ops.is_empty() {
        return Ok(match refused {
            Some(problem) => Outcome::stopped(problem, command.a.to_string(), cursor),
            None => nothing_selected(command),
        });
    }
    for op in ops {
        doc.apply(op)?;
    }
    Ok(Outcome::at(cursor))
}

/// Removes the note on the cursor's string, or the selected notes; `ClearSelection` turns
/// the selected beats into rests. With no selection, on a rest (a beat without notes) it
/// deletes the beat instead (`delete_beats`).
pub(super) fn remove(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let score = doc.score();
    if command.selection.is_some() || command.code == EditCode::ClearSelection {
        let Some(selection) = &command.selection else {
            return Ok(nothing_selected(command));
        };
        let Some(resolved) = selection::resolve(score, selection) else {
            return Ok(nothing_selected(command));
        };
        let drums =
            |staff: Id| locate_staff_kind(score, staff).is_some_and(|k| k == InstrumentKind::Drums);
        let mut ops = Vec::new();
        for hit in selection::beats_in(score, &resolved) {
            let target = BeatRef {
                voice: VoiceRef {
                    staff: hit.staff,
                    bar: hit.bar,
                    voice: hit.voice,
                },
                beat: hit.beat.id,
            };
            // Some drum pieces or some notes: only those go; otherwise the beat is cleared.
            let some = resolved.notes.is_some() || (resolved.pieces.is_some() && drums(hit.staff));
            if some {
                for note in hit.beat.notes.iter().filter(|n| resolved.takes(n)) {
                    ops.push(Op::RemoveNote {
                        note: NoteRef {
                            beat: target,
                            note: note.id,
                        },
                    });
                }
            } else if !hit.beat.notes.is_empty() {
                ops.push(Op::ClearNotes { beat: target });
            }
        }
        for op in ops {
            doc.apply(op)?;
        }
        return Ok(Outcome::at(cursor));
    }
    let Some(id) = cursor.beat else {
        return Ok(Outcome::at(cursor));
    };
    let here = locate(score, cursor.staff, cursor.bar).ok_or_else(|| missing(command))?;
    let target = beat_ref(&cursor, id);
    let beat = find_beat(score, target).ok_or(Error::NotFound("beat", id))?;
    if let Some(note) = note_at(here.track, beat, cursor.string) {
        let note = NoteRef {
            beat: target,
            note: note.id,
        };
        doc.apply(Op::RemoveNote { note })?;
    } else if beat.is_rest() {
        // A rest has no note to remove: Del deletes the beat, like Shift+Del (#468). A beat
        // with notes on other strings is no rest, and nothing happens.
        return delete_beats(doc, command);
    }
    Ok(Outcome::at(cursor))
}

fn locate_staff_kind(score: &Score, staff: Id) -> Option<InstrumentKind> {
    crate::edit::cursor::staff_of(score, staff).map(|(track, _)| track.instrument.kind)
}

// ---- Durations ------------------------------------------------------------------------------

/// In `c` of `ToggleTuplet`: keeps the beat's tuplet around the new one (#181).
const TUPLET_INSIDE: u8 = 1;
/// In `c` of `ToggleTuplet`: a beat that has the tuplet keeps it.
const TUPLET_SET: u8 = 2;

/// Puts a tuplet's ratio on a beat, or takes it off a beat that has it: one that is inside
/// another tuplet then has only the outer one. A ratio that changes nothing (1:1) takes all off.
fn toggle_tuplet(old: Option<Tuplet>, ratio: Ratio, how: u8) -> Option<Tuplet> {
    let alone = |r: Ratio| Tuplet::new(r.actual, r.normal);
    let inside = how & TUPLET_INSIDE != 0;
    if ratio.actual == ratio.normal {
        return None;
    }
    match old {
        Some(old)
            if how & TUPLET_SET == 0
                && old.inner() == ratio
                && (old.outer.is_some() || !inside) =>
        {
            old.outer.map(alone)
        }
        Some(old) if inside => Some(alone(ratio).inside(old.outermost())),
        _ => Some(alone(ratio)),
    }
}

pub(super) fn set_duration(
    doc: &mut Document,
    entry: &mut EntryState,
    command: &EditCommand,
) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let change = |old: Duration| -> Duration {
        let index = old.value as usize;
        match command.code {
            EditCode::SetNoteValue => Duration {
                value: NOTE_VALUES[usize::from(command.c).min(NOTE_VALUES.len() - 1)],
                ..old
            },
            EditCode::Longer => Duration {
                value: NOTE_VALUES[index.saturating_sub(1).max(NoteValue::Whole as usize)],
                ..old
            },
            EditCode::Shorter => Duration {
                value: NOTE_VALUES[(index + 1).min(NoteValue::SixtyFourth as usize)],
                ..old
            },
            EditCode::ToggleDot => Duration {
                dots: if old.dots == 1 { 0 } else { 1 },
                ..old
            },
            EditCode::ToggleDoubleDot => Duration {
                dots: if old.dots == 2 { 0 } else { 2 },
                ..old
            },
            _ => {
                let (actual, normal) = if command.a == 0 {
                    (3, 2)
                } else {
                    (command.a, command.b.max(1))
                };
                Duration {
                    tuplet: toggle_tuplet(old.tuplet, Ratio::new(actual, normal), command.c),
                    ..old
                }
            }
        }
    };
    let score = doc.score();
    let beats = targets(score, command);
    if beats.is_empty() {
        if command.selection.is_some() {
            return Ok(nothing_selected(command));
        }
        if cursor.beat.is_none() {
            let old = entry_duration(score, entry, &cursor);
            entry.pending = Some((cursor.staff, cursor.bar, cursor.voice, change(old)));
        }
        return Ok(Outcome::at(cursor));
    }
    for (target, beat) in beats {
        let mut properties = beat.properties();
        let duration = change(properties.duration);
        if duration == properties.duration {
            continue;
        }
        grace::set_duration(&mut properties, duration);
        doc.apply(Op::SetBeatProperties {
            beat: target,
            properties,
        })?;
    }
    Ok(Outcome::at(cursor))
}

pub(super) fn toggle_rest(
    doc: &mut Document,
    entry: &mut EntryState,
    command: &EditCommand,
) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let score = doc.score();
    if command.selection.is_none() && cursor.beat.is_none() {
        let duration = entry_duration(score, entry, &cursor);
        doc.apply(Op::InsertBeats {
            voice: voice_ref(&cursor),
            before: None,
            beats: vec![new_beat(duration, Vec::new())],
        })?;
        entry.pending = None;
        return Ok(Outcome::at(cursor));
    }
    let beats = targets(score, command);
    if beats.is_empty() {
        return Ok(nothing_selected(command));
    }
    for (target, beat) in beats {
        if !beat.notes.is_empty() {
            doc.apply(Op::ClearNotes { beat: target })?;
        }
    }
    Ok(Outcome::at(cursor))
}

pub(super) fn toggle_tie(
    doc: &mut Document,
    entry: &mut EntryState,
    command: &EditCommand,
) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let score = doc.score();
    let here = locate(score, cursor.staff, cursor.bar).ok_or_else(|| missing(command))?;
    if here.track.instrument.kind != InstrumentKind::Fretted {
        return Ok(Outcome::at(cursor));
    }
    match cursor.beat {
        Some(id) => {
            let target = beat_ref(&cursor, id);
            let beat = find_beat(score, target).ok_or(Error::NotFound("beat", id))?;
            if let Some(note) = note_at(here.track, beat, cursor.string) {
                doc.apply(Op::SetTie {
                    note: NoteRef {
                        beat: target,
                        note: note.id,
                    },
                    tied: !note.tied,
                })?;
            } else if let Some(previous) = previous_note_on_string(score, &cursor, cursor.string) {
                let note = doc
                    .apply(Op::AddNote {
                        beat: target,
                        pitch: previous.pitch,
                    })?
                    .ok_or(Error::NotFound("note", id))?;
                doc.apply(Op::SetTie {
                    note: NoteRef { beat: target, note },
                    tied: true,
                })?;
                // A tie continues the note before: what that note has, it has (#704).
                doc.apply(Op::SetNoteEffects {
                    note: NoteRef { beat: target, note },
                    effects: previous.effects,
                })?;
            }
            Ok(Outcome::at(cursor))
        }
        None => {
            let Some(previous) = previous_note_on_string(score, &cursor, cursor.string) else {
                return Ok(Outcome::at(cursor));
            };
            let duration = entry_duration(score, entry, &cursor);
            doc.apply(Op::InsertBeats {
                voice: voice_ref(&cursor),
                before: None,
                beats: vec![new_beat(
                    duration,
                    vec![model::Note {
                        effects: previous.effects,
                        ..new_note(previous.pitch, true)
                    }],
                )],
            })?;
            entry.pending = None;
            let created = doc.created()[0];
            Ok(Outcome::at(CursorRef {
                beat: Some(created),
                ..cursor
            }))
        }
    }
}

pub(super) fn insert_beat(
    doc: &mut Document,
    entry: &mut EntryState,
    command: &EditCommand,
) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let score = doc.score();
    let duration = match cursor.beat {
        Some(id) => {
            find_beat(score, beat_ref(&cursor, id))
                .ok_or(Error::NotFound("beat", id))?
                .duration
        }
        None => entry_duration(score, entry, &cursor),
    };
    // Before the cursor's beat; with `FLAG_AFTER` before the one that follows it (none: at the
    // end of the voice). At the end slot both are the same place.
    let before = match cursor.beat {
        Some(id) if command.flags & FLAG_AFTER != 0 => {
            let here = locate(score, cursor.staff, cursor.bar).ok_or_else(|| missing(command))?;
            let list = here.beats(cursor.voice);
            let index = here
                .index_of(cursor.voice, id)
                .ok_or(Error::NotFound("beat", id))?;
            list.get(index + 1).map(|b| b.id)
        }
        other => other,
    };
    doc.apply(Op::InsertBeats {
        voice: voice_ref(&cursor),
        before,
        beats: vec![new_beat(duration, Vec::new())],
    })?;
    entry.pending = None;
    let created = doc.created()[0];
    Ok(Outcome::at(CursorRef {
        beat: Some(created),
        ..cursor
    }))
}

pub(super) fn delete_beats(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let score = doc.score();
    let beats = targets(score, command);
    if beats.is_empty() {
        return Ok(Outcome::at(cursor));
    }
    // The beat after the last deleted one that stays.
    let (last, _) = &beats[beats.len() - 1];
    let deleted: Vec<Id> = beats.iter().map(|(t, _)| t.beat).collect();
    let next = locate(score, last.voice.staff, last.voice.bar).and_then(|here| {
        let list = here.beats(last.voice.voice);
        let index = here.index_of(last.voice.voice, last.beat)?;
        list[index + 1..]
            .iter()
            .map(|b| b.id)
            .find(|id| !deleted.contains(id))
    });
    let result = CursorRef {
        staff: last.voice.staff,
        bar: last.voice.bar,
        voice: last.voice.voice,
        beat: next,
        string: cursor.string,
    };
    for (target, _) in beats {
        doc.apply(Op::DeleteBeat { beat: target })?;
    }
    Ok(Outcome::at(result))
}

/// `SetDynamic`'s `b` (0: set dynamic `a`): make each beat one step louder or softer.
const DYNAMIC_LOUDER: u8 = 1;
const DYNAMIC_SOFTER: u8 = 2;

pub(super) fn set_dynamic(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let beats = targets(doc.score(), command);
    if beats.is_empty() && command.selection.is_some() {
        return Ok(nothing_selected(command));
    }
    for (target, beat) in beats {
        let mut properties = beat.properties();
        let index = DYNAMICS
            .iter()
            .position(|&d| d == properties.dynamic)
            .unwrap_or(4);
        let dynamic = match command.b {
            DYNAMIC_LOUDER => DYNAMICS[(index + 1).min(DYNAMICS.len() - 1)],
            DYNAMIC_SOFTER => DYNAMICS[index.saturating_sub(1)],
            _ => DYNAMICS[usize::from(command.a).min(DYNAMICS.len() - 1)],
        };
        if properties.dynamic != dynamic {
            properties.dynamic = dynamic;
            doc.apply(Op::SetBeatProperties {
                beat: target,
                properties,
            })?;
        }
    }
    Ok(Outcome::at(command.cursor))
}

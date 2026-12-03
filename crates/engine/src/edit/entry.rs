// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Guitar Pro keyboard rules: what typing a fret, a note value, a rest, a tie, an effect
//! or a bar command does, and where the cursor goes.

use document::{BeatRef, Document, Error, NoteRef, Op, VoiceRef};
use model::{
    Beat, BeatMarks, Bend, Clef, Duration, Dynamic, Fade, Grace, Harmonic, Id, InstrumentKind,
    KeySignature, MasterBarProperties, Note, NoteEffects, NotePitch, NoteValue, Score, Slap,
    Stroke, StrokeDirection, StrokeKind, TripletFeel, Tuplet,
};

use super::cursor::{
    beat_ref, entry_duration, locate, previous_note_on_string, staff_of, voice_ref,
};
use super::selection::{self, Hit};
use super::{
    CursorRef, EditCode, EditCommand, EntryState, FLAG_AFTER, FLAG_KEEP_FRET, MAX_FRET, Outcome,
    Problem,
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

/// Undo or redo; the cursor stays where it was, unless its beat is gone.
pub(super) fn undo_redo(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    // The master bar the cursor is at, to find the bar again if a meter region appears or
    // goes away under it.
    let place = {
        let score = doc.score();
        selection::master_of(score, command.cursor.bar).map(|i| score.master_bar_starts()[i])
    };
    if command.code == EditCode::Undo {
        doc.undo()?;
    } else {
        doc.redo()?;
    }
    let mut cursor = command.cursor;
    if locate(doc.score(), cursor.staff, cursor.bar).is_none()
        && let Some(place) = place
    {
        let score = doc.score();
        let found = staff_of(score, cursor.staff).and_then(|(_, staff)| {
            let timeline = score.staff_timeline(staff);
            timeline
                .iter()
                .find(|b| b.start <= place && place < b.start + b.time_signature.bar_length())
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
    Ok(Outcome::at(cursor))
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
        | EditCode::MoveToStaff => Ok(Outcome::at(command.cursor)),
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
pub(super) fn note_at<'a>(track: &model::Track, beat: &'a Beat, string: u8) -> Option<&'a Note> {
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

// ---- Typing notes ---------------------------------------------------------------------------

fn set_fret(
    doc: &mut Document,
    entry: &mut EntryState,
    command: &EditCommand,
) -> Result<Outcome, Error> {
    let cursor = command.cursor;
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

/// Removes the note on the cursor's string, or the selected notes; `ClearSelection` turns
/// the selected beats into rests.
fn remove(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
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
    }
    Ok(Outcome::at(cursor))
}

fn locate_staff_kind(score: &Score, staff: Id) -> Option<InstrumentKind> {
    super::cursor::staff_of(score, staff).map(|(track, _)| track.instrument.kind)
}

// ---- Durations ------------------------------------------------------------------------------

fn set_duration(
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
                let wanted = Tuplet { actual, normal };
                Duration {
                    tuplet: if old.tuplet == Some(wanted) {
                        None
                    } else {
                        Some(wanted)
                    },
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
        properties.duration = duration;
        doc.apply(Op::SetBeatProperties {
            beat: target,
            properties,
        })?;
    }
    Ok(Outcome::at(cursor))
}

fn toggle_rest(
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

fn toggle_tie(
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
                beats: vec![new_beat(duration, vec![new_note(previous.pitch, true)])],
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

fn insert_beat(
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
    doc.apply(Op::InsertBeats {
        voice: voice_ref(&cursor),
        before: cursor.beat,
        beats: vec![new_beat(duration, Vec::new())],
    })?;
    entry.pending = None;
    let created = doc.created()[0];
    Ok(Outcome::at(CursorRef {
        beat: Some(created),
        ..cursor
    }))
}

fn delete_beats(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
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

// ---- Effects --------------------------------------------------------------------------------

/// `SetDynamic`'s `b` (0: set dynamic `a`): make each beat one step louder or softer.
const DYNAMIC_LOUDER: u8 = 1;
const DYNAMIC_SOFTER: u8 = 2;

fn set_dynamic(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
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

/// The note effects a command can toggle (`ToggleNoteEffect`'s argument).
mod note_fx {
    pub const PALM_MUTE: u8 = 1;
    pub const LET_RING: u8 = 2;
    pub const DEAD: u8 = 3;
    pub const GHOST: u8 = 4;
    pub const VIBRATO: u8 = 5;
    pub const HAMMER_PULL: u8 = 6;
    pub const TAPPED: u8 = 7;
    pub const STACCATO: u8 = 8;
    pub const ACCENT: u8 = 9;
    pub const TENUTO: u8 = 10;
    pub const SLIDE: u8 = 11;
    pub const SLIDE_IN: u8 = 12;
    pub const SLIDE_OUT: u8 = 13;
    pub const HARMONIC_NATURAL: u8 = 14;
    pub const HARMONIC_ARTIFICIAL: u8 = 15;
    pub const HARMONIC_PINCH: u8 = 16;
    pub const BEND: u8 = 17;
    pub const TRILL: u8 = 18;
}

fn harmonic_kind(fx: u8) -> &'static str {
    match fx {
        note_fx::HARMONIC_NATURAL => "Natural",
        note_fx::HARMONIC_ARTIFICIAL => "Artificial",
        _ => "Pinch",
    }
}

/// Whether the note has the effect (the cycling ones count as "has" when set).
fn has_note_fx(e: &NoteEffects, fx: u8) -> bool {
    use model::articulation::{ACCENT, HEAVY_ACCENT, STACCATO, TENUTO};
    use model::slide::{IN_FROM_BELOW, LEGATO, OUT_DOWN, SHIFT};
    match fx {
        note_fx::PALM_MUTE => e.palm_mute,
        note_fx::LET_RING => e.let_ring,
        note_fx::DEAD => e.dead,
        note_fx::GHOST => e.ghost,
        note_fx::VIBRATO => e.vibrato,
        note_fx::HAMMER_PULL => e.hammer_pull,
        note_fx::TAPPED => e.tapped,
        note_fx::STACCATO => e.accent_flags & STACCATO != 0,
        note_fx::ACCENT => e.accent_flags & (ACCENT | HEAVY_ACCENT) != 0,
        note_fx::TENUTO => e.accent_flags & TENUTO != 0,
        note_fx::SLIDE => e.slide_flags & (SHIFT | LEGATO) != 0,
        note_fx::SLIDE_IN => e.slide_flags & IN_FROM_BELOW != 0,
        note_fx::SLIDE_OUT => e.slide_flags & OUT_DOWN != 0,
        note_fx::HARMONIC_NATURAL | note_fx::HARMONIC_ARTIFICIAL | note_fx::HARMONIC_PINCH => e
            .harmonic
            .as_ref()
            .is_some_and(|h| h.kind == harmonic_kind(fx)),
        note_fx::BEND => e.bend.is_some(),
        note_fx::TRILL => e.trill.is_some(),
        _ => false,
    }
}

/// Sets (`on`) or clears an effect; the cycling ones (accent, slide) step on instead.
fn apply_note_fx(e: &mut NoteEffects, fx: u8, on: bool, fret: u8) {
    use model::articulation::{ACCENT, HEAVY_ACCENT, STACCATO, TENUTO};
    use model::slide::{IN_FROM_BELOW, LEGATO, OUT_DOWN, SHIFT};
    let bit = |flags: &mut u8, mask: u8| {
        if on {
            *flags |= mask;
        } else {
            *flags &= !mask;
        }
    };
    match fx {
        note_fx::PALM_MUTE => e.palm_mute = on,
        note_fx::LET_RING => e.let_ring = on,
        note_fx::DEAD => e.dead = on,
        note_fx::GHOST => e.ghost = on,
        note_fx::VIBRATO => e.vibrato = on,
        note_fx::HAMMER_PULL => e.hammer_pull = on,
        note_fx::TAPPED => e.tapped = on,
        note_fx::STACCATO => bit(&mut e.accent_flags, STACCATO),
        // none → accent → heavy accent → none
        note_fx::ACCENT => {
            let flags = e.accent_flags;
            e.accent_flags &= !(ACCENT | HEAVY_ACCENT);
            if flags & HEAVY_ACCENT != 0 {
            } else if flags & ACCENT != 0 {
                e.accent_flags |= HEAVY_ACCENT;
            } else {
                e.accent_flags |= ACCENT;
            }
        }
        note_fx::TENUTO => bit(&mut e.accent_flags, TENUTO),
        // none → shift → legato → none
        note_fx::SLIDE => {
            let flags = e.slide_flags;
            e.slide_flags &= !(SHIFT | LEGATO);
            if flags & LEGATO != 0 {
            } else if flags & SHIFT != 0 {
                e.slide_flags |= LEGATO;
            } else {
                e.slide_flags |= SHIFT;
            }
        }
        note_fx::SLIDE_IN => bit(&mut e.slide_flags, IN_FROM_BELOW),
        note_fx::SLIDE_OUT => bit(&mut e.slide_flags, OUT_DOWN),
        note_fx::HARMONIC_NATURAL | note_fx::HARMONIC_ARTIFICIAL | note_fx::HARMONIC_PINCH => {
            e.harmonic = on.then(|| Harmonic {
                kind: harmonic_kind(fx).to_string(),
                // A natural harmonic's node is the fret it is played on; the others sound
                // an octave above the fretted note, as Guitar Pro stores them.
                fret: if fx == note_fx::HARMONIC_NATURAL {
                    f32::from(fret)
                } else {
                    12.0
                },
            });
        }
        note_fx::BEND => {
            // A full bend as Guitar Pro stores it: up a tone and held.
            e.bend = on.then_some(Bend {
                origin: (0.0, 0.0),
                middle1: (30.0, 100.0),
                middle2: (30.0, 100.0),
                destination: (60.0, 100.0),
            });
        }
        note_fx::TRILL => e.trill = on.then(|| fret.saturating_add(2)),
        _ => {}
    }
}

fn toggle_note_effect(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let fx = command.a;
    let score = doc.score();
    // The notes to change: (note, its effects, its fret).
    let mut notes: Vec<(NoteRef, NoteEffects, u8)> = Vec::new();
    let fret_of = |note: &Note| match note.pitch {
        NotePitch::Fretted { fret, .. } => fret,
        NotePitch::Pitched { midi } => midi,
        NotePitch::Drum { .. } => 0,
    };
    if let Some(selection) = &command.selection {
        let Some(resolved) = selection::resolve(score, selection) else {
            return Ok(nothing_selected(command));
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
                if !resolved.takes(note) {
                    continue;
                }
                notes.push((
                    NoteRef {
                        beat: target,
                        note: note.id,
                    },
                    note.effects.clone(),
                    fret_of(note),
                ));
            }
        }
        if notes.is_empty() {
            return Ok(nothing_selected(command));
        }
    } else if let Some(id) = cursor.beat {
        let here = locate(score, cursor.staff, cursor.bar).ok_or_else(|| missing(command))?;
        let target = beat_ref(&cursor, id);
        let beat = find_beat(score, target).ok_or(Error::NotFound("beat", id))?;
        let chosen: Vec<&Note> = match note_at(here.track, beat, cursor.string) {
            Some(note) => vec![note],
            None => beat.notes.iter().collect(),
        };
        for note in chosen {
            notes.push((
                NoteRef {
                    beat: target,
                    note: note.id,
                },
                note.effects.clone(),
                fret_of(note),
            ));
        }
    }
    let cycling = matches!(fx, note_fx::ACCENT | note_fx::SLIDE);
    let all_have = !notes.is_empty() && notes.iter().all(|(_, e, _)| has_note_fx(e, fx));
    for (note, mut effects, fret) in notes {
        apply_note_fx(&mut effects, fx, cycling || !all_have, fret);
        doc.apply(Op::SetNoteEffects { note, effects })?;
    }
    Ok(Outcome::at(cursor))
}

/// The beat effects (`ToggleBeatEffect`'s argument).
mod beat_fx {
    pub const TREMOLO: u8 = 1;
    pub const FADE_IN: u8 = 2;
    pub const FADE_OUT: u8 = 3;
    pub const SWELL: u8 = 4;
    pub const STROKE_DOWN: u8 = 5;
    pub const STROKE_UP: u8 = 6;
    pub const ARPEGGIO_DOWN: u8 = 7;
    pub const ARPEGGIO_UP: u8 = 8;
    pub const TAP: u8 = 9;
    pub const SLAP: u8 = 10;
    pub const POP: u8 = 11;
    pub const GRACE_BEFORE: u8 = 12;
    pub const GRACE_ON: u8 = 13;
}

fn beat_fx_stroke(fx: u8) -> Option<Stroke> {
    let (direction, kind) = match fx {
        beat_fx::STROKE_DOWN => (StrokeDirection::Down, StrokeKind::Pick),
        beat_fx::STROKE_UP => (StrokeDirection::Up, StrokeKind::Pick),
        beat_fx::ARPEGGIO_DOWN => (StrokeDirection::Down, StrokeKind::Arpeggio),
        beat_fx::ARPEGGIO_UP => (StrokeDirection::Up, StrokeKind::Arpeggio),
        _ => return None,
    };
    Some(Stroke { direction, kind })
}

fn has_beat_fx(beat: &Beat, fx: u8) -> bool {
    match fx {
        beat_fx::TREMOLO => beat.marks.tremolo_picking > 0,
        beat_fx::FADE_IN => beat.marks.fade == Some(Fade::In),
        beat_fx::FADE_OUT => beat.marks.fade == Some(Fade::Out),
        beat_fx::SWELL => beat.marks.fade == Some(Fade::VolumeSwell),
        beat_fx::TAP => beat.marks.slap == Some(Slap::Tap),
        beat_fx::SLAP => beat.marks.slap == Some(Slap::Slap),
        beat_fx::POP => beat.marks.slap == Some(Slap::Pop),
        beat_fx::GRACE_BEFORE => beat.grace == Some(Grace::BeforeBeat),
        beat_fx::GRACE_ON => beat.grace == Some(Grace::OnBeat),
        _ => beat_fx_stroke(fx).is_some_and(|s| {
            beat.stroke
                .map(|b| (b.direction, discriminant_kind(b.kind)))
                == Some((s.direction, discriminant_kind(s.kind)))
        }),
    }
}

/// The kind of a stroke without the length of a brush.
fn discriminant_kind(kind: StrokeKind) -> u8 {
    match kind {
        StrokeKind::Pick => 0,
        StrokeKind::Brush { .. } => 1,
        StrokeKind::Arpeggio => 2,
    }
}

fn toggle_beat_effect(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let fx = command.a;
    let beats = targets(doc.score(), command);
    if beats.is_empty() {
        return Ok(if command.selection.is_some() {
            nothing_selected(command)
        } else {
            Outcome::at(command.cursor)
        });
    }
    let all_have = beats.iter().all(|(_, b)| has_beat_fx(b, fx));
    for (target, beat) in beats {
        let mut p = beat.properties();
        let on = !all_have;
        match fx {
            // none → eighths → sixteenths → thirty-seconds → none
            beat_fx::TREMOLO => p.marks.tremolo_picking = (p.marks.tremolo_picking + 1) % 4,
            beat_fx::FADE_IN | beat_fx::FADE_OUT | beat_fx::SWELL => {
                p.marks.fade = on.then_some(match fx {
                    beat_fx::FADE_IN => Fade::In,
                    beat_fx::FADE_OUT => Fade::Out,
                    _ => Fade::VolumeSwell,
                });
            }
            beat_fx::TAP | beat_fx::SLAP | beat_fx::POP => {
                p.marks.slap = on.then_some(match fx {
                    beat_fx::TAP => Slap::Tap,
                    beat_fx::SLAP => Slap::Slap,
                    _ => Slap::Pop,
                });
            }
            beat_fx::GRACE_BEFORE => p.grace = on.then_some(Grace::BeforeBeat),
            beat_fx::GRACE_ON => p.grace = on.then_some(Grace::OnBeat),
            _ => p.stroke = if on { beat_fx_stroke(fx) } else { None },
        }
        if p != beat.properties() {
            doc.apply(Op::SetBeatProperties {
                beat: target,
                properties: p,
            })?;
        }
    }
    Ok(Outcome::at(command.cursor))
}

// ---- Bars -----------------------------------------------------------------------------------

fn insert_bars(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let score = doc.score();
    let index = selection::master_of(score, cursor.bar).ok_or_else(|| missing(command))?;
    let reference = &score.master_bars[index];
    let properties = MasterBarProperties {
        time_signature: reference.time_signature,
        key_signature: reference.key_signature,
        repeat_start: false,
        repeat_end: None,
        alternate_endings: 0,
        targets: Vec::new(),
        jumps: Vec::new(),
        triplet_feel: TripletFeel::None,
        double_bar: false,
        free_time: false,
    };
    let count = usize::from(command.a.max(1));
    // After a local bar means after its whole region.
    let after = selection::master_end_of(score, cursor.bar).unwrap_or(index) + 1;
    let before = if command.flags & FLAG_AFTER != 0 {
        score.master_bars.get(after).map(|b| b.id)
    } else {
        Some(reference.id)
    };
    // A bar inside a track's own meter would cut it in two.
    let at = if command.flags & FLAG_AFTER != 0 {
        after
    } else {
        index
    };
    let cuts = score
        .tracks
        .iter()
        .flat_map(|t| &t.staves)
        .flat_map(|s| &s.regions)
        .any(|r| {
            matches!(
                (score.master_bar_index(r.first_bar), score.master_bar_index(r.last_bar)),
                (Some(a), Some(b)) if a < at && at <= b
            )
        });
    if cuts {
        return Ok(Outcome::stopped(Problem::RegionInside, "", cursor));
    }
    doc.apply(Op::InsertMasterBars {
        before,
        bars: vec![properties; count],
    })?;
    let first = doc.created()[0];
    Ok(Outcome::at(CursorRef {
        bar: first,
        beat: None,
        ..cursor
    }))
}

fn delete_bars(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let score = doc.score();
    let range = match &command.selection {
        Some(selection) => selection::master_range(score, selection),
        None => selection::master_of(score, cursor.bar).map(|i| i..i + 1),
    };
    let Some(range) = range else {
        return Ok(nothing_selected(command));
    };
    if range.len() >= score.master_bars.len() {
        return Ok(Outcome::stopped(Problem::LastBar, "", cursor));
    }
    let ids: Vec<Id> = score.master_bars[range.clone()]
        .iter()
        .map(|b| b.id)
        .collect();
    // The bar after, or the one before if the end of the song was deleted.
    let next = score
        .master_bars
        .get(range.end)
        .or_else(|| score.master_bars.get(range.start.saturating_sub(1)))
        .map(|b| b.id)
        .unwrap_or(cursor.bar);
    // Regions wholly inside the range go with their bars; one that reaches over the edge
    // would be cut in two.
    let Ok(regions) = selection::regions_in(score, &range) else {
        return Ok(Outcome::stopped(Problem::RegionInside, "", cursor));
    };
    for (staff, region) in regions {
        doc.apply(Op::RemoveMeterRegion { staff, region })?;
    }
    for bar in ids {
        doc.apply(Op::DeleteMasterBar { bar })?;
    }
    Ok(Outcome::at(CursorRef {
        bar: next,
        beat: None,
        ..cursor
    }))
}

// ---- The mouse ------------------------------------------------------------------------------

/// The MIDI note a position on a five-line staff stands for: `position` counts half spaces
/// from the top line, down is positive. Fretted instruments sound an octave lower than they
/// are written.
fn pitch_at(clef: Clef, key: KeySignature, position: i32, fretted: bool) -> Option<u8> {
    use layout::notation::{clef_info, key_alter};
    const NATURAL: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    let diatonic = clef_info(clef, fretted).top_line - position;
    let (octave, step) = (diatonic.div_euclid(7), diatonic.rem_euclid(7));
    let midi = 12 * (octave + 1) + NATURAL[step as usize] + i32::from(key_alter(key, step))
        - if fretted { 12 } else { 0 };
    u8::try_from(midi).ok().filter(|&m| m < 128)
}

fn add_staff_position(
    doc: &mut Document,
    entry: &mut EntryState,
    command: &EditCommand,
) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let score = doc.score();
    let here = locate(score, cursor.staff, cursor.bar).ok_or_else(|| missing(command))?;
    let position = i32::from(command.a) - 64;
    let master = here
        .master
        .or_else(|| selection::master_of(score, cursor.bar))
        .ok_or_else(|| missing(command))?;
    let key = score.master_bars[master].key_signature;
    let track = here.track;
    let existing: Vec<NotePitch> = match cursor.beat {
        Some(id) => find_beat(score, beat_ref(&cursor, id))
            .map(|b| b.notes.iter().map(|n| n.pitch).collect())
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let pitch = match track.instrument.kind {
        InstrumentKind::Drums => {
            let Some(piece) = track
                .instrument
                .drum_pieces
                .iter()
                .position(|p| i32::from(p.staff_line) == position)
            else {
                return Ok(Outcome::stopped(
                    Problem::NotInKit,
                    position.to_string(),
                    cursor,
                ));
            };
            NotePitch::Drum {
                piece: piece as u16,
            }
        }
        InstrumentKind::Pitched => {
            let Some(midi) = pitch_at(here.bar.clef, key, position, false) else {
                return Ok(Outcome::stopped(
                    Problem::NoteOutOfRange,
                    position.to_string(),
                    cursor,
                ));
            };
            NotePitch::Pitched { midi }
        }
        InstrumentKind::Fretted => {
            let Some(midi) = pitch_at(here.bar.clef, key, position, true) else {
                return Ok(Outcome::stopped(
                    Problem::NoteOutOfRange,
                    position.to_string(),
                    cursor,
                ));
            };
            let capo = i32::from(here.staff.capo_fret);
            let best = here
                .staff
                .tuning
                .iter()
                .enumerate()
                .filter(|(string, _)| {
                    !existing.iter().any(|p| {
                        matches!(p, NotePitch::Fretted { string: s, .. } if usize::from(*s) == *string)
                    })
                })
                .filter_map(|(string, &open)| {
                    let fret = i32::from(midi) - i32::from(open) - capo;
                    (0..=i32::from(MAX_FRET))
                        .contains(&fret)
                        .then_some((fret, string))
                })
                .min();
            let Some((fret, string)) = best else {
                return Ok(Outcome::stopped(
                    Problem::NoString,
                    position.to_string(),
                    cursor,
                ));
            };
            NotePitch::Fretted {
                string: string as u8,
                fret: fret as u8,
            }
        }
    };
    let string = match pitch {
        NotePitch::Fretted { string, .. } => string,
        _ => cursor.string,
    };
    match cursor.beat {
        Some(id) => {
            doc.apply(Op::AddNote {
                beat: beat_ref(&cursor, id),
                pitch,
            })?;
            Ok(Outcome::at(CursorRef { string, ..cursor }))
        }
        None => {
            let duration = entry_duration(score, entry, &cursor);
            doc.apply(Op::InsertBeats {
                voice: voice_ref(&cursor),
                before: None,
                beats: vec![new_beat(duration, vec![new_note(pitch, false)])],
            })?;
            entry.pending = None;
            let created = doc.created()[0];
            Ok(Outcome::at(CursorRef {
                beat: Some(created),
                string,
                ..cursor
            }))
        }
    }
}

fn move_note(
    doc: &mut Document,
    entry: &mut EntryState,
    command: &EditCommand,
) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let Some(to) = command.target else {
        return Ok(Outcome::at(cursor));
    };
    let score = doc.score();
    let here = locate(score, cursor.staff, cursor.bar).ok_or_else(|| missing(command))?;
    let Some(source_id) = cursor.beat else {
        return Ok(Outcome::at(cursor));
    };
    let source = beat_ref(&cursor, source_id);
    let beat = find_beat(score, source).ok_or(Error::NotFound("beat", source_id))?;
    let Some(note) = note_at(here.track, beat, cursor.string) else {
        return Ok(Outcome::at(cursor));
    };
    let note_ref = NoteRef {
        beat: source,
        note: note.id,
    };
    let same_beat = to.bar == cursor.bar && to.voice == cursor.voice && to.beat == cursor.beat;
    let pitch = match (here.track.instrument.kind, note.pitch) {
        (InstrumentKind::Fretted, NotePitch::Fretted { string, fret }) => {
            if usize::from(to.string) >= here.staff.tuning.len() {
                return Ok(Outcome::stopped(
                    Problem::NoteOutOfRange,
                    to.string.to_string(),
                    cursor,
                ));
            }
            let new_fret = if same_beat && command.flags & FLAG_KEEP_FRET == 0 {
                // Dragged to another string of the same beat: the same pitch.
                let open = |s: u8| i32::from(here.staff.tuning[usize::from(s)]);
                let from = here
                    .staff
                    .tuning
                    .get(usize::from(string))
                    .map(|_| open(string));
                match from {
                    Some(from) => from + i32::from(fret) - open(to.string),
                    None => i32::from(fret),
                }
            } else if same_beat {
                i32::from(fret)
            } else {
                i32::from(to.fret)
            };
            if !(0..=i32::from(MAX_FRET)).contains(&new_fret) {
                return Ok(Outcome::stopped(
                    Problem::NoteOutOfRange,
                    new_fret.to_string(),
                    cursor,
                ));
            }
            NotePitch::Fretted {
                string: to.string,
                fret: new_fret as u8,
            }
        }
        (_, pitch) => pitch,
    };
    let target_voice = VoiceRef {
        staff: cursor.staff,
        bar: to.bar,
        voice: to.voice,
    };
    let result = if same_beat {
        doc.apply(Op::SetPitch {
            note: note_ref,
            pitch,
        })
        .map(|_| ())
    } else {
        move_to_beat(doc, entry, command, note_ref, target_voice, to.beat, pitch)
    };
    match result {
        Ok(()) => {}
        Err(Error::Occupied) => {
            return Ok(Outcome::stopped(Problem::Occupied, "", cursor));
        }
        Err(error) => return Err(error),
    }
    let moved_to = if same_beat {
        to.beat
    } else {
        locate(doc.score(), cursor.staff, to.bar).and_then(|h| {
            h.beats(to.voice)
                .iter()
                .find(|b| b.notes.iter().any(|n| n.id == note_ref.note))
                .map(|b| b.id)
        })
    };
    Ok(Outcome::at(CursorRef {
        bar: to.bar,
        voice: to.voice,
        beat: moved_to,
        string: to.string,
        ..cursor
    }))
}

fn move_to_beat(
    doc: &mut Document,
    entry: &EntryState,
    command: &EditCommand,
    note: NoteRef,
    voice: VoiceRef,
    beat: Option<Id>,
    pitch: NotePitch,
) -> Result<(), Error> {
    let target = match beat {
        Some(beat) => BeatRef { voice, beat },
        None => {
            // An end slot: a rest first, then the note goes into it.
            let at = CursorRef {
                bar: voice.bar,
                voice: voice.voice,
                beat: None,
                ..command.cursor
            };
            let duration = entry_duration(doc.score(), entry, &at);
            doc.apply(Op::InsertBeats {
                voice,
                before: None,
                beats: vec![new_beat(duration, Vec::new())],
            })?;
            BeatRef {
                voice,
                beat: doc.created()[0],
            }
        }
    };
    doc.apply(Op::MoveNote {
        note,
        to: target,
        pitch,
    })?;
    Ok(())
}

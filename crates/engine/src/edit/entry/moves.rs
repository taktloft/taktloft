// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Moving notes: to another string, another beat or another staff position.

use document::{BeatRef, Document, Error, NoteRef, Op, VoiceRef};
use model::{BarClef, Id, InstrumentKind, KeySignature, NotePitch, OctaveSign};

use crate::edit::cursor::{beat_ref, entry_duration, locate, voice_ref};
use crate::edit::selection::{self};
use crate::edit::{CursorRef, EditCommand, EntryState, FLAG_KEEP_FRET, MAX_FRET, Outcome, Problem};

use super::{find_beat, missing, new_beat, new_note, note_at};

/// The MIDI note a position on a five-line staff stands for: `position` counts half spaces
/// from the top line, down is positive. `octave_up`: the instrument is written an octave above its sound.
fn pitch_at(clef: BarClef, key: KeySignature, position: i32, octave_up: bool) -> Option<u8> {
    use layout::notation::{clef_info, key_alter};
    const NATURAL: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    let diatonic = clef_info(clef, octave_up).top_line - position;
    let (octave, step) = (diatonic.div_euclid(7), diatonic.rem_euclid(7));
    let midi = 12 * (octave + 1) + NATURAL[step as usize] + i32::from(key_alter(key, step))
        - if octave_up { 12 } else { 0 };
    u8::try_from(midi).ok().filter(|&m| m < 128)
}

pub(super) fn add_staff_position(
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
    // Under an octave sign the note sounds above or below what is written.
    let beat = cursor
        .beat
        .and_then(|id| find_beat(score, beat_ref(&cursor, id)));
    let sign = beat.and_then(|b| b.marks.octave);
    let written = position - 7 * sign.map_or(0, OctaveSign::octaves);
    let clef = here.bar.bar_clef();
    let octave_up = track.instrument.written_octave_up();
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
            let Some(midi) = pitch_at(clef, key, written, false) else {
                return Ok(Outcome::stopped(
                    Problem::NoteOutOfRange,
                    position.to_string(),
                    cursor,
                ));
            };
            NotePitch::Pitched { midi }
        }
        InstrumentKind::Fretted => {
            let Some(midi) = pitch_at(clef, key, written, octave_up) else {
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

pub(super) fn move_note(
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

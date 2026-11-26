// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Moving notes to the neighbouring string and transposing them, as Guitar Pro does with
//! Alt+↑/↓ (`ShiftString`), Alt+Shift+↑/↓ and Alt+Shift+Page Up/Down (`Transpose`).
//!
//! Both work on the note on the cursor's string (every note of the beat when that string
//! has none), or on every note of the selection, as one undo step. A command that can't be
//! done for every note changes nothing and says why.
//!
//! - `ShiftString` keeps the pitch: the note goes to the next higher (`b` = 0) or lower
//!   (`b` = 1) string, with the fret worked out from the tuning.
//! - `Transpose` changes the pitch by `a` semitones, up (`b` = 0) or down (`b` = 1). A note
//!   stays on its string while the fret stays between 0 and [`MAX_FRET`]; else it goes to
//!   the nearest free string that can play it.

use document::{BeatRef, Document, Error, NoteRef, Op, VoiceRef};
use model::{Beat, Id, InstrumentKind, Note, NotePitch, Staff};

use super::cursor::{beat_ref, locate, staff_of};
use super::entry::{find_beat, note_at};
use super::selection;
use super::{EditCode, EditCommand, MAX_FRET, Outcome, Problem};

/// The notes of one beat a command changes.
struct Group {
    beat: BeatRef,
    /// The notes to change; the other notes of the beat stay where they are.
    notes: Vec<Id>,
}

/// What happens to each note.
#[derive(Clone, Copy)]
enum Change {
    /// To the next string, +1 higher, -1 lower; the same pitch.
    String(i32),
    /// By semitones.
    Pitch(i32),
}

/// A note's new pitch and its trill (which follows the fret or the MIDI note).
struct Planned {
    note: NoteRef,
    pitch: NotePitch,
    trill: Option<Option<u8>>,
}

pub(super) fn perform(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let down = command.b == 1;
    let change = match command.code {
        EditCode::ShiftString => Change::String(if down { -1 } else { 1 }),
        _ => {
            let steps = i32::from(command.a.max(1));
            Change::Pitch(if down { -steps } else { steps })
        }
    };
    let score = doc.score();
    let (groups, drums) = gather(score, command);
    if groups.is_empty() {
        let problem = if drums {
            Problem::NoPitch
        } else if command.selection.is_some() {
            Problem::NothingSelected
        } else {
            return Ok(Outcome::at(cursor));
        };
        return Ok(Outcome::stopped(problem, "", cursor));
    }
    let mut planned = Vec::new();
    for group in &groups {
        let staff = group.beat.voice.staff;
        let Some((track, staff)) = staff_of(score, staff) else {
            continue;
        };
        let beat = find_beat(score, group.beat).ok_or(Error::NotFound("beat", group.beat.beat))?;
        match plan(track.instrument.kind, staff, beat, group, change) {
            Ok(notes) => planned.extend(notes),
            Err((problem, detail)) => return Ok(Outcome::stopped(problem, detail, cursor)),
        }
    }
    // The cursor follows a single note to its new string.
    let mut moved_cursor = cursor;
    if command.selection.is_none()
        && let [only] = planned.as_slice()
        && let NotePitch::Fretted { string, .. } = only.pitch
    {
        moved_cursor.string = string;
    }
    let score = doc.score();
    let ops: Vec<(NoteRef, NotePitch, Option<model::NoteEffects>)> = planned
        .into_iter()
        .map(|planned| {
            let effects = planned.trill.and_then(|trill| {
                let note = find_beat(score, planned.note.beat)?
                    .notes
                    .iter()
                    .find(|n| n.id == planned.note.note)?;
                let mut effects = note.effects.clone();
                effects.trill = trill;
                Some(effects)
            });
            (planned.note, planned.pitch, effects)
        })
        .collect();
    for (note, pitch, effects) in ops {
        doc.apply(Op::SetPitch { note, pitch })?;
        if let Some(effects) = effects {
            doc.apply(Op::SetNoteEffects { note, effects })?;
        }
    }
    Ok(Outcome::at(moved_cursor))
}

/// The notes to change, beat by beat, and whether drum notes were left out (they have no
/// pitch to change).
fn gather(score: &model::Score, command: &EditCommand) -> (Vec<Group>, bool) {
    let mut groups = Vec::new();
    let mut drums = false;
    let is_drums = |staff: Id| {
        staff_of(score, staff).is_some_and(|(t, _)| t.instrument.kind == InstrumentKind::Drums)
    };
    if let Some(selection) = &command.selection {
        let Some(resolved) = selection::resolve(score, selection) else {
            return (groups, drums);
        };
        for hit in selection::beats_in(score, &resolved) {
            if hit.beat.notes.is_empty() {
                continue;
            }
            if is_drums(hit.staff) {
                drums = true;
                continue;
            }
            groups.push(Group {
                beat: BeatRef {
                    voice: VoiceRef {
                        staff: hit.staff,
                        bar: hit.bar,
                        voice: hit.voice,
                    },
                    beat: hit.beat.id,
                },
                notes: hit.beat.notes.iter().map(|n| n.id).collect(),
            });
        }
        return (groups, drums);
    }
    let cursor = &command.cursor;
    let (Some(id), Some(here)) = (cursor.beat, locate(score, cursor.staff, cursor.bar)) else {
        return (groups, drums);
    };
    let target = beat_ref(cursor, id);
    let Some(beat) = find_beat(score, target) else {
        return (groups, drums);
    };
    if beat.notes.is_empty() {
        return (groups, drums);
    }
    if here.track.instrument.kind == InstrumentKind::Drums {
        return (groups, true);
    }
    let notes = match note_at(here.track, beat, cursor.string) {
        Some(note) => vec![note.id],
        None => beat.notes.iter().map(|n| n.id).collect(),
    };
    groups.push(Group {
        beat: target,
        notes,
    });
    (groups, drums)
}

/// Where each note of a group goes, or why it can't.
fn plan(
    kind: InstrumentKind,
    staff: &Staff,
    beat: &Beat,
    group: &Group,
    change: Change,
) -> Result<Vec<Planned>, (Problem, String)> {
    let moving = |note: &&Note| group.notes.contains(&note.id);
    let reference = |note: &Note| NoteRef {
        beat: group.beat,
        note: note.id,
    };
    if kind == InstrumentKind::Pitched {
        let Change::Pitch(steps) = change else {
            // No strings to move between: nothing to do.
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for note in beat.notes.iter().filter(moving) {
            let NotePitch::Pitched { midi } = note.pitch else {
                continue;
            };
            let to = i32::from(midi) + steps;
            if !(0..=127).contains(&to) {
                return Err((Problem::NoteOutOfRange, to.to_string()));
            }
            let trill = note.effects.trill.map(|t| shifted(t, steps, 127));
            out.push(Planned {
                note: reference(note),
                pitch: NotePitch::Pitched { midi: to as u8 },
                trill,
            });
        }
        return Ok(out);
    }
    let tuning = &staff.tuning;
    let open = |string: u8| tuning.get(usize::from(string)).map(|&o| i32::from(o));
    // Strings that notes staying where they are keep.
    let mut used: Vec<u8> = beat
        .notes
        .iter()
        .filter(|n| !moving(n))
        .filter_map(|n| match n.pitch {
            NotePitch::Fretted { string, .. } => Some(string),
            _ => None,
        })
        .collect();
    let fretted: Vec<(&Note, u8, u8)> = beat
        .notes
        .iter()
        .filter(moving)
        .filter_map(|n| match n.pitch {
            NotePitch::Fretted { string, fret } => Some((n, string, fret)),
            _ => None,
        })
        .collect();
    let in_range = |fret: i32| (0..=i32::from(MAX_FRET)).contains(&fret);
    let mut out = Vec::new();
    match change {
        Change::String(direction) => {
            let new_strings: Vec<i32> = fretted
                .iter()
                .map(|&(_, s, _)| i32::from(s) + direction)
                .collect();
            for (&(note, string, fret), &to) in fretted.iter().zip(&new_strings) {
                let (Some(from), Some(target)) =
                    (open(string), u8::try_from(to).ok().and_then(open))
                else {
                    return Err((Problem::NoStringThere, String::new()));
                };
                let to = to as u8;
                let new_fret = from + i32::from(fret) - target;
                if !in_range(new_fret) {
                    return Err((Problem::NoStringThere, String::new()));
                }
                if used.contains(&to) {
                    return Err((Problem::Occupied, String::new()));
                }
                let delta = new_fret - i32::from(fret);
                out.push(Planned {
                    note: reference(note),
                    pitch: NotePitch::Fretted {
                        string: to,
                        fret: new_fret as u8,
                    },
                    trill: note
                        .effects
                        .trill
                        .map(|t| shifted(t, delta, i32::from(MAX_FRET))),
                });
            }
        }
        Change::Pitch(steps) => {
            // Notes whose fret stays in range keep their string; the others look for one.
            let mut homeless = Vec::new();
            for &(note, string, fret) in &fretted {
                let new_fret = i32::from(fret) + steps;
                if in_range(new_fret) {
                    used.push(string);
                    out.push(Planned {
                        note: reference(note),
                        pitch: NotePitch::Fretted {
                            string,
                            fret: new_fret as u8,
                        },
                        trill: note
                            .effects
                            .trill
                            .map(|t| shifted(t, steps, i32::from(MAX_FRET))),
                    });
                } else {
                    homeless.push((note, string, fret));
                }
            }
            for (note, string, fret) in homeless {
                let Some(from) = open(string) else {
                    return Err((Problem::NoString, String::new()));
                };
                let midi = from + i32::from(fret) + steps;
                // The nearest free string that can play it, then the lower fret.
                let best = (0..tuning.len() as u8)
                    .filter(|s| !used.contains(s))
                    .filter_map(|s| {
                        let f = midi - open(s)?;
                        in_range(f).then_some((s, f))
                    })
                    .min_by_key(|&(s, f)| ((i32::from(s) - i32::from(string)).abs(), f));
                let Some((to, new_fret)) = best else {
                    return Err((Problem::NoString, String::new()));
                };
                used.push(to);
                let delta = new_fret - i32::from(fret);
                out.push(Planned {
                    note: reference(note),
                    pitch: NotePitch::Fretted {
                        string: to,
                        fret: new_fret as u8,
                    },
                    trill: note
                        .effects
                        .trill
                        .map(|t| shifted(t, delta, i32::from(MAX_FRET))),
                });
            }
        }
    }
    Ok(out)
}

/// A trill fret or note moved along with its note (dropped when it falls out of range).
fn shifted(value: u8, by: i32, max: i32) -> Option<u8> {
    let to = i32::from(value) + by;
    (0..=max).contains(&to).then_some(to as u8)
}

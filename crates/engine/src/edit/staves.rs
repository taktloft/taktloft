// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Moving notes to the staff above or below of the same track: the right and the left hand
//! of a grand staff (issue #142), Ctrl+Shift+↑/↓ (`MoveToStaff`).
//!
//! It works on the note under the cursor (every note of the beat when the cursor names
//! none), or on the notes of the selection, as one undo step. A note keeps its pitch, its
//! effects and its ID, and goes to the same time in the same bar of the other staff:
//!
//! 1. into a beat that starts there with the same duration (a rest or a chord without that
//!    pitch), preferably in the same voice, else in another one;
//! 2. else into an empty voice (or one with only rests), which takes the rhythm of the
//!    note's own voice as rests first;
//! 3. else nothing changes and [`Problem::StaffHasNoRoom`] names the bar.
//!
//! On staves with strings (a piano's two tab staves, #553) a note keeps its pitch and gets a
//! free string of the beat it goes into; where it finds none, that beat has no room for it.
//!
//! A beat whose notes all moved away becomes a rest. Notes of a track with one staff, or
//! already on the outer staff, have nowhere to go ([`Problem::NoOtherStaff`]). Staves with a
//! meter of their own are left alone ([`Problem::StaffHasNoRoom`] without a bar).

use std::collections::HashMap;

use document::{BeatRef, Document, Error, NoteRef, Op, VoiceRef};
use model::{Bar, Beat, Id, InstrumentKind, Note, NotePitch, Score, Voice};
use timing::Rational;

use super::cursor::locate;
use super::entry::new_beat;
use super::targets;
use super::{CursorRef, EditCommand, Outcome, Problem};
use fingering::{Fretboard, assign, midi_of};

/// A bar has at most this many voices.
const VOICES: u8 = 4;

/// Where a note goes: a beat of a voice of a bar of a staff (the beat by its index, since a
/// voice filled with rests gets its IDs only when it is written).
#[derive(Clone, Copy)]
struct Place {
    staff: Id,
    bar: usize,
    voice: u8,
    beat: usize,
}

pub(super) fn perform(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let down = command.b == 1;
    let score = doc.score();
    let notes = targets::notes(score, &cursor, command.selection.as_ref());
    if notes.is_empty() {
        return Ok(if command.selection.is_some() {
            Outcome::stopped(Problem::NothingSelected, "", cursor)
        } else {
            Outcome::at(cursor)
        });
    }
    // The notes beat by beat, in the order they were found.
    let mut groups: Vec<(BeatRef, Vec<Id>)> = Vec::new();
    for (note, _) in &notes {
        match groups.iter_mut().find(|(beat, _)| *beat == note.beat) {
            Some((_, ids)) => ids.push(note.note),
            None => groups.push((note.beat, vec![note.note])),
        }
    }

    // Plan on copies of the bars involved, so that nothing changes if one note can't move.
    let mut bars: HashMap<(Id, usize), Bar> = HashMap::new();
    let mut fills: Vec<(Id, usize, u8)> = Vec::new();
    let mut moves: Vec<(NoteRef, Note, Place)> = Vec::new();
    for (source, ids) in &groups {
        let Some(here) = locate(score, source.voice.staff, source.voice.bar) else {
            continue;
        };
        let track = here.track;
        if track.instrument.kind == InstrumentKind::Drums {
            continue;
        }
        let Some(position) = track.staves.iter().position(|s| s.id == here.staff.id) else {
            continue;
        };
        let target_position = if down {
            position + 1
        } else {
            match position.checked_sub(1) {
                Some(p) => p,
                None => continue,
            }
        };
        let Some(target) = track.staves.get(target_position) else {
            continue;
        };
        let (Some(index), true) = (
            here.master,
            here.staff.regions.is_empty() && target.regions.is_empty(),
        ) else {
            return Ok(Outcome::stopped(Problem::StaffHasNoRoom, "", cursor));
        };
        let Some(target_bar) = target.bars.get(index) else {
            continue;
        };
        // Take the notes out of the source beat (in the copy).
        let source_bar = bars
            .entry((here.staff.id, index))
            .or_insert_with(|| here.bar.clone());
        let Some(voice) = source_bar
            .voices
            .iter_mut()
            .find(|v| v.slot == source.voice.voice)
        else {
            continue;
        };
        let Some(beat_index) = voice.beats.iter().position(|b| b.id == source.beat) else {
            continue;
        };
        let onset: Rational = voice.beats[..beat_index].iter().map(Beat::bar_fill).sum();
        let rhythm = voice.beats.clone();
        let beat = &mut voice.beats[beat_index];
        let moving: Vec<Note> = beat
            .notes
            .iter()
            .filter(|n| ids.contains(&n.id))
            .cloned()
            .collect();
        beat.notes.retain(|n| !ids.contains(&n.id));
        let target_copy = bars
            .entry((target.id, index))
            .or_insert_with(|| target_bar.clone());
        let strings = Strings {
            from: (&here.staff.tuning, here.staff.capo_fret),
            to: (&target.tuning, target.capo_fret),
        };
        let Some((slot, at, filled, moving)) = place(
            target_copy,
            source.voice.voice,
            onset,
            &rhythm,
            beat_index,
            &moving,
            &strings,
        ) else {
            return Ok(Outcome::stopped(
                Problem::StaffHasNoRoom,
                score.bar_number(index).to_string(),
                cursor,
            ));
        };
        if filled {
            fills.retain(|&(s, b, v)| (s, b, v) != (target.id, index, slot));
            fills.push((target.id, index, slot));
        }
        for note in moving {
            moves.push((
                NoteRef {
                    beat: *source,
                    note: note.id,
                },
                note,
                Place {
                    staff: target.id,
                    bar: index,
                    voice: slot,
                    beat: at,
                },
            ));
        }
    }
    if moves.is_empty() {
        return Ok(Outcome::stopped(Problem::NoOtherStaff, "", cursor));
    }

    // Voices that take the rhythm first, as rests; then the notes move, keeping their IDs.
    for &(staff, index, slot) in &fills {
        let rests = bars[&(staff, index)]
            .voices
            .iter()
            .find(|v| v.slot == slot)
            .map(|v| {
                v.beats
                    .iter()
                    .map(|b| Beat {
                        notes: Vec::new(),
                        text: String::new(),
                        ..b.clone()
                    })
                    .collect()
            })
            .unwrap_or_default();
        let bar = doc.score().master_bars[index].id;
        doc.apply(Op::SetVoice {
            voice: VoiceRef {
                staff,
                bar,
                voice: slot,
            },
            beats: rests,
        })?;
    }
    let mut last = None;
    for (note, content, place) in moves {
        let to = beat_at(doc.score(), place).ok_or(Error::NotFound("beat", note.beat.beat))?;
        doc.apply(Op::MoveNote {
            note,
            to,
            pitch: content.pitch,
        })?;
        last = Some((to, note.note));
    }
    // Without a selection, the cursor follows the note to the other staff.
    let mut moved = cursor;
    if command.selection.is_none()
        && let Some((to, note)) = last
    {
        // On strings the cursor names the note's string, else its place in the beat.
        let string = super::entry::find_beat(doc.score(), to)
            .and_then(|b| {
                let k = b.notes.iter().position(|n| n.id == note)?;
                Some(match b.notes[k].pitch {
                    NotePitch::Fretted { string, .. } => string,
                    _ => k as u8,
                })
            })
            .unwrap_or(255);
        moved = CursorRef {
            staff: to.voice.staff,
            bar: to.voice.bar,
            voice: to.voice.voice,
            beat: Some(to.beat),
            string,
        };
    }
    Ok(Outcome::at(moved))
}

/// The beat a place names, now that the voices are written.
fn beat_at(score: &Score, place: Place) -> Option<BeatRef> {
    let staff = score
        .tracks
        .iter()
        .flat_map(|t| &t.staves)
        .find(|s| s.id == place.staff)?;
    let beat = staff.bars[place.bar]
        .voices
        .iter()
        .find(|v| v.slot == place.voice)?
        .beats
        .get(place.beat)?;
    Some(BeatRef {
        voice: VoiceRef {
            staff: place.staff,
            bar: score.master_bars[place.bar].id,
            voice: place.voice,
        },
        beat: beat.id,
    })
}

/// The strings (tuning and capo) of the staff the notes come from and of the one they go to;
/// a staff without strings has none.
struct Strings<'a> {
    from: (&'a [u8], u8),
    to: (&'a [u8], u8),
}

impl Strings<'_> {
    /// `notes` as they go into a beat that has `there`: with their pitch, on a free string
    /// where the target has strings; `None` if one of them meets a note there (the same
    /// pitch) or finds no free string.
    fn fit(&self, notes: &[Note], there: &[Note]) -> Option<Vec<Note>> {
        if self.from == self.to {
            let meets = there
                .iter()
                .any(|n| notes.iter().any(|m| m.pitch == n.pitch));
            return (!meets).then(|| notes.to_vec());
        }
        let sounding = |n: &Note, (tuning, capo): (&[u8], u8)| midi_of(tuning, capo, n.pitch);
        let taken: Vec<i32> = there.iter().filter_map(|n| sounding(n, self.to)).collect();
        let pitches: Vec<i32> = notes
            .iter()
            .map(|n| sounding(n, self.from))
            .collect::<Option<_>>()?;
        if pitches.iter().any(|p| taken.contains(p)) {
            return None;
        }
        let (tuning, capo) = self.to;
        if tuning.is_empty() {
            return notes
                .iter()
                .zip(&pitches)
                .map(|(n, &midi)| {
                    let midi = u8::try_from(midi).ok()?;
                    Some(Note {
                        pitch: NotePitch::Pitched { midi },
                        ..n.clone()
                    })
                })
                .collect();
        }
        let used: Vec<u8> = there
            .iter()
            .filter_map(|n| match n.pitch {
                NotePitch::Fretted { string, .. } => Some(string),
                _ => None,
            })
            .collect();
        let board = Fretboard {
            tuning,
            capo: i32::from(capo),
        };
        let options: Vec<Vec<(u8, u8)>> = pitches
            .iter()
            .map(|&midi| {
                let mut places = board.places(midi);
                places.retain(|(string, _)| !used.contains(string));
                places
            })
            .collect();
        notes
            .iter()
            .zip(assign(&options, None))
            .map(|(n, place)| {
                let (string, fret) = place?;
                Some(Note {
                    pitch: NotePitch::Fretted { string, fret },
                    ..n.clone()
                })
            })
            .collect()
    }
}

/// Puts `notes` into `bar` at `onset`, as beat `beat` of the voice whose beats are `rhythm`
/// is: preferably in voice `preferred`. Returns the voice, the beat's index, whether the
/// voice was filled with the rhythm, and the notes as they went in (on the target's
/// strings); `None` if there is no room.
fn place(
    bar: &mut Bar,
    preferred: u8,
    onset: Rational,
    rhythm: &[Beat],
    beat: usize,
    notes: &[Note],
    strings: &Strings,
) -> Option<(u8, usize, bool, Vec<Note>)> {
    let model = &rhythm[beat];
    let slots = std::iter::once(preferred).chain((0..VOICES).filter(|&s| s != preferred));
    for slot in slots {
        let Some(voice) = bar.voices.iter_mut().find(|v| v.slot == slot) else {
            let fitted = strings.fit(notes, &[])?;
            let mut voice = Voice {
                slot,
                beats: rests(rhythm, beat),
            };
            voice.beats[beat].notes.extend(fitted.iter().cloned());
            let at = bar.voices.partition_point(|v| v.slot < slot);
            bar.voices.insert(at, voice);
            return Some((slot, beat, true, fitted));
        };
        let mut at = Rational::ZERO;
        let mut found = None;
        for (k, candidate) in voice.beats.iter().enumerate() {
            if at == onset
                && candidate.duration == model.duration
                && candidate.grace == model.grace
                && let Some(fitted) = strings.fit(notes, &candidate.notes)
            {
                found = Some((k, fitted));
                break;
            }
            at += candidate.bar_fill();
        }
        if let Some((k, fitted)) = found {
            voice.beats[k].notes.extend(fitted.iter().cloned());
            return Some((slot, k, false, fitted));
        }
        if voice.beats.iter().all(Beat::is_rest) {
            let fitted = strings.fit(notes, &[])?;
            voice.beats = rests(rhythm, beat);
            voice.beats[beat].notes.extend(fitted.iter().cloned());
            return Some((slot, beat, true, fitted));
        }
    }
    None
}

/// The rhythm of a voice as rests; beat `keep` keeps its dynamic (the notes that come into
/// it keep sounding as loud).
fn rests(rhythm: &[Beat], keep: usize) -> Vec<Beat> {
    rhythm
        .iter()
        .enumerate()
        .map(|(k, b)| {
            let mut rest = new_beat(b.duration, Vec::new());
            rest.grace = b.grace;
            if k == keep {
                rest.dynamic = b.dynamic;
            }
            rest
        })
        .collect()
}

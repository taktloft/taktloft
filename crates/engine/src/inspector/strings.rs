// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adding and removing strings at either end of a staff (#655). The notes stay on their own
//! physical strings, so a string added below moves every note's string number up by one, and
//! a string removed below moves them down by one; only the notes on a string that is gone are
//! deleted. The chord diagrams of the staff follow, string by string.

use document::{Op, VoiceRef};
use model::{Id, NotePitch, Score};

use crate::edit::Problem;
use crate::{Error, MAX_FRET};

use super::read::track_of;
use super::rejected;

/// The ops that put the staff's notes on `new_tuning` when its old string `i` becomes string
/// `i + shift`, and how many notes were deleted because their string is gone.
///
/// A note whose string moved keeps its fret (`keep_pitches` false: a pitch that changes along
/// with the string's tuning follows it) or is fingered again so that it keeps its pitch
/// (`keep_pitches` true; nothing changes if a note can't be fingered).
pub(super) fn restring(
    score: &Score,
    staff_id: Id,
    new_tuning: &[u8],
    capo: u8,
    shift: i32,
    keep_pitches: bool,
) -> Result<(Vec<Op>, usize), Error> {
    let (_, track) = track_of(score, staff_id).ok_or(crate::not_found("staff", staff_id))?;
    let staff = track
        .staves
        .iter()
        .find(|s| s.id == staff_id)
        .ok_or(crate::not_found("staff", staff_id))?;
    let mut ops = Vec::new();
    let mut removed = 0;
    for entry in score.staff_timeline(staff) {
        for voice in &entry.bar.voices {
            let mut changed = false;
            let mut beats = voice.beats.clone();
            for beat in &mut beats {
                let mut taken: Vec<u8> = Vec::new();
                let mut kept = Vec::with_capacity(beat.notes.len());
                for mut note in std::mem::take(&mut beat.notes) {
                    let NotePitch::Fretted { string, fret } = note.pitch else {
                        kept.push(note);
                        continue;
                    };
                    let Some(&open) = staff.tuning.get(usize::from(string)) else {
                        kept.push(note);
                        continue;
                    };
                    let moved = i32::from(string) + shift;
                    let Some(moved) = usize::try_from(moved)
                        .ok()
                        .filter(|m| *m < new_tuning.len())
                    else {
                        removed += 1;
                        changed = true;
                        continue;
                    };
                    let (new_string, new_fret) = if keep_pitches {
                        let sounding =
                            i32::from(open) + i32::from(staff.capo_fret) + i32::from(fret);
                        let fits = |s: usize| {
                            let f = sounding - i32::from(new_tuning[s]) - i32::from(capo);
                            (0..=i32::from(MAX_FRET)).contains(&f).then_some(f as u8)
                        };
                        let own = if taken.contains(&(moved as u8)) {
                            None
                        } else {
                            fits(moved).map(|f| (moved as u8, f))
                        };
                        let Some(choice) = own.or_else(|| {
                            (0..new_tuning.len())
                                .filter(|s| !taken.contains(&(*s as u8)))
                                .filter_map(|s| fits(s).map(|f| (s as u8, f)))
                                .min_by_key(|(_, f)| *f)
                        }) else {
                            return Err(rejected(Problem::NoString, ""));
                        };
                        choice
                    } else {
                        (moved as u8, fret)
                    };
                    taken.push(new_string);
                    if (new_string, new_fret) != (string, fret) {
                        changed = true;
                    }
                    note.pitch = NotePitch::Fretted {
                        string: new_string,
                        fret: new_fret,
                    };
                    kept.push(note);
                }
                beat.notes = kept;
            }
            if changed {
                ops.push(Op::SetVoice {
                    voice: VoiceRef {
                        staff: staff_id,
                        bar: entry.id,
                        voice: voice.slot,
                    },
                    beats,
                });
            }
        }
    }
    Ok((ops, removed))
}

/// `SetChord` for every chord of the staff whose diagram has a shape, with its strings moved
/// like the notes' (`shift`) and cut or padded to `strings`; a string that is new isn't played.
pub(super) fn reshape_chords(score: &Score, staff_id: Id, strings: usize, shift: i32) -> Vec<Op> {
    let Some((_, track)) = track_of(score, staff_id) else {
        return Vec::new();
    };
    let Some(staff) = track.staves.iter().find(|s| s.id == staff_id) else {
        return Vec::new();
    };
    fn moved<T: Clone>(old: &[Option<T>], strings: usize, shift: i32) -> Vec<Option<T>> {
        let mut out = vec![None; strings];
        for (i, value) in old.iter().enumerate() {
            let target = i as i32 + shift;
            if let Some(slot) = usize::try_from(target).ok().and_then(|t| out.get_mut(t)) {
                *slot = value.clone();
            }
        }
        out
    }
    let mut ops = Vec::new();
    for chord in &staff.chords {
        if chord.diagram.frets.is_empty() {
            continue;
        }
        let mut next = chord.clone();
        next.diagram.frets = moved(&chord.diagram.frets, strings, shift);
        if !chord.diagram.fingers.is_empty() {
            next.diagram.fingers = moved(&chord.diagram.fingers, strings, shift);
        }
        if next != *chord {
            ops.push(Op::SetChord {
                staff: staff_id,
                chord: next,
            });
        }
    }
    ops
}

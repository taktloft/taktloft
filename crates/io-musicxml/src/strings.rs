// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The strings of a guitar: its tuning, and the string and fret of every note.

use std::collections::{BTreeMap, HashSet};

use fingering::{Fretboard, assign, midi_of};
use model::{Bar, ImportIssue, ImportReport, NotePitch};

use crate::part::{PartData, Sound};
use crate::staves::{Lane, SLOTS, StaffPlan};

/// Lets ties only continue a note that sounds, and gives the notes of a guitar that have no
/// string one: a tied note that of the note before, the others what is near the hand.
pub(crate) fn finish(
    bars: &mut [Bar],
    tuning: &[u8],
    capo: u8,
    fretted: bool,
    report: &mut ImportReport,
) {
    let board = Fretboard {
        tuning,
        capo: capo.into(),
    };
    let mut hand: Option<f32> = None;
    for slot in 0..SLOTS as u8 {
        let mut before: Vec<(i32, NotePitch)> = Vec::new();
        for bar in bars.iter_mut() {
            let Some(voice) = bar.voices.iter_mut().find(|v| v.slot == slot) else {
                // A voice with nothing to say in a bar isn't kept: it is silent there.
                before.clear();
                continue;
            };
            for beat in &mut voice.beats {
                if beat.notes.is_empty() {
                    before.clear();
                    continue;
                }
                let mut places: Vec<Vec<(u8, u8)>> = Vec::new();
                let mut pitches: Vec<i32> = Vec::new();
                for note in &mut beat.notes {
                    let pitch = midi_of(tuning, capo, note.pitch);
                    let pitch = pitch.unwrap_or_else(|| match note.pitch {
                        NotePitch::Drum { piece } => piece.into(),
                        _ => 0,
                    });
                    let sounding = before.iter().find(|(p, _)| *p == pitch).map(|(_, p)| *p);
                    note.tied &= sounding.is_some();
                    let known = match note.pitch {
                        NotePitch::Pitched { .. } => sounding.filter(|_| note.tied),
                        pitch => Some(pitch),
                    };
                    places.push(match known {
                        Some(NotePitch::Fretted { string, fret }) => vec![(string, fret)],
                        _ => match board.fit(pitch).filter(|_| fretted) {
                            Some((fitted, moved)) => {
                                report.add_many(ImportIssue::Pitches, moved.into());
                                board.places(fitted)
                            }
                            None => Vec::new(),
                        },
                    });
                    pitches.push(pitch);
                }
                if fretted {
                    // Places the file gives stay; if two notes want one, the later one goes.
                    let mut chosen = assign(&places, hand);
                    for (place, options) in chosen.iter_mut().zip(&places) {
                        if let [only] = &options[..] {
                            place.get_or_insert(*only);
                        }
                    }
                    let mut used: HashSet<u8> = HashSet::new();
                    let mut chosen = chosen.into_iter();
                    let mut kept = Vec::new();
                    beat.notes.retain_mut(|note| {
                        let place = chosen.next().flatten();
                        let place = place.filter(|(string, _)| used.insert(*string));
                        if let Some((string, fret)) = place {
                            note.pitch = NotePitch::Fretted { string, fret };
                            if fret > 0 {
                                kept.push(f32::from(fret));
                            }
                        } else {
                            report.add(ImportIssue::Notes);
                        }
                        place.is_some()
                    });
                    if !kept.is_empty() {
                        hand = Some(kept.iter().sum::<f32>() / kept.len() as f32);
                    }
                }
                // A grace note may be tied to the note it leads to.
                if beat.grace.is_none() {
                    before.clear();
                }
                for note in &beat.notes {
                    let midi = midi_of(tuning, capo, note.pitch);
                    let sound = midi.unwrap_or(match note.pitch {
                        NotePitch::Drum { piece } => piece.into(),
                        _ => 0,
                    });
                    before.push((sound, note.pitch));
                }
            }
        }
    }
}

/// The strings of a guitar: what the file says, what its frets and pitches say, or the usual.
pub(crate) fn tuning(data: &PartData, lane: Lane, plan: &StaffPlan) -> (Vec<u8>, u8) {
    let of = |staff: usize| data.strings.get(staff);
    let staves = [lane.tab, Some(lane.staff)].map(|s| s.and_then(of));
    let given = staves.iter().flatten().find(|s| !s.tuning.is_empty());
    let capo = staves.iter().flatten().map(|s| s.capo).max().unwrap_or(0);
    if let Some(strings) = given {
        let highest = strings.tuning.keys().max().copied().unwrap_or(1);
        let line = |line: usize| {
            let usual = plan.usual.get(line - 1).copied().unwrap_or(40);
            strings.tuning.get(&line).copied().unwrap_or(usual)
        };
        return ((1..=highest).map(line).collect(), capo);
    }
    // Per string (from the highest) how often it seems to be tuned to a pitch.
    let mut votes: BTreeMap<usize, BTreeMap<u8, usize>> = BTreeMap::new();
    let voices = data.measures.iter().flat_map(|m| m.voices.iter());
    let own = voices.filter(|((staff, _), _)| *staff == lane.staff || Some(*staff) == lane.tab);
    for note in own.flat_map(|(_, events)| events).flat_map(|e| &e.notes) {
        if let (Sound::Pitch(midi), Some((string, fret)), None) =
            (&note.sound, note.marks.place, &note.marks.effects.harmonic)
            && let Ok(open @ 0..=127) = u8::try_from(midi - i32::from(fret) - i32::from(capo))
            && (1..=12).contains(&string)
        {
            *votes
                .entry(string.into())
                .or_default()
                .entry(open)
                .or_default() += 1;
        }
    }
    let lines = staves
        .iter()
        .flatten()
        .filter(|s| s.tab)
        .find_map(|s| s.lines);
    let used = votes.keys().max().copied().unwrap_or(0);
    let mut usual = plan.usual.clone();
    let count = lines.unwrap_or(usual.len()).max(used);
    while usual.len() < count {
        let lowest = usual.first().copied().unwrap_or(40);
        usual.insert(0, lowest.saturating_sub(5));
    }
    let extra = usual.len() - count;
    let mut tuning = usual.split_off(extra);
    for (string, open) in votes {
        let most = open.into_iter().max_by_key(|(_, count)| *count);
        let place = tuning.len().checked_sub(string);
        if let (Some((open, _)), Some(slot)) = (most, place.and_then(|p| tuning.get_mut(p))) {
            *slot = open;
        }
    }
    (tuning, capo)
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chords in the inspector's API: the list of a staff's chords as JSON, and the changes that
//! add, replace and remove chords and put them on beats (`Changes::chord`, `add_chord`,
//! `chord_from_notes`, `set_chord`, `remove_chord`; see [`crate::api`]).

use document::{BeatRef, Document, Op, VoiceRef};
use model::{Chord, ChordDiagram, Finger, Id, NotePitch, Score, Staff};
use serde_json::{Value, json};

use crate::api::{Changes, ChordJson};
use crate::edit::{self, CursorRef, Problem, Selection};
use crate::{Error, MAX_FRET};

/// Chord names stop here.
const MAX_NAME: usize = 40;

fn rejected(problem: Problem) -> Error {
    Error::Rejected(problem, String::new())
}

pub(crate) fn staff_of(score: &Score, id: Id) -> Option<&Staff> {
    score
        .tracks
        .iter()
        .flat_map(|track| &track.staves)
        .find(|staff| staff.id == id)
}

/// The chords of a staff: `[{"id", "name", "showDiagram", "firstFret", "frets": [null|n …],
/// "fingers": [null|1–4, 0 for the thumb …], "barres": [n …]}]`.
pub(crate) fn chords_json(staff: &Staff) -> Value {
    Value::Array(
        staff
            .chords
            .iter()
            .map(|chord| {
                json!({
                    "id": chord.id.to_string(),
                    "name": chord.name,
                    "showDiagram": chord.show_diagram,
                    "firstFret": chord.diagram.first_fret.max(1),
                    "frets": chord.diagram.frets,
                    "fingers": chord.diagram.fingers.iter().map(|f| f.map(Finger::digit)).collect::<Vec<_>>(),
                    "barres": chord.diagram.barres,
                })
            })
            .collect(),
    )
}

/// The chord a request describes, for a staff with `strings` strings (0: not a fretted
/// staff, the frets are taken as they are). `old` is the chord it replaces: its fingers are
/// kept while the strings stay the same, unless the request has fingers.
fn chord_from_json(json: &ChordJson, strings: usize, old: Option<&Chord>) -> Result<Chord, Error> {
    let name: String = json.name.trim().chars().take(MAX_NAME).collect();
    let mut frets = json.frets.clone();
    if strings > 0 {
        frets.resize(strings, None);
    }
    if frets.len() > 32 || frets.iter().flatten().any(|&fret| fret > MAX_FRET) {
        return Err(Error::Request("not a chord diagram".into()));
    }
    let first_fret = json.first_fret.unwrap_or(1).clamp(1, MAX_FRET);
    let barres = match &json.barres {
        Some(barres) => barres.clone(),
        None => {
            let notes: Vec<(u8, u8)> = frets
                .iter()
                .enumerate()
                .filter_map(|(string, fret)| fret.map(|fret| (string as u8, fret)))
                .collect();
            model::diagram_from_notes(frets.len(), &notes).barres
        }
    };
    let fingers = match (&json.fingers, old) {
        (Some(fingers), _) => {
            let mut parsed = Vec::new();
            for finger in fingers.iter().take(frets.len()) {
                parsed.push(match finger {
                    None => None,
                    Some(0) => Some(Finger::Thumb),
                    Some(1) => Some(Finger::Index),
                    Some(2) => Some(Finger::Middle),
                    Some(3) => Some(Finger::Ring),
                    Some(4) => Some(Finger::Pinky),
                    Some(_) => return Err(Error::Request("not a finger".into())),
                });
            }
            parsed
        }
        (None, Some(old)) if old.diagram.frets == frets => old.diagram.fingers.clone(),
        _ => Vec::new(),
    };
    Ok(Chord {
        id: json.id.as_ref().map_or(
            Ok(old.map_or(
                Id {
                    origin: 0,
                    counter: 0,
                },
                |c| c.id,
            )),
            |id| id.id(),
        )?,
        name,
        diagram: ChordDiagram {
            first_fret,
            frets,
            fingers,
            barres,
        },
        show_diagram: json.show_diagram,
    })
}

/// Every beat of a staff (master bars and meter regions) that shows `chord`.
fn beats_with_chord(staff: &Staff, master_bars: &[model::MasterBar], chord: Id) -> Vec<BeatRef> {
    let mut found = Vec::new();
    let mut collect = |bar_id: Id, bar: &model::Bar| {
        for voice in &bar.voices {
            for beat in voice.beats.iter().filter(|b| b.chord == Some(chord)) {
                found.push(BeatRef {
                    voice: VoiceRef {
                        staff: staff.id,
                        bar: bar_id,
                        voice: voice.slot,
                    },
                    beat: beat.id,
                });
            }
        }
    };
    for (bar, master) in staff.bars.iter().zip(master_bars) {
        collect(master.id, bar);
    }
    for local in staff.regions.iter().flat_map(|region| &region.bars) {
        collect(local.id, &local.bar);
    }
    found
}

/// Puts `chord` on a beat (or takes it off), keeping everything else about the beat.
fn set_on_beat(doc: &mut Document, beat: BeatRef, chord: Option<Id>) -> Result<(), Error> {
    let Some(current) = find_beat(doc.score(), beat) else {
        return Ok(());
    };
    let mut properties = current.properties();
    if properties.chord == chord {
        return Ok(());
    }
    properties.chord = chord;
    doc.apply(Op::SetBeatProperties { beat, properties })?;
    Ok(())
}

fn find_beat(score: &Score, target: BeatRef) -> Option<&model::Beat> {
    let staff = staff_of(score, target.voice.staff)?;
    let bar = match score.master_bar_index(target.voice.bar) {
        Some(index) => staff.bars.get(index)?,
        None => {
            &staff
                .regions
                .iter()
                .flat_map(|r| &r.bars)
                .find(|l| l.id == target.voice.bar)?
                .bar
        }
    };
    bar.voices
        .iter()
        .find(|v| v.slot == target.voice.voice)?
        .beats
        .iter()
        .find(|b| b.id == target.beat)
}

fn targets(
    doc: &Document,
    cursor: &CursorRef,
    selection: Option<&Selection>,
) -> Vec<(BeatRef, model::Beat)> {
    edit::target_beats(doc.score(), cursor, selection)
}

/// Whether `changes` has anything to do with chords.
pub(crate) fn wanted(changes: &Changes) -> bool {
    changes.chord.is_some()
        || changes.add_chord.is_some()
        || changes.chord_from_notes == Some(true)
        || changes.set_chord.is_some()
        || changes.remove_chord.is_some()
}

/// Makes the chord changes of a request. Everything that can be refused is checked before
/// the first write; the caller runs this inside an undo group.
pub(crate) fn apply(
    doc: &mut Document,
    cursor: &CursorRef,
    selection: Option<&Selection>,
    changes: &Changes,
) -> Result<(), Error> {
    let score = doc.score();
    let staff = staff_of(score, cursor.staff).ok_or(crate::not_found("staff", cursor.staff))?;
    let strings = staff.tuning.len();
    let staff_id = staff.id;

    // Checks first.
    let set = match &changes.set_chord {
        Some(json) => {
            let id = json
                .id
                .as_ref()
                .ok_or_else(|| Error::Request("a chord to replace needs its id".into()))?
                .id()?;
            let old = staff
                .chords
                .iter()
                .find(|c| c.id == id)
                .ok_or(crate::not_found("chord", id))?;
            Some(chord_from_json(json, strings, Some(old))?)
        }
        None => None,
    };
    let added = match &changes.add_chord {
        Some(add) => Some((chord_from_json(&add.chord, strings, None)?, add.set_on_beat)),
        None => None,
    };
    let removed = match &changes.remove_chord {
        Some(id) => {
            let id = id.id()?;
            if !staff.chords.iter().any(|c| c.id == id) {
                return Err(crate::not_found("chord", id));
            }
            Some(id)
        }
        None => None,
    };
    let chosen = match &changes.chord {
        Some(Some(id)) => {
            let id = id.id()?;
            if !staff.chords.iter().any(|c| c.id == id) {
                return Err(crate::not_found("chord", id));
            }
            Some(Some(id))
        }
        Some(None) => Some(None),
        None => None,
    };
    if (added.as_ref().is_some_and(|a| a.1) || chosen.is_some())
        && targets(doc, cursor, selection).is_empty()
    {
        return Err(rejected(Problem::NothingSelected));
    }
    let from_notes = if changes.chord_from_notes == Some(true) {
        let named: Vec<(BeatRef, (String, ChordDiagram))> = targets(doc, cursor, selection)
            .into_iter()
            .filter(|(target, _)| target.voice.staff == staff_id)
            .filter_map(|(target, beat)| {
                let notes: Vec<(u8, u8)> = beat
                    .notes
                    .iter()
                    .filter_map(|note| match note.pitch {
                        NotePitch::Fretted { string, fret } => Some((string, fret)),
                        _ => None,
                    })
                    .collect();
                (!notes.is_empty()).then(|| {
                    (
                        target,
                        model::chord_from_notes(&staff.tuning, staff.capo_fret, &notes),
                    )
                })
            })
            .collect();
        if named.is_empty() {
            return Err(rejected(Problem::NoNotes));
        }
        Some(named)
    } else {
        None
    };

    // Writes.
    if let Some(chord) = set {
        doc.apply(Op::SetChord {
            staff: staff_id,
            chord,
        })?;
    }
    if let Some((chord, on_beat)) = added {
        let id = doc
            .apply(Op::AddChord {
                staff: staff_id,
                chord,
            })?
            .ok_or_else(|| Error::Request("the chord was not created".into()))?;
        if on_beat {
            for (target, _) in targets(doc, cursor, selection) {
                set_on_beat(doc, target, Some(id))?;
            }
        }
    }
    if let Some(named) = from_notes {
        for (target, (name, diagram)) in named {
            // The same chord again is the same entry of the list.
            let known = staff_of(doc.score(), staff_id).and_then(|s| {
                s.chords
                    .iter()
                    .find(|c| c.name == name && c.diagram == diagram)
                    .map(|c| c.id)
            });
            let id = match known {
                Some(id) => id,
                None => doc
                    .apply(Op::AddChord {
                        staff: staff_id,
                        chord: Chord {
                            id: Id {
                                origin: 0,
                                counter: 0,
                            },
                            name,
                            show_diagram: diagram.has_shape(),
                            diagram,
                        },
                    })?
                    .ok_or_else(|| Error::Request("the chord was not created".into()))?,
            };
            set_on_beat(doc, target, Some(id))?;
        }
    }
    if let Some(chord) = chosen {
        for (target, _) in targets(doc, cursor, selection) {
            // A chord of another staff isn't one of this staff's: leave those beats.
            if target.voice.staff == staff_id {
                set_on_beat(doc, target, chord)?;
            }
        }
    }
    if let Some(id) = removed {
        let score = doc.score();
        let staff = staff_of(score, staff_id).ok_or(crate::not_found("staff", staff_id))?;
        let beats = beats_with_chord(staff, &score.master_bars, id);
        for beat in beats {
            set_on_beat(doc, beat, None)?;
        }
        doc.apply(Op::RemoveChord {
            staff: staff_id,
            chord: id,
        })?;
    }
    Ok(())
}

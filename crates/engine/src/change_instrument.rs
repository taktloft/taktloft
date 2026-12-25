// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Another instrument for a track that exists (#523): the operations that give it the
//! instrument of a catalogue entry (`model::instruments`) and keep its notes.
//!
//! What follows from the entry, as for a new track of it (`crate::tracks::new_track`):
//!
//! - **Staves and clefs.** The staves are the entry's: a second staff is added for a grand
//!   staff, the staves of a grand staff are merged for an instrument with one (where a bar
//!   has no room for them, nothing changes), and every staff gets the entry's clef.
//! - **Strings.** Every instrument but the drums has strings (#553). A staff keeps its tuning
//!   and capo where the old instrument has the same strings by default (a guitar in drop D
//!   stays so as another guitar or a piano); any other gets the entry's tuning. A track
//!   that had no tab shows it now.
//! - **Notes.** They keep their sounding pitch. A fretted target fingers them again on its
//!   strings (`fingering`), by octaves where a pitch is out of reach, and leaves out
//!   notes that find no free string; a pitched target gets the pitches. Drum notes are pieces
//!   of a kit, not pitches: a track with notes can't change between drums and a melodic
//!   instrument ([`Problem::DrumsLocked`]), an empty one can.
//!
//! Everything is the operations of one undo step.

use std::collections::HashMap;

use document::{NewStaff, Op, TrackProperty, VoiceRef};
use model::instruments::StaffSetup;
use model::{Beat, Id, Instrument, InstrumentKind, Notation, Score, Track};

use crate::edit::Problem;
use crate::{Error, tracks};
use fingering::{Refinger, Stats};

/// A bar has at most this many voices.
const VOICES: u8 = 4;

/// Whether any staff of `track` has a note.
fn has_notes(score: &Score, track: &Track) -> bool {
    track.staves.iter().any(|staff| {
        score.staff_timeline(staff).iter().any(|entry| {
            entry
                .bar
                .voices
                .iter()
                .any(|voice| voice.beats.iter().any(|beat| !beat.notes.is_empty()))
        })
    })
}

/// The tuning and capo `staff` has after the change to `setup`; `default` is the tuning the
/// old instrument has by default on that staff.
fn strings_after(old: (&[u8], u8), default: &[u8], setup: &StaffSetup) -> (Vec<u8>, u8) {
    if !setup.tuning.is_empty() && old.0.len() == setup.tuning.len() && default == setup.tuning {
        (old.0.to_vec(), old.1)
    } else {
        (setup.tuning.to_vec(), 0)
    }
}

/// The operations that make track `track` of `score` an `instrument` of the catalogue (an id
/// or an old preset word, see [`tracks::instrument_entry`]) on the SoundFont bank (or drum
/// kit) `bank`, 0 if `None`. Notes that were left out or moved by octaves go into `notices`.
pub fn change_instrument(
    score: &Score,
    track: &Track,
    instrument: &str,
    bank: Option<u8>,
    notices: &mut Vec<(Problem, String)>,
) -> Result<Vec<Op>, Error> {
    let entry = tracks::instrument_entry(instrument)?;
    let bank = bank.unwrap_or(0);
    if bank > 127 {
        return Err(Error::Request(format!("no bank or kit {bank}: 0–127")));
    }
    let old_kind = track.instrument.kind;
    let kind = entry.kind();
    let drums = (
        old_kind == InstrumentKind::Drums,
        kind == InstrumentKind::Drums,
    );
    if drums.0 != drums.1 && has_notes(score, track) {
        return Err(Error::Rejected(Problem::DrumsLocked, String::new()));
    }
    let setups = entry.staves();
    // The strings the old instrument has by default, staff by staff.
    let defaults: &[StaffSetup] = if drums.0 {
        &[]
    } else {
        model::instruments::entries()
            .nth(usize::from(track.instrument.midi_program))
            .map_or(&[], |old| old.staves())
    };
    let mut ops = Vec::new();
    let mut stats = Stats::default();

    // The staves. A grand staff becomes a single one by merging; a pitched track whose
    // staves can't be merged keeps them, one with strings has no use for a staff without.
    let mut merged: HashMap<(Id, u8), Vec<Beat>> = HashMap::new();
    let mut staves = track.staves.len();
    if track.staves.len() > setups.len() {
        match tracks::merge_staves(score, track, &mut stats) {
            Ok(merge) => {
                staves = setups.len();
                for op in merge {
                    match op {
                        Op::SetVoice { voice, beats } => {
                            merged.insert((voice.bar, voice.voice), beats);
                        }
                        other => ops.push(other),
                    }
                }
            }
            Err(Error::Rejected(Problem::CannotMerge, _)) if kind == InstrumentKind::Pitched => {}
            Err(error) => return Err(error),
        }
    }
    for setup in setups.iter().skip(track.staves.len()) {
        ops.push(Op::AddStaff {
            track: track.id,
            staff: NewStaff {
                tuning: setup.tuning.to_vec(),
                capo_fret: 0,
                clef: setup.clef,
            },
        });
    }

    // Strings, clefs and notes of the staves there were (and stay).
    for (index, staff) in track.staves.iter().take(staves).enumerate() {
        let setup = setups.get(index).copied().unwrap_or(StaffSetup {
            clef: staff.bars.first().map_or_else(Default::default, |b| b.clef),
            tuning: &[],
        });
        let default = defaults.get(index).map_or(&[][..], |d| d.tuning);
        let (tuning, capo) = strings_after((&staff.tuning, staff.capo_fret), default, &setup);
        if tuning != staff.tuning {
            ops.push(Op::SetTuning {
                staff: staff.id,
                tuning: tuning.clone(),
            });
        }
        if capo != staff.capo_fret {
            ops.push(Op::SetCapo {
                staff: staff.id,
                fret: capo,
            });
        }
        if staff
            .bars
            .iter()
            .any(|bar| bar.bar_clef() != setup.clef.into())
        {
            ops.push(Op::SetClef {
                staff: staff.id,
                clef: setup.clef,
            });
        }
        // The notes: untouched where the strings are the same (or nobody has any), else
        // fingered anew.
        let same_strings = old_kind == kind && tuning == staff.tuning && capo == staff.capo_fret;
        let melodic = !drums.0 && !drums.1;
        let convert = melodic
            && (kind == InstrumentKind::Fretted && !same_strings
                || old_kind == InstrumentKind::Fretted && kind == InstrumentKind::Pitched);
        let first = index == 0;
        if !convert && !(first && !merged.is_empty()) {
            continue;
        }
        let mut refinger = Refinger::new(&staff.tuning, staff.capo_fret, kind, &tuning, capo, 0);
        for slot in 0..VOICES {
            refinger.start_voice();
            for entry in score.staff_timeline(staff) {
                let original = entry.bar.voices.iter().find(|v| v.slot == slot);
                let taken = first.then(|| merged.remove(&(entry.id, slot))).flatten();
                let Some(mut beats) = taken.clone().or_else(|| original.map(|v| v.beats.clone()))
                else {
                    continue;
                };
                if convert {
                    for beat in &mut beats {
                        refinger.beat(beat, &mut stats);
                    }
                }
                if taken.is_some() || original.is_none_or(|v| v.beats != beats) {
                    ops.push(Op::SetVoice {
                        voice: VoiceRef {
                            staff: staff.id,
                            bar: entry.id,
                            voice: slot,
                        },
                        beats,
                    });
                }
            }
        }
    }
    crate::edit::fingering_notices(&stats, notices);

    // A track that had no tab shows it: without it, its notes can't be entered (#553).
    let had_strings = old_kind == InstrumentKind::Fretted
        && track.staves.first().is_some_and(|s| !s.tuning.is_empty());
    if kind == InstrumentKind::Fretted && !had_strings && !track.notation.tab {
        ops.push(Op::SetTrackProperty {
            track: track.id,
            property: TrackProperty::Notation(Notation {
                tab: true,
                ..track.notation
            }),
        });
    }

    // The instrument itself. Drum notes refer to the kit's pieces: a drum track stays on the
    // kit it has. The guitar's pickup stays for a guitar that is another one.
    let current = &track.instrument;
    ops.push(Op::SetTrackProperty {
        track: track.id,
        property: TrackProperty::Instrument(Instrument {
            midi_bank: bank,
            drum_pieces: if drums.0 && drums.1 {
                current.drum_pieces.clone()
            } else {
                entry.instrument().drum_pieces
            },
            pickup: if old_kind == InstrumentKind::Fretted && kind == InstrumentKind::Fretted {
                current.pickup
            } else {
                None
            },
            ..entry.instrument()
        }),
    });
    // The lanes of a drum grid belong to the kit.
    if drums.0 != drums.1 && track.drum_lanes.is_some() {
        ops.push(Op::SetTrackProperty {
            track: track.id,
            property: TrackProperty::DrumLanes(None),
        });
    }
    Ok(ops)
}

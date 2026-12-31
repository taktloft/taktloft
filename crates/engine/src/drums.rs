// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The drum grid's API: a drum track's hits on a grid of steps (read), and one hit set or
//! cleared (write, with the velocity). The grid writes fine-grained operations, not whole
//! voices, so a bandmate's edits elsewhere in the same bar survive a merge.

mod carry;
mod cells;
pub(crate) mod fill;
mod grid;
mod triplets;

pub(crate) use cells::add_to_kit;

use model::{
    Beat, BeatProperties, DrumGroup, DrumLane, Duration, Dynamic, Id, Note, NoteEffects, NotePitch,
    Score, Tuplet, articulation,
};
use timing::Rational;

use crate::api::{DrumLaneJson, LaneJson, SectionList, SectionSpan};
use crate::{Engine, Error};

/// Checks the drum grid's lanes of a track with kit `kit`: every piece in the kit, every sound
/// in the General MIDI kit and not in `kit`, none twice.
pub(crate) fn parse_lanes(
    kit: &[model::DrumPiece],
    lanes: &[DrumLaneJson],
) -> Result<Vec<DrumLane>, Error> {
    let mut out = Vec::with_capacity(lanes.len());
    for lane in lanes {
        let parsed = match (lane.piece, lane.midi) {
            (Some(piece), None) if usize::from(piece) < kit.len() => DrumLane::Piece(piece),
            (None, Some(midi))
                if model::drums::gm_piece_for(midi).is_some()
                    && !kit.iter().any(|p| p.midi_note == midi) =>
            {
                DrumLane::Sound(midi)
            }
            _ => return Err(Error::Request("no such drum sound for a lane".into())),
        };
        if out.contains(&parsed) {
            return Err(Error::Request("a drum sound has one lane".into()));
        }
        out.push(parsed);
    }
    Ok(out)
}

/// Checks the names of collapsed drum groups (issue #338): each a group, each once (in order).
pub(crate) fn parse_groups(names: &[String]) -> Result<Vec<DrumGroup>, Error> {
    let mut out = Vec::with_capacity(names.len());
    for name in names {
        let group = DrumGroup::from_name(name)
            .ok_or_else(|| Error::Request(format!("no drum group {name:?}")))?;
        if !out.contains(&group) {
            out.push(group);
        }
    }
    Ok(out)
}

fn lane_json(lane: DrumLane) -> LaneJson {
    match lane {
        DrumLane::Piece(piece) => LaneJson::Piece { piece },
        DrumLane::Sound(midi) => LaneJson::Sound { midi },
    }
}

fn step_of(step: [u32; 2]) -> Result<Rational, Error> {
    if step[0] == 0 || step[1] == 0 {
        return Err(Error::Request("a grid step needs a size".into()));
    }
    Ok(Rational::new(i64::from(step[0]), i64::from(step[1])))
}

/// `a / b` as a whole number, if it is one.
fn quotient(a: Rational, b: Rational) -> Option<i64> {
    let (num, den) = (a.num() * b.den(), a.den() * b.num());
    (den != 0 && num % den == 0).then_some(num / den)
}

fn drum_staff(score: &Score, track: Id) -> Result<&model::Staff, Error> {
    let track = score
        .tracks
        .iter()
        .find(|t| t.id == track)
        .ok_or(crate::not_found("track", track))?;
    track
        .staves
        .first()
        .ok_or_else(|| Error::Request("the track has no staff".into()))
}

/// The beats of a voice of a bar, with their onsets in the bar.
fn voice_beats(bar: &model::Bar, voice: u8) -> Vec<(Rational, Beat)> {
    let mut at = Rational::ZERO;
    bar.voices
        .iter()
        .find(|v| v.slot == voice)
        .map(|v| {
            v.beats
                .iter()
                .map(|beat| {
                    let onset = at;
                    at += beat.bar_fill();
                    (onset, beat.clone())
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The voice slots a bar has, in order.
fn voice_slots(bar: &model::Bar) -> Vec<u8> {
    let mut slots: Vec<u8> = bar.voices.iter().map(|v| v.slot).collect();
    slots.sort_unstable();
    slots.dedup();
    slots
}

/// The voice that holds a hit of `piece` at `at` (issue #312: the grid shows every voice):
/// `wanted` if it does, else the first.
fn voice_with_hit(bar: &model::Bar, piece: u16, at: Rational, wanted: Option<u8>) -> Option<u8> {
    let holds = |slot: u8| {
        voice_beats(bar, slot).iter().any(|(onset, b)| {
            *onset == at
                && b.grace.is_none()
                && b.notes
                    .iter()
                    .any(|n| matches!(n.pitch, NotePitch::Drum { piece: p } if p == piece))
        })
    };
    wanted
        .into_iter()
        .chain(voice_slots(bar))
        .find(|&slot| holds(slot))
}

/// General MIDI sounds played with the feet: the kicks and the pedal hi-hat.
fn is_foot(midi: u8) -> bool {
    matches!(midi, 35 | 36 | 44)
}

/// Where new hits go (issue #312): a sound goes into the voice the track already uses most
/// for it; a sound the track doesn't use yet goes where the track puts most of the sounds of
/// its kind (feet: kicks and pedal hi-hat; hands: the rest), and in an empty track feet go
/// into voice 2, hands into voice 1.
struct VoiceChoice {
    /// Notes per (piece, slot).
    pieces: Vec<((u16, u8), usize)>,
    /// Notes per (foot, slot).
    kinds: Vec<((bool, u8), usize)>,
}

impl VoiceChoice {
    fn of(score: &Score, staff: &model::Staff, kit: &[model::DrumPiece]) -> Self {
        let mut pieces: Vec<((u16, u8), usize)> = Vec::new();
        let mut kinds: Vec<((bool, u8), usize)> = Vec::new();
        fn bump<K: PartialEq>(list: &mut Vec<(K, usize)>, key: K) {
            match list.iter_mut().find(|(k, _)| *k == key) {
                Some((_, n)) => *n += 1,
                None => list.push((key, 1)),
            }
        }
        for entry in score.staff_timeline(staff) {
            for voice in &entry.bar.voices {
                for beat in &voice.beats {
                    for note in &beat.notes {
                        if let NotePitch::Drum { piece } = note.pitch {
                            bump(&mut pieces, (piece, voice.slot));
                            let foot = kit
                                .get(usize::from(piece))
                                .is_some_and(|p| is_foot(p.midi_note));
                            bump(&mut kinds, (foot, voice.slot));
                        }
                    }
                }
            }
        }
        VoiceChoice { pieces, kinds }
    }

    /// The voice for a new hit of `piece` (a General MIDI sound `midi`).
    fn voice_for(&self, piece: Option<u16>, midi: u8) -> u8 {
        fn most<K: PartialEq + Copy>(list: &[((K, u8), usize)], key: K) -> Option<u8> {
            list.iter()
                .filter(|((k, _), _)| *k == key)
                // The most notes; on a tie the lower voice.
                .max_by(|((_, a), n), ((_, b), m)| n.cmp(m).then(b.cmp(a)))
                .map(|((_, slot), _)| *slot)
        }
        let foot = is_foot(midi);
        piece
            .and_then(|p| most(&self.pieces, p))
            .or_else(|| most(&self.kinds, foot))
            .unwrap_or(if foot { 1 } else { 0 })
    }
}

fn velocity(beat: &Beat, note: &Note) -> Dynamic {
    note.effects.dynamic.unwrap_or(beat.dynamic)
}

/// Writes `length` as durations, with a triplet if the plain notes can't (so a triplet grid
/// works in a bar that has no triplets yet).
fn decompose(length: Rational, prefer: Option<Tuplet>) -> Option<Vec<Duration>> {
    let triplet = Some(Tuplet::new(3, 2));
    let order = if prefer.is_some() {
        [prefer, None, triplet]
    } else {
        [None, triplet, None]
    };
    order
        .into_iter()
        .find_map(|tuplet| Duration::decompose(length, tuplet))
}

fn rest_beat(duration: Duration) -> Beat {
    Beat::rest(
        Id {
            origin: 0,
            counter: 0,
        },
        BeatProperties {
            duration,
            grace: None,
            dynamic: Dynamic::MF,
            stroke: None,
            marks: model::BeatMarks::default(),
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
        },
    )
}

fn hit_beat(duration: Duration, piece: u16, effects: NoteEffects) -> Beat {
    let mut beat = rest_beat(duration);
    beat.notes.push(Note {
        id: Id {
            origin: 0,
            counter: 0,
        },
        pitch: NotePitch::Drum { piece },
        tied: false,
        effects,
    });
    beat
}

/// A hit as the grid writes it.
#[derive(Clone, Copy)]
pub(super) struct Hit {
    dynamic: Dynamic,
    accent: bool,
    ghost: bool,
}

impl Hit {
    fn of(set: &crate::api::HitSet) -> Result<Self, Error> {
        Ok(Self {
            dynamic: crate::api::parse_dynamic(&set.dynamic)?,
            accent: set.accent,
            ghost: set.ghost,
        })
    }

    /// The effects of a new note.
    fn effects(self) -> NoteEffects {
        self.onto(&NoteEffects::default())
    }

    /// The effects of the note `old` once it is this hit: what the grid doesn't show stays.
    fn onto(self, old: &NoteEffects) -> NoteEffects {
        let accents = articulation::ACCENT | articulation::HEAVY_ACCENT;
        // A heavy accent that stays an accent stays heavy.
        let accent = match (self.accent, old.accent_flags & accents) {
            (false, _) => 0,
            (true, 0) => articulation::ACCENT,
            (true, was) => was,
        };
        NoteEffects {
            dynamic: Some(self.dynamic),
            accent_flags: (old.accent_flags & !accents) | accent,
            ghost: self.ghost,
            ..old.clone()
        }
    }
}

impl Engine {
    /// The sections of the song as JSON (for the arranger): `{"sections": [{"id", "letter",
    /// "name", "firstBar", "bars"}]}`; a section runs to the next one, or the song's end.
    pub fn sections(&self) -> String {
        let score = self.document.score();
        let sections = score
            .sections
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let end = score
                    .sections
                    .get(k + 1)
                    .map_or(score.master_bars.len(), |n| n.first_bar);
                SectionSpan {
                    id: s.id.to_string(),
                    letter: s.letter.clone(),
                    name: s.name.clone(),
                    first_bar: s.first_bar,
                    bars: end.saturating_sub(s.first_bar),
                }
            })
            .collect();
        crate::to_json(&SectionList { sections })
    }
}

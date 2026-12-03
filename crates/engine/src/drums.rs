// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The drum grid's API: a drum track's hits on a grid of steps (read), and one hit set or
//! cleared (write, with the velocity). The grid writes fine-grained operations, not whole
//! voices, so a bandmate's edits elsewhere in the same bar survive a merge.

mod triplets;

use std::time::Instant;

use document::{BeatRef, NoteRef, Op, TrackProperty, VoiceRef};
use model::{
    Beat, BeatProperties, DrumGroup, DrumLane, DrumLanes, Duration, Dynamic, Id, Note, NoteEffects,
    NotePitch, Score, Tuplet, articulation,
};
use serde_json::{Value, json};
use timing::Rational;

use crate::api::{
    DrumGridRequest, DrumGridSet, DrumGridWrite, DrumLaneJson, dynamic_name, parse, parse_dynamic,
};
use crate::edit::Problem;
use crate::protocol::Extras;
use crate::{Engine, Error, micros};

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

fn lane_json(lane: DrumLane) -> Value {
    match lane {
        DrumLane::Piece(piece) => json!({ "piece": piece }),
        DrumLane::Sound(midi) => json!({ "midi": midi }),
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

/// The voice that holds a hit of `piece` at `at` (issue #312: the grid shows every voice).
fn voice_with_hit(bar: &model::Bar, piece: u16, at: Rational) -> Option<u8> {
    voice_slots(bar).into_iter().find(|&slot| {
        voice_beats(bar, slot).iter().any(|(onset, b)| {
            *onset == at
                && b.grace.is_none()
                && b.notes
                    .iter()
                    .any(|n| matches!(n.pitch, NotePitch::Drum { piece: p } if p == piece))
        })
    })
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
    let triplet = Some(Tuplet {
        actual: 3,
        normal: 2,
    });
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

fn hit_effects(dynamic: Dynamic, accent: bool) -> NoteEffects {
    NoteEffects {
        dynamic: Some(dynamic),
        accent_flags: if accent { articulation::ACCENT } else { 0 },
        ..NoteEffects::default()
    }
}

impl Engine {
    /// The hits of a drum track on a grid, for the bars `first_bar` to `first_bar + bars`:
    /// `{"pieces": […], "more": […], "lanes": […] | null, "bars": [{"id", "index", "steps",
    /// "timeSignature", "division"}], "beats": [{"bar", "id", "start", "end"}], "hits": [{"bar",
    /// "at", "step", "piece", "dynamic", "accent", "note"}], "offGrid": n}` (`bar` counts from
    /// the first bar of the request). A bar's `division` says what each of its beats (quarter
    /// notes) holds: 0 nothing off the beat, 1 straight notes, 3 or 6 a triplet (issue #338);
    /// empty for bars in eighths (6/8 …). A hit's `at` is where it is in its bar, in whole notes
    /// (`[1, 12]`); `step` only where that is on a step.
    /// `beats` are the voice's beats with where they start and end, in steps (the grid puts the
    /// score's cursor on them); `more` are the sounds of the General MIDI kit the track's kit
    /// lacks (`{"name", "midi", "line"}`); `lanes` the lanes saved with the track, in order
    /// (`{"piece"}` or `{"midi"}`), or null for the default. Notes of tuplets other than
    /// triplets (5, 7 …) are counted in `offGrid`, not listed.
    pub fn drum_grid(&self, request: &str) -> Result<String, Error> {
        let request: DrumGridRequest = parse(request)?;
        let step = step_of(request.step)?;
        let score = self.document.score();
        let track_id = request.track.id()?;
        let staff = drum_staff(score, track_id)?;
        let track = score
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(crate::not_found("track", track_id))?;
        let mut bars = Vec::new();
        let mut hits = Vec::new();
        let mut beat_list = Vec::new();
        let mut off_grid = 0usize;
        let last = (request.first_bar + request.bars).min(score.master_bars.len());
        // The bars the staff has: master bars, and its own bars inside a meter region.
        let starts = score.master_bar_starts();
        let timeline = score.staff_timeline(staff);
        for entry in &timeline {
            let index = starts
                .partition_point(|&s| s <= entry.start)
                .saturating_sub(1);
            if index < request.first_bar || index >= last {
                continue;
            }
            let length = entry.time_signature.bar_length();
            let k = bars.len();
            bars.push(json!({
                "id": entry.id.to_string(),
                "index": index,
                "steps": quotient(length, step).unwrap_or_else(|| {
                    (length.num() * step.den()) / (length.den() * step.num())
                }),
                "timeSignature": [entry.time_signature.numerator, entry.time_signature.denominator],
                "local": entry.region.is_some(),
                "division": triplets::divisions(entry.bar, &entry.time_signature),
            }));
            for (slot, (onset, beat)) in voice_slots(entry.bar).into_iter().flat_map(|slot| {
                voice_beats(entry.bar, slot)
                    .into_iter()
                    .map(move |b| (slot, b))
            }) {
                if beat.grace.is_some() {
                    continue;
                }
                let steps = |at: Rational| {
                    at.num() as f64 * step.den() as f64 / (at.den() as f64 * step.num() as f64)
                };
                beat_list.push(json!({
                    "bar": k,
                    "voice": slot,
                    "id": beat.id.to_string(),
                    "start": steps(onset),
                    "end": steps(onset + beat.bar_fill()),
                }));
                for note in &beat.notes {
                    let NotePitch::Drum { piece } = note.pitch else {
                        continue;
                    };
                    if !triplets::on_grid(onset, beat.duration.tuplet) {
                        off_grid += 1;
                        continue;
                    }
                    let mut hit = json!({
                        "bar": k,
                        "at": [onset.num(), onset.den()],
                        "piece": piece,
                        "voice": slot,
                        "dynamic": dynamic_name(velocity(&beat, note)),
                        "accent": note.effects.accent_flags
                            & (articulation::ACCENT | articulation::HEAVY_ACCENT) != 0,
                        "note": note.id.to_string(),
                    });
                    if let Some(at) = quotient(onset, step) {
                        hit["step"] = json!(at);
                    }
                    hits.push(hit);
                }
            }
        }
        let pieces: Vec<Value> = track
            .instrument
            .drum_pieces
            .iter()
            .enumerate()
            .map(|(k, p)| {
                json!({
                    "index": k,
                    "name": p.name,
                    "midi": p.midi_note,
                    "line": p.staff_line,
                    "group": DrumGroup::of(p.midi_note, &p.name).name(),
                })
            })
            .collect();
        let more: Vec<Value> = model::drums::gm_kit()
            .into_iter()
            .filter(|gm| {
                !track
                    .instrument
                    .drum_pieces
                    .iter()
                    .any(|p| p.midi_note == gm.midi_note)
            })
            .map(|p| {
                json!({
                    "name": p.name,
                    "midi": p.midi_note,
                    "line": p.staff_line,
                    "group": DrumGroup::of(p.midi_note, &p.name).name(),
                })
            })
            .collect();
        let lanes = track.drum_lanes.as_ref().map(|lanes| {
            lanes
                .lanes
                .iter()
                .copied()
                .map(lane_json)
                .collect::<Vec<_>>()
        });
        let collapsed: Vec<&str> = track
            .drum_lanes
            .as_ref()
            .map(|lanes| lanes.collapsed.iter().map(|g| g.name()).collect())
            .unwrap_or_default();
        Ok(json!({
            "pieces": pieces,
            "more": more,
            "lanes": lanes,
            "collapsed": collapsed,
            "bars": bars,
            "beats": beat_list,
            "hits": hits,
            "offGrid": off_grid,
        })
        .to_string())
    }

    /// Sets (with its velocity) or clears one hit of the grid and answers with the update.
    pub fn drum_grid_set(&mut self, request: &str) -> Result<Vec<u8>, Error> {
        let started = Instant::now();
        let request: DrumGridSet = parse(request)?;
        let step = step_of(request.step)?;
        let hit = request
            .hit
            .as_ref()
            .map(|h| parse_dynamic(&h.dynamic).map(|d| (d, h.accent)))
            .transpose()?;
        let track_id = request.track.id()?;
        let bar_id = request.bar.id()?;
        let score = self.document.score();
        let staff = drum_staff(score, track_id)?;
        let staff_id = staff.id;
        // A master bar, or a local bar of the staff's own meter.
        let entry = score
            .staff_timeline(staff)
            .into_iter()
            .find(|entry| entry.id == bar_id)
            .ok_or(crate::not_found("bar", bar_id))?;
        let length = entry.time_signature.bar_length();
        let pulse = pulse_of(&entry.time_signature);
        let at = Rational::new(i64::from(request.index), 1) * step;
        if at >= length {
            return Err(Error::Request("that step is outside the bar".into()));
        }
        let kit = &score
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(crate::not_found("track", track_id))?
            .instrument
            .drum_pieces;
        // The voice that has the hit, else the one new hits of the sound go into (#312).
        let slot = match request.add_piece {
            Some(midi) => VoiceChoice::of(score, staff, kit).voice_for(None, midi),
            None => voice_with_hit(entry.bar, request.piece, at).unwrap_or_else(|| {
                let midi = kit
                    .get(usize::from(request.piece))
                    .map_or(0, |p| p.midi_note);
                VoiceChoice::of(score, staff, kit).voice_for(Some(request.piece), midi)
            }),
        };
        let beats = voice_beats(entry.bar, slot);
        let voice = VoiceRef {
            staff: staff_id,
            bar: bar_id,
            voice: slot,
        };
        // A sound the kit lacks joins it, in the same undo step as the hit.
        let added = match request.add_piece {
            None => None,
            Some(midi) => {
                let gm = model::drums::gm_piece_for(midi)
                    .map(|k| model::drums::gm_kit().swap_remove(k))
                    .ok_or_else(|| {
                        Error::Request("no such sound in the General MIDI kit".into())
                    })?;
                if hit.is_none() {
                    // Nothing to clear on a sound the kit doesn't have.
                    return Err(Error::Request("a new sound needs a hit".into()));
                }
                let mut instrument = score
                    .tracks
                    .iter()
                    .find(|t| t.id == track_id)
                    .ok_or(crate::not_found("track", track_id))?
                    .instrument
                    .clone();
                let index = instrument.drum_pieces.len();
                instrument.drum_pieces.push(gm);
                // A saved lane for the sound becomes the kit piece's lane.
                let lanes = score
                    .tracks
                    .iter()
                    .find(|t| t.id == track_id)
                    .and_then(|t| t.drum_lanes.clone())
                    .map(|lanes| sound_becomes_piece(lanes, midi, index as u16));
                Some((instrument, index, lanes))
            }
        };
        let piece = added.as_ref().map_or(request.piece, |(_, k, _)| *k as u16);
        let triplet_beats = triplets::has_beats(&entry.time_signature);
        let span = request.span.map(step_of).transpose()?;
        // A refusal comes before any write: the group stays empty.
        let mut refused = None;
        let result = self.document.group(|doc| {
            // The hit first: a refusal comes before any write, so the kit stays as it was.
            let written = match span {
                Some(span) if hit.is_none() => {
                    clear_span(doc, track_id, bar_id, (at, span), step, request.piece)
                }
                _ => write_cell(
                    doc,
                    voice,
                    &beats,
                    at,
                    step,
                    (length, pulse),
                    piece,
                    hit,
                    triplet_beats,
                ),
            };
            match written {
                Ok(()) => {
                    if let Some((instrument, _, lanes)) = &added {
                        doc.apply(Op::SetTrackProperty {
                            track: track_id,
                            property: TrackProperty::Instrument(instrument.clone()),
                        })?;
                        if lanes.is_some() {
                            doc.apply(Op::SetTrackProperty {
                                track: track_id,
                                property: TrackProperty::DrumLanes(lanes.clone()),
                            })?;
                        }
                    }
                    Ok(())
                }
                Err(Error::Document(error)) => Err(error),
                Err(other) => {
                    refused = Some(other);
                    Ok(())
                }
            }
        });
        let operation = micros(started);
        let layout_started = Instant::now();
        let (flags, columns) = self.relayout();
        let layout_time = micros(layout_started);
        if let Some(error) = refused {
            return Err(error);
        }
        result?;
        Ok(self.encode(
            flags,
            &columns,
            operation,
            layout_time,
            started,
            Extras::default(),
        ))
    }
}

impl Engine {
    /// Sets or clears several hits of the grid as one undo step (a paste, a cut, Delete) and
    /// answers with the update. A hit that can't be written (a step outside its bar, a beat
    /// that can't be split there) is left out; the others are written. Sounds the kit lacks
    /// (`addPiece`) join it once, with their first hit.
    pub fn drum_grid_write(&mut self, request: &str) -> Result<Vec<u8>, Error> {
        let started = Instant::now();
        let request: DrumGridWrite = parse(request)?;
        let step = step_of(request.step)?;
        let track_id = request.track.id()?;
        drum_staff(self.document.score(), track_id)?;
        let mut writes = Vec::with_capacity(request.hits.len());
        for item in &request.hits {
            let hit = item
                .hit
                .as_ref()
                .map(|h| parse_dynamic(&h.dynamic).map(|d| (d, h.accent)))
                .transpose()?;
            let own = item.step.map(step_of).transpose()?.unwrap_or(step);
            let span = item.span.map(step_of).transpose()?;
            writes.push((
                item.bar.id()?,
                item.index,
                item.piece,
                hit,
                item.add_piece,
                own,
                span,
            ));
        }
        // Beats divided anew (issue #338, point 8): checked on the song before anything is
        // written, so a refusal changes nothing.
        let mut divisions = Vec::with_capacity(request.beats.len());
        {
            let score = self.document.score();
            let staff = drum_staff(score, track_id)?;
            let timeline = score.staff_timeline(staff);
            for item in &request.beats {
                let bar_id = item.bar.id()?;
                let entry = timeline
                    .iter()
                    .find(|entry| entry.id == bar_id)
                    .ok_or(crate::not_found("bar", bar_id))?;
                let start = Rational::new(i64::from(item.beat), 4);
                if !triplets::has_beats(&entry.time_signature)
                    || start >= entry.time_signature.bar_length()
                {
                    return Err(Error::Request("that bar has no such beat".into()));
                }
                let straight = step_of(item.straight)?;
                triplets::plan_divide(entry.bar, start, item.division, straight)?;
                divisions.push((bar_id, start, item.division, straight));
            }
        }
        // Where new hits go is decided on the song before this write (#312).
        let choice = {
            let score = self.document.score();
            let staff = drum_staff(score, track_id)?;
            let kit = score
                .tracks
                .iter()
                .find(|t| t.id == track_id)
                .map_or(&[][..], |t| &t.instrument.drum_pieces[..]);
            VoiceChoice::of(score, staff, kit)
        };
        let result = self.document.group(|doc| {
            for &(bar_id, start, division, straight) in &divisions {
                divide_beat(doc, track_id, bar_id, start, division, straight)?;
            }
            // The kit piece each new sound got in this write.
            let mut added: Vec<(u8, u16)> = Vec::new();
            for &(bar_id, index, piece, hit, add_piece, step, span) in &writes {
                let score = doc.score();
                let Ok(staff) = drum_staff(score, track_id) else {
                    continue;
                };
                let staff_id = staff.id;
                let Some(entry) = score
                    .staff_timeline(staff)
                    .into_iter()
                    .find(|entry| entry.id == bar_id)
                else {
                    continue;
                };
                let length = entry.time_signature.bar_length();
                let pulse = pulse_of(&entry.time_signature);
                let at = Rational::new(i64::from(index), 1) * step;
                if at >= length {
                    continue;
                }
                let Some(track) = score.tracks.iter().find(|t| t.id == track_id) else {
                    continue;
                };
                let kit = &track.instrument.drum_pieces;
                // A new sound: its piece if this write added it already, else the next index.
                let mut new_sound = None;
                let piece = match add_piece {
                    None => piece,
                    Some(midi) => match added.iter().find(|(m, _)| *m == midi) {
                        Some(&(_, k)) => k,
                        None => {
                            if hit.is_none() || model::drums::gm_piece_for(midi).is_none() {
                                continue;
                            }
                            let k = kit.len() as u16;
                            new_sound = Some((midi, k));
                            k
                        }
                    },
                };
                let slot = match (new_sound, add_piece) {
                    (Some((midi, _)), _) => choice.voice_for(None, midi),
                    (None, Some(midi)) => voice_with_hit(entry.bar, piece, at)
                        .unwrap_or_else(|| choice.voice_for(None, midi)),
                    (None, None) => voice_with_hit(entry.bar, piece, at).unwrap_or_else(|| {
                        let midi = kit.get(usize::from(piece)).map_or(0, |p| p.midi_note);
                        choice.voice_for(Some(piece), midi)
                    }),
                };
                let beats = voice_beats(entry.bar, slot);
                let voice = VoiceRef {
                    staff: staff_id,
                    bar: bar_id,
                    voice: slot,
                };
                let triplet_beats = triplets::has_beats(&entry.time_signature);
                let written = match span {
                    Some(span) if hit.is_none() => {
                        clear_span(doc, track_id, bar_id, (at, span), step, piece)
                    }
                    _ => write_cell(
                        doc,
                        voice,
                        &beats,
                        at,
                        step,
                        (length, pulse),
                        piece,
                        hit,
                        triplet_beats,
                    ),
                };
                match written {
                    Ok(()) => {}
                    Err(Error::Document(error)) => return Err(error),
                    Err(_) => continue,
                }
                if let Some((midi, k)) = new_sound {
                    add_sound(doc, track_id, midi, k)?;
                    added.push((midi, k));
                }
            }
            Ok(())
        });
        let operation = micros(started);
        let layout_started = Instant::now();
        let (flags, columns) = self.relayout();
        let layout_time = micros(layout_started);
        result?;
        Ok(self.encode(
            flags,
            &columns,
            operation,
            layout_time,
            started,
            Extras::default(),
        ))
    }
}

/// Writes a hit (or clears it) on a cell: in a triplet beat as a triplet group (issue #338,
/// point 8), else as [`write_hit`] does. A hit set on a cell of a triplet step (1/12, 1/24)
/// is in a triplet beat; a hit cleared from a triplet group leaves the rest of the group.
#[allow(clippy::too_many_arguments)]
fn write_cell(
    doc: &mut document::Document,
    voice: VoiceRef,
    beats: &[(Rational, Beat)],
    at: Rational,
    step: Rational,
    bar: (Rational, Rational),
    piece: u16,
    hit: Option<(Dynamic, bool)>,
    triplet_beats: bool,
) -> Result<(), Error> {
    if triplet_beats {
        if hit.is_none() {
            // A hit is cleared as its voice has it: from a triplet group, or straight.
            if let Some(unit) = triplets::unit_of(beats, triplets::beat_start(at)) {
                return triplets::write_triplet_hit(doc, voice, beats, at, unit, bar, piece, None);
            }
        } else if triplets::is_triplet_step(step) {
            return triplets::write_triplet_hit(doc, voice, beats, at, step, bar, piece, hit);
        }
    }
    write_hit(doc, voice, beats, at, step, bar, piece, hit)
}

/// Clears every hit of `piece` from `at` for `span`, in every voice of the bar (a tile over
/// several notes, issue #338): each as a hit cleared on its own.
fn clear_span(
    doc: &mut document::Document,
    track: Id,
    bar_id: Id,
    (at, span): (Rational, Rational),
    step: Rational,
    piece: u16,
) -> Result<(), Error> {
    for _ in 0..512 {
        let score = doc.score();
        let staff = drum_staff(score, track)?;
        let staff_id = staff.id;
        let Some(entry) = score
            .staff_timeline(staff)
            .into_iter()
            .find(|entry| entry.id == bar_id)
        else {
            return Ok(());
        };
        let length = entry.time_signature.bar_length();
        let pulse = pulse_of(&entry.time_signature);
        let triplet_beats = triplets::has_beats(&entry.time_signature);
        let found = voice_slots(entry.bar).into_iter().find_map(|slot| {
            let beats = voice_beats(entry.bar, slot);
            let onset = beats.iter().find_map(|(o, b)| {
                (b.grace.is_none()
                    && *o >= at
                    && *o < at + span
                    && b.notes
                        .iter()
                        .any(|n| matches!(n.pitch, NotePitch::Drum { piece: p } if p == piece)))
                .then_some(*o)
            })?;
            Some((slot, beats, onset))
        });
        let Some((slot, beats, onset)) = found else {
            return Ok(());
        };
        let voice = VoiceRef {
            staff: staff_id,
            bar: bar_id,
            voice: slot,
        };
        write_cell(
            doc,
            voice,
            &beats,
            onset,
            step,
            (length, pulse),
            piece,
            None,
            triplet_beats,
        )?;
    }
    Ok(())
}

/// Divides a beat of a bar anew (issue #338, point 8): every voice's hits in it go to the
/// nearest new cell, written as a triplet group or straight. Checked before (a refusal there
/// writes nothing); a voice that can't be cut here after all is left as it is.
fn divide_beat(
    doc: &mut document::Document,
    track: Id,
    bar_id: Id,
    start: Rational,
    division: u8,
    straight: Rational,
) -> Result<(), document::Error> {
    let score = doc.score();
    let Ok(staff) = drum_staff(score, track) else {
        return Ok(());
    };
    let staff_id = staff.id;
    let Some(entry) = score
        .staff_timeline(staff)
        .into_iter()
        .find(|entry| entry.id == bar_id)
    else {
        return Ok(());
    };
    let length = entry.time_signature.bar_length();
    let pulse = pulse_of(&entry.time_signature);
    let Ok(plans) = triplets::plan_divide(entry.bar, start, division, straight) else {
        return Ok(());
    };
    let bar = entry.bar.clone();
    for plan in plans {
        let beats = voice_beats(&bar, plan.slot);
        let voice = VoiceRef {
            staff: staff_id,
            bar: bar_id,
            voice: plan.slot,
        };
        match triplets::rewrite_beat(
            doc,
            voice,
            &beats,
            start,
            &plan.hits,
            plan.mode,
            (length, pulse),
        ) {
            Ok(()) | Err(Error::Rejected(..) | Error::Request(_)) => {}
            Err(Error::Document(error)) => return Err(error),
            Err(_) => {}
        }
    }
    Ok(())
}

/// A saved lane for the General MIDI sound `midi` becomes the lane of kit piece `index`.
fn sound_becomes_piece(mut lanes: DrumLanes, midi: u8, index: u16) -> DrumLanes {
    for lane in &mut lanes.lanes {
        if *lane == DrumLane::Sound(midi) {
            *lane = DrumLane::Piece(index);
        }
    }
    lanes
}

/// Adds the General MIDI sound `midi` to a track's kit as piece `index` (its next one), and
/// turns a saved lane for the sound into the piece's lane.
fn add_sound(
    doc: &mut document::Document,
    track_id: model::Id,
    midi: u8,
    index: u16,
) -> Result<(), document::Error> {
    let Some(track) = doc.score().tracks.iter().find(|t| t.id == track_id) else {
        return Ok(());
    };
    let Some(gm) = model::drums::gm_piece_for(midi).map(|k| model::drums::gm_kit().swap_remove(k))
    else {
        return Ok(());
    };
    let mut instrument = track.instrument.clone();
    instrument.drum_pieces.push(gm);
    let lanes = track
        .drum_lanes
        .clone()
        .map(|lanes| sound_becomes_piece(lanes, midi, index));
    doc.apply(Op::SetTrackProperty {
        track: track_id,
        property: TrackProperty::Instrument(instrument),
    })?;
    if lanes.is_some() {
        doc.apply(Op::SetTrackProperty {
            track: track_id,
            property: TrackProperty::DrumLanes(lanes),
        })?;
    }
    Ok(())
}

/// The pulse of a bar: the beat that note values must not hide (a quarter in 4/4, a dotted
/// quarter in 6/8, 9/8 and 12/8).
fn pulse_of(time: &timing::TimeSignature) -> Rational {
    let (n, d) = (i64::from(time.numerator), i64::from(time.denominator));
    if d >= 8 && n > 3 && n % 3 == 0 {
        Rational::new(3, d)
    } else {
        Rational::new(1, d)
    }
}

/// The hits of a voice (beats with notes, not grace notes): where they start, and their ids.
fn hits_of(beats: &[(Rational, Beat)]) -> Vec<(Rational, Id)> {
    beats
        .iter()
        .filter(|(_, b)| b.grace.is_none() && !b.notes.is_empty())
        .map(|(o, b)| (*o, b.id))
        .collect()
}

/// `a / b`, rounded down (`b` > 0).
fn floor_div(a: Rational, b: Rational) -> i64 {
    (a.num() * b.den()).div_euclid(a.den() * b.num())
}

/// Whether `r` is a sum of plain note values (its denominator is a power of two).
fn is_plain(r: Rational) -> bool {
    let d = r.den();
    d > 0 && d & (d - 1) == 0
}

/// `length` as one plain or dotted note value, if it is one.
fn single_value(length: Rational) -> Option<Duration> {
    Duration::decompose(length, None).and_then(|v| (v.len() == 1).then(|| v[0]))
}

/// Whether `[at, at + length)` stays within one pulse.
fn within_pulse(at: Rational, length: Rational, pulse: Rational) -> bool {
    let k = floor_div(at, pulse);
    at + length <= Rational::new(k + 1, 1) * pulse
}

/// Rests from `from` to `to`, each a value that starts where it fits: on a multiple of its own
/// length, and within a pulse or over whole pulses (a dotted rest only for a dotted pulse).
fn rests_between(from: Rational, to: Rational, pulse: Rational) -> Option<Vec<Duration>> {
    use model::NoteValue as V;
    let values = [
        V::Whole,
        V::Half,
        V::Quarter,
        V::Eighth,
        V::Sixteenth,
        V::ThirtySecond,
        V::SixtyFourth,
        V::OneHundredTwentyEighth,
    ];
    let mut out = Vec::new();
    let mut at = from;
    while at < to {
        let fits = |d: Duration| {
            let l = d.length();
            if at + l > to {
                return false;
            }
            if d.dots > 0 {
                return l == pulse && quotient(at, pulse).is_some();
            }
            if l <= pulse {
                within_pulse(at, l, pulse) && quotient(at, l).is_some()
            } else {
                quotient(l, pulse).is_some()
                    && quotient(at, pulse).is_some()
                    && quotient(at, l).is_some()
            }
        };
        let found = values.iter().flat_map(|&value| {
            [1u8, 0].map(|dots| Duration {
                value,
                dots,
                tuplet: None,
            })
        });
        let d = found.into_iter().find(|&d| fits(d))?;
        out.push(d);
        at += d.length();
        if out.len() > 64 {
            return None;
        }
    }
    Some(out)
}

/// A hit at `at` that lasts `gap` (to the next hit or the bar's end): its value first, then the
/// rests that make up the gap (issue #338, point 7). One plain or dotted value where it fits the
/// pulse (within one pulse, or from a pulse over whole pulses where the value's own grid
/// allows); else the hit lasts to the farthest pulse it can reach in one value and rests follow
/// (drum notes aren't tied).
fn hit_values(at: Rational, gap: Rational, pulse: Rational) -> Option<Vec<Duration>> {
    let fits = |length: Rational| -> Option<Duration> {
        let v = single_value(length)?;
        let undotted = Duration { dots: 0, ..v }.length();
        let ok = within_pulse(at, length, pulse)
            || (length >= pulse
                && quotient(at, pulse).is_some()
                && quotient(at, undotted).is_some());
        ok.then_some(v)
    };
    if let Some(v) = fits(gap) {
        return Some(vec![v]);
    }
    let end = at + gap;
    let first_boundary = Rational::new(floor_div(at, pulse) + 1, 1) * pulse;
    let mut best = None;
    let mut boundary = first_boundary;
    while boundary < end {
        if let Some(v) = fits(boundary - at) {
            best = Some(v);
        }
        boundary += pulse;
    }
    let first = match best {
        Some(v) => v,
        None => Duration::decompose(first_boundary.min(end) - at, None)?[0],
    };
    let mut out = vec![first];
    out.extend(rests_between(at + first.length(), end, pulse)?);
    Some(out)
}

/// One beat of the part [`fill_between_hits`] writes: a hit that stays (with its new value),
/// or a beat to insert.
enum Part {
    Keep(Id, Duration),
    New(Beat),
}

/// Rewrites the part of a voice around an edit at `at` so that every hit lasts until the next
/// one (issue #338, point 7): from the hit before `at` (or the bar's start) to the hit after it
/// (or the bar's end). `hits` are the voice's hits after the edit, in order: a beat that stays,
/// or `None` for `new` at `at`. The part's other beats (rests, a cleared hit) go; the hits
/// before and after the part are not touched. Returns false, writing nothing, where the part
/// can't be written in plain values (tuplets, a triplet grid).
fn fill_between_hits(
    doc: &mut document::Document,
    voice: VoiceRef,
    beats: &[(Rational, Beat)],
    at: Rational,
    hits: &[(Rational, Option<Id>)],
    new: Option<Beat>,
    (length, pulse): (Rational, Rational),
) -> Result<bool, Error> {
    let mut start = hits
        .iter()
        .rev()
        .find(|(o, _)| *o < at)
        .map_or(Rational::ZERO, |(o, _)| *o);
    let mut end = hits
        .iter()
        .find(|(o, _)| *o > at)
        .map_or(length, |(o, _)| *o);
    // A triplet group (issue #338, point 8) fills its beat on its own: the part stops at its
    // edges, and the hits in it keep their values.
    for (o, b) in beats
        .iter()
        .filter(|(_, b)| b.grace.is_none() && b.duration.tuplet.is_some())
    {
        let until = *o + b.bar_fill();
        if *o <= at && at < until {
            return Ok(false);
        }
        if until <= at {
            start = start.max(until);
        }
        if *o > at {
            end = end.min(*o);
        }
    }
    let region: Vec<&(Rational, Beat)> = beats
        .iter()
        .filter(|(o, b)| b.grace.is_none() && *o >= start && *o < end)
        .collect();
    if ![start, end, at, pulse].into_iter().all(is_plain)
        || region
            .iter()
            .any(|(o, b)| b.duration.tuplet.is_some() || *o + b.bar_fill() > end)
    {
        return Ok(false);
    }
    // The plan: where each beat of the part starts, and what it is.
    let inside: Vec<&(Rational, Option<Id>)> = hits
        .iter()
        .filter(|(o, _)| *o >= start && *o < end)
        .collect();
    let mut parts: Vec<(Rational, Part)> = Vec::new();
    let first = inside.first().map_or(end, |(o, _)| *o);
    if first > start {
        let Some(rests) = rests_between(start, first, pulse) else {
            return Ok(false);
        };
        let mut p = start;
        for d in rests {
            parts.push((p, Part::New(rest_beat(d))));
            p += d.length();
        }
    }
    for (k, (onset, id)) in inside.iter().enumerate() {
        let next = inside.get(k + 1).map_or(end, |(n, _)| *n);
        let Some(values) = hit_values(*onset, next - *onset, pulse) else {
            return Ok(false);
        };
        match id {
            Some(id) => parts.push((*onset, Part::Keep(*id, values[0]))),
            None => {
                let Some(mut beat) = new.clone() else {
                    return Ok(false);
                };
                beat.duration = values[0];
                parts.push((*onset, Part::New(beat)));
            }
        }
        let mut p = *onset + values[0].length();
        for d in &values[1..] {
            parts.push((p, Part::New(rest_beat(*d))));
            p += d.length();
        }
    }
    apply_plan(doc, voice, beats, &region, parts)?;
    Ok(true)
}

/// Writes a plan for a part of a voice: the part's beats (`region`) that the plan doesn't keep
/// go, the hits that stay get their values, the new beats go in before the first beat that
/// stays after them. `parts` are in order of their onsets.
fn apply_plan(
    doc: &mut document::Document,
    voice: VoiceRef,
    beats: &[(Rational, Beat)],
    region: &[&(Rational, Beat)],
    parts: Vec<(Rational, Part)>,
) -> Result<(), Error> {
    let kept: Vec<Id> = parts
        .iter()
        .filter_map(|(_, part)| match part {
            Part::Keep(id, _) => Some(*id),
            Part::New(_) => None,
        })
        .collect();
    let gone: Vec<Id> = region
        .iter()
        .map(|(_, b)| b.id)
        .filter(|id| !kept.contains(id))
        .collect();
    for id in &gone {
        doc.apply(Op::DeleteBeat {
            beat: BeatRef { voice, beat: *id },
        })?;
    }
    let staying: Vec<(Rational, Id)> = beats
        .iter()
        .filter(|(_, b)| !gone.contains(&b.id))
        .map(|(o, b)| (*o, b.id))
        .collect();
    let mut run: Vec<Beat> = Vec::new();
    let mut run_start = Rational::ZERO;
    let flush =
        |doc: &mut document::Document, run: &mut Vec<Beat>, from: Rational| -> Result<(), Error> {
            if run.is_empty() {
                return Ok(());
            }
            let before = staying.iter().find(|(o, _)| *o >= from).map(|(_, id)| *id);
            doc.apply(Op::InsertBeats {
                voice,
                before,
                beats: std::mem::take(run),
            })?;
            Ok(())
        };
    for (onset, part) in parts {
        match part {
            Part::Keep(id, duration) => {
                flush(doc, &mut run, run_start)?;
                let Some((_, beat)) = beats.iter().find(|(_, b)| b.id == id) else {
                    continue;
                };
                if beat.duration != duration {
                    let mut properties = beat.properties();
                    properties.duration = duration;
                    doc.apply(Op::SetBeatProperties {
                        beat: BeatRef { voice, beat: id },
                        properties,
                    })?;
                }
            }
            Part::New(beat) => {
                if run.is_empty() {
                    run_start = onset;
                }
                run.push(beat);
            }
        }
    }
    flush(doc, &mut run, run_start)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_hit(
    doc: &mut document::Document,
    voice: VoiceRef,
    beats: &[(Rational, Beat)],
    at: Rational,
    step: Rational,
    (length, pulse): (Rational, Rational),
    piece: u16,
    hit: Option<(Dynamic, bool)>,
) -> Result<(), Error> {
    let cannot = || Error::Rejected(Problem::CannotSplit, String::new());
    let ref_of = |beat: Id| BeatRef { voice, beat };
    let exact = beats
        .iter()
        .find(|(onset, b)| *onset == at && b.grace.is_none());
    fn has_piece_in(b: &Beat, piece: u16) -> Option<&Note> {
        b.notes
            .iter()
            .find(|n| matches!(n.pitch, NotePitch::Drum { piece: p } if p == piece))
    }
    let Some((dynamic, accent)) = hit else {
        // Clear the hit, then close up the rests it leaves.
        let Some((_, beat)) = exact else {
            return Ok(());
        };
        let Some(note) = has_piece_in(beat, piece) else {
            return Ok(());
        };
        doc.apply(Op::RemoveNote {
            note: NoteRef {
                beat: ref_of(beat.id),
                note: note.id,
            },
        })?;
        if beat.notes.len() > 1 {
            // Another sound still plays there: the beat stays a hit.
            return Ok(());
        }
        // The hit before lasts over the gap (issue #338, point 7).
        let others: Vec<(Rational, Option<Id>)> = hits_of(beats)
            .into_iter()
            .filter(|(_, id)| *id != beat.id)
            .map(|(o, id)| (o, Some(id)))
            .collect();
        if fill_between_hits(doc, voice, beats, at, &others, None, (length, pulse))? {
            return Ok(());
        }
        let mut list: Vec<(Rational, Id, Duration, bool)> = beats
            .iter()
            .map(|(o, b)| {
                (
                    *o,
                    b.id,
                    b.duration,
                    b.grace.is_none() && (b.id == beat.id && beat.notes.len() == 1 || b.is_rest()),
                )
            })
            .collect();
        merge_rests(doc, voice, &mut list)?;
        return Ok(());
    };
    let effects = hit_effects(dynamic, accent);
    if let Some((_, beat)) = exact {
        let was_rest = beat.notes.is_empty();
        match has_piece_in(beat, piece) {
            Some(note) => {
                doc.apply(Op::SetNoteEffects {
                    note: NoteRef {
                        beat: ref_of(beat.id),
                        note: note.id,
                    },
                    effects: NoteEffects {
                        dynamic: effects.dynamic,
                        accent_flags: (note.effects.accent_flags
                            & !(articulation::ACCENT | articulation::HEAVY_ACCENT))
                            | effects.accent_flags,
                        ..note.effects.clone()
                    },
                })?;
            }
            None => {
                let id = doc
                    .apply(Op::AddNote {
                        beat: ref_of(beat.id),
                        pitch: NotePitch::Drum { piece },
                    })?
                    .ok_or_else(cannot)?;
                doc.apply(Op::SetNoteEffects {
                    note: NoteRef {
                        beat: ref_of(beat.id),
                        note: id,
                    },
                    effects,
                })?;
            }
        }
        if was_rest {
            // The rest became a hit: it lasts up to the next hit, the hit before ends here.
            let mut all: Vec<(Rational, Option<Id>)> = hits_of(beats)
                .into_iter()
                .map(|(o, id)| (o, Some(id)))
                .collect();
            all.push((at, Some(beat.id)));
            all.sort_by_key(|(o, _)| *o);
            fill_between_hits(doc, voice, beats, at, &all, None, (length, pulse))?;
        }
        return Ok(());
    }
    // A new beat: it lasts up to the next hit, the hit before ends here (issue #338, point 7).
    let mut all: Vec<(Rational, Option<Id>)> = hits_of(beats)
        .into_iter()
        .map(|(o, id)| (o, Some(id)))
        .collect();
    all.push((at, None));
    all.sort_by_key(|(o, _)| *o);
    let new = hit_beat(
        Duration {
            value: model::NoteValue::Quarter,
            dots: 0,
            tuplet: None,
        },
        piece,
        effects.clone(),
    );
    if fill_between_hits(doc, voice, beats, at, &all, Some(new), (length, pulse))? {
        return Ok(());
    }
    // Where plain values can't write it (a triplet grid, tuplets in the bar): split the beat
    // that covers the step, as before.
    let triplet = (step.den() % 3 == 0).then_some(Tuplet {
        actual: 3,
        normal: 2,
    });
    let covering = beats
        .iter()
        .enumerate()
        .find(|(_, (onset, b))| b.grace.is_none() && *onset < at && at < *onset + b.bar_fill());
    match covering {
        Some((position, (onset, cover))) => {
            // Split the beat that covers the step: what comes before it, the hit, the rest.
            let end = *onset + cover.bar_fill();
            let own = cover.duration.tuplet;
            let before = decompose(at - *onset, own).ok_or_else(cannot)?;
            let hit_length = step.min(end - at);
            let hit_duration = decompose(hit_length, own.or(triplet))
                .ok_or_else(cannot)?
                .remove(0);
            let after_length = end - at - hit_duration.length();
            let after = if after_length.is_zero() {
                Vec::new()
            } else {
                decompose(after_length, own).ok_or_else(cannot)?
            };
            let mut properties = cover.properties();
            properties.duration = before[0];
            doc.apply(Op::SetBeatProperties {
                beat: ref_of(cover.id),
                properties,
            })?;
            let mut insert: Vec<Beat> = before[1..].iter().map(|d| rest_beat(*d)).collect();
            insert.push(hit_beat(hit_duration, piece, effects));
            insert.extend(after.into_iter().map(rest_beat));
            let next = beats.get(position + 1).map(|(_, b)| b.id);
            doc.apply(Op::InsertBeats {
                voice,
                before: next,
                beats: insert,
            })?;
        }
        None => {
            // Past the end of the voice (or an empty voice): rests up to the step, the hit,
            // and rests to the end of the bar.
            let fill: Rational = beats.iter().map(|(_, b)| b.bar_fill()).sum();
            if fill > at {
                return Err(cannot());
            }
            let mut insert = Vec::new();
            if at > fill {
                insert.extend(
                    decompose(at - fill, triplet)
                        .ok_or_else(cannot)?
                        .into_iter()
                        .map(rest_beat),
                );
            }
            let hit_duration = decompose(step.min(length - at), triplet)
                .ok_or_else(cannot)?
                .remove(0);
            insert.push(hit_beat(hit_duration, piece, effects));
            let after = length - at - hit_duration.length();
            if after > Rational::ZERO {
                insert.extend(
                    decompose(after, triplet)
                        .ok_or_else(cannot)?
                        .into_iter()
                        .map(rest_beat),
                );
            }
            doc.apply(Op::InsertBeats {
                voice,
                before: None,
                beats: insert,
            })?;
        }
    }
    Ok(())
}

/// Joins neighbouring rests whose sum is one duration of at most a quarter note that starts
/// where it fits (a value starts on a multiple of its own length), until nothing joins. `list` holds (onset, id,
/// duration, is a rest now).
fn merge_rests(
    doc: &mut document::Document,
    voice: VoiceRef,
    list: &mut Vec<(Rational, Id, Duration, bool)>,
) -> Result<(), Error> {
    'again: loop {
        for k in 0..list.len().saturating_sub(1) {
            let (onset, id, duration, rest) = list[k];
            let (_, next_id, next_duration, next_rest) = list[k + 1];
            if !(rest && next_rest) || duration.tuplet != next_duration.tuplet {
                continue;
            }
            let sum = duration.length() + next_duration.length();
            let Some(parts) = Duration::decompose(sum, duration.tuplet) else {
                continue;
            };
            // Up to a quarter note: the grid clears a hit, it doesn't rewrite the bar's rests.
            if parts.len() != 1 || sum > Rational::new(1, 4) || quotient(onset, sum).is_none() {
                continue;
            }
            // The first beat's other properties stay; the second one goes.
            let beat = doc
                .score()
                .tracks
                .iter()
                .flat_map(|t| &t.staves)
                .find(|s| s.id == voice.staff)
                .and_then(|s| {
                    let local = s.regions.iter().flat_map(|r| r.bars.iter().map(|l| &l.bar));
                    s.bars.iter().chain(local).find_map(|bar| {
                        bar.voices
                            .iter()
                            .flat_map(|v| &v.beats)
                            .find(|b| b.id == id)
                    })
                })
                .cloned();
            let Some(beat) = beat else {
                return Ok(());
            };
            let mut properties = beat.properties();
            properties.duration = parts[0];
            doc.apply(Op::SetBeatProperties {
                beat: BeatRef { voice, beat: id },
                properties,
            })?;
            doc.apply(Op::DeleteBeat {
                beat: BeatRef {
                    voice,
                    beat: next_id,
                },
            })?;
            list[k].2 = parts[0];
            list.remove(k + 1);
            continue 'again;
        }
        return Ok(());
    }
}

impl Engine {
    /// The sections of the song as JSON (for the arranger): `{"sections": [{"id", "letter",
    /// "name", "firstBar", "bars"}]}`; a section runs to the next one, or the song's end.
    pub fn sections(&self) -> String {
        let score = self.document.score();
        let sections: Vec<Value> = score
            .sections
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let end = score
                    .sections
                    .get(k + 1)
                    .map_or(score.master_bars.len(), |n| n.first_bar);
                json!({
                    "id": s.id.to_string(),
                    "letter": s.letter,
                    "name": s.name,
                    "firstBar": s.first_bar,
                    "bars": end.saturating_sub(s.first_bar),
                })
            })
            .collect();
        json!({ "sections": sections }).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Durations as lengths ("3/8"), to compare them in one line.
    fn lengths(values: &[Duration]) -> Vec<String> {
        values.iter().map(|d| d.length().to_string()).collect()
    }

    fn r(n: i64, d: i64) -> Rational {
        Rational::new(n, d)
    }

    #[test]
    fn the_pulse_is_a_quarter_or_a_dotted_quarter_in_compound_time() {
        let pulse = |numerator, denominator| {
            pulse_of(&timing::TimeSignature {
                numerator,
                denominator,
            })
        };
        assert_eq!(pulse(4, 4), r(1, 4));
        assert_eq!(pulse(2, 2), r(1, 2));
        assert_eq!(pulse(3, 8), r(1, 8));
        assert_eq!(pulse(6, 8), r(3, 8));
        assert_eq!(pulse(12, 8), r(3, 8));
        assert_eq!(pulse(7, 8), r(1, 8));
    }

    #[test]
    fn a_gap_is_one_value_where_it_fits_the_pulse_else_a_value_and_rests() {
        let quarter = r(1, 4);
        // One plain or dotted value.
        assert_eq!(
            lengths(&hit_values(r(0, 1), r(1, 4), quarter).unwrap()),
            ["1/4"]
        );
        assert_eq!(
            lengths(&hit_values(r(0, 1), r(3, 8), quarter).unwrap()),
            ["3/8"]
        );
        assert_eq!(
            lengths(&hit_values(r(1, 16), r(3, 16), quarter).unwrap()),
            ["3/16"]
        );
        assert_eq!(
            lengths(&hit_values(r(0, 1), r(1, 1), quarter).unwrap()),
            ["1"]
        );
        // A half note from beat 2 would hide beat 3: a quarter, then a half rest.
        assert_eq!(
            lengths(&hit_values(r(1, 4), r(3, 4), quarter).unwrap()),
            ["1/4", "1/2"]
        );
        // Beat 1 to the "e" of 3: a half note, then a sixteenth rest.
        assert_eq!(
            lengths(&hit_values(r(0, 1), r(9, 16), quarter).unwrap()),
            ["1/2", "1/16"]
        );
        // From the "e" of 1 to the end of the bar: to the beat, then rests on the beats.
        assert_eq!(
            lengths(&hit_values(r(1, 16), r(15, 16), quarter).unwrap()),
            ["3/16", "1/4", "1/2"]
        );
        // In 6/8 a dotted quarter is the pulse: a dotted half fills the bar.
        let dotted = r(3, 8);
        assert_eq!(
            lengths(&hit_values(r(0, 1), r(3, 4), dotted).unwrap()),
            ["3/4"]
        );
        assert_eq!(
            lengths(&hit_values(r(1, 8), r(5, 8), dotted).unwrap()),
            ["1/4", "3/8"]
        );
    }

    #[test]
    fn rests_start_where_they_fit() {
        let quarter = r(1, 4);
        assert_eq!(
            lengths(&rests_between(r(0, 1), r(9, 16), quarter).unwrap()),
            ["1/2", "1/16"]
        );
        assert_eq!(
            lengths(&rests_between(r(1, 16), r(1, 2), quarter).unwrap()),
            ["1/16", "1/8", "1/4"]
        );
        assert_eq!(
            lengths(&rests_between(r(1, 4), r(1, 1), quarter).unwrap()),
            ["1/4", "1/2"]
        );
        assert!(rests_between(r(0, 1), r(0, 1), quarter).unwrap().is_empty());
    }
}

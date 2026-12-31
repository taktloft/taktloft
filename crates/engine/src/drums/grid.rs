// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine's drum grid commands: reading a track's hits on a grid, and setting or writing them.

use std::time::Instant;

use document::{Op, TrackProperty, VoiceRef};
use model::{DrumGroup, NotePitch, articulation};
use timing::Rational;

use super::carry::{carry, effects_of};
use super::cells::{add_sound, clear_span, divide_beat, has_hit, sound_becomes_piece, write_cell};
use super::fill::pulse_of;
use super::{
    Hit, VoiceChoice, drum_staff, lane_json, quotient, step_of, triplets, velocity, voice_beats,
    voice_slots, voice_with_hit,
};
use crate::api::{
    DrumGrid, DrumGridRequest, DrumGridSet, DrumGridWrite, GridBar, GridBeat, GridHit, GridPiece,
    GridSound, dynamic_name, parse,
};
use crate::protocol::Extras;
use crate::{Engine, Error, micros, to_json};

/// The kit's piece on the General MIDI note `midi`.
fn piece_of(kit: &[model::DrumPiece], midi: u8) -> Option<u16> {
    let k = kit.iter().position(|p| p.midi_note == midi)?;
    u16::try_from(k).ok()
}

/// The kit piece a hit is for and the sound to add, from the piece's number and the note `midi`
/// the client knows: the kit may have changed since it read the grid (issue #890).
fn settled(
    kit: &[model::DrumPiece],
    piece: u16,
    midi: Option<u8>,
    add_piece: Option<u8>,
) -> (u16, Option<u8>) {
    match midi {
        Some(midi)
            if add_piece.is_none()
                && kit.get(usize::from(piece)).map(|p| p.midi_note) != Some(midi) =>
        {
            piece_of(kit, midi).map_or((piece, Some(midi)), |k| (k, None))
        }
        _ => (piece, add_piece),
    }
}

impl Engine {
    /// The hits of a drum track on a grid, for the bars `first_bar` to `first_bar + bars`:
    /// `{"pieces": […], "more": […], "lanes": […] | null, "bars": [{"id", "index", "steps",
    /// "timeSignature", "division"}], "beats": [{"bar", "id", "start", "end"}], "hits": [{"bar",
    /// "at", "step", "piece", "dynamic", "accent", "ghost", "note"}], "offGrid": n}` (`bar` counts from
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
            let length = entry.length;
            let k = bars.len();
            bars.push(GridBar {
                id: entry.id.to_string(),
                index,
                steps: quotient(length, step)
                    .unwrap_or_else(|| (length.num() * step.den()) / (length.den() * step.num())),
                time_signature: [
                    entry.time_signature.numerator,
                    entry.time_signature.denominator,
                ],
                local: entry.region.is_some(),
                division: triplets::divisions(entry.bar, &entry.time_signature, entry.length),
            });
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
                beat_list.push(GridBeat {
                    bar: k,
                    voice: slot,
                    id: beat.id.to_string(),
                    start: steps(onset),
                    end: steps(onset + beat.bar_fill()),
                });
                for note in &beat.notes {
                    let NotePitch::Drum { piece } = note.pitch else {
                        continue;
                    };
                    if !triplets::on_grid(onset, beat.duration.tuplet) {
                        off_grid += 1;
                        continue;
                    }
                    hits.push(GridHit {
                        bar: k,
                        at: [onset.num(), onset.den()],
                        step: quotient(onset, step),
                        piece,
                        voice: slot,
                        dynamic: dynamic_name(velocity(&beat, note)),
                        accent: note.effects.accent_flags
                            & (articulation::ACCENT | articulation::HEAVY_ACCENT)
                            != 0,
                        ghost: note.effects.ghost,
                        note: note.id.to_string(),
                    });
                }
            }
        }
        let keys = playback::drums::mixer_keys(&track.instrument.drum_pieces);
        let pieces: Vec<GridPiece> = track
            .instrument
            .drum_pieces
            .iter()
            .enumerate()
            .map(|(k, p)| GridPiece {
                key: keys[k],
                index: k,
                name: p.name.clone(),
                midi: p.midi_note,
                line: p.staff_line,
                group: DrumGroup::of(p.midi_note, &p.name).name(),
            })
            .collect();
        let more: Vec<GridSound> = model::drums::gm_kit()
            .into_iter()
            .filter(|gm| {
                !track
                    .instrument
                    .drum_pieces
                    .iter()
                    .any(|p| p.midi_note == gm.midi_note)
            })
            .map(|p| GridSound {
                group: DrumGroup::of(p.midi_note, &p.name).name(),
                name: p.name,
                midi: p.midi_note,
                line: p.staff_line,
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
        Ok(to_json(&DrumGrid {
            pieces,
            more,
            lanes,
            collapsed,
            bars,
            beats: beat_list,
            hits,
            off_grid,
        }))
    }

    /// Sets (with its velocity) or clears one hit of the grid and answers with the update.
    pub fn drum_grid_set(&mut self, request: &str) -> Result<Vec<u8>, Error> {
        let started = Instant::now();
        let mut request: DrumGridSet = parse(request)?;
        let step = step_of(request.step)?;
        let hit = request.hit.as_ref().map(Hit::of).transpose()?;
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
        let length = entry.length;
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
        (request.piece, request.add_piece) =
            settled(kit, request.piece, request.midi, request.add_piece);
        // A sound that joined the kit since the grid was read (quick clicks on its lane).
        if let Some(k) = request.add_piece.and_then(|midi| piece_of(kit, midi)) {
            request.piece = k;
            request.add_piece = None;
        }
        if request.add_piece.is_none() && usize::from(request.piece) >= kit.len() {
            return Err(Error::Request("the kit has no such sound".into()));
        }
        let span = request.span.map(step_of).transpose()?;
        // A hit only for an empty tile, and the tile has one by now (#897).
        let taken = hit.is_some()
            && request.add_piece.is_none()
            && span.is_some_and(|span| has_hit(entry.bar, request.piece, (at, span)));
        // A hit to change that an undo has taken out since (#900).
        let undone = request.existing
            && (request.add_piece.is_some()
                || voice_with_hit(entry.bar, request.piece, at, request.voice).is_none());
        // The voice that has the hit, else the one new hits of the sound go into (#312).
        let slot = match request.add_piece {
            Some(midi) => VoiceChoice::of(score, staff, kit).voice_for(None, midi),
            None => {
                voice_with_hit(entry.bar, request.piece, at, request.voice).unwrap_or_else(|| {
                    let midi = kit
                        .get(usize::from(request.piece))
                        .map_or(0, |p| p.midi_note);
                    VoiceChoice::of(score, staff, kit).voice_for(Some(request.piece), midi)
                })
            }
        };
        let beats = voice_beats(entry.bar, slot);
        let voice = VoiceRef {
            staff: staff_id,
            bar: bar_id,
            voice: slot,
        };
        // A hit to clear whose sound has left the kit since the grid was read went with it.
        let gone = undone || hit.is_none() && request.midi.is_some() && request.add_piece.is_some();
        // A sound the kit lacks joins it, in the same undo step as the hit.
        let added = match request.add_piece {
            None => None,
            Some(_) if gone => None,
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
        // A refusal comes before any write: the group stays empty.
        let mut refused = None;
        let result = self.document.group(|doc| {
            // The hit first: a refusal comes before any write, so the kit stays as it was.
            let written = match span {
                _ if gone || taken => Ok(()),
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
            let hit = item.hit.as_ref().map(Hit::of).transpose()?;
            let own = item.step.map(step_of).transpose()?.unwrap_or(step);
            let span = item.span.map(step_of).transpose()?;
            writes.push((
                item.bar.id()?,
                item.index,
                (item.piece, item.midi),
                hit,
                item.add_piece,
                own,
                span,
                item.voice,
            ));
        }
        // What the notes of moved hits have, before anything is written.
        let carried = request
            .hits
            .iter()
            .map(|item| match &item.from {
                Some(from) => effects_of(self.document.score(), track_id, from),
                None => Ok(None),
            })
            .collect::<Result<Vec<_>, Error>>()?;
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
                if !triplets::has_beats(&entry.time_signature) || start >= entry.length {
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
        let result = self.document.group_or_nothing(|doc| -> Result<(), Error> {
            for &(bar_id, start, division, straight) in &divisions {
                divide_beat(doc, track_id, bar_id, start, division, straight)?;
            }
            // The kit piece each new sound got in this write.
            let mut added: Vec<(u8, u16)> = Vec::new();
            for (
                (&(bar_id, index, (piece, midi), hit, add_piece, step, span, wanted), carried),
                item,
            ) in writes.iter().zip(&carried).zip(&request.hits)
            {
                // A hit to move or copy that an undo has taken out since (#900).
                if item.from.is_some() && carried.is_none() {
                    continue;
                }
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
                let length = entry.length;
                let pulse = pulse_of(&entry.time_signature);
                let at = Rational::new(i64::from(index), 1) * step;
                if at >= length {
                    if request.whole {
                        return Err(Error::Request("that step is outside the bar".into()));
                    }
                    continue;
                }
                let Some(track) = score.tracks.iter().find(|t| t.id == track_id) else {
                    continue;
                };
                let kit = &track.instrument.drum_pieces;
                let (piece, add_piece) = settled(kit, piece, midi, add_piece);
                if add_piece.is_none() && usize::from(piece) >= kit.len() {
                    if request.whole {
                        return Err(Error::Request("the kit has no such sound".into()));
                    }
                    continue;
                }
                // A sound that joined the kit since the grid was read counts as added.
                if let Some(midi) = add_piece
                    && let Some(k) = piece_of(kit, midi)
                    && !added.iter().any(|(m, _)| *m == midi)
                {
                    added.push((midi, k));
                }
                // A new sound: its piece if this write added it already, else the next index.
                let mut new_sound = None;
                let piece = match add_piece {
                    None => piece,
                    Some(midi) => match added.iter().find(|(m, _)| *m == midi) {
                        Some(&(_, k)) => k,
                        None => {
                            if hit.is_none()
                                || item.existing
                                || model::drums::gm_piece_for(midi).is_none()
                            {
                                continue;
                            }
                            let k = kit.len() as u16;
                            new_sound = Some((midi, k));
                            k
                        }
                    },
                };
                // A hit to change that an undo has taken out since (#900).
                if item.existing && voice_with_hit(entry.bar, piece, at, wanted).is_none() {
                    continue;
                }
                // A hit only for an empty tile, and the tile has one by now (#897).
                if hit.is_some()
                    && new_sound.is_none()
                    && span.is_some_and(|span| has_hit(entry.bar, piece, (at, span)))
                {
                    continue;
                }
                let slot = match (new_sound, add_piece) {
                    _ if wanted.is_some() && carried.is_some() => wanted.unwrap_or_default(),
                    (Some((midi, _)), _) => choice.voice_for(None, midi),
                    (None, Some(midi)) => voice_with_hit(entry.bar, piece, at, wanted)
                        .unwrap_or_else(|| choice.voice_for(None, midi)),
                    (None, None) => {
                        voice_with_hit(entry.bar, piece, at, wanted).unwrap_or_else(|| {
                            let midi = kit.get(usize::from(piece)).map_or(0, |p| p.midi_note);
                            choice.voice_for(Some(piece), midi)
                        })
                    }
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
                    Err(error @ Error::Document(_)) => return Err(error),
                    Err(error) if request.whole => return Err(error),
                    Err(_) => continue,
                }
                if let (Some(hit), Some(effects)) = (hit, carried) {
                    carry(doc, track_id, voice, (piece, at), hit.onto(effects))?;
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

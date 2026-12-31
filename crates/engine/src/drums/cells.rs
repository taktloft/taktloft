// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing one hit or one cell of the grid into a voice: clearing the span a hit takes, dividing
//! beats, and keeping the rests around it.

use document::{BeatRef, NoteRef, Op, TrackProperty, VoiceRef};
use model::{Bar, Beat, DrumLane, DrumLanes, Duration, Id, Note, NotePitch, Tuplet};
use timing::Rational;

use super::fill::{fill_between_hits, hits_of, pulse_of};
use super::{
    Hit, decompose, drum_staff, hit_beat, quotient, rest_beat, triplets, voice_beats, voice_slots,
};
use crate::Error;
use crate::edit::Problem;

/// Writes a hit (or clears it) on a cell: in a triplet beat as a triplet group (issue #338,
/// point 8), else as [`write_hit`] does. A hit set on a cell of a triplet step (1/12, 1/24)
/// is in a triplet beat; a hit cleared from a triplet group leaves the rest of the group.
#[allow(clippy::too_many_arguments)]
pub(super) fn write_cell(
    doc: &mut document::Document,
    voice: VoiceRef,
    beats: &[(Rational, Beat)],
    at: Rational,
    step: Rational,
    bar: (Rational, Rational),
    piece: u16,
    hit: Option<Hit>,
    triplet_beats: bool,
) -> Result<(), Error> {
    // In a pickup bar a voice may rest for the whole bar, which is longer than the pickup: a
    // hit starts the voice anew, or it would make the pickup a whole bar.
    let filled: Rational = beats.iter().map(|(_, b)| b.bar_fill()).sum();
    if hit.is_some() && filled > bar.0 && beats.iter().all(|(_, b)| b.is_rest()) {
        doc.apply(Op::SetVoice {
            voice,
            beats: Vec::new(),
        })?;
        return write_cell(doc, voice, &[], at, step, bar, piece, hit, triplet_beats);
    }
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

/// Where a voice's first hit of `piece` from `at` for `span` is (grace notes aside, as in the grid).
fn hit_from(
    beats: &[(Rational, Beat)],
    piece: u16,
    (at, span): (Rational, Rational),
) -> Option<Rational> {
    beats.iter().find_map(|(o, b)| {
        (b.grace.is_none()
            && *o >= at
            && *o < at + span
            && b.notes
                .iter()
                .any(|n| matches!(n.pitch, NotePitch::Drum { piece: p } if p == piece)))
        .then_some(*o)
    })
}

/// Whether any voice of the bar has a hit of `piece` from `at` for `span`.
pub(super) fn has_hit(bar: &Bar, piece: u16, tile: (Rational, Rational)) -> bool {
    voice_slots(bar)
        .into_iter()
        .any(|slot| hit_from(&voice_beats(bar, slot), piece, tile).is_some())
}

/// Clears every hit of `piece` from `at` for `span`, in every voice of the bar (a tile over
/// several notes, issue #338): each as a hit cleared on its own.
pub(super) fn clear_span(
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
        let length = entry.length;
        let pulse = pulse_of(&entry.time_signature);
        let triplet_beats = triplets::has_beats(&entry.time_signature);
        let found = voice_slots(entry.bar).into_iter().find_map(|slot| {
            let beats = voice_beats(entry.bar, slot);
            let onset = hit_from(&beats, piece, (at, span))?;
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
pub(super) fn divide_beat(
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
    let length = entry.length;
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
pub(super) fn sound_becomes_piece(mut lanes: DrumLanes, midi: u8, index: u16) -> DrumLanes {
    for lane in &mut lanes.lanes {
        if *lane == DrumLane::Sound(midi) {
            *lane = DrumLane::Piece(index);
        }
    }
    lanes
}

/// Adds the General MIDI sound `midi` to a track's kit as piece `index` (its next one), and
/// turns a saved lane for the sound into the piece's lane.
pub(super) fn add_sound(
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

/// Adds the General MIDI sound `midi` to the kit of the drum track of `staff`, unless the kit
/// has it.
pub(crate) fn add_to_kit(
    doc: &mut document::Document,
    staff: Id,
    midi: u8,
) -> Result<(), document::Error> {
    let Some((track, _)) = crate::edit::staff_of(doc.score(), staff) else {
        return Ok(());
    };
    let kit = &track.instrument.drum_pieces;
    if track.instrument.kind != model::InstrumentKind::Drums
        || kit.iter().any(|p| p.midi_note == midi)
    {
        return Ok(());
    }
    let (track, index) = (track.id, kit.len() as u16);
    add_sound(doc, track, midi, index)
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
    hit: Option<Hit>,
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
    let Some(hit) = hit else {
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
    let effects = hit.effects();
    if let Some((_, beat)) = exact {
        let was_rest = beat.notes.is_empty();
        match has_piece_in(beat, piece) {
            Some(note) => {
                doc.apply(Op::SetNoteEffects {
                    note: NoteRef {
                        beat: ref_of(beat.id),
                        note: note.id,
                    },
                    effects: hit.onto(&note.effects),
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
    let triplet = (step.den() % 3 == 0).then_some(Tuplet::new(3, 2));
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
            // The first beat's other properties stay; the second one goes, unless it has a text.
            let score = doc.score();
            let find = |id: Id| {
                score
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
            };
            let (Some(beat), Some(next)) = (find(id), find(next_id)) else {
                return Ok(());
            };
            if !next.text.is_empty() {
                continue;
            }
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

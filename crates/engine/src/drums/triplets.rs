// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Triplet beats in the drum grid (issue #338, point 8). A beat (a quarter note) of a bar in
//! 2/4, 3/4, 4/4 … is divided in 3 (eighth triplets) or 6 (16th triplets), or straight. Nothing
//! new is stored: a beat counts as triplet when the drum track's notes in it are a triplet.
//! Hits in a triplet beat are written as a complete triplet group in their voice, each lasting
//! up to the next hit in the group (point 7), so the group fills its beat exactly.

use document::{BeatRef, NoteRef, Op, VoiceRef};
use model::{Beat, Duration, Dynamic, Id, NotePitch, Tuplet};
use timing::Rational;

use super::fill::{
    Part, apply_plan, fill_between_hits, floor_div, hit_values, hits_of, is_plain, rests_between,
};
use super::{hit_beat, hit_effects, quotient, rest_beat, voice_beats, voice_slots};
use crate::Error;
use crate::edit::Problem;

/// A beat of the grid: a quarter note.
pub(crate) fn beat_length() -> Rational {
    Rational::new(1, 4)
}

/// The tuplet the grid writes triplets with.
const TRIPLET: Tuplet = Tuplet {
    actual: 3,
    normal: 2,
};

/// Whether the bars of a time signature have triplet beats: quarter-note beats (2/4, 3/4, 4/4,
/// 2/2 …), not eighths (6/8, 7/8 …).
pub(crate) fn has_beats(time: &timing::TimeSignature) -> bool {
    time.denominator <= 4 && quotient(time.bar_length(), beat_length()).is_some()
}

/// Whether a tuplet is a triplet (3:2, or 6:4 as Guitar Pro writes 16th triplets).
pub(crate) fn is_triplet(tuplet: Tuplet) -> bool {
    matches!((tuplet.actual, tuplet.normal), (3, 2) | (6, 4))
}

/// Whether a note at `onset` of a beat with `tuplet` can stand on a grid cell: straight values
/// and triplets can; other tuplets (5, 7 …) can't (they are "off grid").
pub(crate) fn on_grid(onset: Rational, tuplet: Option<Tuplet>) -> bool {
    if tuplet.is_some_and(|t| !is_triplet(t)) {
        return false;
    }
    let mut d = onset.den();
    while d % 2 == 0 {
        d /= 2;
    }
    while d % 3 == 0 {
        d /= 3;
    }
    d == 1
}

/// What the notes of a beat of a bar are: 0 nothing but a hit on the beat (or nothing), 1
/// straight, 3, 6, 12 or 24 the triplet cells in a quarter.
pub(crate) const FREE: u8 = 0;
pub(crate) const STRAIGHT: u8 = 1;

/// The division of every beat of a bar, from its notes in every voice (empty for a bar without
/// triplet beats).
pub(crate) fn divisions(bar: &model::Bar, time: &timing::TimeSignature) -> Vec<u8> {
    if !has_beats(time) {
        return Vec::new();
    }
    let count = quotient(time.bar_length(), beat_length()).unwrap_or(0);
    let beats: Vec<(Rational, Beat)> = voice_slots(bar)
        .into_iter()
        .flat_map(|slot| voice_beats(bar, slot))
        .filter(|(_, b)| b.grace.is_none())
        .collect();
    (0..count)
        .map(|k| {
            let start = Rational::new(k, 4);
            let inside: Vec<&(Rational, Beat)> = beats
                .iter()
                .filter(|(o, _)| *o >= start && *o < start + beat_length())
                .collect();
            division_of(start, &inside)
        })
        .collect()
}

fn division_of(start: Rational, inside: &[&(Rational, Beat)]) -> u8 {
    let triplet = inside
        .iter()
        .any(|(_, b)| b.duration.tuplet.is_some_and(is_triplet));
    let on = |unit: Rational| {
        inside
            .iter()
            .all(|(o, _)| quotient(*o - start, unit).is_some())
    };
    if triplet {
        for division in [3, 6, 12, 24] {
            if on(Rational::new(1, 4 * i64::from(division))) {
                return division;
            }
        }
    }
    let struck_off_beat = inside
        .iter()
        .any(|(o, b)| *o != start && (!b.notes.is_empty() || b.duration.tuplet.is_some()));
    if struck_off_beat { STRAIGHT } else { FREE }
}

/// Where a hit goes in a beat that is divided anew: the nearest cell of `unit` (a hit on the
/// beat's last part goes to its last cell, not into the next beat).
fn nearest(onset: Rational, start: Rational, unit: Rational) -> Rational {
    let offset = onset - start;
    // round(offset / unit), halves up.
    let (n, d) = (offset.num() * unit.den(), offset.den() * unit.num());
    let k = (2 * n + d).div_euclid(2 * d);
    let last = quotient(beat_length(), unit).unwrap_or(1) - 1;
    start + Rational::new(k.clamp(0, last), 1) * unit
}

/// A hit of a beat being rewritten: one that stays where it is, or a beat to write anew (a
/// moved hit, or a new one).
#[derive(Clone)]
pub(crate) enum Src {
    Keep(Id),
    New(Beat),
}

/// How a beat's hits are written: straight, or as a triplet group of cells of `unit`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    Straight,
    Triplet,
}

fn cannot() -> Error {
    Error::Rejected(Problem::CannotSplit, String::new())
}

/// The values of a part of a triplet group of length `length`: one value where it can be one,
/// else the values Duration::decompose gives (the first for the hit, rests after it).
fn triplet_values(length: Rational) -> Option<Vec<Duration>> {
    Duration::decompose(length, Some(TRIPLET))
}

/// Rewrites one voice's beat `[start, start + beat_length())` with `hits` (onset, what), in order: a
/// triplet group (`Mode::Triplet`), or straight values. A beat that holds nothing but a hit on
/// its start (or nothing) is written straight: it is no triplet. The beat before that reaches
/// into it ends at its start, the one that reaches past its end is cut there (rests fill up to
/// where it ended); a voice that ends earlier (or is empty) is filled with rests to the bar's
/// end. Writes nothing and fails where the voice can't be cut there (another tuplet).
pub(crate) fn rewrite_beat(
    doc: &mut document::Document,
    voice: VoiceRef,
    beats: &[(Rational, Beat)],
    start: Rational,
    hits: &[(Rational, Src)],
    mode: Mode,
    (length, pulse): (Rational, Rational),
) -> Result<(), Error> {
    let end = start + beat_length();
    let notes: Vec<&(Rational, Beat)> = beats.iter().filter(|(_, b)| b.grace.is_none()).collect();
    let fill: Rational = notes.iter().map(|(_, b)| b.bar_fill()).sum();
    let mut from = start;
    let mut until = end;
    let mut parts: Vec<(Rational, Part)> = Vec::new();
    // The beat that reaches into this one from before.
    let before = notes
        .iter()
        .find(|(o, b)| *o < start && *o + b.bar_fill() > start);
    if let Some((o, b)) = before {
        if b.duration.tuplet.is_some() || !is_plain(*o) {
            return Err(cannot());
        }
        from = *o;
        if b.notes.is_empty() {
            push_rests(&mut parts, *o, start, pulse)?;
        } else {
            let values = hit_values(*o, start - *o, pulse).ok_or_else(cannot)?;
            parts.push((*o, Part::Keep(b.id, values[0])));
            push_rests(&mut parts, *o + values[0].length(), start, pulse)?;
        }
    } else if fill < start {
        // The voice ends before the beat (or is empty): rests up to it.
        from = fill;
        push_rests(&mut parts, fill, start, pulse)?;
    }
    // This beat's values.
    let struck: Vec<&(Rational, Src)> = hits.iter().collect();
    let triplet = mode == Mode::Triplet && struck.iter().any(|(o, _)| *o != start);
    let first = struck.first().map_or(end, |(o, _)| *o);
    if first > start {
        if triplet {
            let mut p = start;
            for d in triplet_values(first - start).ok_or_else(cannot)? {
                parts.push((p, Part::New(rest_beat(d))));
                p += d.length();
            }
        } else {
            push_rests(&mut parts, start, first, pulse)?;
        }
    }
    for (k, (onset, src)) in struck.iter().enumerate() {
        let next = struck.get(k + 1).map_or(end, |(n, _)| *n);
        let values = if triplet {
            triplet_values(next - *onset).ok_or_else(cannot)?
        } else {
            hit_values(*onset, next - *onset, pulse).ok_or_else(cannot)?
        };
        let keeps = match src {
            Src::Keep(id) => beats.iter().any(|(o, b)| b.id == *id && *o == *onset),
            Src::New(_) => false,
        };
        match src {
            Src::Keep(id) if keeps => parts.push((*onset, Part::Keep(*id, values[0]))),
            Src::Keep(id) => {
                let Some((_, b)) = beats.iter().find(|(_, b)| b.id == *id) else {
                    return Err(cannot());
                };
                let mut beat = b.clone();
                beat.duration = values[0];
                parts.push((*onset, Part::New(beat)));
            }
            Src::New(beat) => {
                let mut beat = beat.clone();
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
    // The beat that reaches past this one's end: rests from the end to where it ended. A voice
    // that ends inside this beat (or before it) is filled up to the bar's end.
    let after = notes
        .iter()
        .find(|(o, b)| *o >= start && *o < end && *o + b.bar_fill() > end);
    let reaches = before.map(|(o, b)| *o + b.bar_fill()).filter(|e| *e > end);
    if let Some((o, b)) = after {
        if b.duration.tuplet.is_some() {
            return Err(cannot());
        }
        until = *o + b.bar_fill();
        push_rests(&mut parts, end, until, pulse)?;
    } else if let Some(reach) = reaches {
        // The beat before reaches over this one, too.
        until = reach;
        push_rests(&mut parts, end, until, pulse)?;
    } else if fill < end {
        until = length;
        push_rests(&mut parts, end, length, pulse)?;
    }
    let region: Vec<&(Rational, Beat)> = notes
        .iter()
        .copied()
        .filter(|(o, _)| *o >= from && *o < until)
        .collect();
    apply_plan(doc, voice, beats, &region, parts)
}

fn push_rests(
    parts: &mut Vec<(Rational, Part)>,
    from: Rational,
    to: Rational,
    pulse: Rational,
) -> Result<(), Error> {
    if to <= from {
        return Ok(());
    }
    let mut at = from;
    for d in rests_between(from, to, pulse).ok_or_else(cannot)? {
        parts.push((at, Part::New(rest_beat(d))));
        at += d.length();
    }
    Ok(())
}

/// The hits of a voice in the beat at `start`: onset and beat.
fn hits_in(beats: &[(Rational, Beat)], start: Rational) -> Vec<(Rational, Beat)> {
    beats
        .iter()
        .filter(|(o, b)| {
            b.grace.is_none() && !b.notes.is_empty() && *o >= start && *o < start + beat_length()
        })
        .cloned()
        .collect()
}

/// The beat (its start) that `at` is in.
pub(crate) fn beat_start(at: Rational) -> Rational {
    Rational::new(floor_div(at, beat_length()), 4)
}

/// Sets (with its velocity) or clears a hit of `piece` at `at` in a triplet beat of cells of
/// `unit` (1/12 through 1/96): the voice's hits in the beat are written as a triplet group
/// (issue #338, point 8). Hits of the voice that aren't on the triplet's cells go to the nearest
/// one; two on one cell can't be written.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_triplet_hit(
    doc: &mut document::Document,
    voice: VoiceRef,
    beats: &[(Rational, Beat)],
    at: Rational,
    unit: Rational,
    (length, pulse): (Rational, Rational),
    piece: u16,
    hit: Option<(Dynamic, bool)>,
) -> Result<(), Error> {
    let start = beat_start(at);
    let existing = hits_in(beats, start);
    let exact = existing.iter().find(|(o, _)| *o == at);
    let has_piece = |b: &Beat| {
        b.notes
            .iter()
            .find(|n| matches!(n.pitch, NotePitch::Drum { piece: p } if p == piece))
            .cloned()
    };
    // Changes that leave the rhythm as it is.
    if let Some((_, beat)) = exact {
        let beat_ref = BeatRef {
            voice,
            beat: beat.id,
        };
        match (has_piece(beat), hit) {
            (Some(note), Some((dynamic, accent))) => {
                let effects = hit_effects(dynamic, accent);
                doc.apply(Op::SetNoteEffects {
                    note: NoteRef {
                        beat: beat_ref,
                        note: note.id,
                    },
                    effects: model::NoteEffects {
                        dynamic: effects.dynamic,
                        accent_flags: (note.effects.accent_flags
                            & !(model::articulation::ACCENT | model::articulation::HEAVY_ACCENT))
                            | effects.accent_flags,
                        ..note.effects.clone()
                    },
                })?;
                return Ok(());
            }
            (None, Some((dynamic, accent))) => {
                let id = doc
                    .apply(Op::AddNote {
                        beat: beat_ref,
                        pitch: NotePitch::Drum { piece },
                    })?
                    .ok_or_else(cannot)?;
                doc.apply(Op::SetNoteEffects {
                    note: NoteRef {
                        beat: beat_ref,
                        note: id,
                    },
                    effects: hit_effects(dynamic, accent),
                })?;
                return Ok(());
            }
            (Some(note), None) if beat.notes.len() > 1 => {
                doc.apply(Op::RemoveNote {
                    note: NoteRef {
                        beat: beat_ref,
                        note: note.id,
                    },
                })?;
                return Ok(());
            }
            (None, None) => return Ok(()),
            (Some(_), None) => {}
        }
    } else if hit.is_none() {
        return Ok(());
    }
    // The beat's hits after the change, on the triplet's cells.
    let mut hits: Vec<(Rational, Src)> = Vec::new();
    for (o, b) in &existing {
        if *o == at && hit.is_none() {
            continue;
        }
        hits.push((nearest(*o, start, unit), Src::Keep(b.id)));
    }
    if let Some((dynamic, accent)) = hit {
        let beat = hit_beat(
            Duration {
                value: model::NoteValue::Eighth,
                dots: 0,
                tuplet: Some(TRIPLET),
            },
            piece,
            hit_effects(dynamic, accent),
        );
        hits.push((at, Src::New(beat)));
    }
    hits.sort_by_key(|(o, _)| *o);
    if hits.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(Error::Rejected(Problem::HitsCollide, String::new()));
    }
    rewrite_beat(
        doc,
        voice,
        beats,
        start,
        &hits,
        Mode::Triplet,
        (length, pulse),
    )?;
    if hits.is_empty() {
        // The beat's last hit went: the hit before lasts over the gap (point 7), as for a hit
        // cleared from a straight beat.
        let beats = current_beats(doc, voice);
        let all: Vec<(Rational, Option<Id>)> = hits_of(&beats)
            .into_iter()
            .map(|(o, id)| (o, Some(id)))
            .collect();
        fill_between_hits(doc, voice, &beats, start, &all, None, (length, pulse))?;
    }
    Ok(())
}

/// The beats of a voice as the document has them now.
fn current_beats(doc: &document::Document, voice: VoiceRef) -> Vec<(Rational, Beat)> {
    let score = doc.score();
    score
        .tracks
        .iter()
        .flat_map(|t| &t.staves)
        .find(|s| s.id == voice.staff)
        .and_then(|staff| {
            score
                .staff_timeline(staff)
                .into_iter()
                .find(|entry| entry.id == voice.bar)
                .map(|entry| voice_beats(entry.bar, voice.voice))
        })
        .unwrap_or_default()
}

/// A beat of a bar divided anew: what each voice's hits become, checked before anything is
/// written. A voice that stays as it is has none.
pub(crate) struct Divide {
    pub slot: u8,
    pub hits: Vec<(Rational, Src)>,
    pub mode: Mode,
}

/// Plans dividing the beat at `start` of `bar` into `division` cells (3, 6, or straight cells
/// of `straight`): every voice's hits go to the nearest new cell. Fails with `HitsCollide`
/// where two hits of a voice, or of one sound in two voices, would land on one cell.
pub(crate) fn plan_divide(
    bar: &model::Bar,
    start: Rational,
    division: u8,
    straight: Rational,
) -> Result<Vec<Divide>, Error> {
    let (unit, mode) = match division {
        3 => (Rational::new(1, 12), Mode::Triplet),
        6 => (Rational::new(1, 24), Mode::Triplet),
        _ => (straight, Mode::Straight),
    };
    if quotient(beat_length(), unit).is_none() {
        return Err(Error::Request(
            "a beat can't be divided in that step".into(),
        ));
    }
    let mut out = Vec::new();
    // (piece, cell, voice) of every hit after the move, to find two on one cell.
    let mut taken: Vec<(u16, Rational, u8, bool)> = Vec::new();
    for slot in voice_slots(bar) {
        let beats = voice_beats(bar, slot);
        let existing = hits_in(&beats, start);
        let mut hits = Vec::new();
        let mut moved = 0;
        for (o, b) in &existing {
            let cell = nearest(*o, start, unit);
            if cell != *o {
                moved += 1;
            }
            for note in &b.notes {
                if let NotePitch::Drum { piece } = note.pitch {
                    taken.push((piece, cell, slot, cell != *o));
                }
            }
            hits.push((cell, Src::Keep(b.id)));
        }
        if hits.windows(2).any(|w| w[0].0 == w[1].0) {
            return Err(Error::Rejected(Problem::HitsCollide, String::new()));
        }
        let tuplets = beats.iter().any(|(o, b)| {
            b.grace.is_none()
                && b.duration.tuplet.is_some()
                && *o >= start
                && *o < start + beat_length()
        });
        let off_beat = hits.iter().any(|(o, _)| *o != start);
        // Already as wanted: nothing moves, and the beat is a triplet group (or straight).
        let as_is = moved == 0
            && match mode {
                Mode::Triplet => tuplets || !off_beat,
                Mode::Straight => !tuplets,
            };
        if !as_is {
            out.push(Divide { slot, hits, mode });
        }
    }
    for (k, a) in taken.iter().enumerate() {
        if taken[k + 1..]
            .iter()
            .any(|b| a.0 == b.0 && a.1 == b.1 && a.2 != b.2 && (a.3 || b.3))
        {
            return Err(Error::Rejected(Problem::HitsCollide, String::new()));
        }
    }
    Ok(out)
}

/// The finest triplet grid needed by the voice's beat at `start`, from
/// its onsets.
pub(crate) fn unit_of(beats: &[(Rational, Beat)], start: Rational) -> Option<Rational> {
    let inside: Vec<&(Rational, Beat)> = beats
        .iter()
        .filter(|(o, b)| b.grace.is_none() && *o >= start && *o < start + beat_length())
        .collect();
    match division_of(start, &inside) {
        n @ (3 | 6 | 12 | 24) => Some(Rational::new(1, 4 * i64::from(n))),
        _ => None,
    }
}

/// Whether a step writes triplet cells (1/12, 1/24 …).
pub(crate) fn is_triplet_step(step: Rational) -> bool {
    step.den() % 3 == 0 && quotient(beat_length(), step).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(n: i64, d: i64) -> Rational {
        Rational::new(n, d)
    }

    #[test]
    fn a_hit_goes_to_the_nearest_cell_of_its_beat() {
        // Eighth triplets on a 16th grid: the second to the "e", the third to the "and" … but
        // never into the next beat.
        assert_eq!(nearest(r(1, 12), r(0, 1), r(1, 16)), r(1, 16));
        assert_eq!(nearest(r(1, 6), r(0, 1), r(1, 16)), r(3, 16));
        assert_eq!(nearest(r(1, 4) + r(1, 6), r(1, 4), r(1, 8)), r(3, 8));
        assert_eq!(nearest(r(23, 96), r(0, 1), r(1, 12)), r(1, 6));
        // Straight 16ths on eighth triplets.
        assert_eq!(nearest(r(1, 16), r(0, 1), r(1, 12)), r(1, 12));
        assert_eq!(nearest(r(3, 16), r(0, 1), r(1, 12)), r(1, 6));
    }

    #[test]
    fn notes_of_quintuplets_are_off_the_grid() {
        assert!(on_grid(r(1, 12), Some(TRIPLET)));
        assert!(on_grid(r(3, 16), None));
        assert!(!on_grid(
            r(1, 20),
            Some(Tuplet {
                actual: 5,
                normal: 4
            })
        ));
        assert!(!on_grid(r(1, 20), None));
    }
}

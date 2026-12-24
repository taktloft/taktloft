// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Beats and notes as a Guitar Pro file can hold them.

use fingering::Fretboard;
use model::{
    Beat, Bend, Dynamic, ExportIssue, Id, InstrumentKind, MAX_LYRIC_LINES, MAX_STRUM_EARLY, Note,
    NotePitch, Slap, Staff, StrokeKind, one_line,
};
use timing::Rational;

use super::fit::Issues;
use super::xml::clean;

/// What plays the notes of a staff.
pub(super) struct Player {
    pub kind: InstrumentKind,
    pub strings: usize,
    pub pieces: usize,
}

/// MIDI ticks of a whole note, in which a file has the length of a strum.
pub(super) const TICKS: i64 = 3840;

pub(super) fn fit(staff: &mut Staff, player: &Player, issues: &mut Issues) {
    let chords: Vec<Id> = staff.chords.iter().map(|c| c.id).collect();
    let tuning = staff.tuning.clone();
    let capo = i32::from(staff.capo_fret);
    let board = Fretboard {
        tuning: &tuning,
        capo,
    };
    for bar in &mut staff.bars {
        bar.voices.retain(|v| v.slot < 4 && !v.beats.is_empty());
        bar.voices.sort_by_key(|v| v.slot);
        bar.voices.dedup_by_key(|v| v.slot);
        for beat in bar.voices.iter_mut().flat_map(|v| &mut v.beats) {
            beat.chord = beat.chord.filter(|id| chords.contains(id));
            fit_beat(beat, issues);
            let before = beat.notes.len();
            fit_pitches(&mut beat.notes, player, &board);
            issues.add(ExportIssue::UnplayableNotes, beat.notes.len() < before);
        }
    }
}

fn fit_beat(beat: &mut Beat, issues: &mut Issues) {
    let duration = &mut beat.duration;
    duration.dots = duration.dots.min(4);
    let tuplet = duration.tuplet;
    duration.tuplet = tuplet.filter(|t| t.actual != t.normal && t.actual > 0 && t.normal > 0);
    beat.text = one_line(&clean(&beat.text));
    beat.lyrics.truncate(MAX_LYRIC_LINES);
    for syllable in &mut beat.lyrics {
        *syllable = clean(syllable).trim().to_string();
    }
    while beat.lyrics.last().is_some_and(String::is_empty) {
        beat.lyrics.pop();
    }
    if let Some(stroke) = &mut beat.stroke
        && let StrokeKind::Brush { length, early } = &mut stroke.kind
    {
        let ticks = (length.to_f64() * TICKS as f64).round().max(0.0);
        *length = Rational::new(ticks as i64, TICKS);
        *early = (*early).min(MAX_STRUM_EARLY);
    }
    let marks = &mut beat.marks;
    marks.tremolo_picking = marks.tremolo_picking.min(3);
    issues.add(ExportIssue::RingBreaks, marks.ring_break);
    marks.ring_break = false;
    if marks.slap == Some(Slap::Tap) {
        marks.slap = None;
        for note in &mut beat.notes {
            note.effects.tapped = true;
        }
    }
    let mut curves = [&mut marks.whammy].into_iter().collect::<Vec<_>>();
    curves.extend(beat.notes.iter_mut().map(|n| &mut n.effects.bend));
    for curve in curves.into_iter().flatten() {
        let (fitted, exact) = one_middle(curve);
        issues.add(ExportIssue::BendCurves, !exact);
        *curve = fitted;
    }
    beat.dynamic = dynamic(beat, issues);
    for note in &mut beat.notes {
        let effects = &mut note.effects;
        effects.dynamic = None;
        if let Some(harmonic) = &mut effects.harmonic {
            harmonic.kind = clean(&harmonic.kind).trim().to_string();
        }
    }
}

/// The dynamic of a beat, for all of its notes: their own if they agree, else the loudest.
fn dynamic(beat: &Beat, issues: &mut Issues) -> Dynamic {
    let of = |note: &Note| note.effects.dynamic.unwrap_or(beat.dynamic);
    let loudest = beat.notes.iter().map(of).max_by_key(|&d| d as u8);
    let loudest = loudest.unwrap_or(beat.dynamic);
    let differ = beat.notes.iter().any(|note| of(note) != loudest);
    issues.add(ExportIssue::NoteDynamics, differ);
    loudest
}

/// A curve whose two middle points have the same value, the only one a file has; and whether it
/// is the same curve.
pub(super) fn one_middle(bend: &Bend) -> (Bend, bool) {
    if bend.middle1.1 == bend.middle2.1 {
        return (*bend, true);
    }
    let points = bend.points();
    let of = |origin, middle: [(f32, f32); 2], destination| Bend {
        origin,
        middle1: middle[0],
        middle2: middle[1],
        destination,
    };
    const NONE: [(f32, f32); 2] = [(0.0, 0.0); 2];
    let candidate = match points[..] {
        [a, z] => of(a, NONE, z),
        [a, m, z] => of(a, [m, m], z),
        // A stretch without a change at either end needs no point of its own.
        [a, m, n, z] if a.1 == m.1 => of(m, [n, n], z),
        [a, m, n, z] if n.1 == z.1 => of(a, [m, m], n),
        _ => *bend,
    };
    if candidate.middle1.1 == candidate.middle2.1 && same_curve(&candidate, bend) {
        return (candidate, true);
    }
    // The one that is further from where the curve starts says more about it.
    let start = bend.origin.1;
    let further = (bend.middle1.1 - start).abs() >= (bend.middle2.1 - start).abs();
    let value = if further {
        bend.middle1.1
    } else {
        bend.middle2.1
    };
    let fitted = Bend {
        middle1: (bend.middle1.0, value),
        middle2: (bend.middle2.0, value),
        ..*bend
    };
    (fitted, false)
}

/// Whether two curves are the same at every point of either.
fn same_curve(a: &Bend, b: &Bend) -> bool {
    let (a, b) = (a.semitone_points(), b.semitone_points());
    let at = |points: &[(f64, f64)], x: f64| {
        let after = points.iter().position(|p| p.0 >= x);
        let after = after.and_then(|i| points.get(i));
        let before = points.iter().rev().find(|p| p.0 < x);
        match (before, after) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0),
            (Some(p), None) | (None, Some(p)) => p.1,
            (None, None) => 0.0,
        }
    };
    let mut places = a.iter().chain(&b).map(|p| p.0);
    places.all(|x| (at(&a, x) - at(&b, x)).abs() < 1e-6)
}

/// Notes the instrument has: each on a string or piece it has.
fn fit_pitches(notes: &mut Vec<Note>, player: &Player, board: &Fretboard) {
    let mut taken: Vec<u8> = Vec::new();
    for note in notes.iter() {
        if let NotePitch::Fretted { string, .. } = note.pitch {
            taken.push(string);
        }
    }
    notes.retain_mut(|note| match (player.kind, note.pitch) {
        (InstrumentKind::Fretted, NotePitch::Fretted { string, .. }) => {
            fit_trill(note, board.tuning.get(usize::from(string)), board.capo);
            usize::from(string) < player.strings
        }
        (InstrumentKind::Fretted, NotePitch::Pitched { midi }) => {
            let places = board.places(i32::from(midi));
            let free = places.into_iter().filter(|(s, _)| !taken.contains(s));
            let Some((string, fret)) = free.min_by_key(|&(_, fret)| fret) else {
                return false;
            };
            taken.push(string);
            note.pitch = NotePitch::Fretted { string, fret };
            // Its trill went to a pitch.
            let trill = note.effects.trill.map(i32::from);
            let trill = trill.map(|t| t - i32::from(midi) + i32::from(fret));
            note.effects.trill = trill.and_then(|t| u8::try_from(t).ok());
            true
        }
        (InstrumentKind::Pitched, NotePitch::Pitched { midi }) => midi <= 127,
        (InstrumentKind::Drums, NotePitch::Drum { piece }) => usize::from(piece) < player.pieces,
        _ => false,
    });
}

/// A trill goes to a note that MIDI has; nobody could hear another.
fn fit_trill(note: &mut Note, open: Option<&u8>, capo: i32) {
    let open = open.map_or(0, |&open| i32::from(open));
    let heard = |fret: &u8| open + capo + i32::from(*fret) <= 127;
    note.effects.trill = note.effects.trill.filter(heard);
}

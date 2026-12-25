// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Marked strums and arpeggios (#367) for every instrument that isn't played by the guitar
//! engine, which has its own hand (`guitar::score`): when each note of the beat is struck,
//! seen from the beat.

use model::{Beat, NotePitch, Stroke, StrokeDirection, StrokeKind};
use timing::Rational;

/// Seconds from one string to the next in a strum of natural length, as the guitar engine
/// has it for an average stroke: quicker when harder.
fn natural_gap(velocity: f32) -> f64 {
    0.0045 / (0.6 + 0.6 * f64::from(velocity))
}

/// Seconds from one string to the next in an arpeggio.
const ARPEGGIO_GAP: f64 = 0.04;

/// One stroke of a rasgueado (#185).
pub struct RasgueadoStroke {
    /// Where it starts and ends, in whole notes from the beat.
    pub start: Rational,
    pub end: Rational,
    /// When it strikes each note, like [`offsets`], in seconds from its own start.
    pub offsets: Option<Vec<f64>>,
}

/// The strokes of a beat with a rasgueado, none for any other beat. `seconds` turns written time
/// from the beat on into seconds of the performance.
pub fn rasgueado(
    beat: &Beat,
    velocity: f32,
    seconds: impl Fn(Rational) -> f64,
) -> Vec<RasgueadoStroke> {
    let Some(pattern) = beat.marks.rasgueado.filter(|_| beat.grace.is_none()) else {
        return Vec::new();
    };
    let length = beat.duration.length();
    pattern
        .strokes()
        .map(|(direction, from, to)| {
            let (start, end) = (length * from, length * to);
            let kind = StrokeKind::Brush {
                length: Rational::ZERO,
                early: 0,
            };
            let at = seconds(start);
            let most = 0.5 * (seconds(end) - at);
            let stroke = Stroke { direction, kind };
            let mut offsets = across(beat, stroke, velocity, at, |l| seconds(start + l) - at);
            // All strings are struck well before the next stroke.
            let widest = offsets.iter().flatten().copied().fold(0.0, f64::max);
            if widest > most {
                for offset in offsets.iter_mut().flatten() {
                    *offset *= most / widest;
                }
            }
            RasgueadoStroke {
                start,
                end,
                offsets,
            }
        })
        .collect()
}

/// Seconds from the beat to where each note of `beat` is struck (negative: before it), one
/// for each note; `None` where nothing marks a strum or there is nothing to spread. A tied
/// note isn't struck and gets 0. `start` is when the beat is played: nothing sounds before
/// the performance begins. `seconds` is how long a stretch of written time from the beat on
/// lasts.
pub fn offsets(
    beat: &Beat,
    velocity: f32,
    start: f64,
    seconds: impl Fn(Rational) -> f64,
) -> Option<Vec<f64>> {
    across(beat, beat.stroke?, velocity, start, seconds)
}

/// [`offsets`] of a given stroke.
fn across(
    beat: &Beat,
    stroke: Stroke,
    velocity: f32,
    start: f64,
    seconds: impl Fn(Rational) -> f64,
) -> Option<Vec<f64>> {
    let Stroke { direction, kind } = stroke;
    if kind == StrokeKind::Pick || beat.grace.is_some() {
        return None;
    }
    // Strings where there are strings, else keys: a note's place on the way.
    let place = |pitch: NotePitch| match pitch {
        NotePitch::Fretted { string, .. } => Some(f64::from(string)),
        NotePitch::Pitched { midi } => Some(f64::from(midi)),
        NotePitch::Drum { .. } => None,
    };
    let mut struck = Vec::new();
    for note in beat.notes.iter().filter(|n| !n.tied) {
        struck.push(place(note.pitch)?);
    }
    struck.sort_by(f64::total_cmp);
    let (lowest, highest) = (*struck.first()?, *struck.last()?);
    if lowest == highest {
        return None;
    }
    let keys = matches!(beat.notes[0].pitch, NotePitch::Pitched { .. });
    // The pick crosses strings that aren't played too; a hand goes from key to key.
    let steps = if keys {
        (struck.len() - 1) as f64
    } else {
        highest - lowest
    };
    let half = 0.5 * seconds(beat.duration.length());
    let (spread, early) = match kind {
        StrokeKind::Brush { length, early } => (
            if length > Rational::ZERO {
                seconds(length)
            } else {
                (natural_gap(velocity) * steps).min(half)
            },
            f64::from(early) / f64::from(model::MAX_STRUM_EARLY),
        ),
        _ => ((ARPEGGIO_GAP * steps).min(half), 0.0),
    };
    let lead = (-spread * early).max(-start);
    let along = |at: f64| {
        let up = if keys {
            struck.partition_point(|&s| s < at) as f64 / steps
        } else {
            (at - lowest) / steps
        };
        match direction {
            StrokeDirection::Down => up,
            StrokeDirection::Up => 1.0 - up,
        }
    };
    Some(
        beat.notes
            .iter()
            .map(|n| match place(n.pitch) {
                Some(at) if !n.tied => lead + spread * along(at),
                _ => 0.0,
            })
            .collect(),
    )
}

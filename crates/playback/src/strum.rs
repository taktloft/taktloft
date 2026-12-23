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
    let Stroke { direction, kind } = beat.stroke?;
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

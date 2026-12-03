// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stroke marks (issue #140). A brush (strum) or an arpeggio is an arrow left of the chord,
//! on the five-line staff and on the tab, from its highest note to its lowest: a straight
//! line for a brush, a wavy one for an arpeggio. A down-stroke (from the low strings to the
//! high ones) points up, towards the higher notes, an up-stroke down, as Guitar Pro and
//! alphaTab draw them. Pick strokes are down-bow and up-bow signs in the marks lane above
//! the staff that shows the techniques (`marks.rs`).

use model::{Beat, StrokeDirection, StrokeKind};

use super::{Builder, MUSIC};
use crate::glyphs::Smufl;

const LINE: f32 = 0.12;
/// Size of the arrowhead.
const ARROWHEAD: f32 = 2.0;
/// Gap between the arrow and the notes (or what is left of them).
const GAP: f32 = 0.35;
/// Half the width the arrow takes.
const HALF: f32 = 0.3;
/// The wave of an arpeggio: how far it swings to each side, and its length per swing.
const WAVE: f32 = 0.18;
const WAVE_STEP: f32 = 0.3;
/// Room left for the arrowhead at the end of the line.
const HEAD: f32 = 0.45;
/// The shortest arrow (a single note).
const MIN_LENGTH: f32 = 2.0;
/// Size of the pick-stroke signs.
pub(super) const PICK_SIZE: f32 = MUSIC * 0.75;

/// The arrow a beat shows: (points up, wavy), for a brush or an arpeggio on a beat with notes.
pub(super) fn arrow(beat: &Beat) -> Option<(bool, bool)> {
    let stroke = beat.stroke?;
    if beat.notes.is_empty() {
        return None;
    }
    let wavy = match stroke.kind {
        StrokeKind::Pick => return None,
        StrokeKind::Brush { .. } => false,
        StrokeKind::Arpeggio => true,
    };
    Some((stroke.direction == StrokeDirection::Down, wavy))
}

/// The down-bow or up-bow sign of a beat's pick stroke.
pub(super) fn pick_glyph(beat: &Beat) -> Option<Smufl> {
    let stroke = beat.stroke?;
    match (stroke.kind, stroke.direction) {
        (StrokeKind::Pick, StrokeDirection::Down) => Some(Smufl::StringsDownBow),
        (StrokeKind::Pick, StrokeDirection::Up) => Some(Smufl::StringsUpBow),
        _ => None,
    }
}

impl Builder<'_, '_> {
    /// Draws a beat's brush or arpeggio arrow left of `left` (relative to the beat), from
    /// `top` to `bottom`. Returns the new left edge, `left` when the beat has no arrow.
    pub(super) fn stroke_arrow(
        &mut self,
        beat: &Beat,
        left: f32,
        top: f32,
        bottom: f32,
        role: u8,
    ) -> f32 {
        let Some((up, wavy)) = arrow(beat) else {
            return left;
        };
        let (mut top, mut bottom) = (top, bottom);
        let short = MIN_LENGTH - (bottom - top);
        if short > 0.0 {
            top -= short / 2.0;
            bottom += short / 2.0;
        }
        let x = left - GAP - HALF;
        // The line runs from the tail to the arrowhead's base.
        let (from, to) = if up {
            (bottom, top + HEAD)
        } else {
            (top, bottom - HEAD)
        };
        if wavy {
            let steps = ((to - from).abs() / WAVE_STEP).round().max(1.0) as usize;
            let step = (to - from) / steps as f32;
            let mut previous = (x, from);
            for k in 1..=steps {
                let side = if k == steps {
                    0.0
                } else if k % 2 == 1 {
                    WAVE
                } else {
                    -WAVE
                };
                let next = (x + side, from + step * k as f32);
                self.display
                    .line(previous.0, previous.1, next.0, next.1, LINE, role);
                previous = next;
            }
        } else {
            self.display.line(x, from, x, to, LINE, role);
        }
        self.arrowhead(x, if up { top } else { bottom }, up, ARROWHEAD, role);
        x - HALF
    }
}

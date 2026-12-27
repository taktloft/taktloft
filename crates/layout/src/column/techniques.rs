// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Guitar techniques in the lanes above a staff (`crate::Lanes`): palm mute and let ring
//! with dashed lines, vibrato as a wavy line, harmonic types, and bends as arrows that rise
//! from the fret number with "full", "½", … above them.

use std::f32::consts::FRAC_PI_2;

use model::{Beat, InstrumentKind, Note, Rasgueado, Switch, Vibrato, slide};

use super::Builder;
use super::marks::spread;
use crate::Lanes;
use crate::curves::{dashed, saw_tooth};
use crate::display::{DisplayList, color};
use crate::glyphs::{GlyphId, Smufl, text_width};
use crate::notation::{bend_label, bend_shape};
use crate::rows::Row;

const SCRAPE_LENGTH: f32 = 2.6;
const SCRAPE_RISE: f32 = 1.4;
const LANE_TEXT: f32 = 1.1;
const LANE_LINE: f32 = 0.1;
/// From a lane's baseline up to where its dashed line runs.
const LINE_ABOVE_BASELINE: f32 = 0.4;
const VIBRATO_SIZE: f32 = 3.0;
const BEND_LINE: f32 = 0.12;
const BEND_STEP: f32 = 1.3;
const BEND_TEXT: f32 = 1.0;
const ARROWHEAD: f32 = 2.4;

/// Room a bend needs to the right of its fret number.
pub(super) fn bend_width(note: &Note) -> f32 {
    note.effects
        .bend
        .as_ref()
        .and_then(bend_shape)
        .map_or(0.0, |shape| {
            if note.tied && shape.steps.is_empty() {
                return 0.0; // a bend held over a tie: nothing is drawn
            }
            // The arrows, and half of the last label beyond the last one.
            let label = shape.steps.last().copied().unwrap_or(shape.start);
            BEND_STEP * shape.steps.len() as f32
                + text_width(&bend_label(label)) * BEND_TEXT / 2.0
                + 0.4
        })
}

/// The jagged line of a pick scrape from (`x`, `y`) on, up or down. Returns where it ends;
/// nothing for a note without one.
pub(super) fn pick_scrape(list: &mut DisplayList, note: &Note, x: f32, y: f32, role: u8) -> f32 {
    let flags = note.effects.slide_flags;
    let rise = if flags & slide::SCRAPE_UP != 0 {
        -SCRAPE_RISE
    } else if flags & slide::SCRAPE_DOWN != 0 {
        SCRAPE_RISE
    } else {
        return 0.0;
    };
    let to = (x + SCRAPE_LENGTH, y + rise / 2.0);
    saw_tooth(list, (x, y - rise / 2.0), to, 0.22, 0.4, role);
    to.0
}

/// What happens at one point in time on a staff, over all its voices.
pub(super) struct Moment<'a> {
    pub(super) x: f32,
    pub(super) left: f32,
    right: f32,
    pub(super) beats: Vec<&'a Beat>,
    /// The beats before and after these in their voices.
    previous: Vec<&'a Beat>,
    next: Vec<&'a Beat>,
    shapes: Vec<usize>,
    /// A grace beat with a technique ([`Builder::grace_shapes`]).
    grace: Option<usize>,
}

/// Whether anything of a grace beat is shown above the staff. Others don't interrupt the lines
/// of the beats around them.
fn has_technique(beat: &Beat) -> bool {
    let marks = &beat.marks;
    let marked = marks.fade.is_some() || marks.slap.is_some() || marks.bar_vibrato.is_some();
    marked
        || marks.whammy.is_some()
        || beat.notes.iter().any(|note| {
            let e = &note.effects;
            let held = e.palm_mute || e.let_ring || e.tapped;
            let shaped = e.vibrato.is_some() || e.bend.is_some() || e.harmonic.is_some();
            held || shaped || e.trill.is_some()
        })
}

fn harmonic_text(kind: &str) -> &'static str {
    match kind {
        "Natural" => "N.H.",
        "Artificial" => "A.H.",
        "Pinch" => "P.H.",
        "Tap" => "T.H.",
        "Semi" => "S.H.",
        "Feedback" => "Fdbk.",
        _ => "Harm.",
    }
}

impl<'a> Builder<'a, '_> {
    pub(super) fn draw_techniques(&mut self, x: &[f32], width: f32) {
        let layout = self.cx.layout;
        for staff in &layout.model_staves {
            let drawn = staff.technique_staff();
            let Some(drawn) = drawn.filter(|_| staff.kind != InstrumentKind::Drums) else {
                continue;
            };
            let lanes = layout.lanes[drawn];
            if lanes.techniques() == Lanes::default() {
                continue;
            }
            let moments = self.moments(drawn, x);
            if moments.is_empty() {
                continue;
            }
            if let Some(y) = lanes.let_ring {
                self.row(drawn, Row::LetRing);
                // A ring break (#697) ends the line before its beat and starts a new one there.
                let has = |b: &Beat| b.notes.iter().any(|n| n.effects.let_ring).then_some("");
                self.lane_line(&moments, has, true, "let ring", y, width);
            }
            if let Some(y) = lanes.palm_mute {
                self.row(drawn, Row::PalmMute);
                let has = |b: &Beat| b.notes.iter().any(|n| n.effects.palm_mute).then_some("");
                self.lane_line(&moments, has, false, "P.M.", y, width);
            }
            if let Some(y) = lanes.rasgueado {
                self.row(drawn, Row::Rasgueado);
                let has = |b: &Beat| {
                    let pattern = b.marks.rasgueado.filter(|_| !b.is_rest());
                    pattern.map(Rasgueado::fingers)
                };
                self.lane_line(&moments, has, false, "rasg. ", y, width);
            }
            if let Some(y) = lanes.harmonic {
                self.row(drawn, Row::Harmonic);
                let labels: Vec<(f32, &str)> = moments
                    .iter()
                    .filter_map(|moment| {
                        let harmonic = moment
                            .beats
                            .iter()
                            .flat_map(|b| &b.notes)
                            .find_map(|n| n.effects.harmonic.as_ref())?;
                        Some((moment.x, harmonic_text(&harmonic.kind)))
                    })
                    .collect();
                let centres: Vec<f32> = labels.iter().map(|l| l.0).collect();
                let widths: Vec<f32> = labels.iter().map(|l| text_width(l.1) * LANE_TEXT).collect();
                for ((_, text), left) in labels.iter().zip(spread(&centres, &widths)) {
                    self.display.text(text, left, y, LANE_TEXT, color::INK);
                }
            }
            if let Some(y) = lanes.vibrato {
                self.row(drawn, Row::Vibrato);
                for (k, moment) in moments.iter().enumerate() {
                    let notes = moment.beats.iter().flat_map(|b| &b.notes);
                    let Some(vibrato) = notes.filter_map(|n| n.effects.vibrato).max() else {
                        continue;
                    };
                    let end = moments.get(k + 1).map_or(width - 0.4, |m| m.x - 0.6);
                    self.vibrato(vibrato, moment.x - 0.4, end, y);
                }
            }
            if let Some(y) = lanes.bar_vibrato {
                self.row(drawn, Row::BarVibrato);
                for (k, moment) in moments.iter().enumerate() {
                    let beats = moment.beats.iter().filter(|b| !b.is_rest());
                    let Some(vibrato) = beats.filter_map(|b| b.marks.bar_vibrato).max() else {
                        continue;
                    };
                    let from = moment.x - 0.4;
                    let end = moments.get(k + 1).map_or(width - 0.4, |m| m.x - 0.6);
                    let to = end.max(from + 1.0);
                    let (swing, step) = match vibrato {
                        Vibrato::Slight => (0.2, 0.45),
                        Vibrato::Wide => (0.42, 0.7),
                    };
                    saw_tooth(
                        &mut self.display,
                        (from, y),
                        (to, y),
                        swing,
                        step,
                        color::INK,
                    );
                }
            }
            if let Some(y) = lanes.marks {
                self.row(drawn, Row::Marks);
                self.draw_marks_lane(&moments, y, width);
            }
            if let Some(y) = lanes.whammy {
                self.row(drawn, Row::Whammy);
                self.draw_whammy(&moments, y, width);
            }
            if let Some(top) = lanes.bend {
                self.row(drawn, Row::Notes);
                for moment in &moments {
                    for &s in &moment.shapes {
                        self.voice_of(s);
                        self.bends(s, moment.x, top);
                    }
                    if let Some(g) = moment.grace {
                        self.grace_bends(g, moment.x, top);
                    }
                }
                self.display.voice = 0;
            }
        }
    }

    /// The beats on a drawn staff, by point in time.
    fn moments(&self, drawn: usize, x: &[f32]) -> Vec<Moment<'a>> {
        let mut shapes: Vec<usize> = (0..self.shapes.len())
            .filter(|&s| self.shapes[s].staff == drawn)
            .collect();
        shapes.sort_by_key(|&s| (self.slots[self.shapes[s].slot].event, s));
        let mut moments: Vec<Moment<'a>> = Vec::new();
        let mut last_event = usize::MAX;
        for s in shapes {
            let shape = &self.shapes[s];
            let slot = &self.slots[shape.slot];
            let at = x[slot.event];
            if slot.event != last_event {
                last_event = slot.event;
                moments.push(Moment {
                    x: at,
                    left: at + shape.left,
                    right: at + shape.right,
                    beats: Vec::new(),
                    previous: Vec::new(),
                    next: Vec::new(),
                    shapes: Vec::new(),
                    grace: None,
                });
            }
            let moment = moments.last_mut().expect("just pushed");
            moment.left = moment.left.min(at + shape.left);
            moment.right = moment.right.max(at + shape.right);
            moment.beats.push(slot.beat);
            moment.previous.extend(slot.previous);
            moment.next.extend(slot.next);
            moment.shapes.push(s);
        }
        let graces = self.grace_shapes.iter().enumerate();
        let mut graces = graces
            .filter(|(_, g)| g.staff == drawn && has_technique(g.beat))
            .map(|(k, g)| {
                let at = x[g.event] + g.x;
                Moment {
                    x: at,
                    left: at - g.left,
                    right: at + g.right,
                    beats: vec![g.beat],
                    previous: Vec::new(),
                    next: Vec::new(),
                    shapes: Vec::new(),
                    grace: Some(k),
                }
            })
            .peekable();
        if graces.peek().is_some() {
            moments.extend(graces);
            moments.sort_by(|a, b| a.x.total_cmp(&b.x));
        }
        moments
    }

    /// A technique shown as a label and a dashed line over the beats that have it, ending
    /// in a short hook ("P.M. ‐ ‐ ‐┐"). A line that goes on into the next column runs to
    /// the edge, and one that comes from the previous column starts at the edge, without
    /// its label.
    fn lane_line(
        &mut self,
        moments: &[Moment],
        has: impl Fn(&Beat) -> Option<&'static str>,
        split_at_ring_breaks: bool,
        label: &str,
        baseline: f32,
        width: f32,
    ) {
        let any = |beats: &[&Beat]| beats.iter().find_map(|b| has(b));
        // A grace beat without the technique doesn't end the line.
        let moments: Vec<&Moment> = moments
            .iter()
            .filter(|m| m.grace.is_none() || any(&m.beats).is_some())
            .collect();
        let kinds: Vec<_> = moments.iter().map(|m| any(&m.beats)).collect();
        let broken =
            |beats: &[&Beat]| split_at_ring_breaks && beats.iter().any(|b| b.marks.ring_break);
        let line_y = baseline - LINE_ABOVE_BASELINE;
        let mut k = 0;
        while k < moments.len() {
            let Some(kind) = kinds[k] else {
                k += 1;
                continue;
            };
            let full = format!("{label}{kind}");
            let a = k;
            while k + 1 < moments.len()
                && kinds[k + 1] == Some(kind)
                && !broken(&moments[k + 1].beats)
            {
                k += 1;
            }
            let b = k;
            k += 1;
            // The line carries on from, or into, the next system unless a ring break is there.
            let from_edge =
                a == 0 && any(&moments[a].previous) == Some(kind) && !broken(&moments[a].beats);
            let to_edge = b + 1 == moments.len()
                && any(&moments[b].next) == Some(kind)
                && !broken(&moments[b].next);
            // To the end of the last beat: where the next one starts.
            let end = if to_edge {
                width
            } else {
                moments
                    .get(b + 1)
                    .map_or(width - 0.6, |m| m.left - 0.3)
                    .max(moments[b].right + 0.3)
            };
            let mut line_start = 0.0;
            if !from_edge {
                let start = moments[a].left;
                // A run cut short by a ring break (or another rasgueado) may be too short for its
                // label: the fingers alone or only the line and its end are drawn, so the label
                // doesn't run into the next one.
                let cut_short = b + 1 < moments.len()
                    && (broken(&moments[b + 1].beats) || kinds[b + 1].is_some());
                let fits = |label: &&str| {
                    !label.is_empty()
                        && (!cut_short || start + text_width(label) * LANE_TEXT + 0.6 <= end)
                };
                line_start = match [full.as_str(), kind].into_iter().find(fits) {
                    Some(label) => {
                        let list = &mut self.display;
                        let w = list.text(label, start, baseline, LANE_TEXT, color::INK);
                        start + w + 0.3
                    }
                    None => start,
                };
            }
            if end > line_start + 0.3 && self.style().switch(Switch::TechniqueLines) {
                dashed(
                    &mut self.display,
                    line_start,
                    end,
                    line_y,
                    LANE_LINE,
                    color::INK,
                );
                if !to_edge {
                    self.display.line(
                        end - LANE_LINE / 2.0,
                        line_y,
                        end - LANE_LINE / 2.0,
                        line_y + 0.5,
                        LANE_LINE,
                        color::INK,
                    );
                }
            }
        }
    }

    /// A wavy line from `x1` to `x2`, centred on `y`.
    fn vibrato(&mut self, vibrato: Vibrato, x1: f32, x2: f32, y: f32) {
        let glyph = GlyphId::from(match vibrato {
            Vibrato::Slight => Smufl::WiggleTrill,
            Vibrato::Wide => Smufl::GuitarWideVibratoStroke,
        });
        let metrics = glyph.metrics();
        let step = metrics.advance.max(glyph.width()) * VIBRATO_SIZE;
        let baseline = y + (metrics.bbox[1] + metrics.bbox[3]) / 2.0 * VIBRATO_SIZE;
        let count = (((x2 - x1) / step).floor() as usize).max(1);
        for k in 0..count {
            self.display.glyph(
                glyph,
                x1 + k as f32 * step - metrics.bbox[0] * VIBRATO_SIZE,
                baseline,
                VIBRATO_SIZE,
                color::INK,
            );
        }
    }

    /// The bends of one beat on a tab staff. `top`: the height their arrows reach.
    fn bends(&mut self, shape: usize, at: f32, top: f32) {
        let s = &self.shapes[shape];
        let beat = self.slots[s.slot].beat;
        let frets: Vec<_> = self.frets[s.frets.clone()].to_vec();
        let staff_top = self.cx.layout.staves[s.staff].top;
        for fret in frets {
            if let Some(note) = beat.notes.get(usize::from(fret.note)) {
                self.bend(note, at, (fret.half, fret.y), (staff_top, top));
            }
        }
    }

    fn grace_bends(&mut self, grace: usize, at: f32, top: f32) {
        let shape = &self.grace_shapes[grace];
        let beat = shape.beat;
        let staff_top = self.cx.layout.staves[shape.staff].top;
        self.display.voice = shape.voice + 1;
        for drawn in shape.notes.clone() {
            let note = &beat.notes[usize::from(drawn.note)];
            self.bend(note, at, (drawn.half, drawn.y), (staff_top, top));
        }
    }

    /// The bend of a note whose number at `at` is twice `half` wide, on a staff that starts at
    /// `staff_top`.
    fn bend(&mut self, note: &Note, at: f32, (half, y): (f32, f32), (staff_top, top): (f32, f32)) {
        let Some(shape) = note.effects.bend.as_ref().and_then(bend_shape) else {
            return;
        };
        // Where a released bend comes back down to: just above the staff.
        let rest = staff_top - 0.4;
        let mut point = (at + half + 0.1, y - 0.3);
        let mut level = 0;
        if shape.start > 0 && note.tied {
            // A bend that goes on over a tie: it continues from the top.
            point = (at, top);
            level = shape.start;
        } else if shape.start > 0 {
            // A pre-bend: straight up from the number.
            let x = at;
            self.display
                .line(x, y - 0.7, x, top + 0.5, BEND_LINE, color::INK);
            self.arrowhead(x, top, true, ARROWHEAD, color::INK);
            self.bend_label(shape.start, x, top);
            point = (x, top);
            level = shape.start;
        }
        for &value in &shape.steps {
            let up = value > level;
            let end = (
                point.0 + BEND_STEP,
                if value == 0 {
                    rest
                } else if up {
                    top
                } else {
                    top + 0.9
                },
            );
            let tip = if up { end.1 + 0.5 } else { end.1 - 0.5 };
            self.bend_curve(point, (end.0, tip));
            self.arrowhead(end.0, end.1, up, ARROWHEAD, color::INK);
            if value > 0 {
                self.bend_label(value, end.0, if up { end.1 } else { top });
            }
            point = (end.0, end.1);
            level = value;
        }
    }

    /// A quarter of an ellipse: leaves `from` horizontally and arrives at `to` vertically.
    fn bend_curve(&mut self, from: (f32, f32), to: (f32, f32)) {
        let segments = 10;
        let point = |t: f32| {
            let angle = t * FRAC_PI_2;
            (
                from.0 + (to.0 - from.0) * angle.sin(),
                from.1 + (to.1 - from.1) * (1.0 - angle.cos()),
            )
        };
        let mut previous = point(0.0);
        for k in 1..=segments {
            let next = point(k as f32 / segments as f32);
            self.display.line(
                previous.0,
                previous.1,
                next.0,
                next.1,
                BEND_LINE,
                color::INK,
            );
            previous = next;
        }
    }

    /// An arrowhead of size `size` with its tip at (x, y), pointing up or down.
    pub(super) fn arrowhead(&mut self, x: f32, y: f32, up: bool, size: f32, role: u8) {
        let glyph = GlyphId::from(if up {
            Smufl::ArrowheadBlackUp
        } else {
            Smufl::ArrowheadBlackDown
        });
        let bbox = glyph.metrics().bbox;
        let left = x - (bbox[0] + bbox[2]) / 2.0 * size;
        let baseline = if up {
            y + bbox[3] * size
        } else {
            y + bbox[1] * size
        };
        self.display.glyph(glyph, left, baseline, size, role);
    }

    fn bend_label(&mut self, value: u32, x: f32, top: f32) {
        let label = bend_label(value);
        let w = text_width(&label) * BEND_TEXT;
        self.display
            .text(&label, x - w / 2.0, top - 0.25, BEND_TEXT, color::INK);
    }
}

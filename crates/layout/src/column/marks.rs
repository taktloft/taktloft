// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Marks of a whole beat: tremolo picking (slashes on the stem), and in the lanes above the
//! staff trills, slap, pop and tap, pick strokes (down-bow and up-bow signs), fades
//! (hairpins) and the whammy bar's curve.

use model::{Beat, Fade, Golpe, Note, Slap, Switch};

use super::strokes::{PICK_SIZE, pick_glyph};
use super::techniques::Moment;
use super::{Bare, Builder, MUSIC};
use crate::display::{DisplayList, color};
use crate::glyphs::{GlyphId, Smufl, text_width};
use crate::notation::bend_label;
use crate::rows::Row;

const LANE_TEXT: f32 = 1.1;
const LINE: f32 = 0.12;
/// From a boxed label to the middle of its box's sides.
const BOX_PAD: f32 = 0.25;
const GOLPE_SIZE: f32 = MUSIC * 0.8;
/// Gap kept between two labels of one lane.
const LABEL_GAP: f32 = 0.35;
/// Height of a fade's wedge at its thick end, and the bars it is filled with: they overlap a
/// little there.
const WEDGE: f32 = 0.8;
const WEDGE_BAR: f32 = 0.13;
const WEDGE_BARS: u8 = 8;
/// How far the whammy bar's curve moves per whole tone, and the limits it is kept in.
const WHAMMY_PER_TONE: f32 = 0.55;
const WHAMMY_UP: f32 = 0.9;
const WHAMMY_DOWN: f32 = 1.9;
/// Size of the tremolo slashes on a tab staff's rhythm stems, relative to standard notation.
const TAB_SLASH_SIZE: f32 = 0.8;
/// Distance between the stem's tip and the nearest slash, and what a flag takes of the stem.
const SLASH_FROM_TIP: f32 = 0.5;
/// Space between a stemless note's edge and its tremolo slashes.
const BARE_SLASH_GAP: f32 = 0.9;
const FLAG_REACH: f32 = 1.3;
const FLAG_STEP: f32 = 0.8;
const TRILL_SIZE: f32 = MUSIC * 0.8;

/// The text of a beat's slap, pop or tap mark.
pub(super) fn slap_text(beat: &Beat) -> Option<&'static str> {
    match beat.marks.slap {
        Some(Slap::Slap) => Some("S"),
        Some(Slap::Pop) => Some("P"),
        Some(Slap::Tap) => Some("T"),
        None => beat.notes.iter().any(|n| n.effects.tapped).then_some("T"),
    }
}

pub(super) fn has_trill(note: &Note) -> bool {
    note.effects.trill.is_some()
}

/// A label (text or glyph) in a lane.
enum Label {
    Text(&'static str),
    /// A music glyph, and its size.
    Glyph(Smufl, f32),
    /// A text in a box.
    Boxed(&'static str),
}

impl Label {
    fn width(&self) -> f32 {
        match self {
            Label::Text(text) => text_width(text) * LANE_TEXT,
            Label::Glyph(glyph, size) => GlyphId::from(*glyph).width() * size,
            Label::Boxed(text) => text_width(text) * LANE_TEXT + 2.0 * BOX_PAD,
        }
    }
}

/// Where labels of one lane go so that none overlaps the one before it: each is centred on
/// its point in time (`centres`) unless that would touch its left neighbour, and then moves
/// right. Returns the left edge of each label.
pub(crate) fn spread(centres: &[f32], widths: &[f32]) -> Vec<f32> {
    let mut lefts = Vec::with_capacity(centres.len());
    let mut edge = f32::MIN / 2.0;
    for (&centre, &width) in centres.iter().zip(widths) {
        let left = (centre - width / 2.0).max(edge + LABEL_GAP);
        lefts.push(left);
        edge = left + width;
    }
    lefts
}

impl Builder<'_, '_> {
    /// The marks lane (trill, slap/pop/tap, fades) of a staff whose moments are `moments`.
    pub(super) fn draw_marks_lane(&mut self, moments: &[Moment], baseline: f32, width: f32) {
        let picks = self.style().switch(Switch::PickStrokes);
        let mut labels: Vec<(f32, Label)> = Vec::new();
        for moment in moments {
            if moment.beats.iter().flat_map(|b| &b.notes).any(has_trill) {
                labels.push((moment.x, Label::Glyph(Smufl::OrnamentTrill, TRILL_SIZE)));
            }
            if let Some(glyph) = moment
                .beats
                .iter()
                .find_map(|b| pick_glyph(b))
                .filter(|_| picks)
            {
                labels.push((moment.x, Label::Glyph(glyph, PICK_SIZE)));
            }
            if let Some(text) = moment.beats.iter().find_map(|b| slap_text(b)) {
                labels.push((moment.x, Label::Text(text)));
            }
            // A knock with a finger is an asterisk, one with the thumb (p) a letter in a box.
            match moment.beats.iter().find_map(|b| b.marks.golpe) {
                Some(Golpe::Finger) => {
                    labels.push((moment.x, Label::Glyph(Smufl::GuitarGolpe, GOLPE_SIZE)));
                }
                Some(Golpe::Thumb) => labels.push((moment.x, Label::Boxed("p"))),
                None => {}
            }
        }
        let centres: Vec<f32> = labels.iter().map(|l| l.0).collect();
        let widths: Vec<f32> = labels.iter().map(|l| l.1.width()).collect();
        for ((_, label), left) in labels.iter().zip(spread(&centres, &widths)) {
            match label {
                Label::Text(text) => {
                    self.display
                        .text(text, left, baseline, LANE_TEXT, color::INK);
                }
                Label::Boxed(text) => {
                    let at = left + BOX_PAD;
                    let width = self.display.text(text, at, baseline, LANE_TEXT, color::INK);
                    let (x1, x2) = (left, at + width + BOX_PAD);
                    let (y1, y2) = (baseline - 0.8, baseline + 0.35);
                    for (a, b) in [
                        ((x1, y1), (x2, y1)),
                        ((x1, y2), (x2, y2)),
                        ((x1, y1), (x1, y2)),
                        ((x2, y1), (x2, y2)),
                    ] {
                        self.display.line(a.0, a.1, b.0, b.1, LINE, color::INK);
                    }
                }
                Label::Glyph(glyph, size) => {
                    let glyph = GlyphId::from(*glyph);
                    let bbox = glyph.metrics().bbox;
                    self.display
                        .glyph(glyph, left - bbox[0] * size, baseline, *size, color::INK);
                }
            }
        }
        for (k, moment) in moments.iter().enumerate() {
            let Some(fade) = moment.beats.iter().find_map(|b| b.marks.fade) else {
                continue;
            };
            let from = moment.x - 0.3;
            let to = moments.get(k + 1).map_or(width - 0.6, |m| m.x - 0.6);
            if to > from + 0.8 {
                self.wedge(fade, from, to, baseline - 0.4);
            }
        }
    }

    /// A fade as a filled wedge, which can't be taken for a hairpin (#828): a fade in grows, a
    /// fade out shrinks, a swell does both. Filled with bars that fan out from the point.
    fn wedge(&mut self, fade: Fade, from: f32, to: f32, y: f32) {
        let mid = (from + to) / 2.0;
        let reach = (WEDGE - WEDGE_BAR) / 2.0;
        for k in 0..WEDGE_BARS {
            let at = y - reach + 2.0 * reach * f32::from(k) / f32::from(WEDGE_BARS - 1);
            let mut bar = |x1: f32, y1: f32, x2: f32, y2: f32| {
                self.display.beam(x1, y1, x2, y2, WEDGE_BAR, color::INK);
            };
            match fade {
                Fade::In => bar(from, y, to, at),
                Fade::Out => bar(from, at, to, y),
                Fade::VolumeSwell => {
                    bar(from, y, mid, at);
                    // Without the overlap a hairline shows between the halves.
                    bar(mid - 0.05, at, to, y);
                }
            }
        }
    }

    /// The whammy bar's curve of the beats that have one. `zero`: the y of the resting pitch.
    pub(super) fn draw_whammy(&mut self, moments: &[Moment], zero: f32, width: f32) {
        for (k, moment) in moments.iter().enumerate() {
            let Some(whammy) = moment.beats.iter().find_map(|b| b.marks.whammy) else {
                continue;
            };
            let from = moment.x;
            let to = moments
                .get(k + 1)
                .map_or(width - 0.6, |m| m.left - 0.4)
                .max(from + 2.0);
            let points = [
                whammy.origin,
                whammy.middle1,
                whammy.middle2,
                whammy.destination,
            ];
            let at = |(offset, value): (f32, f32)| {
                let dy = (-value / 100.0 * WHAMMY_PER_TONE).clamp(-WHAMMY_UP, WHAMMY_DOWN);
                (
                    from + (to - from) * offset.clamp(0.0, 100.0) / 100.0,
                    zero + dy,
                )
            };
            let mut previous = at(points[0]);
            for &point in &points[1..] {
                let next = at(point);
                if next != previous {
                    self.display
                        .line(previous.0, previous.1, next.0, next.1, LINE, color::INK);
                }
                previous = next;
            }
            // The deepest (or highest) point gets its size: "-½", "-full", "+½".
            let Some(extreme) = points
                .into_iter()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            else {
                continue;
            };
            if extreme.1.abs() >= 12.5 {
                let label = format!(
                    "{}{}",
                    if extreme.1 < 0.0 { "-" } else { "+" },
                    bend_label(extreme.1.abs().round() as u32)
                );
                let (x, y) = at(extreme);
                let w = text_width(&label) * 0.9;
                let baseline = if extreme.1 < 0.0 { y + 0.95 } else { y - 0.3 };
                self.display
                    .text(&label, x - w / 2.0, baseline, 0.9, color::INK);
            }
        }
    }

    /// Tremolo picking: slashes across the stems of the beats that have it. Called after the
    /// beams are drawn, which fix where the stems end.
    pub(super) fn draw_tremolo_picking(&mut self, x: &[f32]) {
        for s in 0..self.shapes.len() {
            let shape = &self.shapes[s];
            let slashes = self.slots[shape.slot].beat.marks.tremolo_picking.min(3);
            if slashes == 0 || self.slots[shape.slot].beat.is_rest() {
                continue;
            }
            self.row(shape.staff, Row::Notes);
            self.voice_of(s);
            let shape = &self.shapes[s];
            let slot = &self.slots[shape.slot];
            let Some(stem) = shape.stem else {
                if let Some(bare) = shape.bare {
                    draw_bare_tremolo(&mut self.display, x[slot.event], slashes, bare);
                }
                continue;
            };
            let glyph = GlyphId::from(match slashes {
                1 => Smufl::Tremolo1,
                2 => Smufl::Tremolo2,
                _ => Smufl::Tremolo3,
            });
            let size = if stem.tab {
                MUSIC * TAB_SLASH_SIZE
            } else {
                MUSIC
            };
            let bbox = glyph.metrics().bbox;
            let height = (bbox[3] - bbox[1]) * size;
            let (thickness, step) = if stem.tab { (0.4, 0.65) } else { (0.5, 0.75) };
            let beams = f32::from(stem.beams);
            // Room the beams (or the flag) take at the tip. Grouped beats have their beams
            // there, a single one has its flag.
            let grouped = shape.grouped;
            let taken = match (stem.beams, grouped) {
                (0, _) => 0.0,
                (_, true) => thickness + (beams - 1.0) * step,
                (_, false) => FLAG_REACH + (beams - 1.0) * FLAG_STEP,
            };
            let from_tip = taken + SLASH_FROM_TIP + height / 2.0;
            // Towards the notes: down from an up stem's tip, up from a down stem's (and from
            // a tab staff's rhythm stem, which hangs below the staff).
            let centre = if stem.up {
                stem.tip + from_tip
            } else {
                stem.tip - from_tip
            };
            let baseline = centre + (bbox[1] + bbox[3]) / 2.0 * size;
            let left = x[slot.event] + stem.x - (bbox[0] + bbox[2]) / 2.0 * size;
            let role = if stem.tab {
                color::TAB_RHYTHM
            } else {
                color::INK
            };
            self.display.glyph(glyph, left, baseline, size, role);
        }
        self.display.voice = 0;
    }
}

/// Tremolo picking on a note without a stem (a whole note): the slashes centred on the
/// beat, on the side a stem would be, clear of the notes.
fn draw_bare_tremolo(display: &mut DisplayList, x: f32, slashes: u8, bare: Bare) {
    let glyph = GlyphId::from(match slashes {
        1 => Smufl::Tremolo1,
        2 => Smufl::Tremolo2,
        _ => Smufl::Tremolo3,
    });
    let size = if bare.tab {
        MUSIC * TAB_SLASH_SIZE
    } else {
        MUSIC
    };
    let bbox = glyph.metrics().bbox;
    let height = (bbox[3] - bbox[1]) * size;
    let from_edge = BARE_SLASH_GAP + height / 2.0;
    let centre = if bare.up {
        bare.edge - from_edge
    } else {
        bare.edge + from_edge
    };
    let baseline = centre + (bbox[1] + bbox[3]) / 2.0 * size;
    let left = x - (bbox[0] + bbox[2]) / 2.0 * size;
    let role = if bare.tab {
        color::TAB_RHYTHM
    } else {
        color::INK
    };
    display.glyph(glyph, left, baseline, size, role);
}

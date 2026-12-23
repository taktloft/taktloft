// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chords above a staff: the name at the beat, and, when the chord shows one, a small
//! fretboard diagram (grid, dots, x and o over the strings, the number of its first fret, a
//! bar across the strings of a barre, the fingers under the strings). Every staff with chords
//! writes them above its own top staff; which staves those are is decided by the layout
//! (`Layout::chords`). The lanes they sit in are `SystemLanes::chord_name` and
//! `chord_diagram` for the first staff, `Lanes::chord_name` and `chord_diagram` for the
//! others.

use model::{Beat, Chord, Finger};

use super::Builder;
use super::marks::spread;
use crate::display::color;
use crate::glyphs::{GlyphId, Smufl, text_width};
use crate::rows::Row;

const NAME_SIZE: f32 = 1.7;
/// Distance between strings and between frets, in staff spaces.
const STRING_GAP: f32 = 0.8;
const FRET_GAP: f32 = 0.95;
/// Frets the grid shows.
const ROWS: usize = 5;
/// The row of x and o above the grid.
const SYMBOL_ROW: f32 = 1.1;
const GRID_LINE: f32 = 0.1;
const NUT: f32 = 0.3;
const DOT: f32 = 0.7;
const SYMBOL: f32 = 0.65;
const FRET_NUMBER_SIZE: f32 = 1.2;
/// Room left of the grid for the number of its first fret.
const NUMBER_ROOM: f32 = 0.9;
const FINGER_SIZE: f32 = 1.1;
/// From the last fret line of the grid to the baseline of the fingers.
const FINGER_BASELINE: f32 = 1.2;

/// How wide a chord's name and diagram are, centred on the beat.
fn chord_width(chord: &Chord, diagrams: bool) -> f32 {
    let name = text_width(&chord.name) * NAME_SIZE;
    if shows_diagram(chord, diagrams) {
        name.max(grid_width(chord) + 2.0 * NUMBER_ROOM)
    } else {
        name
    }
}

/// Whether a chord is drawn with its diagram; `diagrams` is false when the stylesheet hides
/// them.
fn shows_diagram(chord: &Chord, diagrams: bool) -> bool {
    diagrams && chord.show_diagram && chord.diagram.has_shape()
}

fn grid_width(chord: &Chord) -> f32 {
    chord.diagram.frets.len().saturating_sub(1) as f32 * STRING_GAP
}

impl Builder<'_, '_> {
    /// The chord of a beat of the staff whose chords are written, if it has one.
    fn chord_of(&self, model: usize, beat: &Beat) -> Option<&'_ Chord> {
        let staff = &self.cx.layout.model_staves[model];
        let id = beat.chord?;
        self.cx
            .score
            .tracks
            .get(staff.track)?
            .staves
            .get(staff.staff)?
            .chords
            .iter()
            .find(|chord| chord.id == id)
    }

    /// The lanes of the chords of the shown staff `model`: the baseline of the names, and the
    /// top of the diagrams' room.
    fn chord_lanes(&self, model: usize) -> (Option<f32>, Option<f32>) {
        let layout = self.cx.layout;
        if model == 0 {
            let lanes = layout.system_lanes();
            return (lanes.chord_name, lanes.chord_diagram);
        }
        let staff = &layout.model_staves[model];
        match staff.standard.or(staff.tab) {
            Some(drawn) => (
                layout.lanes[drawn].chord_name,
                layout.lanes[drawn].chord_diagram,
            ),
            None => (None, None),
        }
    }

    /// How far each event of the column has to keep clear to its left and right for the
    /// chord written at it: (drawn staff, event, half the width). Empty for scores without
    /// chords.
    pub(super) fn chord_reaches(&self) -> Vec<(usize, usize, f32)> {
        let mut reaches = Vec::new();
        for &(model, _) in &self.cx.layout.chords {
            let Some(drawn) = self.drawn_staves(model).next() else {
                continue;
            };
            for slot in self.slots.iter().filter(|slot| slot.model == model) {
                if let Some(chord) = self.chord_of(model, slot.beat) {
                    reaches.push((
                        drawn,
                        slot.event,
                        chord_width(chord, self.cx.layout.chord_diagrams()) / 2.0,
                    ));
                }
            }
        }
        reaches
    }

    pub(super) fn draw_chords(&mut self, x: &[f32]) {
        let layout = self.cx.layout;
        for &(model, _) in &layout.chords {
            self.draw_staff_chords(model, x);
        }
    }

    fn draw_staff_chords(&mut self, model: usize, x: &[f32]) {
        let (name_lane, diagram_lane) = self.chord_lanes(model);
        // One chord per point in time, however many voices have one there.
        let mut found: Vec<(f32, Chord)> = Vec::new();
        let mut last_event = usize::MAX;
        let mut slots: Vec<_> = self.slots.iter().filter(|s| s.model == model).collect();
        slots.sort_by_key(|slot| slot.event);
        for slot in slots {
            if slot.event == last_event {
                continue;
            }
            if let Some(chord) = self.chord_of(model, slot.beat) {
                last_event = slot.event;
                found.push((x[slot.event], chord.clone()));
            }
        }
        if found.is_empty() {
            return;
        }
        let staff = &self.cx.layout.model_staves[model];
        let Some(drawn) = staff.standard.or(staff.tab) else {
            return;
        };
        let centres: Vec<f32> = found.iter().map(|(x, _)| *x).collect();
        let diagrams = self.cx.layout.chord_diagrams();
        let widths: Vec<f32> = found
            .iter()
            .map(|(_, c)| chord_width(c, diagrams))
            .collect();
        for (((_, chord), left), width) in found.iter().zip(spread(&centres, &widths)).zip(&widths)
        {
            let centre = left + width / 2.0;
            match (shows_diagram(chord, diagrams), diagram_lane, name_lane) {
                (true, Some(top), _) => {
                    self.row(drawn, Row::ChordDiagram);
                    self.draw_name(&chord.name, centre, top - 0.5);
                    self.draw_diagram(chord, centre, top);
                }
                (_, _, Some(baseline)) => {
                    self.row(drawn, Row::ChordName);
                    self.draw_name(&chord.name, centre, baseline);
                }
                _ => {}
            }
        }
    }

    fn draw_name(&mut self, name: &str, centre: f32, baseline: f32) {
        let width = text_width(name) * NAME_SIZE;
        self.display
            .text(name, centre - width / 2.0, baseline, NAME_SIZE, color::INK);
    }

    /// The diagram with the top of its room at `top`, centred on `centre`.
    fn draw_diagram(&mut self, chord: &Chord, centre: f32, top: f32) {
        let d = &chord.diagram;
        let strings = d.frets.len();
        let left = centre - grid_width(chord) / 2.0;
        let right = left + grid_width(chord);
        let y0 = top + SYMBOL_ROW;
        let y1 = y0 + ROWS as f32 * FRET_GAP;
        // The window starts at the diagram's first fret, moved up if the shape doesn't fit.
        let lowest = d.frets.iter().flatten().copied().filter(|&f| f > 0).min();
        let mut first = d.first_fret.max(1);
        if usize::from(d.highest_fret()) >= usize::from(first) + ROWS {
            first = lowest.unwrap_or(1).max(1);
        }

        // The nut is thick when the window starts at the first fret.
        let nut = if first == 1 { NUT } else { GRID_LINE };
        self.display.line(left, y0, right, y0, nut, color::INK);
        for row in 1..=ROWS {
            let y = y0 + row as f32 * FRET_GAP;
            self.display.line(left, y, right, y, GRID_LINE, color::INK);
        }
        for string in 0..strings {
            let x = left + string as f32 * STRING_GAP;
            self.display.line(x, y0, x, y1, GRID_LINE, color::INK);
        }
        if first > 1 {
            let number = first.to_string();
            let width = text_width(&number) * FRET_NUMBER_SIZE;
            self.display.text(
                &number,
                left - 0.35 - width,
                y0 + FRET_GAP * 0.5 + 0.35,
                FRET_NUMBER_SIZE,
                color::INK,
            );
        }

        let row_y = |fret: u8| y0 + (f32::from(fret - first) + 0.5) * FRET_GAP;
        let in_window = |fret: u8| fret >= first && usize::from(fret - first) < ROWS;
        // Bars lie under the dots.
        for &fret in &d.barres {
            if let Some((a, b)) = d.barre_span(fret)
                && in_window(fret)
            {
                let y = row_y(fret);
                let xa = left + a as f32 * STRING_GAP;
                let xb = left + b as f32 * STRING_GAP;
                self.display.line(xa, y, xb, y, DOT, color::INK);
            }
        }
        for (string, fret) in d.frets.iter().enumerate() {
            let x = left + string as f32 * STRING_GAP;
            match *fret {
                None => self.centred(Smufl::FretboardX, x, y0 - SYMBOL_ROW / 2.0, SYMBOL),
                Some(0) => self.centred(Smufl::FretboardO, x, y0 - SYMBOL_ROW / 2.0, SYMBOL),
                Some(fret) if in_window(fret) => {
                    self.centred(Smufl::FretboardFilledCircle, x, row_y(fret), DOT);
                }
                Some(_) => {}
            }
        }
        // The fingers, under the strings they press (Guitar Pro prints them there).
        for (string, finger) in d.fingers.iter().enumerate().take(strings) {
            let Some(finger) = finger else { continue };
            let label = match finger {
                Finger::Thumb => "T".to_string(),
                other => other.digit().to_string(),
            };
            let width = text_width(&label) * FINGER_SIZE;
            let x = left + string as f32 * STRING_GAP;
            self.display.text(
                &label,
                x - width / 2.0,
                y1 + FINGER_BASELINE,
                FINGER_SIZE,
                color::INK,
            );
        }
    }

    /// A glyph whose outline is `diameter` wide, centred on a point.
    fn centred(&mut self, glyph: Smufl, x: f32, y: f32, diameter: f32) {
        let id = GlyphId::from(glyph);
        let [l, b, r, t] = id.metrics().bbox;
        let size = diameter / (r - l).max(0.01);
        self.display.glyph(
            id,
            x - (l + r) / 2.0 * size,
            y + (b + t) / 2.0 * size,
            size,
            color::INK,
        );
    }
}

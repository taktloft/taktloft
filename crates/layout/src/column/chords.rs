// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chords above a staff: the name at the beat, and, when the chord shows one, a small
//! fretboard diagram (grid, dots, x and o over the strings, the number of its first fret, a
//! bar across the strings of a barre, the fingers under the strings). Every staff with chords
//! writes them above its own top staff; which staves those are is decided by the layout
//! (`Layout::chords`). The lanes they sit in are `SystemLanes::chord_name` and
//! `chord_diagram` for the first staff, `Lanes::chord_name` and `chord_diagram` for the
//! others.

use model::{Bar, Choice, Chord, Finger, Id, Staff, Stylesheet, Switch, TextStyle};
use timing::Rational;

use super::Builder;
use super::marks::spread;
use crate::display::{DisplayList, color};
use crate::glyphs::{GlyphId, Smufl, text_width};
use crate::rows::Row;

const NAME_SIZE: f32 = 1.7;
/// Distance between strings and between frets, in staff spaces.
const STRING_GAP: f32 = 0.8;
pub(crate) const FRET_GAP: f32 = 0.95;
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
/// What the stylesheet makes of the chords in one place (#150): above the score, or in the list
/// on the first page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ChordLook {
    pub(crate) names: bool,
    pub(crate) diagrams: bool,
    /// The size of the diagrams, 1 as usual, and of the names.
    pub(crate) size: f32,
    name_size: f32,
    /// How many frets a diagram has at least.
    pub(crate) frets: usize,
    fingers: bool,
    open_muted: bool,
}

impl ChordLook {
    fn new(style: &Stylesheet, size: Choice) -> ChordLook {
        ChordLook {
            names: style.switch(Switch::ChordNames),
            diagrams: !style.switch(Switch::HideChordDiagrams),
            size: match style.choice(size) {
                "small" => 0.8,
                "large" => 1.35,
                _ => 1.0,
            },
            name_size: NAME_SIZE * style.text_size(TextStyle::Chords),
            frets: style.choice(Choice::ChordFrets).parse().unwrap_or(5),
            fingers: style.switch(Switch::ChordFingers),
            open_muted: style.switch(Switch::ChordOpenMuted),
        }
    }

    /// The chords above the staves: without diagrams if those are only in the list.
    pub(crate) fn above(style: &Stylesheet) -> ChordLook {
        let look = ChordLook::new(style, Choice::ChordSize);
        ChordLook {
            diagrams: look.diagrams && style.choice(Choice::ChordPlace) != "list",
            ..look
        }
    }

    /// The chords in the list on the first page, if the stylesheet wants one. Its diagrams
    /// always have their name: without it the list says nothing.
    pub(crate) fn list(style: &Stylesheet) -> Option<ChordLook> {
        let look = ChordLook::new(style, Choice::ChordListSize);
        (look.diagrams && style.choice(Choice::ChordPlace) != "above").then_some(ChordLook {
            names: true,
            ..look
        })
    }

    /// The same with everything a little smaller.
    pub(crate) fn smaller(self) -> ChordLook {
        ChordLook {
            size: self.size * 0.85,
            name_size: self.name_size * 0.85,
            ..self
        }
    }

    pub(crate) fn shows_diagram(&self, chord: &Chord) -> bool {
        self.diagrams && chord.show_diagram && chord.diagram.has_shape()
    }

    pub(crate) fn has_fingers(&self, chord: &Chord) -> bool {
        self.fingers && chord.diagram.has_fingering()
    }

    fn name_width(&self, chord: &Chord) -> f32 {
        if self.names {
            text_width(&chord.name) * self.name_size
        } else {
            0.0
        }
    }

    /// How wide a chord with its diagram is.
    pub(crate) fn width(&self, chord: &Chord) -> f32 {
        let grid = (grid_width(chord) + 2.0 * NUMBER_ROOM) * self.size;
        self.name_width(chord).max(grid)
    }

    /// How high the name over a diagram is, from the top of the diagram's room.
    pub(crate) fn name_height(&self) -> f32 {
        if self.names {
            NAME_ABOVE + self.name_size
        } else {
            0.0
        }
    }

    fn draw_name(&self, list: &mut DisplayList, chord: &Chord, centre: f32, baseline: f32) {
        if self.names {
            let left = centre - self.name_width(chord) / 2.0;
            list.text(&chord.name, left, baseline, self.name_size, color::INK);
        }
    }

    /// Draws a chord with its diagram: the top of the diagram's room at `top`, its name above
    /// that, centred on `centre`. Returns where it ends below.
    pub(crate) fn draw(&self, list: &mut DisplayList, chord: &Chord, centre: f32, top: f32) -> f32 {
        self.draw_name(list, chord, centre, top - NAME_ABOVE);
        let (glyphs, quads) = (list.glyphs.len(), list.quads.len());
        let bottom = self.draw_diagram(list, chord, centre, top);
        if self.size != 1.0 {
            list.scale_from(glyphs, quads, [centre, top], self.size);
        }
        top + (bottom - top) * self.size
    }

    /// The diagram in its usual size.
    fn draw_diagram(&self, list: &mut DisplayList, chord: &Chord, centre: f32, top: f32) -> f32 {
        let d = &chord.diagram;
        let strings = d.frets.len();
        let left = centre - grid_width(chord) / 2.0;
        let right = left + grid_width(chord);
        let y0 = top + SYMBOL_ROW;
        // The window starts at the diagram's first fret, moved up if the shape doesn't fit,
        // and has more frets if it still doesn't.
        let lowest = d.frets.iter().flatten().copied().filter(|&f| f > 0).min();
        let highest = d.highest_fret();
        let mut first = d.first_fret.max(1);
        if usize::from(highest) >= usize::from(first) + self.frets {
            first = lowest.unwrap_or(1).max(1);
        }
        let rows = self
            .frets
            .max((usize::from(highest) + 1).saturating_sub(first.into()));
        let y1 = y0 + rows as f32 * FRET_GAP;

        // The nut is thick when the window starts at the first fret.
        let nut = if first == 1 { NUT } else { GRID_LINE };
        list.line(left, y0, right, y0, nut, color::INK);
        for row in 1..=rows {
            let y = y0 + row as f32 * FRET_GAP;
            list.line(left, y, right, y, GRID_LINE, color::INK);
        }
        for string in 0..strings {
            let x = left + string as f32 * STRING_GAP;
            list.line(x, y0, x, y1, GRID_LINE, color::INK);
        }
        if first > 1 {
            let number = first.to_string();
            let width = text_width(&number) * FRET_NUMBER_SIZE;
            list.text(
                &number,
                left - 0.35 - width,
                y0 + FRET_GAP * 0.5 + 0.35,
                FRET_NUMBER_SIZE,
                color::INK,
            );
        }

        let row_y = |fret: u8| y0 + (f32::from(fret - first) + 0.5) * FRET_GAP;
        // Bars lie under the dots.
        for &fret in d.barres.iter().filter(|&&fret| fret >= first) {
            if let Some((a, b)) = d.barre_span(fret) {
                let y = row_y(fret);
                let xa = left + a as f32 * STRING_GAP;
                let xb = left + b as f32 * STRING_GAP;
                list.line(xa, y, xb, y, DOT, color::INK);
            }
        }
        for (string, fret) in d.frets.iter().enumerate() {
            let x = left + string as f32 * STRING_GAP;
            let sign = y0 - SYMBOL_ROW / 2.0;
            match *fret {
                None if self.open_muted => centred(list, Smufl::FretboardX, x, sign, SYMBOL),
                Some(0) if self.open_muted => centred(list, Smufl::FretboardO, x, sign, SYMBOL),
                Some(fret) if fret >= first => {
                    centred(list, Smufl::FretboardFilledCircle, x, row_y(fret), DOT);
                }
                _ => {}
            }
        }
        if !self.has_fingers(chord) {
            return y1;
        }
        // The fingers, under the strings they press (Guitar Pro prints them there).
        for (string, finger) in d.fingers.iter().enumerate().take(strings) {
            let Some(finger) = finger else { continue };
            let label = match finger {
                Finger::Thumb => "T".to_string(),
                other => other.digit().to_string(),
            };
            let width = text_width(&label) * FINGER_SIZE;
            let x = left + string as f32 * STRING_GAP - width / 2.0;
            list.text(&label, x, y1 + FINGER_BASELINE, FINGER_SIZE, color::INK);
        }
        y1 + FINGER_BASELINE
    }
}

/// From a chord's name down to its diagram's room.
const NAME_ABOVE: f32 = 0.5;

/// Width of a chord's diagram from its first string to its last.
fn grid_width(chord: &Chord) -> f32 {
    chord.diagram.frets.len().saturating_sub(1) as f32 * STRING_GAP
}

/// A glyph whose outline is `diameter` wide, centred on a point.
fn centred(list: &mut DisplayList, glyph: Smufl, x: f32, y: f32, diameter: f32) {
    let id = GlyphId::from(glyph);
    let [l, b, r, t] = id.metrics().bbox;
    let size = diameter / (r - l).max(0.01);
    list.glyph(
        id,
        x - (l + r) / 2.0 * size,
        y + (b + t) / 2.0 * size,
        size,
        color::INK,
    );
}

/// The last chord written in a bar, in time.
pub(crate) fn last_chord(bar: &Bar) -> Option<Id> {
    let mut last: Option<(Rational, Id)> = None;
    for voice in &bar.voices {
        let mut at = Rational::ZERO;
        for beat in &voice.beats {
            if let Some(chord) = beat.chord
                && last.is_none_or(|(time, _)| at > time)
            {
                last = Some((at, chord));
            }
            at += beat.bar_fill();
        }
    }
    last.map(|(_, chord)| chord)
}

/// How a chord is written at a beat.
#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Diagram,
    Name,
}

impl<'a> Builder<'a, '_> {
    fn chord_look(&self) -> ChordLook {
        ChordLook::above(self.style())
    }

    /// The staff of the score that shown staff `model` is.
    fn score_staff(&self, model: usize) -> Option<&'a Staff> {
        let staff = &self.cx.layout.model_staves[model];
        self.cx
            .score
            .tracks
            .get(staff.track)?
            .staves
            .get(staff.staff)
    }

    /// The chords the shown staff `model` writes in this column, with their events: one per
    /// point in time, however many voices have one there.
    fn shown_chords(&self, model: usize) -> Vec<(usize, &'a Chord, Shown)> {
        let Some(staff) = self.score_staff(model) else {
            return Vec::new();
        };
        let mut found: Vec<(usize, u8, &'a Chord)> = self
            .slots
            .iter()
            .filter(|slot| slot.model == model)
            .filter_map(|slot| {
                let id = slot.beat.chord?;
                let chord = staff.chords.iter().find(|chord| chord.id == id)?;
                Some((slot.event, slot.voice_index, chord))
            })
            .collect();
        found.sort_by_key(|&(event, ..)| event);
        found.dedup_by_key(|&mut (event, ..)| event);
        let look = self.chord_look();
        let repeat = self.style().choice(Choice::ChordRepeat);
        let mut before = match found.first() {
            Some(_) if repeat != "diagram" => staff.bars[..self.index.min(staff.bars.len())]
                .iter()
                .rev()
                .find_map(last_chord),
            _ => None,
        };
        found
            .into_iter()
            .filter_map(|(event, _, chord)| {
                let repeated = before.replace(chord.id) == Some(chord.id);
                let shown = match repeat {
                    "nothing" if repeated => return None,
                    "name" if repeated => Shown::Name,
                    _ if look.shows_diagram(chord) => Shown::Diagram,
                    _ => Shown::Name,
                };
                (shown == Shown::Diagram || look.names).then_some((event, chord, shown))
            })
            .collect()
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
        let look = self.chord_look();
        let mut reaches = Vec::new();
        for &(model, _) in &self.cx.layout.chords {
            let Some(drawn) = self.drawn_staves(model).next() else {
                continue;
            };
            for (event, chord, shown) in self.shown_chords(model) {
                let width = match shown {
                    Shown::Diagram => look.width(chord),
                    Shown::Name => look.name_width(chord),
                };
                reaches.push((drawn, event, width / 2.0));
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
        let look = self.chord_look();
        let (name_lane, diagram_lane) = self.chord_lanes(model);
        let staff = &self.cx.layout.model_staves[model];
        let Some(drawn) = staff.standard.or(staff.tab) else {
            return;
        };
        let found = self.shown_chords(model);
        let centres: Vec<f32> = found.iter().map(|&(event, ..)| x[event]).collect();
        let widths: Vec<f32> = found
            .iter()
            .map(|&(_, chord, shown)| match shown {
                Shown::Diagram => look.width(chord),
                Shown::Name => look.name_width(chord),
            })
            .collect();
        for ((&(_, chord, shown), left), width) in
            found.iter().zip(spread(&centres, &widths)).zip(&widths)
        {
            let centre = left + width / 2.0;
            match (shown, diagram_lane, name_lane) {
                (Shown::Diagram, Some(top), _) => {
                    self.row(drawn, Row::ChordDiagram);
                    look.draw(&mut self.display, chord, centre, top);
                }
                (_, _, Some(baseline)) => {
                    self.row(drawn, Row::ChordName);
                    look.draw_name(&mut self.display, chord, centre, baseline);
                }
                _ => {}
            }
        }
    }
}

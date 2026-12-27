// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawing a laid-out score outside the UI: the walk over its display lists, for a [`Canvas`]
//! that writes a vector format ([`crate::svg`]; print and PDF, #151 and #152).
//!
//! The walk draws what the UI's renderer draws (`ui/src/view/draw.ts`, `renderer.ts`), in the
//! same order: the staff lines, what a system shows before its first bar, the lines, beams
//! and rectangles of all columns, then their glyphs. A canvas gets every item where it
//! belongs on the canvas, in staff spaces with y downwards; it only turns shapes into its
//! format.

use std::ops::Range;

use model::Score;

use crate::display::{DisplayList, GlyphItem, QuadItem, color, quad_kind};
use crate::{Column, Layout, Placement};

/// Thickness of a staff line, as in `ui/src/view/draw.ts`.
pub const STAFF_LINE: f32 = 0.13;

/// Something a score is drawn on.
pub trait Canvas {
    /// A line, a beam or a rectangle; [`QuadItem::corners`] gives its shape.
    fn quad(&mut self, quad: &QuadItem);
    /// A music symbol or a character; [`crate::glyphs::GlyphId::outline`] gives its shape.
    fn glyph(&mut self, glyph: &GlyphItem);
}

impl QuadItem {
    /// The four corners of the shape to fill, in order around it.
    pub fn corners(&self) -> [[f32; 2]; 4] {
        let QuadItem { x1, y1, x2, y2, .. } = *self;
        let half = self.thickness / 2.0;
        let (dx, dy) = match self.kind {
            quad_kind::RECT => return [[x1, y1], [x2, y1], [x2, y2], [x1, y2]],
            // The thickness of a beam is measured vertically.
            quad_kind::BEAM => (0.0, half),
            _ => {
                let length = (x2 - x1).hypot(y2 - y1);
                if length > 0.0 {
                    ((y1 - y2) / length * half, (x2 - x1) / length * half)
                } else {
                    (0.0, half)
                }
            }
        };
        [
            [x1 - dx, y1 - dy],
            [x2 - dx, y2 - dy],
            [x2 + dx, y2 + dy],
            [x1 + dx, y1 + dy],
        ]
    }
}

impl Layout {
    /// Draws system `index` of the page view with its top left corner at `at`. Nothing in the
    /// horizontal view, or when there is no such system.
    pub fn draw_system(
        &mut self,
        score: &Score,
        index: usize,
        at: [f32; 2],
        canvas: &mut dyn Canvas,
    ) {
        let Some(system) = self.systems().get(index).copied() else {
            return;
        };
        let columns: Vec<usize> = (system.first..system.end).collect();
        self.ensure_shown(score, &columns);
        let start = self.placed_start(system.first).map(|c| (c, system.indent));
        let shown = columns
            .iter()
            .filter_map(|&i| Some((self.placed_column(i)?, self.column_offset(i))));
        let columns: Vec<(Column, f32)> = start.into_iter().chain(shown).collect();
        if let Some(placement) = self.placement(index) {
            self.draw_row(&columns, placement, system.indent..system.width, at, canvas);
        }
    }

    /// Draws the master bars `bars` of the horizontal view in one row, the first one's left
    /// edge at `at`. Returns the row's width.
    pub fn draw_bars(
        &mut self,
        score: &Score,
        bars: Range<usize>,
        at: [f32; 2],
        canvas: &mut dyn Canvas,
    ) -> f32 {
        let bars = bars.start..bars.end.min(self.column_count());
        self.lay_out(score, bars.clone());
        self.fit_line(bars.clone(), true);
        let mut width = 0.0;
        let mut columns = Vec::with_capacity(bars.len());
        for column in bars.filter_map(|i| self.placed_column(i)) {
            let left = width;
            width += column.width;
            columns.push((column, left));
        }
        self.draw_row(&columns, &self.line.placement, 0.0..width, at, canvas);
        width
    }

    /// One system: its staff lines, from one x to the other, and its columns with their x in it.
    fn draw_row(
        &self,
        columns: &[(Column, f32)],
        placement: &Placement,
        lines: Range<f32>,
        at: [f32; 2],
        canvas: &mut dyn Canvas,
    ) {
        let mut staff_lines = DisplayList::default();
        for (staff, top) in self.staves().iter().zip(placement.staff_tops()) {
            for line in staff.drawn_lines() {
                let y = top + f32::from(line) * staff.line_spacing;
                staff_lines.line(lines.start, y, lines.end, y, STAFF_LINE, color::STAFF_LINE);
            }
        }
        let lists = std::iter::once((&staff_lines, 0.0))
            .chain(columns.iter().map(|(column, x)| (&column.display, *x)));
        for (list, x) in lists.clone() {
            draw_quads(list, [x + at[0], at[1]], canvas);
        }
        for (list, x) in lists {
            draw_glyphs(list, [x + at[0], at[1]], canvas);
        }
    }
}

fn draw_quads(list: &DisplayList, at: [f32; 2], canvas: &mut dyn Canvas) {
    for quad in &list.quads {
        canvas.quad(&QuadItem {
            x1: quad.x1 + at[0],
            y1: quad.y1 + at[1],
            x2: quad.x2 + at[0],
            y2: quad.y2 + at[1],
            ..*quad
        });
    }
}

fn draw_glyphs(list: &DisplayList, at: [f32; 2], canvas: &mut dyn Canvas) {
    for glyph in &list.glyphs {
        canvas.glyph(&GlyphItem {
            x: glyph.x + at[0],
            y: glyph.y + at[1],
            ..*glyph
        });
    }
}

/// Draws one list with its origin at `at`.
pub(crate) fn draw_list(list: &DisplayList, at: [f32; 2], canvas: &mut dyn Canvas) {
    draw_quads(list, at, canvas);
    draw_glyphs(list, at, canvas);
}

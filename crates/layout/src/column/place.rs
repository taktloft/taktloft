// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Phase 3, part 2: the shapes move to their x and the column is assembled.

use super::*;

impl<'a> Builder<'a, '_> {
    /// The drawn staves of a model staff.
    pub(super) fn drawn_staves(&self, model: usize) -> impl Iterator<Item = usize> + use<> {
        let staff = &self.cx.layout.model_staves[model];
        staff.standard.into_iter().chain(staff.tab)
    }

    /// Phase 3, part 2: everything to its place, and the rest drawn.
    pub(super) fn place(mut self, x: &[f32], header: &Header, fixed: f32) -> Column {
        let width = *x.last().expect("a column has an end event");
        for shape in &self.shapes {
            let dx = x[self.slots[shape.slot].event];
            self.display
                .shift(shape.glyphs.clone(), shape.quads.clone(), dx);
        }
        for g in 0..self.groups.len() {
            self.draw_group(g, x);
        }
        self.draw_tremolo_picking(x);
        let runs = self.voice_runs();
        self.draw_links(x, width, &runs);
        self.draw_tuplets(x, &runs);
        self.draw_techniques(x, width);
        self.draw_chords(x);
        self.draw_dynamics(x);
        self.draw_hairpins(x);
        self.draw_lyrics(x, width);
        self.draw_bar_lines(x, width, header);
        if let Some(repeat_x) = header.repeat_x {
            self.draw_repeat_start(repeat_x);
        }
        self.draw_header(header, width);
        self.draw_system_marks(width, header.width);
        self.draw_tempo(x);
        let (bars, beats, notes) = self.targets(x);
        let (glyph_bands, quad_bands) = self.sort_into_bands();
        let dynamics = self.voice_dynamics();
        Column {
            width,
            fixed,
            display: self.display,
            glyph_bands,
            quad_bands,
            bars,
            beats,
            notes,
            dynamics,
        }
    }

    /// Sorts the items by the staff band they are in (a stable counting sort: each item's
    /// band is computed once); returns where each band starts.
    pub(super) fn sort_into_bands(&mut self) -> (Vec<u32>, Vec<u32>) {
        let layout = self.cx.layout;
        let bands = layout.staves.len();
        let glyph_keys: Vec<usize> = self
            .display
            .glyphs
            .iter()
            .map(|item| layout.band_of(item.y))
            .collect();
        let quad_keys: Vec<usize> = self
            .display
            .quads
            .iter()
            .map(|item| layout.band_of(item.y1.min(item.y2)))
            .collect();
        let glyph_starts = band_starts(&glyph_keys, bands);
        let quad_starts = band_starts(&quad_keys, bands);
        self.display.glyphs = sort_by_band(&self.display.glyphs, &glyph_keys, &glyph_starts);
        self.display.quads = sort_by_band(&self.display.quads, &quad_keys, &quad_starts);
        (glyph_starts, quad_starts)
    }

    /// Stems, beams and the tuplet number of a beam group.
    pub(super) fn draw_group(&mut self, g: usize, x: &[f32]) {
        let members: Vec<(f32, Stem, &Beat)> = self.groups[g]
            .shapes
            .iter()
            .filter_map(|&s| {
                let shape = &self.shapes[s];
                let slot = &self.slots[shape.slot];
                shape
                    .stem
                    .map(|stem| (x[slot.event] + stem.x, stem, slot.beat))
            })
            .collect();
        if members.len() < 2 {
            return;
        }
        let first = members[0];
        let last = members[members.len() - 1];
        let up = first.1.up;
        let tab = first.1.tab;
        let max_beams = members.iter().map(|m| m.1.beams).max().unwrap_or(1);
        let role = if tab { color::TAB_RHYTHM } else { color::INK };

        // The beam line: y = y0 + slope × (x − first x).
        let (y0, slope) = if tab {
            (first.1.tip, 0.0)
        } else {
            let extra = f32::from(max_beams.saturating_sub(1)) * BEAM_STEP;
            let length = STEM_LENGTH + extra;
            let direction = if up { -1.0 } else { 1.0 };
            let ideal_first = first.1.outer + direction * length;
            let ideal_last = last.1.outer + direction * length;
            let span = (last.0 - first.0).max(0.01);
            let slope = ((ideal_last - ideal_first) / span)
                .clamp(-0.25, 0.25)
                .clamp(-1.0 / span, 1.0 / span);
            let clearance = 2.5 + extra;
            let mut y0 = ideal_first;
            for (stem_x, stem, _) in &members {
                let limit = stem.outer + direction * clearance - slope * (stem_x - first.0);
                y0 = if up { y0.min(limit) } else { y0.max(limit) };
            }
            (y0, slope)
        };
        let beam_y = |stem_x: f32| y0 + slope * (stem_x - first.0);

        for (stem_x, stem, _) in &members {
            self.display
                .line(*stem_x, stem.start, *stem_x, beam_y(*stem_x), STEM, role);
        }
        let (thickness, step) = if tab {
            (TAB_BEAM, TAB_BEAM_STEP)
        } else {
            (BEAM, BEAM_STEP)
        };
        // Beams go from the tip towards the notes.
        let towards_notes = if up { 1.0 } else { -1.0 };
        let level_offset = |level: u8| towards_notes * (thickness / 2.0 + f32::from(level) * step);
        for level in 0..max_beams {
            let mut k = 0;
            while k < members.len() {
                if members[k].1.beams <= level {
                    k += 1;
                    continue;
                }
                let run_start = k;
                while k < members.len() && members[k].1.beams > level {
                    k += 1;
                }
                let run_end = k - 1;
                let (x1, x2) = if run_end > run_start || level == 0 {
                    (
                        members[run_start].0 - STEM / 2.0,
                        members[run_end].0 + STEM / 2.0,
                    )
                } else if run_start == members.len() - 1 {
                    (
                        members[run_start].0 - 1.0,
                        members[run_start].0 + STEM / 2.0,
                    )
                } else {
                    (
                        members[run_start].0 - STEM / 2.0,
                        members[run_start].0 + 1.0,
                    )
                };
                let offset = level_offset(level);
                self.display.beam(
                    x1,
                    beam_y(x1) + offset,
                    x2,
                    beam_y(x2) + offset,
                    thickness,
                    role,
                );
            }
        }

        // The beams are part of what the beats reach up or down to.
        let reach = thickness / 2.0 + f32::from(max_beams.saturating_sub(1)) * step + 0.1;
        for k in 0..self.groups[g].shapes.len() {
            let s = self.groups[g].shapes[k];
            let Some(stem) = self.shapes[s].stem else {
                continue;
            };
            let y = beam_y(x[self.slots[self.shapes[s].slot].event] + stem.x);
            let shape = &mut self.shapes[s];
            if let (Some(stem), false) = (&mut shape.stem, tab) {
                // Where the stem really ends, for what is drawn on it afterwards.
                stem.tip = y;
            }
            if up {
                shape.top = shape.top.min(y - reach);
            } else {
                shape.bottom = shape.bottom.max(y + reach);
            }
        }
    }
}

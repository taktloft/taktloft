// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bar lines and the braces of the grand staves.

use super::*;

impl<'a> Builder<'a, '_> {
    pub(super) fn draw_bar_lines(&mut self, x: &[f32], width: f32, header: &Header) {
        let layout = self.cx.layout;
        let score = self.cx.score;
        let master = &score.master_bars[self.index];
        let last_column = self.index + 1 == score.master_bars.len();
        // A local bar running across the master bar line: no line there on this staff.
        let crosses: Vec<bool> = layout
            .staves
            .iter()
            .map(|staff| {
                let model = usize::from(staff.model);
                self.bars
                    .iter()
                    .any(|b| b.model == model && b.local && b.start < self.t1 && b.end > self.t1)
            })
            .collect();
        for (k, staff) in layout.staves.iter().enumerate() {
            let model = usize::from(staff.model);
            let wrong = self.bars.iter().any(|b| b.model == model && b.wrong_length);
            let role = if wrong { color::ERROR } else { color::BAR_LINE };
            // A grand staff's bar lines go on to the next staff (issue #142), unless only
            // one of them has a line here.
            let bottom = if crosses.get(k + 1) == Some(&crosses[k]) {
                layout.bar_line_bottom(k)
            } else {
                staff.bottom()
            };
            if self.index == 0 && !(master.repeat_start && header.repeat_x == Some(0.0)) {
                self.bar_line(k, THIN_BAR / 2.0, bottom, THIN_BAR, role);
            }
            if !crosses[k] {
                if master.repeat_end.is_some() {
                    self.draw_repeat_end(k, bottom, width, role);
                } else if self.next_starts_repeat() {
                    // The next column's start repeat sign is the bar line.
                } else if last_column {
                    let thick = width - THICK_BAR / 2.0;
                    let thin = width - THICK_BAR - 0.4 - THIN_BAR / 2.0;
                    self.bar_line(k, thin, bottom, THIN_BAR, role);
                    self.bar_line(k, thick, bottom, THICK_BAR, role);
                } else if master.double_bar {
                    let second = width - THIN_BAR / 2.0;
                    let first = second - 0.4 - THIN_BAR;
                    self.bar_line(k, first, bottom, THIN_BAR, role);
                    self.bar_line(k, second, bottom, THIN_BAR, role);
                } else {
                    let line = width - THIN_BAR / 2.0;
                    self.bar_line(k, line, bottom, THIN_BAR, role);
                }
            }
        }
        if self.index == 0 {
            self.draw_braces();
        }

        // Bar lines of meter regions inside the column, with their time signatures.
        let local: Vec<(usize, Rational, Option<TimeSignature>, f32)> = (0..self.bars.len())
            .map(|index| (index, &self.bars[index]))
            .filter(|(_, b)| b.local && b.start > self.t0 && b.start < self.t1)
            .map(|(index, b)| {
                let shown = b.show_time_signature.then_some(b.time_signature);
                (b.model, b.start, shown, self.local_clef_room(index).1)
            })
            .collect();
        for (model, start, time_signature, clef) in local {
            let event = self
                .events
                .binary_search(&(start, EVENT_BAR_LINE))
                .expect("local bar lines are events");
            for staff_index in self.drawn_staves(model).collect::<Vec<_>>() {
                let staff = layout.staves[staff_index];
                let line = x[event];
                self.row(staff_index, Row::Notes);
                self.display.line(
                    line,
                    staff.top,
                    line,
                    staff.bottom(),
                    THIN_BAR,
                    color::REGION_BAR_LINE,
                );
                let clef = match staff.kind {
                    StaffKind::Standard => clef,
                    _ => 0.0,
                };
                if let Some(time_signature) = time_signature {
                    let digits_width = time_signature_width(self.style(), time_signature, MUSIC);
                    self.draw_time_signature(
                        &staff,
                        time_signature,
                        line + clef + 0.6 + digits_width / 2.0,
                    );
                }
            }
        }
    }

    /// A bar line of drawn staff `k` at `x`, from its top line down to `bottom` (its bottom
    /// line, or the next staff of a grand staff).
    pub(super) fn bar_line(&mut self, k: usize, x: f32, bottom: f32, thickness: f32, role: u8) {
        let staff = self.cx.layout.staves[k];
        let joined = bottom > staff.bottom();
        self.row(
            k,
            if joined {
                Row::JoinedBarLine
            } else {
                Row::Notes
            },
        );
        self.display.line(x, staff.top, x, bottom, thickness, role);
    }

    /// The braces of the grand staves, left of the system's opening bar line (in the margin:
    /// x < 0), at the start of every system.
    pub(super) fn draw_braces(&mut self) {
        for &(first, last) in self.cx.layout.braces() {
            self.row(first, Row::Brace);
            let staves = &self.cx.layout.staves;
            curves::brace(
                &mut self.display,
                -BRACE_GAP,
                staves[first].top,
                staves[last].bottom(),
                color::INK,
            );
        }
    }
}

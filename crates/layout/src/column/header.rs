// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The clef, key signature and time signature after a column's left bar line.

use super::*;

/// The frame around a section's name.
const FRAME: f32 = 0.12;

impl<'a> Builder<'a, '_> {
    /// The clef and the key signature of one staff, as `header` places them.
    pub(super) fn draw_clef_and_key(&mut self, staff: StaffLayout, header: &Header) {
        let layout = self.cx.layout;
        let model = usize::from(staff.model);
        let clef = self
            .bars
            .iter()
            .find(|b| b.model == model)
            .map_or(model::Clef::Treble, |b| b.bar.clef);
        let octave_up = layout.model_staves[model].octave_up;
        if header.show_clef {
            match staff.kind {
                StaffKind::Tab if !self.style().switch(Switch::TabClef) => {}
                StaffKind::Tab => {
                    let height = staff.bottom() - staff.top;
                    let size = (MUSIC * height * 0.8 / 6.05).max(2.5);
                    self.display.glyph(
                        Smufl::SixStringTabClef,
                        header.clef_x,
                        staff.middle(),
                        size,
                        color::INK,
                    );
                }
                StaffKind::Percussion => self.display.glyph(
                    Smufl::UnpitchedPercussionClef1,
                    header.clef_x + 0.4,
                    staff.middle(),
                    MUSIC,
                    color::INK,
                ),
                StaffKind::Standard => {
                    let info = clef_info(clef, octave_up);
                    self.display.glyph(
                        info.glyph,
                        header.clef_x,
                        staff.top + info.position as f32 * 0.5,
                        MUSIC,
                        color::INK,
                    );
                }
            }
        }
        if let Some(key) = header.key
            && staff.kind == StaffKind::Standard
        {
            let offset = clef_info(clef, octave_up).key_offset;
            let (glyph, positions) = key_signature_positions(key);
            for (k, position) in positions.iter().enumerate() {
                self.display.glyph(
                    glyph,
                    header.key_x + k as f32 * 1.1,
                    staff.top + (position + offset) as f32 * 0.5,
                    MUSIC,
                    color::INK,
                );
            }
        }
    }

    pub(super) fn draw_header(&mut self, header: &Header, width: f32) {
        let layout = self.cx.layout;
        let score = self.cx.score;
        for (k, staff) in layout.staves.iter().copied().enumerate() {
            self.row(k, Row::Notes);
            let model = usize::from(staff.model);
            self.draw_clef_and_key(staff, header);
            // A staff in a meter region shows its own time signatures.
            let local_here = self
                .bars
                .iter()
                .find(|b| b.model == model && b.local && b.start == self.t0);
            match local_here {
                Some(bar) if bar.show_time_signature => {
                    let ts = bar.time_signature;
                    let center =
                        header.time_x + time_signature_width(self.style(), ts, MUSIC) / 2.0;
                    self.draw_time_signature(&staff, ts, center);
                }
                Some(_) => {}
                None => {
                    let in_region = self.bars.iter().any(|b| b.model == model && b.local);
                    if header.free && !in_region {
                        self.draw_free(&staff, header.time_x);
                    } else if let Some(ts) = header.time
                        && !in_region
                    {
                        let center =
                            header.time_x + time_signature_width(self.style(), ts, MUSIC) / 2.0;
                        self.draw_time_signature(&staff, ts, center);
                    }
                }
            }
        }

        // Bar number and section name above the first staff.
        let lanes = layout.system_lanes();
        if !layout.staves.is_empty() {
            let number = score.bar_number(self.index);
            if layout.bar_numbered(number) {
                self.row(0, Row::BarNumber);
                self.display.text(
                    &number.to_string(),
                    0.3,
                    lanes.bar_number,
                    self.text_size(TextStyle::BarNumbers, BAR_NUMBER_SIZE),
                    color::BAR_NUMBER,
                );
            }
            if let Some(section) = score.sections.iter().find(|s| s.first_bar == self.index) {
                let label = match (section.letter.is_empty(), section.name.is_empty()) {
                    (false, false) => format!("{} {}", section.letter, section.name),
                    (false, true) => section.letter.clone(),
                    _ => section.name.clone(),
                };
                let size = self.text_size(TextStyle::Sections, SECTION_SIZE);
                let framed = self.style().switch(Switch::SectionFrame);
                let inset = if framed { 0.45 * size } else { 0.0 };
                let y = lanes.section.unwrap_or(lanes.bar_number - 2.0);
                // A name that would run into the next section's is cut short.
                let next_has_section = score.sections.iter().any(|s| s.first_bar == self.index + 1);
                let label = if next_has_section {
                    fit_text(&label, size, width - 0.9 - 2.0 * inset)
                } else {
                    label
                };
                self.row(0, Row::Section);
                let left = 0.3 + inset;
                let right = left + self.display.text(&label, left, y, size, color::SECTION);
                if framed && !label.is_empty() {
                    let (x1, x2) = (0.3, right + inset);
                    let (y1, y2) = (y - size, y + 0.4 * size);
                    for (xa, ya, xb, yb) in [
                        (x1, y1, x2, y1),
                        (x1, y2, x2, y2),
                        (x1, y1, x1, y2),
                        (x2, y1, x2, y2),
                    ] {
                        self.display.line(xa, ya, xb, yb, FRAME, color::SECTION);
                    }
                }
            }
        }
    }

    /// Draws a time signature centred on `center`.
    pub(super) fn draw_time_signature(
        &mut self,
        staff: &StaffLayout,
        ts: TimeSignature,
        center: f32,
    ) {
        let size = match staff.kind {
            StaffKind::Tab => (MUSIC * (staff.bottom() - staff.top) / 6.0).clamp(2.5, 6.0),
            _ => MUSIC,
        };
        if let Some(glyph) = common_time(self.style(), ts) {
            let left = center - glyph.width() * size / 2.0 - glyph.metrics().bbox[0] * size;
            self.display
                .glyph(glyph, left, staff.middle(), size, color::INK);
            return;
        }
        let half = size / 4.0;
        for (number, y) in [
            (u32::from(ts.numerator), staff.middle() - half),
            (u32::from(ts.denominator), staff.middle() + half),
        ] {
            let digits = digits_of(number);
            let total: f32 = digits.iter().map(|d| d.width() * size).sum();
            let mut pen = center - total / 2.0;
            for digit in digits {
                self.display.glyph(digit, pen, y, size, color::INK);
                pen += digit.width() * size;
            }
        }
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The form of the song: repeat signs, alternate endings (volta brackets), and the
//! navigation marks and jumps (Segno, Coda, Fine, D.C., D.S., To Coda) above the system.

use crate::StaffLayout;
use crate::column::{Builder, MUSIC, THICK_BAR, THIN_BAR};
use crate::display::color;
use crate::glyphs::{GlyphId, Smufl, text_width};
use crate::notation::{jump_text, target_signs, volta_label};
use crate::rows::Row;

/// A start repeat sign: thick line, thin line, dots, and the space after it.
pub(super) const REPEAT_START_WIDTH: f32 = THICK_BAR + 0.4 + THIN_BAR + 0.3 + 0.4 + 0.5;
/// Room an end repeat sign needs before the bar line, beyond the usual padding.
pub(super) const REPEAT_END_EXTRA: f32 = 1.2;
/// The thin line and dots that follow an end repeat sign directly (":‖:").
const REPEAT_AFTER_END_WIDTH: f32 = 0.4 + THIN_BAR + 0.3 + 0.4 + 0.5;

const VOLTA_HOOK: f32 = 1.2;
const VOLTA_TEXT: f32 = 1.1;
pub(super) const VOLTA_LINE: f32 = 0.12;
const DIRECTION_TEXT: f32 = 1.3;
const DIRECTION_SIGN: f32 = 3.0;
const REPEAT_COUNT_TEXT: f32 = 1.1;

/// What an end repeat sign takes of the column's end: dots, thin and thick line.
pub(super) const REPEAT_END_WIDTH: f32 = THICK_BAR + 0.4 + THIN_BAR + 0.3 + 0.4;

impl Builder<'_, '_> {
    /// The width of the start repeat sign this column begins with, or 0.
    pub(super) fn repeat_start_width(&self) -> f32 {
        let master = &self.cx.score.master_bars[self.index];
        if !master.repeat_start {
            return 0.0;
        }
        if self.previous_ends_repeat() {
            REPEAT_AFTER_END_WIDTH
        } else {
            REPEAT_START_WIDTH
        }
    }

    fn previous_ends_repeat(&self) -> bool {
        self.index
            .checked_sub(1)
            .is_some_and(|i| self.cx.score.master_bars[i].repeat_end.is_some())
    }

    /// Whether the next column begins with a start repeat sign, which then takes the place of
    /// this column's closing bar line.
    pub(super) fn next_starts_repeat(&self) -> bool {
        self.cx
            .score
            .master_bars
            .get(self.index + 1)
            .is_some_and(|b| b.repeat_start)
    }

    /// The start repeat sign at `x` on every staff: thick and thin line and dots, or only
    /// thin line and dots right after an end repeat sign.
    pub(super) fn draw_repeat_start(&mut self, x: f32) {
        let shared = self.previous_ends_repeat() && self.index > 0;
        let layout = self.cx.layout;
        for (k, staff) in layout.staves.iter().copied().enumerate() {
            let bottom = layout.bar_line_bottom(k);
            let thin = if shared {
                x + 0.4 + THIN_BAR / 2.0
            } else {
                let thick = x + THICK_BAR / 2.0;
                self.bar_line(k, thick, bottom, THICK_BAR, color::BAR_LINE);
                x + THICK_BAR + 0.4 + THIN_BAR / 2.0
            };
            self.bar_line(k, thin, bottom, THIN_BAR, color::BAR_LINE);
            self.row(k, Row::Notes);
            self.draw_repeat_dots(&staff, thin + THIN_BAR / 2.0 + 0.3);
        }
    }

    /// The end repeat sign of drawn staff `k`, ending at `right`: dots, thin and thick line
    /// (down to `bottom`: the next staff of a grand staff).
    pub(super) fn draw_repeat_end(&mut self, k: usize, bottom: f32, right: f32, role: u8) {
        let thick = right - THICK_BAR / 2.0;
        let thin = right - THICK_BAR - 0.4 - THIN_BAR / 2.0;
        self.bar_line(k, thin, bottom, THIN_BAR, role);
        self.bar_line(k, thick, bottom, THICK_BAR, role);
        self.row(k, Row::Notes);
        let dot = GlyphId::from(Smufl::RepeatDot);
        let width = dot.width() * MUSIC;
        let staff = self.cx.layout.staves[k];
        self.draw_repeat_dots(&staff, thin - THIN_BAR / 2.0 - 0.3 - width);
    }

    /// Two repeat dots starting at `x`, in the spaces on either side of the staff's middle.
    fn draw_repeat_dots(&mut self, staff: &StaffLayout, x: f32) {
        let dot = GlyphId::from(Smufl::RepeatDot);
        let bbox = dot.metrics().bbox;
        let offset = if staff.lines % 2 == 1 {
            staff.line_spacing / 2.0
        } else {
            staff.line_spacing
        };
        for y in [staff.middle() - offset, staff.middle() + offset] {
            let baseline = y + (bbox[1] + bbox[3]) / 2.0 * MUSIC;
            self.display
                .glyph(dot, x - bbox[0] * MUSIC, baseline, MUSIC, color::INK);
        }
    }

    /// How wide the column must be for the marks above it: navigation signs, jumps, the
    /// repeat count and the volta label side by side.
    pub(super) fn marks_width(&self) -> f32 {
        let master = &self.cx.score.master_bars[self.index];
        let mut width = 0.0;
        for &target in &master.targets {
            let (glyphs, text) = target_signs(target);
            width += glyphs
                .iter()
                .map(|&g| GlyphId::from(g).width() * DIRECTION_SIGN + 0.2)
                .sum::<f32>()
                + text_width(text) * DIRECTION_TEXT
                + 0.8;
        }
        for &jump in &master.jumps {
            let (text, coda) = jump_text(jump);
            width += text_width(text) * DIRECTION_TEXT + 0.8;
            if coda {
                width += GlyphId::from(Smufl::Coda).width() * DIRECTION_SIGN + 0.3;
            }
        }
        if master.repeat_end.is_some_and(|n| n > 2) {
            width += 2.0;
        }
        if master.alternate_endings != 0 {
            width =
                width.max(text_width(&volta_label(master.alternate_endings)) * VOLTA_TEXT + 1.5);
        }
        width
    }

    /// Above the first staff: the volta bracket, navigation marks, jumps and the repeat
    /// count.
    pub(super) fn draw_system_marks(&mut self, width: f32, header_width: f32) {
        let score = self.cx.score;
        let lanes = self.cx.layout.system_lanes();
        let master = &score.master_bars[self.index];

        if let Some(y) = lanes.volta
            && master.alternate_endings != 0
        {
            self.row(0, Row::Volta);
            let passes = master.alternate_endings;
            let previous = self
                .index
                .checked_sub(1)
                .map(|i| score.master_bars[i].alternate_endings);
            let next = score
                .master_bars
                .get(self.index + 1)
                .map(|b| b.alternate_endings);
            let starts = previous != Some(passes);
            let ends = next != Some(passes);
            let x1 = if starts { 0.4 } else { 0.0 };
            let x2 = if ends { width - 0.5 } else { width };
            self.display.line(x1, y, x2, y, VOLTA_LINE, color::INK);
            if starts {
                self.display
                    .line(x1, y, x1, y + VOLTA_HOOK, VOLTA_LINE, color::INK);
                let label = volta_label(passes);
                self.display
                    .text(&label, x1 + 0.35, y + 1.15, VOLTA_TEXT, color::INK);
            }
            // An ending that goes back to the repeat is closed; the last one stays open.
            if ends && master.repeat_end.is_some() {
                self.display
                    .line(x2, y, x2, y + VOLTA_HOOK, VOLTA_LINE, color::INK);
            }
        }

        let Some(baseline) = lanes.direction else {
            return;
        };
        self.row(0, Row::Direction);
        // Navigation marks at the start of the bar; Fine at its end.
        let sign_size = DIRECTION_SIGN;
        let mut pen = header_width.max(0.3);
        let mut right = width - 0.3;
        // Signs at the left and texts at the right of a narrow bar would overlap: the texts
        // then go into a second row above (the lane has room for it, see `DIRECTION_ROWS`).
        let mut left_end = pen;
        for &target in &master.targets {
            for &glyph in target_signs(target).0 {
                left_end += GlyphId::from(glyph).width() * sign_size + 0.2;
            }
        }
        let mut right_width = 0.0;
        for &target in &master.targets {
            let text = target_signs(target).1;
            if !text.is_empty() {
                right_width += text_width(text) * DIRECTION_TEXT + 0.8;
            }
        }
        for &jump in &master.jumps {
            let (text, coda) = jump_text(jump);
            right_width += text_width(text) * DIRECTION_TEXT + 0.8;
            if coda {
                right_width += GlyphId::from(Smufl::Coda).width() * sign_size + 0.3;
            }
        }
        if master.repeat_end.is_some_and(|n| n > 2) {
            right_width += text_width("\u{d7}00") * REPEAT_COUNT_TEXT;
        }
        let baseline = if left_end > header_width.max(0.3)
            && right - right_width < left_end + 0.4
            && lanes.direction_rows > 1
        {
            baseline - crate::lanes::DIRECTION_ROW
        } else {
            baseline
        };
        let left_baseline = lanes.direction.unwrap_or(baseline);
        for &target in &master.targets {
            let (glyphs, text) = target_signs(target);
            for &glyph in glyphs {
                let id = GlyphId::from(glyph);
                self.display.glyph(
                    id,
                    pen - id.metrics().bbox[0] * sign_size,
                    left_baseline,
                    sign_size,
                    color::INK,
                );
                pen += id.width() * sign_size + 0.2;
            }
            if !text.is_empty() {
                let w = text_width(text) * DIRECTION_TEXT;
                self.display
                    .text(text, right - w, baseline, DIRECTION_TEXT, color::INK);
                right -= w + 0.8;
            }
        }
        // Jumps at the end of the bar, right-aligned.
        for &jump in master.jumps.iter().rev() {
            let (text, coda) = jump_text(jump);
            if coda {
                let id = GlyphId::from(Smufl::Coda);
                let w = id.width() * sign_size;
                self.display.glyph(
                    id,
                    right - w - id.metrics().bbox[0] * sign_size,
                    baseline,
                    sign_size,
                    color::INK,
                );
                right -= w + 0.3;
            }
            let w = text_width(text) * DIRECTION_TEXT;
            self.display
                .text(text, right - w, baseline, DIRECTION_TEXT, color::INK);
            right -= w + 0.8;
        }
        // How often a repeated range is played, when more than twice.
        if let Some(times) = master.repeat_end
            && times > 2
        {
            let label = format!("\u{d7}{times}");
            let w = text_width(&label) * REPEAT_COUNT_TEXT;
            self.display
                .text(&label, right - w, baseline, REPEAT_COUNT_TEXT, color::INK);
        }
    }
}

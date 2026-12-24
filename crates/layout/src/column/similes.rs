// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Simile signs (#179): one in the middle of its bar, or one for two bars on the line between
//! them. Such a bar has no beats, so the sign has the staff for itself.

use model::Simile;

use super::{Builder, MUSIC, THIN_BAR};
use crate::display::color;
use crate::glyphs::{GlyphId, Smufl};
use crate::rows::Row;

impl Builder<'_, '_> {
    /// `left` is where the bar's beats could begin, after clef and signatures.
    pub(super) fn draw_similes(&mut self, left: f32, width: f32) {
        let (score, layout) = (self.cx.score, self.cx.layout);
        for model in 0..layout.model_staves.len() {
            let of = &layout.model_staves[model];
            let staff = &score.tracks[of.track].staves[of.staff];
            let (sign, center) = match score.simile(staff, self.index) {
                Some(Simile::Single) => (Smufl::Repeat1Bar, (left + width) / 2.0),
                Some(Simile::DoubleFirst) => (Smufl::Repeat2Bars, width - THIN_BAR / 2.0),
                // Its sign is on the line before it, which is the first half's.
                Some(Simile::DoubleSecond) | None => continue,
            };
            let glyph = GlyphId::from(sign);
            let bbox = glyph.metrics().bbox;
            let x = center - (bbox[0] + bbox[2]) / 2.0 * MUSIC;
            for drawn in self.drawn_staves(model).collect::<Vec<_>>() {
                let staff = layout.staves[drawn];
                let middle = (staff.top + staff.bottom()) / 2.0;
                let baseline = middle - (bbox[1] + bbox[3]) / 2.0 * MUSIC;
                self.row(drawn, Row::Notes);
                self.display.glyph(glyph, x, baseline, MUSIC, color::INK);
            }
        }
    }
}

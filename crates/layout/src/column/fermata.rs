// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fermatas (#175): the whole band waits, so every staff shows them, over the note (or the
//! rest) that is held and close to the staff.

use model::{Fermata, FermataKind};

use super::{Builder, EVENT_BEATS, MUSIC};
use crate::display::color;
use crate::glyphs::{GlyphId, Smufl};
use crate::rows::Row;

pub(super) fn glyph(kind: FermataKind) -> Smufl {
    match kind {
        FermataKind::Short => Smufl::FermataShortAbove,
        FermataKind::Medium => Smufl::FermataAbove,
        FermataKind::Long => Smufl::FermataLongAbove,
    }
}

impl<'a> Builder<'a, '_> {
    /// The fermatas of the column's master bar that are inside it.
    pub(super) fn fermatas(&self) -> impl Iterator<Item = &'a Fermata> + use<'a> {
        let length = self.t1 - self.t0;
        let all = self.cx.score.master_bars[self.index].fermatas.iter();
        all.filter(move |f| f.offset < length)
    }

    pub(super) fn draw_fermatas(&mut self, x: &[f32]) {
        for model in 0..self.cx.layout.model_staves.len() {
            let staff = &self.cx.layout.model_staves[model];
            let Some(drawn) = staff.standard.or(staff.tab) else {
                continue;
            };
            let Some(baseline) = self.cx.layout.lanes[drawn].fermata else {
                continue;
            };
            self.row(drawn, Row::Fermata);
            for fermata in self.fermatas() {
                let event = (self.t0 + fermata.offset, EVENT_BEATS);
                let Ok(event) = self.events.binary_search(&event) else {
                    continue;
                };
                let glyph = GlyphId::from(glyph(fermata.kind));
                let bbox = glyph.metrics().bbox;
                let left = x[event] - (bbox[0] + bbox[2]) / 2.0 * MUSIC;
                self.display.glyph(glyph, left, baseline, MUSIC, color::INK);
            }
        }
    }
}

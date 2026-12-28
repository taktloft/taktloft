// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Clef changes (#177): a smaller clef in front of the bar line where the new one begins, so
//! that a system that starts there announces it at the end of the one before. Or, if the
//! stylesheet says so (#823), after the bar line; a system that starts there has only its
//! whole clef.

use model::{BarClef, Choice, Clef};

use super::form::REPEAT_END_WIDTH;
use super::*;

/// The size of the clef at a change, next to a full one.
pub(super) const CHANGE: f32 = MUSIC * 0.72;
/// Between it and the bar line.
const CHANGE_GAP: f32 = 0.45;
/// The size of a small 8 or 15 at a C clef, as a share of the clef's.
const DIGIT: f32 = 0.85;

/// How much room a change to `clef` takes at the bar line.
fn change_width(clef: BarClef, octave_up: bool) -> f32 {
    clef_info(clef, octave_up).glyph_id().width() * CHANGE + CHANGE_GAP
}

impl Builder<'_, '_> {
    /// Draws the clef of a five-line staff with its left edge at `x`.
    pub(super) fn draw_clef(&mut self, staff: StaffLayout, clef: BarClef, x: f32, size: f32) {
        let info = clef_info(clef, self.shows_eight(usize::from(staff.model)));
        let y = staff.top + info.position as f32 * 0.5;
        self.display.glyph(info.glyph, x, y, size, color::INK);
        let digit = GlyphId::from(match info.octaves {
            0 => return,
            -1 | 1 => Smufl::Clef8,
            _ => Smufl::Clef15,
        });
        let (clef, bbox) = (info.glyph_id(), digit.metrics().bbox);
        let own = size * DIGIT;
        let left = x + clef.width() * size / 2.0 - (bbox[0] + bbox[2]) / 2.0 * own;
        let y = if info.octaves < 0 {
            y - clef.metrics().bbox[1] * size + 0.15 + bbox[3] * own
        } else {
            y - clef.metrics().bbox[3] * size - 0.15 + bbox[1] * own
        };
        self.display.glyph(digit, left, y, own, color::INK);
    }

    /// Whether the clefs of a staff show that it sounds an octave lower than written. Where
    /// they don't, their octave signs are those of the bar's clef alone.
    fn shows_eight(&self, model: usize) -> bool {
        self.cx.layout.model_staves[model].octave_up && self.style().switch(Switch::GuitarClefEight)
    }

    /// Whether clef changes stand after the bar line.
    fn clefs_after(&self) -> bool {
        self.style().choice(Choice::ClefChanges) == "after"
    }

    /// The clef the column begins with on a staff, if the bar before it has another one and
    /// it stands after the bar line.
    pub(super) fn starting_clef(&self, model: usize) -> Option<BarClef> {
        if !self.clefs_after() || self.begins_system {
            return None;
        }
        let first = self.bars.iter().find(|b| b.model == model)?;
        if first.start != self.t0 {
            return None;
        }
        let staff = &self.cx.layout.model_staves[model];
        let before = match &self.cx.timelines[model] {
            None => {
                let bars = &self.cx.score.tracks[staff.track].staves[staff.staff].bars;
                bars.get(self.index.checked_sub(1)?)?.bar_clef()
            }
            Some(timeline) => {
                let at = timeline.partition_point(|entry| entry.start < self.t0);
                timeline.get(at.checked_sub(1)?)?.bar.bar_clef()
            }
        };
        let clef = first.bar.bar_clef();
        (clef != before).then_some(clef)
    }

    /// The room of the small clefs after the column's left bar line, or 0.
    pub(super) fn starting_clef_room(&self) -> f32 {
        let staves = self.cx.layout.staves.iter();
        let standard = staves.filter(|staff| staff.kind == StaffKind::Standard);
        let rooms = standard.filter_map(|staff| {
            let model = usize::from(staff.model);
            let clef = self.starting_clef(model)?;
            Some(change_width(clef, self.shows_eight(model)))
        });
        rooms.fold(0.0, f32::max)
    }

    /// The clef after the column's right bar line on a staff, if it is another one there.
    fn next_clef(&self, model: usize) -> Option<BarClef> {
        let last = self.bars.iter().rev().find(|b| b.model == model)?;
        if last.end > self.t1 {
            return None;
        }
        let staff = &self.cx.layout.model_staves[model];
        let next = match &self.cx.timelines[model] {
            None => {
                let bars = &self.cx.score.tracks[staff.track].staves[staff.staff].bars;
                bars.get(self.index + 1)?.bar_clef()
            }
            Some(timeline) => {
                let next = timeline.partition_point(|entry| entry.start < self.t1);
                timeline.get(next)?.bar.bar_clef()
            }
        };
        (next != last.bar.bar_clef()).then_some(next)
    }

    /// The clef of bar `bar` of the column, if it is another one than that of the bar before
    /// it in the column.
    fn changed_inside(&self, bar: usize) -> Option<BarClef> {
        let model = self.bars[bar].model;
        let before = self.bars[..bar].iter().rev().find(|b| b.model == model)?;
        let clef = self.bars[bar].bar.bar_clef();
        (clef != before.bar.bar_clef()).then_some(clef)
    }

    /// The room of the clef in front of the right bar line on drawn staff `k`, or 0.
    pub(super) fn next_clef_room(&self, k: usize) -> f32 {
        let staff = self.cx.layout.staves[k];
        let model = usize::from(staff.model);
        match self.next_clef(model) {
            Some(clef) if staff.kind == StaffKind::Standard && !self.clefs_after() => {
                change_width(clef, self.shows_eight(model))
            }
            _ => 0.0,
        }
    }

    /// The room of the clef in front of the bar line of the local bar `bar`, and after it.
    pub(super) fn local_clef_room(&self, bar: usize) -> (f32, f32) {
        let eight = self.shows_eight(self.bars[bar].model);
        let clef = self.changed_inside(bar);
        let room = clef.map_or(0.0, |clef| change_width(clef, eight));
        if self.clefs_after() {
            (0.0, room)
        } else {
            (room, 0.0)
        }
    }

    pub(super) fn draw_clef_changes(&mut self, x: &[f32], width: f32) {
        let master = &self.cx.score.master_bars[self.index];
        let sign = if master.repeat_end.is_some() {
            REPEAT_END_WIDTH
        } else if self.next_starts_repeat() {
            0.0
        } else if master.double_bar {
            0.4 + 2.0 * THIN_BAR
        } else {
            THIN_BAR
        };
        let layout = self.cx.layout;
        for (k, staff) in layout.staves.iter().copied().enumerate() {
            if staff.kind != StaffKind::Standard {
                continue;
            }
            self.row(k, Row::Notes);
            let model = usize::from(staff.model);
            let eight = self.shows_eight(model);
            let after = self.clefs_after();
            if let Some(clef) = self.next_clef(model).filter(|_| !after) {
                let left = width - sign - change_width(clef, eight);
                self.draw_clef(staff, clef, left, CHANGE);
            }
            for bar in 0..self.bars.len() {
                let b = &self.bars[bar];
                if b.model != model || b.start <= self.t0 || b.start >= self.t1 {
                    continue;
                }
                let event = self.events.binary_search(&(b.start, EVENT_BAR_LINE));
                if let (Some(clef), Ok(event)) = (self.changed_inside(bar), event) {
                    let left = if after {
                        x[event] + CHANGE_GAP
                    } else {
                        x[event] - change_width(clef, eight)
                    };
                    self.draw_clef(staff, clef, left, CHANGE);
                }
            }
        }
    }

    /// The clef a staff begins the column with.
    pub(super) fn first_clef(&self, model: usize) -> BarClef {
        let first = self.bars.iter().find(|b| b.model == model);
        first.map_or(Clef::Treble.into(), |b| b.bar.bar_clef())
    }
}

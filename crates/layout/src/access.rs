// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a [`Layout`] tells about itself: its staves, lanes, columns and sizes.

use super::*;
use crate::lanes::{SystemShape, Uses};

impl Layout {
    pub fn options(&self) -> &Options {
        &self.options
    }

    pub fn staves(&self) -> &[StaffLayout] {
        &self.staves
    }

    /// The grand staves: the first and the last drawn staff (indices into
    /// [`Layout::staves`]) that a brace joins at the start of each system (issue #142).
    pub fn braces(&self) -> &[(usize, usize)] {
        &self.braces
    }

    /// The technique lanes of each drawn staff.
    pub fn lanes(&self) -> &[Lanes] {
        &self.lanes
    }

    pub fn system_lanes(&self) -> SystemLanes {
        self.system
    }

    /// Whether `score` needs other lanes above the first staff than this layout has: the
    /// first ending, navigation mark, jump, section or chord added, or the last one removed. The
    /// layout must then be built again ([`Layout::new`]); relaying out bars doesn't move the
    /// staves.
    pub fn system_lanes_outdated(&self, score: &Score) -> bool {
        SystemShape::of(score, &self.options) != SystemShape::of_lanes(&self.system, &self.chords)
    }

    /// Whether bar `bar` (a master or local bar ID) of staff `staff` now uses a technique its
    /// staff has no lane for (the staff's first palm mute, say). The layout must then be built
    /// again ([`Layout::new`]); relaying out the bar doesn't move the staves (also when a lyric
    /// line is used that the staff has no room for). A lane that is no
    /// longer used only leaves room until then.
    pub fn bar_needs_new_lanes(&self, score: &Score, staff: Id, bar: Id) -> bool {
        let Some(entry) = self.model_staves.iter().find(|s| s.id == staff) else {
            return false;
        };
        let Some(model) = score
            .tracks
            .get(entry.track)
            .and_then(|t| t.staves.get(entry.staff))
        else {
            return false;
        };
        let content = match self.master_index.get(&bar) {
            Some(&index) => model.bars.get(index),
            None => model
                .regions
                .iter()
                .flat_map(|r| &r.bars)
                .find(|l| l.id == bar)
                .map(|l| &l.bar),
        };
        let Some(content) = content else {
            return false;
        };
        // The techniques have their lanes on the tab when there is one (the standard staff
        // above it has none), else on the staff itself.
        let Some(lanes) = entry.tab.or(entry.standard).and_then(|i| self.lanes.get(i)) else {
            return false;
        };
        let mut uses = Uses::of_bars(std::iter::once(content));
        uses.dynamics &= !self.style.switch(Switch::HideDynamics);
        // The dynamics and lyrics are below the standard notation when it is shown, else below the tab.
        let lyric_lanes = entry.standard.or(entry.tab).and_then(|i| self.lanes.get(i));
        uses.lacks_lane_in(lanes) || lyric_lanes.is_some_and(|lanes| uses.lacks_room_below(lanes))
    }

    pub fn model_staves(&self) -> &[ModelStaff] {
        &self.model_staves
    }

    /// Height of the system: from its top to below the last staff.
    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn column_count(&self) -> usize {
        self.columns.len()
    }

    pub fn column(&self, index: usize) -> Option<&Column> {
        self.columns.get(index).and_then(Option::as_ref)
    }

    /// The column's width if it is laid out, otherwise a guess from its length in time, so
    /// that the UI can size its scroll range before everything is laid out.
    pub fn width_or_estimate(&self, index: usize) -> f32 {
        match &self.columns[index] {
            Some(column) => column.width,
            None => 4.0 + 24.0 * (self.starts[index + 1] - self.starts[index]).to_f64() as f32,
        }
    }

    pub(crate) fn starts(&self) -> &[Rational] {
        &self.starts
    }

    /// Whether the tab staff of model staff `model` draws its rhythm: always, unless the
    /// stylesheet hides it and the staff shows standard notation above the tab.
    pub(crate) fn tab_rhythm(&self, model: usize) -> bool {
        !self.style.switch(Switch::HideTabRhythm)
            || self
                .model_staves
                .get(model)
                .is_none_or(|s| s.standard.is_none())
    }

    /// Whether chords may show their fretboard diagram (the stylesheet can hide them).
    pub(crate) fn chord_diagrams(&self) -> bool {
        !self.style.switch(Switch::HideChordDiagrams)
    }

    /// Whether bar numbers are drawn (a stylesheet switch).
    pub(crate) fn bar_numbers(&self) -> bool {
        self.style.switch(Switch::BarNumbers)
    }

    /// Whether model staff `model` shows standard notation (above its tab, if it has one).
    /// Tied notes are shown in its tab only at the start of a bar then (the standard
    /// notation shows the ties), otherwise always.
    pub(crate) fn has_standard(&self, model: usize) -> bool {
        self.model_staves
            .get(model)
            .is_some_and(|s| s.standard.is_some())
    }

    /// Where the bar lines of drawn staff `k` end: at its bottom line, or at the next staff's
    /// top line when they are joined (a grand staff).
    pub(crate) fn bar_line_bottom(&self, k: usize) -> f32 {
        let staff = &self.staves[k];
        match self.staves.get(k + 1) {
            Some(next) if staff.joined => next.top,
            _ => staff.bottom(),
        }
    }

    /// The drawn staff whose band contains `y`.
    pub(crate) fn band_of(&self, y: f32) -> usize {
        self.band_tops
            .partition_point(|&top| top <= y)
            .saturating_sub(1)
    }
}

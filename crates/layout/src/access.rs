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
        let uses = Uses::of_bars(std::iter::once(content), &self.style);
        if uses.pedal && self.lacks_pedal(entry.track) {
            return true;
        }
        // The techniques have their lanes on the tab when there is one (the standard staff
        // above it has none), else on the staff itself.
        let Some(lanes) = entry.technique_staff().and_then(|i| self.lanes.get(i)) else {
            return false;
        };
        let sung_lanes = entry.sung_staff().and_then(|i| self.lanes.get(i));
        let top_lanes = entry.top_staff().and_then(|i| self.lanes.get(i));
        let notes = entry
            .standard
            .filter(|_| entry.kind != InstrumentKind::Drums);
        let octave_lanes = notes.and_then(|i| self.lanes.get(i));
        octave_lanes.is_some_and(|lanes| uses.lacks_octave_in(lanes))
            || uses.lacks_lane_in(lanes)
            || sung_lanes.is_some_and(|lanes| uses.lacks_room_in(lanes))
            || top_lanes.is_some_and(|lanes| uses.lacks_text_in(lanes))
    }

    /// Whether a track could show a sustain pedal and has no room for one.
    fn lacks_pedal(&self, track: usize) -> bool {
        let of_track = |s: &&ModelStaff| s.track == track;
        let staves = self.model_staves.iter().filter(of_track);
        staves.clone().any(|s| s.has_pedal)
            && !self
                .pedal_lanes()
                .any(|(_, with_pedal, _)| with_pedal == track)
    }

    /// The staves with a sustain pedal below them: the drawn staff, its track, and where the
    /// marks are ([`Lanes::pedal`]).
    pub(crate) fn pedal_lanes(&self) -> impl Iterator<Item = (usize, usize, f32)> {
        let lanes = self.lanes.iter().zip(&self.staves).enumerate();
        lanes.filter_map(|(k, (lanes, staff))| {
            let model = &self.model_staves[usize::from(staff.model)];
            Some((k, model.track, lanes.pedal?))
        })
    }

    /// Whether the pedal of a track is down where master bar `index` begins.
    pub(crate) fn pedal_before(&self, score: &Score, track: usize, index: usize) -> bool {
        let track = score.tracks.get(track);
        track.is_some_and(|track| score.pedal_before(track, index))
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

    /// The stylesheet the layout was made with.
    pub(crate) fn style(&self) -> &Stylesheet {
        &self.style
    }

    /// Whether the tab staff of model staff `model` draws its rhythm.
    pub(crate) fn tab_rhythm(&self, model: usize) -> bool {
        crate::new::tab_rhythm(&self.style, self.has_standard(model))
    }

    /// Whether the tab staff of model staff `model` draws its rests: unless the stylesheet
    /// hides them, or the standard notation above has them and the rhythm.
    pub(crate) fn tab_rests(&self, model: usize) -> bool {
        self.style.switch(Switch::TabRests)
            && !(self.has_standard(model) && self.style.switch(Switch::HideTabRhythm))
    }

    /// Whether the song's pickup bar is no longer as long as when this was laid out.
    pub fn starts_outdated(&self, score: &Score) -> bool {
        (self.starts.get(1)).is_some_and(|&first| first != score.bar_length(0))
    }

    /// Whether the bar with this number has it drawn in its column; a pickup bar (number 0)
    /// has none. With numbers at the start of a
    /// system only, every column has one; the page view leaves out those inside a system
    /// ([`Layout::numbers_systems`]).
    pub(crate) fn bar_numbered(&self, number: usize) -> bool {
        self.style.switch(Switch::BarNumbers)
            && number > 0
            && (self.style.choice(Choice::BarNumbering) != "five"
                || number == 1
                || number.is_multiple_of(5))
    }

    /// Whether only the first bar of a system has a number.
    pub(crate) fn numbers_systems(&self) -> bool {
        self.style.choice(Choice::BarNumbering) == "system"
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
}

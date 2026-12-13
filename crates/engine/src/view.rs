// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the engine shows: the layout, the two view modes and the messages that carry columns
//! to the UI.

use std::ops::Range;
use std::time::Instant;

use document::{Change, Document};
use layout::{Layout, Options};

use crate::protocol::{
    Extras, FLAG_CAN_REDO, FLAG_CAN_UNDO, FLAG_DIRTY, FLAG_OFFSETS, FLAG_RESET, FLAG_TITLE,
    Timings, Update, encode_update, set_total,
};
use crate::{Engine, OpenTimings, ViewMode, micros, next_generation};

impl Engine {
    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn open_timings(&self) -> OpenTimings {
        self.open_timings
    }

    /// The current view.
    pub fn mode(&self) -> ViewMode {
        self.mode
    }

    /// Starts a view: everything about the system(s), and the first columns. The horizontal
    /// view sends enough to fill `width` staff spaces; the page view cuts systems of `width`
    /// staff spaces (all columns are laid out for that) and sends the first systems. The rest
    /// comes through [`Engine::columns`].
    pub fn view(&mut self, width: f32, mode: ViewMode) -> Vec<u8> {
        let started = Instant::now();
        self.generation = next_generation();
        self.mode = mode;
        self.page_width = width;
        self.sent = vec![false; self.layout.column_count()];
        let score = self.document.score();
        let mut laid_out = Vec::new();
        match mode {
            ViewMode::Horizontal => {
                self.layout.clear_page();
                let mut x = 0.0;
                let mut next = 0;
                // A few columns at a time until the screen is full.
                while x < width && next < self.layout.column_count() {
                    let end = (next + 4).min(self.layout.column_count());
                    self.layout.lay_out(score, next..end);
                    for index in next..end {
                        x += self.layout.width_or_estimate(index);
                        laid_out.push(index);
                    }
                    next = end;
                }
            }
            ViewMode::Page => {
                self.layout.set_page(score, width);
                let end = self
                    .layout
                    .systems()
                    .get(2)
                    .map_or(self.layout.column_count(), |s| s.end);
                laid_out.extend(0..end);
                self.prepare(&laid_out);
            }
        }
        for &index in &laid_out {
            self.sent[index] = true;
        }
        let layout_time = micros(started);
        self.encode(
            FLAG_RESET | FLAG_OFFSETS,
            &laid_out,
            0.0,
            layout_time,
            started,
            Extras::default(),
        )
    }

    /// The view again, for a UI that kept what it had of view `generation` while the song
    /// was in the back (another tab was in front): if that view is still current (same
    /// generation and mode, and in the page view the same width), the answer has no
    /// `FLAG_RESET`, only the offsets and whatever changed meanwhile (the player's settings
    /// were written into the song when it went to the back), so the UI goes on with the
    /// columns it holds. Otherwise it is a new [`Engine::view`].
    pub fn resume(&mut self, generation: u32, width: f32, mode: ViewMode) -> Vec<u8> {
        let current = generation != 0
            && generation == self.generation
            && mode == self.mode
            && (mode == ViewMode::Horizontal || width == self.page_width);
        if !current {
            return self.view(width, mode);
        }
        let started = Instant::now();
        let (flags, columns) = self.relayout();
        if flags & FLAG_RESET != 0 {
            return self.view(width, mode);
        }
        let layout_time = micros(started);
        self.encode(
            flags,
            &columns,
            0.0,
            layout_time,
            started,
            Extras::default(),
        )
    }

    /// The columns in `range`, laid out now if they aren't yet, with the current offsets.
    pub fn columns(&mut self, range: Range<usize>) -> Vec<u8> {
        let started = Instant::now();
        let range =
            range.start.min(self.layout.column_count())..range.end.min(self.layout.column_count());
        self.layout.lay_out(self.document.score(), range.clone());
        let columns: Vec<usize> = range.collect();
        self.prepare(&columns);
        for &index in &columns {
            self.sent[index] = true;
        }
        let layout_time = micros(started);
        self.encode(
            FLAG_OFFSETS,
            &columns,
            0.0,
            layout_time,
            started,
            Extras::default(),
        )
    }

    /// The shown tracks as indices into the score's tracks (None: all, also when the tracks
    /// that were shown are gone).
    fn shown_indices(&self) -> Option<Vec<usize>> {
        let ids = self.shown_tracks.as_ref()?;
        let score = self.document.score();
        let indices: Vec<usize> = score
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| ids.contains(&t.id))
            .map(|(i, _)| i)
            .collect();
        (!indices.is_empty()).then_some(indices)
    }

    /// Brings the layout up to date with what the document changed since the last call.
    /// Builds the layout again, for the tracks shown and in the current view mode.
    fn rebuild_layout(&mut self) {
        let options = Options {
            tracks: self.shown_indices(),
            track_room: self.layout.options().track_room,
        };
        self.layout = Layout::new(self.document.score(), options);
        if self.mode == ViewMode::Page {
            self.layout.set_page(self.document.score(), self.page_width);
        }
        self.sent = vec![false; self.layout.column_count()];
        self.generation = next_generation();
    }

    /// Returns the update flags (`FLAG_RESET` if the structure changed, `FLAG_TITLE`,
    /// `FLAG_DIRTY`) and the columns the UI has to get again.
    pub(crate) fn relayout(&mut self) -> (u32, Vec<usize>) {
        let mut columns = Vec::new();
        let mut changed_natural = Vec::new();
        let mut flags = FLAG_OFFSETS;
        let changes = self.document.take_changes();
        if !changes.is_empty() {
            self.changed();
        }
        if changes.contains(&Change::Meta) {
            flags |= FLAG_TITLE;
        }
        if changes.contains(&Change::Mixer) {
            self.mixer_changed = true;
        }
        // A column holds every staff of its bar: one layout per bar, however many staves
        // changed in it (a paste changes all of them).
        let mut laid_out_bars: Vec<model::Id> = Vec::new();
        let mut reset = false;
        for change in changes {
            match change {
                Change::Bar { staff, bar }
                    if self
                        .layout
                        .bar_needs_new_lanes(self.document.score(), staff, bar) =>
                {
                    // The staff's first use of a technique: a lane for it moves the staves.
                    reset = true;
                    break;
                }
                Change::Bar { bar, .. } | Change::MasterBar { bar } => {
                    if laid_out_bars.contains(&bar) {
                        continue;
                    }
                    laid_out_bars.push(bar);
                    let changed = self.layout.relayout_bar(self.document.score(), bar);
                    changed_natural.extend(changed.iter().copied());
                    columns.extend(changed);
                }
                // The tempo marks above the system: the bars that have or had one.
                Change::Tempo => {
                    let changed = self.layout.relayout_tempo(self.document.score());
                    changed_natural.extend(changed.iter().copied());
                    columns.extend(changed);
                }
                Change::Automation | Change::Meta | Change::Mixer => {}
                // The stylesheet's switches change what every column draws.
                Change::Tracks | Change::MasterBars | Change::Staff { .. } | Change::Style => {
                    reset = true;
                    break;
                }
            }
        }
        // The first ending, navigation mark or section, or the last one gone: the lanes above
        // the staves change, which moves every staff.
        if reset || self.layout.system_lanes_outdated(self.document.score()) {
            // A new view. The UI asks for its columns again.
            self.rebuild_layout();
            flags |= FLAG_RESET;
            columns.clear();
            changed_natural.clear();
        }
        if self.mode == ViewMode::Page && !changed_natural.is_empty() {
            columns = self.rebreak(&changed_natural);
        }
        columns.sort_unstable();
        columns.dedup();
        self.prepare(&columns);
        for &index in &columns {
            self.sent[index] = true;
        }
        (flags, columns)
    }

    /// The page view after columns changed: breaks again from the first of them and returns
    /// the columns the UI has to get again: in a system whose breaks or scale are new, all
    /// that the UI holds; in the others the columns that changed.
    fn rebreak(&mut self, changed: &[usize]) -> Vec<usize> {
        let first = changed.iter().copied().min().unwrap_or(0);
        let last = changed.iter().copied().max().unwrap_or(0);
        let old = self.layout.systems().to_vec();
        let updated = self.layout.rebreak(self.document.score(), first..last + 1);
        let mut columns = Vec::new();
        for system in &self.layout.systems()[updated] {
            if old.contains(system) {
                columns.extend(
                    changed
                        .iter()
                        .copied()
                        .filter(|&i| (system.first..system.end).contains(&i)),
                );
            } else {
                columns.extend(
                    (system.first..system.end).filter(|&i| self.sent[i] || changed.contains(&i)),
                );
            }
        }
        columns
    }

    /// Lays out what the page view draws for `columns`: stretched columns, and the start of
    /// each system they begin. Nothing in the horizontal view.
    fn prepare(&mut self, columns: &[usize]) {
        if !self.layout.is_page() {
            return;
        }
        let score = self.document.score();
        self.layout.ensure_shown(score, columns);
        for &index in columns {
            if let Some((_, system)) = self.layout.system_of(index)
                && system.first == index
            {
                self.layout.ensure_start(score, index);
            }
        }
    }

    pub(crate) fn encode(
        &self,
        flags: u32,
        columns: &[usize],
        operation: f32,
        layout: f32,
        started: Instant,
        extras: Extras,
    ) -> Vec<u8> {
        let encoding_started = Instant::now();
        let mut flags = flags;
        if self.dirty {
            flags |= FLAG_DIRTY;
        }
        if self.document.can_undo() {
            flags |= FLAG_CAN_UNDO;
        }
        if self.document.can_redo() {
            flags |= FLAG_CAN_REDO;
        }
        let mut message = encode_update(&Update {
            flags,
            generation: self.generation,
            timings: Timings {
                operation,
                layout,
                encoding: 0.0,
                total: 0.0,
            },
            score: self.document.score(),
            layout: &self.layout,
            columns,
            extras,
        });
        set_total(&mut message, micros(started), micros(encoding_started));
        message
    }
}

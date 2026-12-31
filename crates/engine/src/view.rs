// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the engine shows: the layout, the view modes and the messages that carry columns
//! to the UI.

use std::ops::Range;
use std::time::Instant;

use document::{Change, Document};
use layout::{Layout, Options};

use crate::protocol::{
    Extras, FLAG_CAN_REDO, FLAG_CAN_UNDO, FLAG_DIRTY, FLAG_OFFSETS, FLAG_PICKUP, FLAG_RESET,
    FLAG_TITLE, Timings, Update, encode_update, set_total,
};
use crate::{Engine, OpenTimings, ViewMode, micros, next_generation};

/// How much an edit sends again besides what it changed, in columns × staves: a few
/// milliseconds of work, and more than a large screen shows.
const RESEND_STAVES: usize = 600;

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
        self.sent_pages.clear();
        self.dropped.clear();
        let score = self.document.score();
        let mut laid_out = Vec::new();
        match mode {
            ViewMode::Horizontal => {
                self.layout.clear_page();
                self.layout.reset_line();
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
                self.line_fits = self.layout.is_complete();
                let known = if self.line_fits {
                    self.layout.column_count()
                } else {
                    next
                };
                self.layout.fit_line(0..known, true);
            }
            ViewMode::Page | ViewMode::Paper => {
                if mode == ViewMode::Paper {
                    self.layout.set_paper(score);
                } else {
                    self.layout.set_page(score, width);
                }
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
        self.pages_out = self.pages_to_send(&laid_out);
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
            && (mode != ViewMode::Page || width == self.page_width);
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
        let mut columns: Vec<usize> = range.collect();
        self.dropped.clear();
        if self.mode == ViewMode::Horizontal && !self.line_fits {
            let near = columns.first().copied().unwrap_or(0);
            let mut moved = self.layout.fit_line(columns.iter().copied(), false).columns;
            // Once the whole song is here, the line makes room for all of it at once: while
            // it loads, the staves would move with every batch.
            self.line_fits = self.layout.is_complete();
            if self.line_fits && self.layout.spread_line() {
                moved = (0..self.sent.len()).collect();
            }
            columns = self.resend(&columns, moved, near);
        }
        self.prepare(&columns);
        for &index in &columns {
            self.sent[index] = true;
        }
        self.pages_out = self.pages_to_send(&columns);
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
            ..self.layout.options().clone()
        };
        let layout = Layout::new(self.document.score(), options);
        let old = std::mem::replace(&mut self.layout, layout);
        self.layout.keep_line(&old);
        self.line_fits = false;
        let score = self.document.score();
        match self.mode {
            ViewMode::Horizontal => {}
            ViewMode::Page => self.layout.set_page(score, self.page_width),
            ViewMode::Paper => self.layout.set_paper(score),
        }
        self.sent_pages.clear();
        self.sent = vec![false; self.layout.column_count()];
        self.generation = next_generation();
    }

    /// Returns the update flags (`FLAG_RESET` if the structure changed, `FLAG_TITLE`,
    /// `FLAG_DIRTY`) and the columns the UI has to get again.
    pub(crate) fn relayout(&mut self) -> (u32, Vec<usize>) {
        self.dropped.clear();
        let mut columns = Vec::new();
        let mut changed_natural = Vec::new();
        let mut flags = FLAG_OFFSETS;
        let changes = self.document.take_changes();
        let replaced = self.document.take_replaced_voices();
        self.audition = crate::audition::changed_place(self.document.score(), replaced);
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
        let sheets = self.layout.pages().to_vec();
        // The title block grew or shrank; on a very high system that changes the size of
        // all the music.
        if flags & FLAG_TITLE != 0 && self.layout.update_opening(self.document.score()) {
            reset = true;
        }
        // A beat more or less in a pickup bar: every bar after it starts elsewhere.
        if self.layout.starts_outdated(self.document.score()) {
            reset = true;
        }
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
        if self.mode != ViewMode::Horizontal && !changed_natural.is_empty() {
            columns = self.rebreak(&changed_natural);
        } else if self.mode == ViewMode::Horizontal && !columns.is_empty() {
            let near = columns.first().copied().unwrap_or(0);
            let fitted = self.layout.fit_line(columns.iter().copied(), true);
            let moved = if fitted.staves {
                (0..self.sent.len()).collect()
            } else {
                fitted.columns
            };
            columns = self.resend(&columns, moved, near);
        }
        columns.sort_unstable();
        columns.dedup();
        self.prepare(&columns);
        for &index in &columns {
            self.sent[index] = true;
        }
        self.pages_out = if self.mode == ViewMode::Paper {
            self.changed_pages(&sheets, &columns, flags & FLAG_TITLE != 0)
        } else {
            Vec::new()
        };
        (flags, columns)
    }

    /// The page view after columns changed: breaks again from the first of them and returns
    /// the columns the UI has to get again: in a system whose breaks or scale are new, all
    /// that the UI holds; in the others the columns that changed.
    fn rebreak(&mut self, changed: &[usize]) -> Vec<usize> {
        let first = changed.iter().copied().min().unwrap_or(0);
        let last = changed.iter().copied().max().unwrap_or(0);
        let systems = self.layout.rebreak(self.document.score(), first..last + 1);
        let mut moved: Vec<usize> = systems
            .into_iter()
            .filter_map(|k| self.layout.systems().get(k))
            .flat_map(|system| system.first..system.end)
            .filter(|&i| self.sent[i] && !changed.contains(&i))
            .collect();
        self.nearest(&mut moved, first);
        moved.extend_from_slice(changed);
        // A system after the last changed bar starts with the clef and key that bar ends with.
        let starts = |&i: &usize| self.layout.system_of(i).is_some_and(|(_, s)| s.first == i);
        moved.extend(
            Some(last + 1)
                .filter(|&i| self.sent.get(i) == Some(&true))
                .filter(starts),
        );
        moved
    }

    /// The horizontal view after the columns `moved` got other heights. Returns `columns` and
    /// as many of the moved ones the UI holds as go into one answer.
    fn resend(&mut self, columns: &[usize], mut moved: Vec<usize>, near: usize) -> Vec<usize> {
        moved.retain(|&i| self.sent[i] && !columns.contains(&i));
        self.nearest(&mut moved, near);
        moved.extend_from_slice(columns);
        moved
    }

    /// Keeps those of `columns` nearest to column `near`, as many as [`RESEND_STAVES`] allows.
    /// The UI drops the others and asks for them when they come into view: new breaks can
    /// ripple through a long song, and laying all of that out again would hold up the key
    /// that caused it.
    fn nearest(&mut self, columns: &mut Vec<usize>, near: usize) {
        let most = RESEND_STAVES / self.layout.staves().len().max(1);
        if columns.len() <= most {
            return;
        }
        columns.sort_by_key(|&i| i.abs_diff(near));
        for index in columns.drain(most..) {
            self.sent[index] = false;
            self.dropped.push(index);
        }
    }

    /// Lays out what the page view draws for `columns`: stretched columns, and the start of
    /// each system they begin. Nothing in the horizontal view.
    fn prepare(&mut self, columns: &[usize]) {
        if !self.layout.is_page() {
            return;
        }
        self.layout.ensure_shown(self.document.score(), columns);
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
        if self.document.score().is_pickup(0) {
            flags |= FLAG_PICKUP;
        }
        let mut message = encode_update(&Update {
            flags,
            generation: self.generation,
            step: self.document.latest_step() as u32,
            timings: Timings {
                operation,
                layout,
                encoding: 0.0,
                total: 0.0,
            },
            score: self.document.score(),
            layout: &self.layout,
            columns,
            pages: &self.pages_out,
            dropped: &self.dropped,
            extras,
        });
        set_total(&mut message, micros(started), micros(encoding_started));
        message
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;

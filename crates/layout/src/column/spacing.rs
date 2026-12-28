// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Phase 3, part 1: the header and x for every event.

use super::*;

impl<'a> Builder<'a, '_> {
    /// What the column shows after its left bar line, and how wide that is.
    pub(super) fn header(&self) -> Header {
        let score = self.cx.score;
        let master = &score.master_bars[self.index];
        let previous = self.index.checked_sub(1).map(|i| &score.master_bars[i]);
        let show_clef = self.index == 0;
        let key = match previous {
            None if master.key_signature.accidentals != 0 => Some(master.key_signature),
            Some(p) if p.key_signature != master.key_signature => Some(master.key_signature),
            _ => None,
        };
        let time = match previous {
            // Free time has no meter.
            _ if master.free_time => None,
            // Where free time ends, the meter is written again.
            Some(p) if p.time_signature == master.time_signature && !p.free_time => None,
            _ => Some(master.time_signature),
        };
        let free = feel::free_time_begins(score, self.index);
        let clef_change = self.starting_clef_room();
        let clef_width = if show_clef { CLEF_WIDTH } else { clef_change };
        let key_width = key.map_or(0.0, key_signature_width);
        // Room for the master time signature, and for the time signature of a meter region's
        // local bar that starts with this column.
        let local_width = self
            .bars
            .iter()
            .filter(|b| b.local && b.start == self.t0 && b.show_time_signature)
            .map(|b| time_signature_width(self.style(), b.time_signature, MUSIC) + 1.0)
            .fold(0.0, f32::max);
        let time_width = time
            .map_or(0.0, |t| time_signature_width(self.style(), t, MUSIC) + 1.0)
            .max(local_width)
            .max(if free { feel::free_width() + 1.0 } else { 0.0 });
        // A start repeat sign comes after clef, key and time signature at the start of the
        // song, and right at the bar line elsewhere.
        let repeat_width = self.repeat_start_width();
        let (clef_x, repeat_x) = if self.index == 0 {
            (0.8, 0.8 + clef_width + key_width + time_width)
        } else {
            (repeat_width + 0.3, 0.0)
        };
        let key_x = clef_x + clef_width;
        let time_x = key_x + key_width;
        let width = if self.index == 0 {
            repeat_x + repeat_width
        } else if clef_width + key_width + time_width > 0.0 {
            time_x + time_width
        } else {
            repeat_width
        };
        Header {
            clef_x,
            key_x,
            time_x,
            repeat_x: (repeat_width > 0.0).then_some(repeat_x),
            width,
            show_clef,
            key,
            time,
            free,
        }
    }

    /// Phase 3, part 1: x of every event.
    pub(super) fn space(&self, header: &Header) -> Vec<f32> {
        let staves = self.cx.layout.staves.len();
        let events = self.events.len();
        // Per drawn staff and event: how far its shapes reach left and right; NaN = nothing.
        let mut lefts = vec![f32::NAN; staves * events];
        let mut rights = vec![f32::NAN; staves * events];
        for shape in &self.shapes {
            let cell = shape.staff * events + self.slots[shape.slot].event;
            lefts[cell] = max_or(lefts[cell], -shape.left);
            rights[cell] = max_or(rights[cell], shape.right);
        }
        for tail in &self.tails {
            for staff in self.drawn_staves(tail.model) {
                let cell = staff * events + tail.event;
                lefts[cell] = max_or(lefts[cell], -tail.left);
            }
        }
        // A chord written above a beat keeps its neighbours at a distance.
        for (drawn, event, half) in self.chord_reaches() {
            let cell = drawn * events + event;
            lefts[cell] = max_or(lefts[cell], half);
            rights[cell] = max_or(rights[cell], half);
        }
        // The syllables under the beats of a staff keep their neighbours at a distance.
        // So do the dynamics under them.
        for (drawn, event, half) in self.dynamic_reaches() {
            let cell = drawn * events + event;
            lefts[cell] = max_or(lefts[cell], half);
            rights[cell] = max_or(rights[cell], half);
        }
        for (drawn, event, half) in self.lyric_reaches() {
            let cell = drawn * events + event;
            lefts[cell] = max_or(lefts[cell], half);
            rights[cell] = max_or(rights[cell], half);
        }
        for (index, bar) in self.bars.iter().enumerate() {
            if !(bar.local && bar.start > self.t0 && bar.start < self.t1) {
                continue;
            }
            let event = self
                .events
                .binary_search(&(bar.start, EVENT_BAR_LINE))
                .expect("local bar lines are events");
            for staff in self.drawn_staves(bar.model) {
                let cell = staff * events + event;
                let clef = match self.cx.layout.staves[staff].kind {
                    StaffKind::Standard => self.local_clef_room(index),
                    _ => (0.0, 0.0),
                };
                lefts[cell] = max_or(lefts[cell], 0.6 + clef.0);
                rights[cell] = max_or(rights[cell], local_bar_reach(self.style(), bar) + clef.1);
            }
        }

        let pad_end = PAD_RIGHT
            + if self.cx.score.master_bars[self.index].repeat_end.is_some() {
                form::REPEAT_END_EXTRA
            } else {
                0.0
            };
        // A clef change stands between the last note and the bar line.
        let pads: Vec<f32> = (0..staves)
            .map(|k| pad_end + self.next_clef_room(k))
            .collect();
        let mut x = Vec::with_capacity(events);
        let mut last_right = vec![header.width; staves];
        for (e, &(time, kind)) in self.events.iter().enumerate() {
            let mut position = match e {
                0 => header.width + PAD_LEFT,
                _ => x[e - 1] + ideal_space(time - self.events[e - 1].0),
            };
            for (staff, &right) in last_right.iter().enumerate() {
                let left = lefts[staff * events + e];
                if !left.is_nan() {
                    position = position.max(right + GAP + left);
                }
                if kind == EVENT_END {
                    position = position.max(right + pads[staff]);
                }
            }
            if kind == EVENT_END {
                position = position.max(header.width + self.marks_width());
                position = position.max(self.tempo_end(&x));
                position = position.max(self.text_end(&x));
            }
            x.push(position);
            for (staff, right) in last_right.iter_mut().enumerate() {
                let reach = rights[staff * events + e];
                if !reach.is_nan() {
                    *right = position + reach;
                }
            }
        }
        x
    }
}

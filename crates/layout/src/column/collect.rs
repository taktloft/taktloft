// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Phase 1: the bars that overlap the column, their beats, and the events.

use super::*;

impl<'a> Builder<'a, '_> {
    pub(super) fn collect_bars(&mut self) {
        let score = self.cx.score;
        let master = &score.master_bars[self.index];
        for (model, staff) in self.cx.layout.model_staves.iter().enumerate() {
            match &self.cx.timelines[model] {
                None => {
                    let bar = &score.tracks[staff.track].staves[staff.staff].bars[self.index];
                    self.push_bar(
                        model,
                        master.id,
                        false,
                        (self.t0, self.t1 - self.t0),
                        master.time_signature,
                        false,
                        bar,
                    );
                }
                Some(timeline) => {
                    for (k, entry) in timeline.iter().enumerate() {
                        let end = entry.start + entry.length;
                        let overlaps = entry.start < self.t1 && end > self.t0;
                        if !(overlaps || entry.start == self.t0) {
                            continue;
                        }
                        let show = entry.region.is_some()
                            && (k == 0
                                || timeline[k - 1].region != entry.region
                                || timeline[k - 1].time_signature != entry.time_signature);
                        self.push_bar(
                            model,
                            entry.id,
                            entry.region.is_some(),
                            (entry.start, entry.length),
                            entry.time_signature,
                            show,
                            entry.bar,
                        );
                        if entry
                            .region
                            .is_some_and(|region| self.cx.flagged_regions.contains(&region))
                            && let Some(pushed) = self.bars.last_mut()
                        {
                            pushed.wrong_length = self.cx.layout.options.checks.bars;
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn push_bar(
        &mut self,
        model: usize,
        id: Id,
        local: bool,
        (start, length): (Rational, Rational),
        time_signature: TimeSignature,
        show_time_signature: bool,
        bar: &'a Bar,
    ) {
        let voices = bar.voices.iter().filter(|v| !v.beats.is_empty()).count();
        let full = time_signature.bar_length();
        let wrong_length = self.cx.layout.options.checks.bars && self.wrong_length(bar, length);
        self.bars.push(ColumnBar {
            model,
            id,
            local,
            start,
            end: start + length,
            gap: full - length,
            time_signature,
            show_time_signature,
            bar,
            multi_voice: voices > 1,
            wrong_length,
        });
    }

    /// Whether the beats of `bar` don't add up to `length`: a voice has too many, or no voice
    /// has enough (a second voice may stop early). A pickup bar is as long as its longest voice,
    /// so another staff may stop before it; a bar with a simile sign has no beats.
    fn wrong_length(&self, bar: &Bar, length: Rational) -> bool {
        let longest = bar
            .voices
            .iter()
            .map(model::Voice::length)
            .max()
            .unwrap_or(length);
        let may_be_short = self.cx.score.is_pickup(self.index)
            || self.cx.score.master_bars[self.index].free_time
            || bar.beats().all(Beat::is_rest);
        longest > length || (longest < length && !may_be_short)
    }

    pub(super) fn collect_slots(&mut self) {
        let score = self.cx.score;
        for (bar_index, bar) in self.bars.iter().enumerate() {
            let window = beam_window(bar.time_signature);
            // The bars before and after a master bar, for beats that connect across its
            // bar lines.
            let staff = &self.cx.layout.model_staves[bar.model];
            let staff_bars = &score.tracks[staff.track].staves[staff.staff].bars;
            let other_bar = |offset: isize| -> Option<&'a Bar> {
                if bar.local {
                    return None;
                }
                self.index
                    .checked_add_signed(offset)
                    .and_then(|i| staff_bars.get(i))
            };
            let mut voice_index = 0;
            for voice in &bar.bar.voices {
                if voice.beats.is_empty() {
                    continue;
                }
                let in_voice = |other: Option<&'a Bar>| {
                    other
                        .and_then(|b| b.voices.iter().find(|v| v.slot == voice.slot))
                        .map(|v| v.beats.iter().filter(|b| b.grace.is_none()))
                };
                let before = in_voice(other_bar(-1)).and_then(|mut beats| beats.next_back());
                let after = in_voice(other_bar(1)).and_then(|mut beats| beats.next());
                let main: Vec<usize> = (0..voice.beats.len())
                    .filter(|&k| voice.beats[k].grace.is_none())
                    .collect();
                let mut t = bar.start;
                let mut graces: Vec<&'a Beat> = Vec::new();
                for (k, beat) in voice.beats.iter().enumerate() {
                    if beat.grace.is_some() {
                        graces.push(beat);
                        continue;
                    }
                    let position = main.iter().position(|&m| m == k).unwrap_or(0);
                    let previous = match position {
                        0 => before,
                        p => Some(&voice.beats[main[p - 1]]),
                    };
                    let next = main
                        .get(position + 1)
                        .map_or(after, |&m| Some(&voice.beats[m]));
                    let excess = t >= bar.end;
                    let inside = if excess {
                        bar.end > self.t0 && bar.end <= self.t1
                    } else {
                        t >= self.t0 && t < self.t1
                    };
                    let fill = beat.bar_fill();
                    if inside {
                        self.slots.push(Slot {
                            model: bar.model,
                            bar: bar_index,
                            voice: voice.slot,
                            voice_index,
                            beat,
                            onset: t,
                            event: 0,
                            window: floor_div(t - bar.start + bar.gap, window),
                            graces: std::mem::take(&mut graces),
                            previous,
                            next,
                            first_in_bar: t == bar.start,
                        });
                        if excess {
                            self.t_end = self.t_end.max(t + fill);
                        }
                    }
                    graces.clear();
                    t += fill;
                }
                voice_index += 1;
            }
        }
    }

    pub(super) fn collect_events(&mut self) {
        self.events.push((self.t0, EVENT_BEATS));
        for slot in &self.slots {
            self.events.push((slot.onset, EVENT_BEATS));
        }
        for fermata in self.fermatas() {
            self.events.push((self.t0 + fermata.offset, EVENT_BEATS));
        }
        for bar in &self.bars {
            if bar.local && bar.start > self.t0 && bar.start < self.t1 {
                self.events.push((bar.start, EVENT_BAR_LINE));
            }
        }
        self.events.push((self.t_end, EVENT_END));
        self.events.sort();
        self.events.dedup();
        for slot in &mut self.slots {
            slot.event = self
                .events
                .binary_search(&(slot.onset, EVENT_BEATS))
                .expect("every onset is an event");
        }
    }
}

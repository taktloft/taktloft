// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where time is drawn: the playhead and the beats around a point in time.

use crate::Engine;

impl Engine {
    /// Where the playhead is drawn, in staff spaces from the start of the system, at
    /// `offset` whole notes into master bar `bar`: between the beats around that time,
    /// interpolated linearly. A column not laid out yet is interpolated over its estimated
    /// width.
    pub fn playhead_x(&self, bar: usize, offset: f64) -> Option<f32> {
        let points = self.time_anchors(bar)?;
        let left = if self.layout.system_of(bar).is_some() {
            self.layout.natural_offset(bar)
        } else {
            (0..bar).map(|i| self.layout.width_or_estimate(i)).sum()
        };
        let &(length, width) = points.last()?;
        let offset = offset.clamp(0., length);
        let i = points.partition_point(|p| p.0 <= offset).max(1) - 1;
        let (t0, x0) = points[i];
        let (t1, x1) = points.get(i + 1).copied().unwrap_or((length, width));
        let f = if t1 > t0 {
            ((offset - t0) / (t1 - t0)) as f32
        } else {
            0.
        };
        Some(left + x0 + (x1 - x0) * f)
    }

    /// The same x positions as playback, including fixed signatures and page stretch, from the
    /// left edge of each bar's column as the view has it.
    pub fn automation_grid(&self, first: usize, end: usize) -> String {
        let grid: Vec<_> = (first..end.min(first.saturating_add(512)))
            .map(|i| self.shown_anchors(i).unwrap_or_default())
            .collect();
        serde_json::to_string(&grid).unwrap_or_else(|_| "[]".into())
    }

    fn shown_anchors(&self, bar: usize) -> Option<Vec<(f64, f32)>> {
        let mut points = self.time_anchors(bar)?;
        if self.layout.system_of(bar).is_some() {
            // At a system's start the view's column leaves out the small clef.
            let clef = self.layout.column_offset(bar) - self.layout.natural_offset(bar);
            points.iter_mut().for_each(|p| p.1 = (p.1 - clef).max(0.0));
        }
        Some(points)
    }

    fn time_anchors(&self, bar: usize) -> Option<Vec<(f64, f32)>> {
        let score = self.document.score();
        score.master_bars.get(bar)?;
        let length = score.bar_length(bar).to_f64();
        // In the page view: x within the bar's system, with the column stretched.
        let scale = self
            .layout
            .system_of(bar)
            .map_or(1., |(_, system)| system.scale);
        let fixed = self.layout.column(bar).map_or(0.0, |c| c.fixed);
        let stretch = |x: f32| fixed + (x - fixed) * scale;
        let width = stretch(self.layout.width_or_estimate(bar));
        // (onset in whole notes, x in the column) of every beat drawn in this bar.
        let mut points: Vec<(f64, f32)> = vec![(length, width)];
        if let Some(column) = self.layout.column(bar) {
            let mut onsets = std::collections::HashMap::new();
            for staff in score.tracks.iter().flat_map(|t| &t.staves) {
                // Staves with their own bar lines (meter regions) don't follow master bars.
                if !staff.regions.is_empty() {
                    continue;
                }
                let Some(staff_bar) = staff.bars.get(bar) else {
                    continue;
                };
                for voice in &staff_bar.voices {
                    let mut at = timing::Rational::ZERO;
                    for beat in &voice.beats {
                        onsets.insert(beat.id, at.to_f64());
                        at += beat.bar_fill();
                    }
                }
            }
            points.extend(
                column
                    .beats
                    .iter()
                    .filter_map(|b| onsets.get(&b.beat).map(|&t| (t, stretch(b.x)))),
            );
        }
        // Without beats (a column not laid out yet), from the bar line.
        if points.len() == 1 {
            points.push((0.0, 0.0));
        }
        points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        points.dedup_by(|a, b| a.0 == b.0);
        Some(points)
    }

    /// Where beat `beat` starts in master bar `bar`: whole notes from the bar's start (for a
    /// play from that beat). None if no staff that follows the master bars has the beat there
    /// (a staff with its own bar lines, a beat that is gone).
    pub fn beat_onset(&self, bar: usize, beat: model::Id) -> Option<f64> {
        self.beat_span(bar, beat).map(|(start, _)| start)
    }

    /// Where beat `beat` starts and where it ends in master bar `bar`: whole notes from the
    /// bar's start (the end of a loop that stops with that beat). Otherwise like
    /// [`Engine::beat_onset`].
    pub fn beat_span(&self, bar: usize, beat: model::Id) -> Option<(f64, f64)> {
        self.beat_span_exact(bar, beat)
            .map(|(start, end)| (start.to_f64(), end.to_f64()))
    }

    /// [`Engine::beat_span`] in exact fractions of a whole note.
    pub(crate) fn beat_span_exact(
        &self,
        bar: usize,
        beat: model::Id,
    ) -> Option<(timing::Rational, timing::Rational)> {
        let score = self.document.score();
        for staff in score.tracks.iter().flat_map(|t| &t.staves) {
            if !staff.regions.is_empty() {
                continue;
            }
            for voice in &staff.bars.get(bar)?.voices {
                let mut at = timing::Rational::ZERO;
                for b in &voice.beats {
                    let end = at + b.bar_fill();
                    if b.id == beat {
                        return Some((at, end));
                    }
                    at = end;
                }
            }
        }
        None
    }

    /// The beat of voice `voice` of staff `staff` that plays at `offset` whole notes into
    /// master bar `bar`: the last one that starts at or before it (or the first, if none
    /// does). None if the staff has no beats there or its own bar lines.
    pub fn beat_at(
        &self,
        bar: usize,
        offset: f64,
        staff: model::Id,
        voice: u8,
    ) -> Option<model::Id> {
        let score = self.document.score();
        let staff = score
            .tracks
            .iter()
            .flat_map(|t| &t.staves)
            .find(|s| s.id == staff && s.regions.is_empty())?;
        let voice = staff
            .bars
            .get(bar)?
            .voices
            .iter()
            .find(|v| v.slot == voice)?;
        let mut at = timing::Rational::ZERO;
        let mut found = voice.beats.first()?.id;
        for b in &voice.beats {
            if at.to_f64() > offset + 1e-9 {
                break;
            }
            found = b.id;
            at += b.bar_fill();
        }
        Some(found)
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tempo marks above the system, as Guitar Pro draws them: the tempo's text if it has one
//! ("Moderate"), the beat as a note and its count ("♩ = 120"), at the beat where the tempo
//! changes. A change that ramps to the next one adds "accel." or "rit.". They go in
//! `SystemLanes::tempo`, which the layout sets only when the song has a tempo change and the
//! stylesheet doesn't hide them. The marks for feel and free time (`feel.rs`) stand in the
//! same row, after the tempo of their bar's start.

use model::{Switch, TempoChange, TextStyle};
use timing::Rational;

use super::feel::{self, Part};
use super::{Builder, EVENT_END};
use crate::display::color;
use crate::glyphs::{GlyphId, Smufl, text_width};
use crate::rows::Row;

/// What stands in the row: a tempo mark, or the parts of a feel or free time mark.
enum Entry {
    Tempo(Mark),
    Parts(Vec<Part>),
}

/// Size of the text, and of the note (a music size: 4.0 is a notehead's own).
const TEMPO_TEXT: f32 = 1.3;
const TEMPO_NOTE: f32 = 2.6;
/// Space between the parts of a mark, and between two marks in one bar.
const PART_GAP: f32 = 0.35;
const MARK_GAP: f32 = 0.8;
/// How far a mark starts left of its beat.
const BEFORE_BEAT: f32 = 0.4;

/// The note that stands for a beat unit (in whole notes), and whether it is dotted. Units
/// that are no single note, dotted or not, are drawn as a quarter.
pub(crate) fn unit_note(unit: Rational) -> (Smufl, bool) {
    let (plain, dotted) = if unit.num() == 3 {
        (unit * Rational::new(2, 3), true)
    } else {
        (unit, false)
    };
    let note = match (plain.num(), plain.den()) {
        (1, 1) => Smufl::MetNoteWhole,
        (1, 2) => Smufl::MetNoteHalfUp,
        (1, 4) => Smufl::MetNoteQuarterUp,
        (1, 8) => Smufl::MetNote8thUp,
        (1, 16) => Smufl::MetNote16thUp,
        _ => return (Smufl::MetNoteQuarterUp, false),
    };
    (note, dotted)
}

/// The count as written: whole numbers without decimals, others with at most two.
pub(crate) fn count_text(beats_per_minute: f64) -> String {
    let rounded = (beats_per_minute * 100.0).round() / 100.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.0}")
    } else {
        format!("{rounded:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}

/// What a ramp to the next change is called: faster or slower. Not translated: these are the
/// Italian terms printed music uses everywhere.
fn ramp_text(change: &TempoChange, next: Option<&TempoChange>) -> Option<&'static str> {
    let next = next.filter(|_| change.ramp_to_next)?;
    if next.quarters_per_minute > change.quarters_per_minute {
        Some("accel.")
    } else if next.quarters_per_minute < change.quarters_per_minute {
        Some("rit.")
    } else {
        None
    }
}

/// One mark's parts, ready to draw.
struct Mark {
    time: Rational,
    text: String,
    note: Smufl,
    dotted: bool,
    count: String,
    ramp: Option<&'static str>,
}

impl Mark {
    fn text_part(&self) -> f32 {
        if self.text.is_empty() {
            0.0
        } else {
            text_width(&self.text) * TEMPO_TEXT + PART_GAP
        }
    }

    fn note_part(&self) -> f32 {
        let mut width = GlyphId::from(self.note).width() * TEMPO_NOTE;
        if self.dotted {
            width += 0.2 + GlyphId::from(Smufl::MetAugmentationDot).width() * TEMPO_NOTE;
        }
        width
    }

    fn width(&self) -> f32 {
        let mut width = self.text_part()
            + self.note_part()
            + text_width(&format!(" = {}", self.count)) * TEMPO_TEXT;
        if let Some(ramp) = self.ramp {
            width += PART_GAP + text_width(ramp) * TEMPO_TEXT;
        }
        width
    }
}

impl Builder<'_, '_> {
    /// The marks of this column in time order, those of feel and free time after a tempo at
    /// the same place.
    fn tempo_row(&self) -> Vec<(Rational, Entry)> {
        let mut entries: Vec<(Rational, Entry)> = self
            .tempo_marks()
            .into_iter()
            .map(|mark| (mark.time, Entry::Tempo(mark)))
            .collect();
        if !self.style().switch(Switch::FeelMarks) {
            return entries;
        }
        let score = self.cx.score;
        let mut marks = Vec::new();
        if feel::free_time_begins(score, self.index) {
            marks.push(vec![Part::Text(feel::FREE_TIME.to_string())]);
        }
        marks.extend(feel::new_feel(score, self.index).map(|feel| feel.parts()));
        let at = entries.partition_point(|&(time, _)| time <= self.t0);
        let marks = marks.into_iter().map(|m| (self.t0, Entry::Parts(m)));
        entries.splice(at..at, marks);
        entries
    }

    /// The tempo marks of this column, in time order; none when they aren't drawn.
    fn tempo_marks(&self) -> Vec<Mark> {
        if self.style().switch(Switch::HideTempo) {
            return Vec::new();
        }
        let changes = &self.cx.score.tempo_changes;
        changes
            .iter()
            .enumerate()
            .filter(|(_, c)| c.bar == self.index)
            .map(|(k, change)| {
                let (note, dotted) = unit_note(change.beat_unit);
                Mark {
                    time: (self.t0 + change.offset).min(self.t_end),
                    text: change.text.clone(),
                    note,
                    dotted,
                    count: count_text(change.beats_per_minute),
                    ramp: ramp_text(change, changes.get(k + 1)),
                }
            })
            .collect()
    }

    /// x of a time in the column, from the x of its events (between two, in proportion).
    fn x_at_time(&self, x: &[f32], time: Rational) -> f32 {
        let after = self.events.partition_point(|&(t, _)| t < time);
        match (after.checked_sub(1), self.events.get(after)) {
            (_, Some(&(t, _))) if t == time => x[after],
            (Some(before), Some(&(t1, _))) if after < x.len() => {
                let t0 = self.events[before].0;
                let share = ((time - t0).to_f64() / (t1 - t0).to_f64()) as f32;
                x[before] + (x[after] - x[before]) * share
            }
            (Some(before), _) => x[before.min(x.len() - 1)],
            (None, _) => x.first().copied().unwrap_or(0.0),
        }
    }

    /// Where the column has to end at least so that its tempo marks fit, with `x` the
    /// events placed so far (every event before the end).
    pub(super) fn tempo_end(&self, x: &[f32]) -> f32 {
        let mut pen = f32::MIN;
        for (time, entry) in self.tempo_row() {
            let event = self
                .events
                .partition_point(|&(t, kind)| (t, kind) <= (time, EVENT_END))
                .saturating_sub(1)
                .min(x.len().saturating_sub(1));
            let start = x.get(event).copied().unwrap_or(0.0) - BEFORE_BEAT;
            let width = self.text_size(TextStyle::Tempo, 1.0)
                * match &entry {
                    Entry::Tempo(mark) => mark.width(),
                    Entry::Parts(parts) => feel::width(parts),
                };
            pen = pen.max(start) + width + MARK_GAP;
        }
        pen
    }

    pub(super) fn draw_tempo(&mut self, x: &[f32]) {
        let Some(baseline) = self.cx.layout.system_lanes().tempo else {
            return;
        };
        self.row(0, Row::Tempo);
        let size = self.text_size(TextStyle::Tempo, 1.0);
        let mut pen = f32::MIN;
        for (time, entry) in self.tempo_row() {
            let left = (self.x_at_time(x, time) - BEFORE_BEAT).max(pen);
            let (glyphs, quads) = (self.display.glyphs.len(), self.display.quads.len());
            let end = self.draw_entry(entry, left, baseline);
            self.display
                .scale_from(glyphs, quads, [left, baseline], size);
            pen = left + (end - left) * size + MARK_GAP;
        }
    }

    /// Draws a mark from `left` on; returns where it ends.
    fn draw_entry(&mut self, entry: Entry, mut left: f32, baseline: f32) -> f32 {
        let mark = match entry {
            Entry::Tempo(mark) => mark,
            Entry::Parts(parts) => return self.draw_parts(&parts, left, baseline),
        };
        if !mark.text.is_empty() {
            self.display
                .text(&mark.text, left, baseline, TEMPO_TEXT, color::INK);
            left += mark.text_part();
        }
        let note = GlyphId::from(mark.note);
        let bbox = note.metrics().bbox;
        self.display.glyph(
            note,
            left - bbox[0] * TEMPO_NOTE,
            baseline,
            TEMPO_NOTE,
            color::INK,
        );
        let mut after = left + note.width() * TEMPO_NOTE;
        if mark.dotted {
            let dot = GlyphId::from(Smufl::MetAugmentationDot);
            after += 0.2;
            self.display.glyph(
                dot,
                after - dot.metrics().bbox[0] * TEMPO_NOTE,
                baseline,
                TEMPO_NOTE,
                color::INK,
            );
            after += dot.width() * TEMPO_NOTE;
        }
        let count = format!(" = {}", mark.count);
        after += self
            .display
            .text(&count, after, baseline, TEMPO_TEXT, color::INK);
        if let Some(ramp) = mark.ramp {
            after += PART_GAP;
            after += self
                .display
                .text(ramp, after, baseline, TEMPO_TEXT, color::INK);
        }
        after
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beat_units_are_notes() {
        assert_eq!(
            unit_note(Rational::new(1, 4)),
            (Smufl::MetNoteQuarterUp, false)
        );
        assert_eq!(
            unit_note(Rational::new(3, 8)),
            (Smufl::MetNoteQuarterUp, true)
        );
        assert_eq!(
            unit_note(Rational::new(1, 2)),
            (Smufl::MetNoteHalfUp, false)
        );
        assert_eq!(unit_note(Rational::new(3, 4)), (Smufl::MetNoteHalfUp, true));
        assert_eq!(unit_note(Rational::new(1, 8)), (Smufl::MetNote8thUp, false));
        assert_eq!(
            unit_note(Rational::new(1, 3)),
            (Smufl::MetNoteQuarterUp, false)
        );
    }

    #[test]
    fn counts_drop_needless_decimals() {
        assert_eq!(count_text(120.0), "120");
        assert_eq!(count_text(92.5), "92.5");
        assert_eq!(count_text(100.125), "100.13");
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lyrics below a staff: one text line per lyric line, each syllable centred under its beat.
//! A syllable that ends in `-` continues its word: a hyphen is drawn in the gap to the next
//! syllable (or, at the end of a column, in the room before the bar line). A syllable that is
//! only `_` extends the one before it: a line runs from its beat to the next one. Which
//! staff has lyrics, and where, is `Lanes::lyrics` (the layout decides, `Uses` counts the
//! lines in use).

use model::{Beat, TextStyle, lyric_line};

use super::Builder;
use crate::display::color;
use crate::glyphs::text_width;
use crate::lanes::LYRIC_LINE;
use crate::rows::Row;

const LYRIC_SIZE: f32 = 1.5;
/// Width of the hyphen drawn after a syllable, with the space around it.
const HYPHEN_ROOM: f32 = 0.9;
/// The line of a melisma, and its distance above the baseline.
const EXTENDER_THICKNESS: f32 = 0.1;
const EXTENDER_RISE: f32 = 0.25;

/// What is drawn of a syllable: the text without its dash, and whether a hyphen follows.
fn parts(syllable: &str) -> (&str, bool) {
    match syllable.strip_suffix('-') {
        Some(text) => (text.trim_end_matches('-'), true),
        None => (syllable, false),
    }
}

/// How wide a syllable is as drawn, with the room its hyphen needs.
fn lyric_width(syllable: &str, size: f32) -> f32 {
    if syllable == "_" {
        return 0.0;
    }
    let (text, hyphen) = parts(syllable);
    text_width(text) * size + if hyphen { HYPHEN_ROOM } else { 0.0 }
}

impl Builder<'_, '_> {
    /// The drawn staff that shows the lyrics of model staff `model`, if it has any.
    fn lyrics_staff(&self, model: usize) -> Option<usize> {
        let staff = &self.cx.layout.model_staves[model];
        let drawn = staff.standard.or(staff.tab)?;
        (self.cx.layout.lanes[drawn].lyric_lines > 0).then_some(drawn)
    }

    /// How far each event of the column has to keep clear to its left and right for the
    /// syllable written under it: (drawn staff, event, half the width). Empty for staves
    /// without lyrics.
    pub(super) fn lyric_reaches(&self) -> Vec<(usize, usize, f32)> {
        let size = self.text_size(TextStyle::Lyrics, LYRIC_SIZE);
        let mut reaches = Vec::new();
        for model in 0..self.cx.layout.model_staves.len() {
            let Some(drawn) = self.lyrics_staff(model) else {
                continue;
            };
            for slot in self.slots.iter().filter(|slot| slot.model == model) {
                let width = slot
                    .beat
                    .lyrics
                    .iter()
                    .map(|syllable| lyric_width(syllable, size))
                    .fold(0.0, f32::max);
                if width > 0.0 {
                    reaches.push((drawn, slot.event, width / 2.0));
                }
            }
        }
        reaches
    }

    pub(super) fn draw_lyrics(&mut self, x: &[f32], width: f32) {
        let layout = self.cx.layout;
        for model in 0..layout.model_staves.len() {
            let Some(drawn) = self.lyrics_staff(model) else {
                continue;
            };
            let lanes = layout.lanes[drawn];
            let Some(first) = lanes.lyrics else {
                continue;
            };
            self.row(drawn, Row::Lyrics);
            // One beat per point in time (the first voice's), in time order.
            let mut found: Vec<_> = self
                .slots
                .iter()
                .filter(|s| s.model == model)
                .map(|slot| (slot.event, slot.voice_index, slot.beat))
                .collect();
            found.sort_by_key(|&(event, voice, _)| (event, voice));
            found.dedup_by_key(|&mut (event, ..)| event);
            let slots: Vec<(usize, &Beat)> = found
                .into_iter()
                .map(|(event, _, beat)| (event, beat))
                .collect();
            for line in 0..usize::from(lanes.lyric_lines) {
                let baseline = first + self.text_size(TextStyle::Lyrics, line as f32 * LYRIC_LINE);
                self.draw_lyric_line(&slots, line, baseline, x, width);
            }
        }
    }

    fn draw_lyric_line(
        &mut self,
        slots: &[(usize, &Beat)],
        line: usize,
        baseline: f32,
        x: &[f32],
        width: f32,
    ) {
        let size = self.text_size(TextStyle::Lyrics, LYRIC_SIZE);
        // The syllables of this line with their beat's x, then where the next one is.
        let sung: Vec<(f32, &str)> = slots
            .iter()
            .filter_map(|&(event, beat)| {
                let syllable = lyric_line(&beat.lyrics, line);
                (!syllable.is_empty()).then_some((x[event], syllable))
            })
            .collect();
        for (k, &(at, syllable)) in sung.iter().enumerate() {
            let next = sung.get(k + 1).map(|&(next_at, next_text)| {
                // The next syllable's left edge (an extender has no text).
                (next_at
                    - lyric_width(next_text, size).min(text_width(parts(next_text).0) * size) / 2.0)
                    .max(at)
            });
            if syllable == "_" {
                let to = next.map_or(width - 0.5, |left| left - 0.4);
                if to > at {
                    let y = baseline - EXTENDER_RISE;
                    self.display
                        .line(at, y, to, y, EXTENDER_THICKNESS, color::INK);
                }
                continue;
            }
            let (text, hyphen) = parts(syllable);
            let text_w = text_width(text) * size;
            self.display
                .text(text, at - text_w / 2.0, baseline, size, color::INK);
            if hyphen {
                // Centred between this syllable and the next; at the end of the column,
                // between it and the bar line.
                let right = at + text_w / 2.0;
                let target = next.unwrap_or(width);
                let centre = (right + target) / 2.0;
                let half = HYPHEN_ROOM / 2.0 - 0.2;
                let y = baseline - 0.35;
                self.display
                    .line(centre - half, y, centre + half, y, 0.12, color::INK);
            }
        }
    }
}

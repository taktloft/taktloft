// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Free text above a staff (#138): each beat's text in one row over the staff that is drawn
//! on top (its standard notation if shown, else its tab). A text begins at its beat; near the
//! end of the bar it moves left, by up to half its width, before it makes the bar wider. So
//! the texts of a bar never meet, and none runs over the bar line into the next bar's or past
//! the end of a system. Where the row is, is `Lanes::text`.

use super::Builder;
use model::{Id, TextStyle};

use crate::display::{TextTarget, color};
use crate::glyphs::text_width;
use crate::rows::Row;

const TEXT_SIZE: f32 = 1.4;
/// How far a text begins left of its beat.
const BEFORE_BEAT: f32 = 0.5;
/// Space between two texts, and between a text and the bar line.
const BETWEEN: f32 = 0.8;
const AT_BAR_LINE: f32 = 0.3;

/// A text of the column: where its beat is, and how wide it is.
struct Text<'a> {
    event: usize,
    /// Its beat; none for a grace beat, which has no place of its own.
    beat: Option<Id>,
    text: &'a str,
    width: f32,
}

/// The least x each text can begin at, for the x of their beats, and where they end.
fn leftmost(texts: &[Text], x: &[f32]) -> (Vec<f32>, f32) {
    let mut pen = AT_BAR_LINE;
    let starts = texts
        .iter()
        .map(|t| {
            let start = pen.max(x[t.event] - t.width / 2.0);
            pen = start + t.width + BETWEEN;
            start
        })
        .collect();
    (starts, pen - BETWEEN)
}

impl<'a> Builder<'a, '_> {
    /// The drawn staff the texts of model staff `model` stand above, if it has any.
    fn text_staff(&self, model: usize) -> Option<usize> {
        let staff = &self.cx.layout.model_staves[model];
        let drawn = staff.standard.or(staff.tab)?;
        self.cx.layout.lanes[drawn].text.map(|_| drawn)
    }

    /// The texts of a model staff in the order of their beats (at one beat: of its voices).
    fn texts(&self, model: usize) -> Vec<Text<'a>> {
        let size = self.text_size(TextStyle::FreeText, TEXT_SIZE);
        let mut found: Vec<_> = self
            .slots
            .iter()
            .filter(|slot| slot.model == model)
            .flat_map(|slot| {
                let graces = slot.graces.iter().map(|&beat| (beat, None));
                let beats = graces.chain([(slot.beat, Some(slot.beat.id))]);
                beats.map(|(beat, id)| (slot.event, slot.voice_index, id, beat.text.as_str()))
            })
            .filter(|(_, _, _, text)| !text.is_empty())
            .collect();
        found.sort_by_key(|&(event, voice, _, _)| (event, voice));
        found
            .into_iter()
            .map(|(event, _, beat, text)| Text {
                event,
                beat,
                text,
                width: text_width(text) * size,
            })
            .collect()
    }

    /// Where the column has to end at least so that its texts fit, with `x` the events placed
    /// so far (every event before the end).
    pub(super) fn text_end(&self, x: &[f32]) -> f32 {
        (0..self.cx.layout.model_staves.len())
            .filter(|&model| self.text_staff(model).is_some())
            .map(|model| self.texts(model))
            .filter(|texts| !texts.is_empty())
            .map(|texts| leftmost(&texts, x).1 + AT_BAR_LINE)
            .fold(0.0, f32::max)
    }

    /// Draws the texts; the result is where they are.
    pub(super) fn draw_texts(&mut self, x: &[f32], width: f32) -> Vec<TextTarget> {
        let mut targets = Vec::new();
        for model in 0..self.cx.layout.model_staves.len() {
            let Some(drawn) = self.text_staff(model) else {
                continue;
            };
            let Some(baseline) = self.cx.layout.lanes[drawn].text else {
                continue;
            };
            let texts = self.texts(model);
            let size = self.text_size(TextStyle::FreeText, TEXT_SIZE);
            let (mut starts, _) = leftmost(&texts, x);
            // From the right: at the beat, or as much further left as what follows asks for.
            let mut end = width - AT_BAR_LINE;
            for (start, text) in starts.iter_mut().zip(&texts).rev() {
                *start = start.max((x[text.event] - BEFORE_BEAT).min(end - text.width));
                end = *start - BETWEEN;
            }
            self.row(drawn, Row::Text);
            for (start, text) in starts.into_iter().zip(&texts) {
                self.display
                    .text(text.text, start, baseline, size, color::INK);
                targets.extend(text.beat.map(|beat| TextTarget {
                    beat,
                    staff: model as u16,
                    x0: start,
                    x1: start + text.width,
                    y: baseline,
                }));
            }
        }
        targets
    }
}

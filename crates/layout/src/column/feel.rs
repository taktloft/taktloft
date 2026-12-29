// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The marks for how a passage is played (#139), beside the tempo above the system: the
//! triplet feel or the swing of a section's groove as an equation of notes, a groove's name,
//! each where it begins; back to even eighths is written as such. Free time stands on the
//! staves instead (#795): "FREE" from top to bottom where the time signature would be, which is
//! drawn again where free time ends (`header.rs`). Not translated, like the other terms in the
//! score.

use model::{Groove, GrooveTemplate, Score, SwingGrid, TripletFeel};

use super::{Builder, STEM};
use crate::StaffLayout;
use crate::display::color;
use crate::glyphs::{GlyphId, Smufl, in_text, text_width};

/// Size of the notes and the text (as in a tempo mark).
const NOTE: f32 = 2.2;
const TEXT: f32 = 1.3;
/// From one note of a pair to the next, and between the parts of a mark.
const NOTE_STEP: f32 = 1.4;
const GAP: f32 = 0.3;
const BEAM: f32 = 0.28;
const BEAM_STEP: f32 = 0.42;
const STUB: f32 = 0.6;
/// The bracket of a triplet: its height, the space under it, and the size of its number.
const BRACKET: f32 = 0.35;
const BRACKET_GAP: f32 = 0.45;
const BRACKET_NUMBER: f32 = 0.8;

/// What stands on a staff where free time begins, one letter under the other: its size at
/// most and at least, and the share of its room a letter fills.
const FREE: &str = "FREE";
const FREE_MOST: f32 = 1.6;
const FREE_LEAST: f32 = 1.45;
const FREE_FILL: f32 = 0.84;

/// The room "FREE" takes, on the highest staff.
pub(super) fn free_width() -> f32 {
    let widths = FREE.chars().map(|c| in_text(c).advance);
    widths.fold(0.0, f32::max) * FREE_MOST
}

/// How the off-beats of a bar are played.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Feel {
    Triplet(TripletFeel),
    Groove(Groove),
}

/// The feel in force in a bar, as playback has it: the groove of its section, if it has one,
/// else the bar's triplet feel. A swing that is one of the feels counts as that feel.
fn feel_at(score: &Score, bar: usize) -> Feel {
    let Some(groove) = score.section_at(bar).and_then(|s| s.groove) else {
        return Feel::Triplet(score.master_bars[bar].triplet_feel);
    };
    if groove.template.is_some() && groove.amount > 0 {
        return Feel::Groove(groove);
    }
    let eighths = groove.grid == SwingGrid::Eighth;
    let feel = |eighth, sixteenth| Feel::Triplet(if eighths { eighth } else { sixteenth });
    if groove.swing == Groove::straight() {
        Feel::Triplet(TripletFeel::None)
    } else if groove.swing == Groove::triplet() {
        feel(TripletFeel::Triplet8th, TripletFeel::Triplet16th)
    } else if groove.swing == Groove::dotted() {
        feel(TripletFeel::Dotted8th, TripletFeel::Dotted16th)
    } else {
        Feel::Groove(groove)
    }
}

/// The feel to write at the start of `bar`: when it isn't the one of the bar before.
pub(super) fn new_feel(score: &Score, bar: usize) -> Option<Feel> {
    let before = bar
        .checked_sub(1)
        .map_or(Feel::Triplet(TripletFeel::None), |b| feel_at(score, b));
    Some(feel_at(score, bar)).filter(|&feel| feel != before)
}

/// Whether free time begins in `bar`.
pub(super) fn free_time_begins(score: &Score, bar: usize) -> bool {
    let free = |bar: usize| score.master_bars[bar].free_time;
    free(bar) && !bar.checked_sub(1).is_some_and(free)
}

/// Whether any mark of this kind is written in the song.
pub(crate) fn has_marks(score: &Score) -> bool {
    score
        .master_bars
        .iter()
        .any(|b| b.triplet_feel != TripletFeel::None)
        || score.sections.iter().any(|s| s.groove.is_some())
}

/// A template's name, as in the app's English.
fn template_name(template: GrooveTemplate) -> &'static str {
    match template {
        GrooveTemplate::LaidBack => "Laid back",
        GrooveTemplate::Pushed => "Pushed",
        GrooveTemplate::Funk16ths => "Funk 16ths",
        GrooveTemplate::HipHop => "Hip-hop",
        GrooveTemplate::Shuffle => "Shuffle",
        GrooveTemplate::BossaNova => "Bossa nova",
        GrooveTemplate::ReggaeOneDrop => "Reggae one drop",
        GrooveTemplate::Backbeat => "Backbeat",
    }
}

/// One note of a pair: how many beams or flags it has, and whether it is dotted.
type Half = (u8, bool);

/// What a mark is made of, from left to right.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Part {
    Text(String),
    /// Two notes under a beam, or without one when the first is a quarter; `triplet`: under a
    /// bracket with a 3.
    Pair {
        notes: [Half; 2],
        triplet: bool,
    },
}

impl Feel {
    pub(super) fn parts(&self) -> Vec<Part> {
        let text = |text: &str| Part::Text(text.to_string());
        let pair = |notes, triplet| Part::Pair { notes, triplet };
        let even = |beams| pair([(beams, false); 2], false);
        match self {
            Feel::Triplet(feel) => {
                let (beams, played) = match feel {
                    TripletFeel::None => (1, even(1)),
                    TripletFeel::Triplet8th => (1, pair([(0, false), (1, false)], true)),
                    TripletFeel::Triplet16th => (2, pair([(1, false), (2, false)], true)),
                    TripletFeel::Dotted8th => (1, pair([(1, true), (2, false)], false)),
                    TripletFeel::Dotted16th => (2, pair([(2, true), (3, false)], false)),
                    TripletFeel::Scottish8th => (1, pair([(2, false), (1, true)], false)),
                    TripletFeel::Scottish16th => (2, pair([(3, false), (2, true)], false)),
                };
                vec![text("("), even(beams), text("="), played, text(")")]
            }
            Feel::Groove(groove) => {
                let name = groove.template.filter(|_| groove.amount > 0).map(|t| {
                    let name = template_name(t);
                    match groove.amount {
                        100 => name.to_string(),
                        amount => format!("{name} {amount} %"),
                    }
                });
                if groove.swing == Groove::straight() {
                    return vec![Part::Text(format!("({})", name.unwrap_or_default()))];
                }
                let beams = match groove.grid {
                    SwingGrid::Eighth => 1,
                    SwingGrid::Sixteenth => 2,
                };
                let percent = f64::from(groove.swing_permille()) / 10.0;
                let swing = format!("Swing {} %", super::tempo::count_text(percent));
                let words = [Some(swing), name]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>();
                let words = Part::Text(format!("{})", words.join(", ")));
                vec![text("("), even(beams), words]
            }
        }
    }
}

fn quarter_width() -> f32 {
    GlyphId::from(Smufl::MetNoteQuarterUp).width() * NOTE
}

fn dot_width() -> f32 {
    GlyphId::from(Smufl::MetAugmentationDot).width() * NOTE
}

/// From the first note of a pair to the second.
fn step(notes: &[Half; 2]) -> f32 {
    NOTE_STEP + if notes[0].1 { dot_width() + 0.1 } else { 0.0 }
}

impl Part {
    fn width(&self) -> f32 {
        match self {
            Part::Text(text) => text_width(text) * TEXT,
            Part::Pair { notes, .. } => {
                let last = match notes[1] {
                    (1, false) if notes[0].0 == 0 => {
                        GlyphId::from(Smufl::MetNote8thUp).width() * NOTE
                    }
                    (_, true) => quarter_width() + 0.15 + dot_width(),
                    _ => quarter_width(),
                };
                step(notes) + last
            }
        }
    }
}

/// How wide `parts` are together.
pub(super) fn width(parts: &[Part]) -> f32 {
    let gaps = parts.len().saturating_sub(1) as f32 * GAP;
    parts.iter().map(Part::width).sum::<f32>() + gaps
}

impl Builder<'_, '_> {
    /// "FREE" on a staff from its top line to its bottom line, from `left` on; the lines leave
    /// room for it, as for a fret number.
    pub(super) fn draw_free(&mut self, staff: &StaffLayout, left: f32) {
        let [_, _, _, capital] = in_text('F').glyph.metrics().bbox;
        let height = staff.bottom() - staff.top;
        let count = FREE.len() as f32;
        let size = (height / count * FREE_FILL / capital).clamp(FREE_LEAST, FREE_MOST);
        let step = (height / count).max(size * capital / FREE_FILL);
        let first = staff.middle() - step * (count - 1.0) / 2.0 + size * capital / 2.0;
        let half = step * count / 2.0;
        self.display.rect(
            left - 0.1,
            staff.middle() - half,
            left + free_width() + 0.1,
            staff.middle() + half,
            color::BACKGROUND,
        );
        for (k, letter) in FREE.chars().enumerate() {
            let x = left + (free_width() - in_text(letter).advance * size) / 2.0;
            let y = first + k as f32 * step;
            let text = letter.to_string();
            self.display.text(&text, x, y, size, color::INK);
        }
    }

    /// Draws `parts` from `left` on; the result is where they end.
    pub(super) fn draw_parts(&mut self, parts: &[Part], mut left: f32, baseline: f32) -> f32 {
        for (k, part) in parts.iter().enumerate() {
            if k > 0 {
                left += GAP;
            }
            match part {
                Part::Text(text) => {
                    self.display.text(text, left, baseline, TEXT, color::INK);
                }
                Part::Pair { notes, triplet } => self.draw_pair(notes, *triplet, left, baseline),
            }
            left += part.width();
        }
        left
    }

    /// A small note, or the dot after one, with its left edge at `left`.
    fn draw_small(&mut self, glyph: Smufl, left: f32, baseline: f32) {
        let glyph = GlyphId::from(glyph);
        let x = left - glyph.metrics().bbox[0] * NOTE;
        self.display.glyph(glyph, x, baseline, NOTE, color::INK);
    }

    fn draw_pair(&mut self, notes: &[Half; 2], triplet: bool, left: f32, baseline: f32) {
        let second = left + step(notes);
        let beamed = notes[0].0 > 0;
        for (x, (_, dotted)) in [left, second].into_iter().zip(*notes) {
            let glyph = if beamed || x == left {
                Smufl::MetNoteQuarterUp
            } else {
                Smufl::MetNote8thUp
            };
            self.draw_small(glyph, x, baseline);
            if dotted {
                let dot = x + quarter_width() + 0.15;
                self.draw_small(Smufl::MetAugmentationDot, dot, baseline);
            }
        }
        let quarter = GlyphId::from(Smufl::MetNoteQuarterUp).metrics().bbox;
        let top = baseline - quarter[3] * NOTE;
        // The stems are the right edges of the noteheads.
        let stem = |x: f32| x + quarter_width();
        if beamed {
            let (from, to) = (stem(left) - STEM / 2.0, stem(second));
            for level in 0..notes[0].0.max(notes[1].0) {
                let y = top + BEAM / 2.0 + f32::from(level) * BEAM_STEP;
                let (x1, x2) = match (notes[0].0 > level, notes[1].0 > level) {
                    (true, true) => (from, to),
                    (true, false) => (from, from + STUB),
                    _ => (to - STUB, to),
                };
                self.display.beam(x1, y, x2, y, BEAM, color::INK);
            }
        }
        if triplet {
            let y = top - BRACKET_GAP;
            let (x1, x2) = (left, stem(second) + 0.2);
            let half = text_width("3") * BRACKET_NUMBER / 2.0;
            let middle = (x1 + x2) / 2.0;
            for (from, to) in [(x1, middle - half - 0.1), (middle + half + 0.1, x2)] {
                self.display.line(from, y, to, y, 0.1, color::INK);
            }
            for x in [x1, x2] {
                self.display.line(x, y, x, y + BRACKET, 0.1, color::INK);
            }
            let number = y + 0.35 * BRACKET_NUMBER;
            self.display
                .text("3", middle - half, number, BRACKET_NUMBER, color::INK);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use timing::Rational;

    fn words(feel: Feel) -> String {
        feel.parts()
            .iter()
            .map(|p| match p {
                Part::Text(text) => text.clone(),
                Part::Pair { notes, triplet } => format!("{notes:?}{triplet}"),
            })
            .collect()
    }

    #[test]
    fn a_groove_is_named_with_its_swing_and_amount() {
        let groove = Groove {
            swing: Rational::new(62, 100),
            ..Groove::default()
        };
        assert_eq!(
            words(Feel::Groove(groove)),
            "([(1, false), (1, false)]falseSwing 62 %)"
        );
        let groove = Groove {
            template: Some(GrooveTemplate::LaidBack),
            amount: 80,
            ..Groove::default()
        };
        assert_eq!(words(Feel::Groove(groove)), "(Laid back 80 %)");
        let both = Groove {
            swing: Rational::new(585, 1000),
            grid: SwingGrid::Sixteenth,
            amount: 100,
            ..groove
        };
        assert_eq!(
            words(Feel::Groove(both)),
            "([(2, false), (2, false)]falseSwing 58.5 %, Laid back)"
        );
    }
}

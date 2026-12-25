// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Phase 2 on a tab staff: fret numbers on the strings and the rhythm below.

use super::*;

impl<'a> Builder<'a, '_> {
    /// A beat on a tab staff: fret numbers on the strings, the rhythm below.
    pub(super) fn tab_shape(
        &mut self,
        staff_index: usize,
        staff: &StaffLayout,
        slot_index: usize,
        grouped: bool,
    ) -> Shape {
        let slot = &self.slots[slot_index];
        let beat = slot.beat;
        let value = beat.duration.value;
        let glyphs_start = self.display.glyphs.len();
        let quads_start = self.display.quads.len();
        let frets_start = self.frets.len();
        let lines = i32::from(staff.lines);
        let digit_height = text_glyph('0').metrics().bbox[3] * TAB_TEXT;
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        let mut stem = None;
        let mut bare = None;
        // Tied notes: shown in parentheses at the start of a bar, otherwise left out (Guitar
        // Pro's convention; the tie is in the standard notation above). Without standard
        // notation they are always shown.
        let show_tied = slot.first_in_bar || !self.cx.layout.has_standard(usize::from(staff.model));
        let line_of = |string: u8| lines - 1 - i32::from(string).min(lines - 1);
        // The stylesheet can hide the rhythm (stems, beams, flags, dots) and the rests.
        let rhythm = self.cx.layout.tab_rhythm(usize::from(staff.model));

        if beat.is_rest() && !self.cx.layout.tab_rests(usize::from(staff.model)) {
            // Nothing.
        } else if beat.is_rest() {
            let glyph = rest_glyph(value);
            let width = GlyphId::from(glyph).width() * TAB_REST;
            let y = staff.middle()
                + match glyph {
                    Smufl::RestWhole => -0.4,
                    Smufl::RestHalf => 0.2,
                    _ => 0.0,
                };
            self.display
                .glyph(glyph, -width / 2.0, y, TAB_REST, color::TAB_RHYTHM);
            left = -width / 2.0;
            right = width / 2.0;
        } else {
            let slash = slash::slashed(beat, staff.kind);
            // A tied slash is left out like the numbers of tied notes.
            if slash && (show_tied || !beat.notes.iter().all(|n| n.tied)) {
                let glyph = GlyphId::from(slash_notehead(value));
                let half = glyph.width() * MUSIC / 2.0;
                let y = staff.middle();
                self.display
                    .glyph(glyph, -half, y, MUSIC, color::TAB_NUMBER);
                (left, right) = (-half, half);
                self.frets.push(Fret { note: 0, half, y });
            }
            let notes = if slash { &[] } else { beat.notes.as_slice() };
            for (n, note) in notes.iter().enumerate() {
                let NotePitch::Fretted { string, fret } = note.pitch else {
                    continue;
                };
                let y = staff.top + line_of(string) as f32 * staff.line_spacing;
                if note.tied && !show_tied {
                    // A bend that goes on over a tie still needs its room.
                    right = right.max(techniques::bend_width(note));
                    self.frets.push(Fret {
                        note: n as u16,
                        half: 0.0,
                        y,
                    });
                    continue;
                }
                let natural = note
                    .effects
                    .harmonic
                    .as_ref()
                    .is_some_and(|h| h.kind == "Natural");
                let number = if note.effects.dead {
                    "x".to_string()
                } else if natural {
                    format!("<{fret}>")
                } else {
                    fret.to_string()
                };
                let (label, role) = if note.effects.ghost || note.tied {
                    (format!("({number})"), color::SECONDARY)
                } else {
                    (number, color::TAB_NUMBER)
                };
                let role = self.note_role(usize::from(staff.model), note.pitch, role);
                let width = text_width(&label) * TAB_TEXT;
                self.display.rect(
                    -width / 2.0 - 0.1,
                    y - 0.62,
                    width / 2.0 + 0.1,
                    y + 0.62,
                    color::BACKGROUND,
                );
                self.display
                    .text(&label, -width / 2.0, y + digit_height / 2.0, TAB_TEXT, role);
                left = left.min(-width / 2.0 - 0.1);
                right = right.max(width / 2.0 + 0.1 + techniques::bend_width(note));
                self.frets.push(Fret {
                    note: n as u16,
                    half: width / 2.0,
                    y,
                });
                let (from, to) = slide_in_out(note.effects.slide_flags);
                let half = width / 2.0;
                if let Some(rising) = from {
                    let dy = if rising { 0.3 } else { -0.3 };
                    self.display.line(
                        -half - 0.2 - SLIDE_LENGTH,
                        y + dy,
                        -half - 0.2,
                        y - dy,
                        SLIDE_LINE,
                        color::TAB_NUMBER,
                    );
                    left = left.min(-half - 0.2 - SLIDE_LENGTH);
                }
                if let Some(rising) = to {
                    let dy = if rising { -0.3 } else { 0.3 };
                    self.display.line(
                        half + 0.2,
                        y - dy,
                        half + 0.2 + SLIDE_LENGTH,
                        y + dy,
                        SLIDE_LINE,
                        color::TAB_NUMBER,
                    );
                    right = right.max(half + 0.2 + SLIDE_LENGTH);
                }
                right = right.max(techniques::pick_scrape(
                    &mut self.display,
                    note,
                    half + 0.2,
                    y,
                    color::TAB_NUMBER,
                ));
            }
            if rhythm && slot.voice_index == 0 && has_stem(value) {
                let bottom = staff.bottom();
                let start = bottom
                    + if value == model::NoteValue::Half {
                        TAB_STEM_START_HALF
                    } else {
                        TAB_STEM_START
                    };
                let tip = bottom + TAB_STEM_END;
                let beams = beam_count(value);
                if !grouped {
                    self.display
                        .line(0.0, start, 0.0, tip, STEM, color::TAB_RHYTHM);
                    if beams > 0 {
                        let flag = flag_glyph(beams, false);
                        self.display
                            .glyph(flag, -STEM / 2.0, tip, TAB_FLAG, color::TAB_RHYTHM);
                        right = right.max(GlyphId::from(flag).width() * TAB_FLAG);
                    }
                }
                stem = Some(Stem {
                    up: false,
                    x: 0.0,
                    start,
                    outer: start,
                    tip,
                    beams,
                    tab: true,
                });
            } else if rhythm && slot.voice_index == 0 && !beat.is_rest() {
                bare = Some(Bare {
                    up: false,
                    edge: staff.bottom() + TAB_STEM_START,
                    tab: true,
                });
            }
            if rhythm && slot.voice_index == 0 {
                for dot in 0..beat.duration.dots {
                    let x = 0.35 + f32::from(dot) * 0.45;
                    let y = staff.bottom() + TAB_STEM_END - 0.5;
                    self.display
                        .glyph(Smufl::AugmentationDot, x, y, MUSIC, color::TAB_RHYTHM);
                    right = right.max(x + 0.4);
                }
            }
        }

        // A brush or arpeggio arrow, from the highest string to the lowest.
        let strings = self.frets[frets_start..]
            .iter()
            .fold(None, |span: Option<(f32, f32)>, f| {
                Some(span.map_or((f.y, f.y), |(a, b)| (a.min(f.y), b.max(f.y))))
            });
        if let Some((from, to)) = strings {
            left = self.stroke_arrow(beat, left, from - 0.6, to + 0.6, color::TAB_NUMBER);
        }
        let slot = &self.slots[slot_index];

        // Grace notes: small fret numbers before the beat.
        let mut x = left - 0.3;
        for grace in slot.graces.iter().rev() {
            let mut width_max = 0.0f32;
            let labels: Vec<(f32, String, u8)> = grace
                .notes
                .iter()
                .filter_map(|note| match note.pitch {
                    NotePitch::Fretted { string, fret } => {
                        let y = staff.top + line_of(string) as f32 * staff.line_spacing;
                        let label = if note.effects.dead {
                            "x".to_string()
                        } else {
                            fret.to_string()
                        };
                        width_max = width_max.max(text_width(&label) * TAB_GRACE);
                        let role =
                            self.note_role(usize::from(staff.model), note.pitch, color::TAB_NUMBER);
                        Some((y, label, role))
                    }
                    _ => None,
                })
                .collect();
            if labels.is_empty() {
                continue;
            }
            let centre = x - width_max / 2.0 - 0.1;
            let digit = text_glyph('0').metrics().bbox[3] * TAB_GRACE;
            for (y, label, role) in labels {
                let width = text_width(&label) * TAB_GRACE;
                self.display.rect(
                    centre - width / 2.0 - 0.08,
                    y - 0.45,
                    centre + width / 2.0 + 0.08,
                    y + 0.45,
                    color::BACKGROUND,
                );
                self.display.text(
                    &label,
                    centre - width / 2.0,
                    y + digit / 2.0,
                    TAB_GRACE,
                    role,
                );
            }
            x = centre - width_max / 2.0 - 0.35;
        }
        left = left.min(x + 0.3);

        Shape {
            staff: staff_index,
            slot: slot_index,
            glyphs: glyphs_start..self.display.glyphs.len(),
            quads: quads_start..self.display.quads.len(),
            left,
            right,
            stem,
            bare,
            heads: 0..0,
            frets: frets_start..self.frets.len(),
            grouped,
            group: None,
            up: false,
            top: staff.top,
            bottom: stem.map_or(staff.bottom(), |s| s.tip),
        }
    }
}

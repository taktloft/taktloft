// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Phase 2 on a five-line staff (standard or drum notation): one beat's shape.

use super::*;

impl<'a> Builder<'a, '_> {
    /// A beat on a five-line staff (standard or drum notation).
    pub(super) fn standard_shape(
        &mut self,
        staff_index: usize,
        staff: &StaffLayout,
        slot_index: usize,
        heads: Range<usize>,
        up: bool,
        grouped: bool,
    ) -> Shape {
        let slot = &self.slots[slot_index];
        let beat = slot.beat;
        let value = beat.duration.value;
        let glyphs_start = self.display.glyphs.len();
        let quads_start = self.display.quads.len();
        let top = staff.top;
        let y_of = |position: i32| top + position as f32 * 0.5;
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        let mut stem = None;
        let mut bare = None;
        let (mut reach_top, mut reach_bottom);
        // Where a brush or arpeggio arrow goes: from the highest note to the lowest.
        let mut arrow_span = None;

        if heads.is_empty() {
            // A rest. Voices of a two-voice bar move their rests up and down.
            let glyph = rest_glyph(value);
            let width = GlyphId::from(glyph).width() * MUSIC;
            let shift = match (self.bars[slot.bar].multi_voice, slot.voice_index) {
                (false, _) => 0.0,
                (true, 0) => -1.0,
                // Slashes are taller than notes.
                (true, _) if self.beside_slashes(slot_index) => 3.0,
                (true, _) => 2.0,
            };
            let y = match glyph {
                Smufl::RestWhole | Smufl::RestDoubleWhole | Smufl::RestLonga => top + 1.0,
                _ => top + 2.0,
            } + shift;
            self.display
                .glyph(glyph, -width / 2.0, y, MUSIC, color::INK);
            left = -width / 2.0;
            right = width / 2.0;
            reach_top = y - 1.5;
            reach_bottom = y + 1.5;
            for dot in 0..beat.duration.dots {
                let x = right + 0.3 + f32::from(dot) * 0.5;
                self.display.glyph(
                    Smufl::AugmentationDot,
                    x,
                    top + 1.5 + shift,
                    MUSIC,
                    color::INK,
                );
                right = x + 0.4;
            }
        } else {
            let all: Vec<Head> = self.heads[heads.clone()].to_vec();
            let slash = slash::slashed(beat, staff.kind);
            // How far the noteheads reach up and down from their positions.
            let head_reach = if slash { slash::REACH } else { 0.5 };
            let width = GlyphId::from(all[0].glyph).width() * MUSIC;
            // Seconds put a notehead on the other side of the stem.
            let mut offsets = vec![-width / 2.0; all.len()];
            let order: Vec<usize> = if up {
                (0..all.len()).rev().collect()
            } else {
                (0..all.len()).collect()
            };
            let mut previous: Option<(i32, bool)> = None;
            for &h in &order {
                let position = all[h].position;
                let other_side = matches!(previous, Some((p, false)) if (p - position).abs() == 1);
                if other_side {
                    offsets[h] = if up {
                        width / 2.0 - STEM
                    } else {
                        -width / 2.0 - width + STEM
                    };
                }
                previous = Some((position, other_side));
            }
            for (k, &offset) in offsets.iter().enumerate() {
                let head = &mut self.heads[heads.start + k];
                head.x = offset;
                head.width = GlyphId::from(head.glyph).width() * MUSIC;
            }
            let head_left = offsets.iter().copied().fold(f32::MAX, f32::min);
            let head_right = offsets.iter().copied().fold(f32::MIN, f32::max) + width;

            // Ledger lines above and below the staff.
            let highest = all[0].position;
            let lowest = all[all.len() - 1].position;
            reach_top = y_of(highest) - head_reach;
            reach_bottom = y_of(lowest) + head_reach;
            arrow_span = Some((reach_top, reach_bottom));
            let ledger = |position: i32, display: &mut DisplayList| {
                let y = y_of(position);
                display.line(
                    head_left - LEDGER_EXTENSION,
                    y,
                    head_right + LEDGER_EXTENSION,
                    y,
                    LEDGER,
                    color::INK,
                );
            };
            let mut position = -2;
            while position >= highest {
                ledger(position, &mut self.display);
                position -= 2;
            }
            let mut position = 10;
            while position <= lowest {
                ledger(position, &mut self.display);
                position += 2;
            }
            if highest <= -2 || lowest >= 10 {
                left = left.min(head_left - LEDGER_EXTENSION);
                right = right.max(head_right + LEDGER_EXTENSION);
            }

            // Accidentals in columns left of the noteheads, top to bottom.
            let mut columns: Vec<Vec<i32>> = Vec::new();
            for head in &all {
                let Some(accidental) = head.accidental else {
                    continue;
                };
                let column = columns
                    .iter()
                    .position(|c| c.iter().all(|&p| (p - head.position).abs() >= 6))
                    .unwrap_or(columns.len());
                if column == columns.len() {
                    columns.push(Vec::new());
                }
                columns[column].push(head.position);
                let accidental_width = GlyphId::from(accidental).width() * MUSIC;
                let x = head_left - 0.2 - column as f32 * 1.1 - accidental_width;
                self.display
                    .glyph(accidental, x, y_of(head.position), MUSIC, color::INK);
                left = left.min(x);
            }

            for (head, &offset) in all.iter().zip(&offsets) {
                self.display
                    .glyph(head.glyph, offset, y_of(head.position), MUSIC, head.role);
            }
            left = left.min(head_left);
            right = right.max(head_right);

            // Ghost notes in parentheses; slides into and out of the note.
            for (head, &offset) in all.iter().zip(&offsets).filter(|_| !slash) {
                let Some(note) = beat.notes.get(usize::from(head.note)) else {
                    continue;
                };
                let y = y_of(head.position);
                if note.effects.ghost {
                    let open = GlyphId::from(Smufl::NoteheadParenthesisLeft);
                    let close = GlyphId::from(Smufl::NoteheadParenthesisRight);
                    let x_open = offset - 0.12 - open.width() * MUSIC;
                    let x_close = offset + width + 0.12;
                    self.display.glyph(open, x_open, y, MUSIC, color::INK);
                    self.display.glyph(close, x_close, y, MUSIC, color::INK);
                    left = left.min(x_open - open.metrics().bbox[0] * MUSIC);
                    right = right.max(x_close + close.width() * MUSIC);
                }
                let (from, to) = slide_in_out(note.effects.slide_flags);
                if let Some(rising) = from {
                    let x = left.min(offset) - 0.25;
                    let dy = if rising { 0.6 } else { -0.6 };
                    self.display
                        .line(x - SLIDE_LENGTH, y + dy, x, y, SLIDE_LINE, color::INK);
                    left = left.min(x - SLIDE_LENGTH);
                }
                if let Some(rising) = to {
                    let x = offset + width + 0.25;
                    let dy = if rising { -0.6 } else { 0.6 };
                    self.display
                        .line(x, y, x + SLIDE_LENGTH, y + dy, SLIDE_LINE, color::INK);
                    right = right.max(x + SLIDE_LENGTH);
                }
                let x = offset + width + 0.25;
                right = right.max(techniques::pick_scrape(
                    &mut self.display,
                    note,
                    x,
                    y,
                    color::INK,
                ));
            }

            // Dots, in a space next to each notehead.
            if beat.duration.dots > 0 {
                let mut positions: Vec<i32> = all
                    .iter()
                    .map(|h| h.position - i32::from(h.position % 2 == 0))
                    .collect();
                positions.dedup();
                for position in positions {
                    for dot in 0..beat.duration.dots {
                        let x = head_right + 0.3 + f32::from(dot) * 0.5;
                        self.display.glyph(
                            Smufl::AugmentationDot,
                            x,
                            y_of(position),
                            MUSIC,
                            color::INK,
                        );
                        right = right.max(x + 0.4);
                    }
                }
            }

            if has_stem(value) {
                let beams = beam_count(value);
                // A slash has its stem at its corner.
                let anchor = if slash { slash::REACH } else { STEM_ANCHOR };
                let (start, outer, x) = if up {
                    (
                        y_of(lowest) - anchor,
                        y_of(highest),
                        width / 2.0 - STEM / 2.0,
                    )
                } else {
                    (
                        y_of(highest) + anchor,
                        y_of(lowest),
                        -width / 2.0 + STEM / 2.0,
                    )
                };
                let length = STEM_LENGTH + f32::from(beams.saturating_sub(2)) * 0.5;
                let middle = top + 2.0;
                let tip = if up {
                    (outer - length).min(middle)
                } else {
                    (outer + length).max(middle)
                };
                if up {
                    reach_top = reach_top.min(tip);
                } else {
                    reach_bottom = reach_bottom.max(tip);
                }
                if !grouped {
                    self.display.line(x, start, x, tip, STEM, color::INK);
                    if beams > 0 {
                        let flag = flag_glyph(beams, up);
                        let flag_x = x - STEM / 2.0;
                        self.display.glyph(flag, flag_x, tip, MUSIC, color::INK);
                        right = right.max(flag_x + GlyphId::from(flag).width() * MUSIC);
                    }
                }
                stem = Some(Stem {
                    up,
                    x,
                    start,
                    outer,
                    tip,
                    beams,
                    tab: false,
                });
            } else {
                bare = Some(Bare {
                    up,
                    edge: if up {
                        y_of(highest) - head_reach + 0.5
                    } else {
                        y_of(lowest) + head_reach - 0.5
                    },
                    tab: false,
                });
            }

            // Articulations on the side away from the stem, staccato nearest the notes.
            let flags = beat.notes.iter().fold(0, |f, n| f | n.effects.accent_flags);
            let above = !up;
            let mut y = if above {
                y_of(highest) - head_reach - 0.2
            } else {
                y_of(lowest) + head_reach + 0.2
            };
            for glyph in articulation_glyphs(flags, above) {
                let id = GlyphId::from(glyph);
                let bbox = id.metrics().bbox;
                let height = (bbox[3] - bbox[1]) * MUSIC;
                // The mark's centre, in a space when it falls inside the staff.
                let mut centre = if above {
                    y - height / 2.0
                } else {
                    y + height / 2.0
                };
                if centre > top - 0.2 && centre < top + 4.2 {
                    let space = (centre - top - 0.5).round().clamp(0.0, 3.0);
                    let snapped = top + 0.5 + space;
                    centre = if above {
                        snapped.min(centre)
                    } else {
                        snapped.max(centre)
                    };
                    if (above && centre > y) || (!above && centre < y) {
                        centre += if above { -1.0 } else { 1.0 };
                    }
                }
                let baseline = centre + (bbox[1] + bbox[3]) / 2.0 * MUSIC;
                let x = -(bbox[0] + bbox[2]) / 2.0 * MUSIC;
                self.display.glyph(glyph, x, baseline, MUSIC, color::INK);
                y = if above {
                    centre - height / 2.0 - 0.3
                } else {
                    centre + height / 2.0 + 0.3
                };
                reach_top = reach_top.min(centre - height / 2.0);
                reach_bottom = reach_bottom.max(centre + height / 2.0);
            }
        }
        let graces = !slot.graces.is_empty();
        if let Some((from, to)) = arrow_span {
            left = self.stroke_arrow(beat, left, from, to, color::INK);
        }
        if graces && staff.kind == StaffKind::Standard {
            left = self.standard_graces(slot_index, staff, left);
        }
        Shape {
            staff: staff_index,
            slot: slot_index,
            glyphs: glyphs_start..self.display.glyphs.len(),
            quads: quads_start..self.display.quads.len(),
            left,
            right,
            stem,
            bare,
            heads,
            frets: 0..0,
            grouped,
            group: None,
            up,
            top: reach_top,
            bottom: reach_bottom,
        }
    }

    /// Grace notes before a beat on a five-line staff: small notes with a slashed flag,
    /// stems up, right to left from `left`. Returns the new left edge.
    pub(super) fn standard_graces(
        &mut self,
        slot_index: usize,
        staff: &StaffLayout,
        left: f32,
    ) -> f32 {
        let slot = &self.slots[slot_index];
        let (model, bar) = (slot.model, slot.bar);
        let graces = slot.graces.clone();
        let key = self.cx.score.master_bars[self.index].key_signature;
        let y_of = |position: i32| staff.top + position as f32 * 0.5;
        let head = GlyphId::from(Smufl::NoteheadBlack);
        let head_width = head.width() * GRACE;
        let flag = GlyphId::from(Smufl::Flag8thUp);
        let mut x = left - 0.4;
        for beat in graces.iter().rev() {
            let mut written: Vec<(i32, Spelled, u8)> = beat
                .notes
                .iter()
                .filter_map(|n| {
                    let (position, spelled) =
                        self.written(model, bar, n.pitch, beat.marks.octave)?;
                    Some((
                        position,
                        spelled,
                        self.note_role(model, n.pitch, color::INK),
                    ))
                })
                .collect();
            if written.is_empty() {
                continue;
            }
            written.sort_by_key(|w| w.0);
            let head_x = x - flag.width() * GRACE - head_width + STEM;
            let highest = written[0].0;
            let lowest = written[written.len() - 1].0;
            for &(position, spelled, role) in &written {
                self.display
                    .glyph(head, head_x, y_of(position), GRACE, role);
                if spelled.alter != key_alter(key, spelled.diatonic.rem_euclid(7)) {
                    let glyph = match spelled.alter {
                        2 => Smufl::AccidentalDoubleSharp,
                        1 => Smufl::AccidentalSharp,
                        -1 => Smufl::AccidentalFlat,
                        -2 => Smufl::AccidentalDoubleFlat,
                        _ => Smufl::AccidentalNatural,
                    };
                    let width = GlyphId::from(glyph).width() * GRACE;
                    self.display.glyph(
                        glyph,
                        head_x - 0.15 - width,
                        y_of(position),
                        GRACE,
                        color::INK,
                    );
                    x = x.min(head_x - 0.15 - width + flag.width() * GRACE + head_width);
                }
            }
            let mut ledger = |position: i32| {
                let y = y_of(position);
                self.display.line(
                    head_x - 0.25,
                    y,
                    head_x + head_width + 0.25,
                    y,
                    LEDGER * 0.8,
                    color::INK,
                );
            };
            let mut position = -2;
            while position >= highest {
                ledger(position);
                position -= 2;
            }
            let mut position = 10;
            while position <= lowest {
                ledger(position);
                position += 2;
            }
            let stem_x = head_x + head_width - STEM * 0.4;
            let start = y_of(lowest) - STEM_ANCHOR * GRACE / MUSIC;
            let tip = y_of(highest) - 2.5;
            self.display
                .line(stem_x, start, stem_x, tip, STEM * 0.8, color::INK);
            self.display
                .glyph(flag, stem_x - STEM * 0.4, tip, GRACE, color::INK);
            // The slash through stem and flag.
            self.display.line(
                stem_x - 0.45,
                tip + 1.45,
                stem_x + 0.75,
                tip + 0.55,
                0.1,
                color::INK,
            );
            x = head_x - 0.45 - 0.3;
        }
        x.min(left)
    }
}

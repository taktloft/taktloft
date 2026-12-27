// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What connects beats: ties, slurs of hammer-ons and pull-offs (with "H" and "P" over the
//! tab), slides between notes, and tuplet numbers and brackets.
//!
//! A connection to a beat in the next column is drawn up to this column's right edge, and
//! the rest of it by the next column from its left edge (`curves::tie_to_edge`): each
//! column stays independent of the others' layout.

use model::{Beat, Duration, Note, NotePitch, Ratio, tuplet_groups};

use crate::StaffKind;
use crate::column::slash::slashed;
use crate::column::{Builder, Head, Shape};
use crate::curves::{self, tie_height};
use crate::display::color;
use crate::glyphs::{GlyphId, Smufl, text_width, tuplet_digit};
use crate::notation::{SLIDE_LEGATO, SLIDE_SHIFT};
use crate::rows::Row;

const TUPLET_SIZE: f32 = 3.0;
const TUPLET_LINE: f32 = 0.12;
const TUPLET_HOOK: f32 = 0.6;
const HOPO_TEXT: f32 = 1.0;
pub(super) const SLIDE_LINE: f32 = 0.13;

/// How a note connects to a note of the next beat.
#[derive(Clone, Copy, Default)]
pub(super) struct Link {
    tie: bool,
    /// A slur: hammer-on, pull-off or legato slide.
    pub(super) slur: bool,
    /// A slide line.
    pub(super) slide: bool,
    /// "H" or "P" over the tab: the second note is higher (hammer-on) or lower (pull-off).
    pub(super) hopo: Option<bool>,
    /// The second note is higher.
    pub(super) rising: bool,
}

/// The note of `beat` that a note connects to: on the same string, or of the same pitch.
pub(super) fn partner(note: &Note, beat: &Beat) -> Option<usize> {
    beat.notes
        .iter()
        .position(|other| match (note.pitch, other.pitch) {
            (NotePitch::Fretted { string: a, .. }, NotePitch::Fretted { string: b, .. }) => a == b,
            (NotePitch::Pitched { midi: a }, NotePitch::Pitched { midi: b }) => a == b,
            _ => false,
        })
}

pub(super) fn link(from: &Note, to: &Note) -> Link {
    let effects = &from.effects;
    let height = |note: &Note| match note.pitch {
        NotePitch::Fretted { fret, .. } => i32::from(fret),
        NotePitch::Pitched { midi } => i32::from(midi),
        NotePitch::Drum { .. } => 0,
    };
    let rising = height(to) > height(from);
    let legato_slide = effects.slide_flags & SLIDE_LEGATO != 0;
    Link {
        tie: to.tied,
        slur: !to.tied && (effects.hammer_pull || legato_slide),
        slide: !to.tied && effects.slide_flags & (SLIDE_SHIFT | SLIDE_LEGATO) != 0,
        hopo: (effects.hammer_pull && !legato_slide && height(to) != height(from))
            .then_some(rising),
        rising,
    }
}

/// Where a connection starts or ends on one note.
#[derive(Clone, Copy)]
struct End {
    /// The edge of the notehead or fret number it leaves from or arrives at.
    x: f32,
    y: f32,
    /// Ties and slurs bend upwards.
    up: bool,
}

impl Builder<'_, '_> {
    /// The shapes of each voice on each drawn staff, left to right.
    pub(super) fn voice_runs(&self) -> Vec<Vec<usize>> {
        let mut keys: Vec<(usize, usize, u8, usize)> = self
            .shapes
            .iter()
            .enumerate()
            .map(|(s, shape)| {
                let slot = &self.slots[shape.slot];
                (shape.staff, slot.model, slot.voice, s)
            })
            .collect();
        // Shapes of one staff are already in time order (phase 2); keep it.
        keys.sort_by_key(|&(staff, model, voice, s)| (staff, model, voice, s));
        let mut runs: Vec<Vec<usize>> = Vec::new();
        let mut last = None;
        for (staff, model, voice, s) in keys {
            if last != Some((staff, model, voice)) {
                runs.push(Vec::new());
                last = Some((staff, model, voice));
            }
            runs.last_mut().expect("just pushed").push(s);
        }
        runs
    }

    fn head_of(&self, shape: usize, note: usize) -> Option<(usize, Head)> {
        let heads = self.shapes[shape].heads.clone();
        self.heads[heads.clone()]
            .iter()
            .position(|h| usize::from(h.note) == note)
            .map(|k| (k, self.heads[heads.start + k]))
    }

    /// Where a tie or slur meets a note on a five-line staff, on the side away from the stem
    /// (chords: upper notes up, lower notes down; two voices: first voice up).
    fn standard_end(&self, shape: usize, note: usize, x: f32, leaving: bool) -> Option<End> {
        let (k, head) = self.head_of(shape, note)?;
        let s = &self.shapes[shape];
        let staff = self.cx.layout.staves[s.staff];
        let slot = &self.slots[s.slot];
        let count = s.heads.len();
        let up = if self.bars[slot.bar].multi_voice {
            slot.voice_index == 0
        } else if count > 1 && 2 * k + 1 < count {
            true
        } else if count > 1 && 2 * k + 1 > count {
            false
        } else {
            !s.up
        };
        let y = staff.top + head.position as f32 * 0.5 + if up { -0.3 } else { 0.3 };
        let edge = if leaving {
            x + head.x + head.width + 0.08
        } else {
            x + head.x - 0.08
        };
        Some(End { x: edge, y, up })
    }

    /// Where a slur or slide meets a fret number on a tab staff.
    fn tab_end(&self, shape: usize, note: usize, x: f32, leaving: bool) -> Option<End> {
        let s = &self.shapes[shape];
        let fret = self.frets[s.frets.clone()]
            .iter()
            .find(|f| usize::from(f.note) == note)?;
        let edge = if leaving {
            x + fret.half + 0.1
        } else {
            x - fret.half - 0.1
        };
        Some(End {
            x: edge,
            y: fret.y,
            up: true,
        })
    }

    fn end(&self, shape: usize, note: usize, x: f32, leaving: bool) -> Option<End> {
        match self.cx.layout.staves[self.shapes[shape].staff].kind {
            StaffKind::Tab => self.tab_end(shape, note, x, leaving),
            StaffKind::Standard => self.standard_end(shape, note, x, leaving),
            StaffKind::Slash => self.standard_end(shape, note, x, leaving),
            StaffKind::Percussion if self.is_slash(shape) => {
                self.standard_end(shape, note, x, leaving)
            }
            StaffKind::Percussion => None,
        }
    }

    /// Ties, slurs and slides between the beats of each voice, and halves of those that
    /// cross this column's edges.
    pub(super) fn draw_links(&mut self, x: &[f32], width: f32, runs: &[Vec<usize>]) {
        for run in runs {
            self.row(self.shapes[run[0]].staff, Row::Notes);
            self.voice_of(run[0]);
            for (i, &s) in run.iter().enumerate() {
                let slot = &self.slots[self.shapes[s].slot];
                let (beat, at, previous, next) =
                    (slot.beat, x[slot.event], slot.previous, slot.next);
                let beat_of = |shape: usize| self.slots[self.shapes[shape].slot].beat;
                let next_here = run
                    .get(i + 1)
                    .copied()
                    .filter(|&n| next.is_some_and(|b| std::ptr::eq(b, beat_of(n))));
                let previous_here =
                    i > 0 && previous.is_some_and(|b| std::ptr::eq(b, beat_of(run[i - 1])));
                // Leaving this beat.
                if let Some(next) = next {
                    let mut links = Vec::new();
                    for (n, m, link) in self.links_between(s, beat, &slot.later_graces, next) {
                        let Some(from) = self.end(s, n, at, true) else {
                            continue;
                        };
                        let to = next_here.and_then(|t| {
                            let tx = x[self.slots[self.shapes[t].slot].event];
                            let mut end = self.end(t, m, tx, false)?;
                            if link.slur && !self.is_tab(t) {
                                // Slurs end before the next notes' accidentals.
                                end.x = end.x.min(tx + self.shapes[t].left - 0.1);
                            }
                            Some(end)
                        });
                        links.push((n, link, from, to));
                    }
                    self.one_slur(s, &mut links);
                    for (_, link, from, to) in links {
                        self.draw_link(s, x, link, from, to.ok_or(width));
                    }
                }
                // Arriving from the previous column.
                if let Some(previous) = previous
                    && !previous_here
                {
                    let slot = &self.slots[self.shapes[s].slot];
                    let between = [&slot.earlier_graces[..], &slot.graces].concat();
                    let mut links = Vec::new();
                    for (_, m, link) in self.links_between(s, previous, &between, beat) {
                        let Some(to) = self.end(s, m, at, false) else {
                            continue;
                        };
                        links.push((m, link, to, None::<End>));
                    }
                    self.one_slur(s, &mut links);
                    for (_, link, to, _) in links {
                        self.draw_link_from_edge(s, link, to);
                    }
                }
            }
        }
        self.display.voice = 0;
    }

    /// How the notes of `beat` connect to those of `next`: (the note, its partner, the link).
    /// `shape` is one of the two beats'. A slash connects as a whole: with one tie if all of the
    /// next notes are tied. A note that one of the grace beats `between` them has a note for is
    /// played to that one ([`Builder::draw_grace_links`]); only a tie goes on over it.
    fn links_between(
        &self,
        shape: usize,
        beat: &Beat,
        between: &[&Beat],
        next: &Beat,
    ) -> Vec<(usize, usize, Link)> {
        let kind = self.cx.layout.staves[self.shapes[shape].staff].kind;
        if [beat, next].into_iter().any(|b| slashed(b, kind)) {
            let tie = Link {
                tie: true,
                ..Link::default()
            };
            let tied = !beat.is_rest() && !next.is_rest() && next.notes.iter().all(|n| n.tied);
            return tied.then_some((0, 0, tie)).into_iter().collect();
        }
        let notes = beat.notes.iter().enumerate();
        notes
            .filter_map(|(n, note)| {
                let m = partner(note, next)?;
                let link = link(note, &next.notes[m]);
                let to_grace = between.iter().any(|grace| partner(note, grace).is_some());
                (link.tie || !to_grace).then_some((n, m, link))
            })
            .collect()
    }

    fn is_tab(&self, shape: usize) -> bool {
        self.cx.layout.staves[self.shapes[shape].staff].kind == StaffKind::Tab
    }

    /// In standard notation a legato passage gets one slur per pair of beats, not one per
    /// note: keep it on the outermost note on the slur's side (above when the stems point
    /// down), and move that end clear of the notehead.
    fn one_slur(&self, shape: usize, links: &mut [(usize, Link, End, Option<End>)]) {
        if self.is_tab(shape) {
            return;
        }
        let s = &self.shapes[shape];
        let slot = &self.slots[s.slot];
        let up = if self.bars[slot.bar].multi_voice {
            slot.voice_index == 0
        } else {
            !s.up
        };
        let position = |note: usize| self.head_of(shape, note).map_or(0, |(_, h)| h.position);
        let chosen = links
            .iter()
            .filter(|l| l.1.slur)
            .map(|l| l.0)
            .min_by_key(|&n| if up { position(n) } else { -position(n) });
        for (n, link, a, b) in links.iter_mut() {
            if !link.slur {
                continue;
            }
            if Some(*n) != chosen {
                link.slur = false;
                continue;
            }
            for end in std::iter::once(a).chain(b.as_mut()) {
                let centre = end.centre();
                end.up = up;
                end.y = centre + if up { -0.55 } else { 0.55 };
            }
        }
    }

    /// The notes and rests of the other voices on the staff of `shape`, with their x.
    fn others<'s>(&'s self, shape: usize, x: &'s [f32]) -> impl Iterator<Item = (f32, &'s Shape)> {
        let own = &self.shapes[shape];
        let slot = &self.slots[own.slot];
        let crowded = self.bars[slot.bar].multi_voice;
        self.shapes
            .iter()
            .take(if crowded { usize::MAX } else { 0 })
            .filter(|s| s.staff == own.staff && self.slots[s.slot].voice != slot.voice)
            .map(|s| (x[self.slots[s.slot].event], s))
    }

    /// One link from a note to a note in this column (`Ok`), or up to the column's right
    /// edge (`Err(width)`).
    fn draw_link(&mut self, shape: usize, x: &[f32], link: Link, from: End, to: Result<End, f32>) {
        let tab = self.cx.layout.staves[self.shapes[shape].staff].kind == StaffKind::Tab;
        let role = if tab { color::TAB_NUMBER } else { color::INK };
        // In tab, ties aren't drawn: the tied note is left out or in parentheses.
        let curve = if tab {
            link.slur
        } else {
            link.tie || link.slur
        };
        if curve {
            let lift = if tab { 0.85 } else { 0.0 };
            let start = (from.x - if tab { 0.15 } else { 0.0 }, from.y - lift);
            match to {
                Ok(to) => {
                    let end = (to.x + if tab { 0.15 } else { 0.0 }, to.y - lift);
                    // Over (or under) the other voice's notes in between.
                    let height = if tab {
                        tie_height(end.0 - start.0)
                    } else {
                        let others = self.others(shape, x).map(|(at, s)| {
                            let y = if from.up { s.top } else { s.bottom };
                            (at, y)
                        });
                        curves::height_over(
                            start,
                            end,
                            from.up,
                            others,
                            tie_height(end.0 - start.0),
                        )
                    };
                    curves::tie(&mut self.display, start, end, height, from.up, role);
                    if let Some(rising) = link.hopo.filter(|_| tab) {
                        let middle = (start.0 + end.0) / 2.0;
                        let top = start.1.min(end.1) - tie_height(end.0 - start.0);
                        self.hopo_letter(rising, middle, top);
                    }
                }
                Err(edge) => {
                    curves::tie_to_edge(&mut self.display, start, edge, from.up, role);
                    if let Some(rising) = link.hopo.filter(|_| tab) {
                        let top = start.1 - curves::CROSSING_HEIGHT;
                        self.hopo_letter(
                            rising,
                            (start.0 + edge).max(start.0 + 0.5) / 2.0 + 0.2,
                            top,
                        );
                    }
                }
            }
        }
        if link.slide {
            let dy = if tab { 0.3 } else { 0.0 };
            let rise = if link.rising { -dy } else { dy };
            let (x1, y1) = (
                from.x + 0.15,
                if tab { from.y - rise } else { from.centre() },
            );
            let (x2, y2) = match to {
                Ok(to) => (to.x - 0.15, if tab { to.y + rise } else { to.centre() }),
                Err(edge) => (edge, y1 + if link.rising { -0.4 } else { 0.4 }),
            };
            self.display.line(x1, y1, x2, y2, SLIDE_LINE, role);
        }
    }

    /// The second half of a link that started in the previous column.
    fn draw_link_from_edge(&mut self, shape: usize, link: Link, to: End) {
        let tab = self.cx.layout.staves[self.shapes[shape].staff].kind == StaffKind::Tab;
        let role = if tab { color::TAB_NUMBER } else { color::INK };
        let curve = if tab {
            link.slur
        } else {
            link.tie || link.slur
        };
        if curve {
            let lift = if tab { 0.85 } else { 0.0 };
            let end = (to.x + if tab { 0.15 } else { 0.0 }, to.y - lift);
            curves::tie_from_edge(&mut self.display, end, to.up, role);
        }
        if link.slide {
            let rise = if link.rising { -0.3 } else { 0.3 };
            let y2 = if tab { to.y + rise } else { to.centre() };
            let y1 = y2 - if link.rising { -0.4 } else { 0.4 };
            self.display
                .line(0.0, y1, to.x - 0.15, y2, SLIDE_LINE, role);
        }
    }

    pub(super) fn hopo_letter(&mut self, rising: bool, middle: f32, top: f32) {
        if !self.style().switch(model::Switch::LegatoLetters) {
            return;
        }
        let letter = if rising { "H" } else { "P" };
        let w = text_width(letter) * HOPO_TEXT;
        self.display.text(
            letter,
            middle - w / 2.0,
            top - 0.25,
            HOPO_TEXT,
            color::TAB_NUMBER,
        );
    }

    /// Tuplet numbers: on the beam when a tuplet is exactly one beam group, otherwise with a
    /// bracket over (or under) its beats. The bracket of a tuplet with others inside is outside
    /// of theirs.
    pub(super) fn draw_tuplets(&mut self, x: &[f32], runs: &[Vec<usize>]) {
        for run in runs {
            let first = &self.shapes[run[0]];
            let staff = self.cx.layout.staves[first.staff];
            let tab = staff.kind == StaffKind::Tab;
            if tab
                && (self.slots[first.slot].voice_index != 0
                    || !self.cx.layout.tab_rhythm(usize::from(staff.model)))
            {
                continue;
            }
            let beats: Vec<_> = run
                .iter()
                .map(|&s| {
                    let duration = self.slots[self.shapes[s].slot].beat.duration;
                    let written = Duration {
                        tuplet: None,
                        ..duration
                    };
                    (duration.tuplet, written.length())
                })
                .collect();
            self.row(first.staff, Row::Notes);
            self.voice_of(run[0]);
            let groups = tuplet_groups(&beats);
            // How far up and down the inner ones of each beat reach.
            let mut inner = vec![(f32::MAX, f32::MIN); run.len()];
            let (inside, outside): (Vec<_>, Vec<_>) = groups.into_iter().partition(|g| g.inside);
            for group in inside.into_iter().chain(outside) {
                let inner = &mut inner[group.beats.clone()];
                let taken = inner
                    .iter()
                    .fold((f32::MAX, f32::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
                let drawn = self.draw_tuplet(x, &run[group.beats], group.ratio, tab, taken);
                inner.fill(drawn);
            }
        }
        self.display.voice = 0;
    }

    /// Draws a tuplet's number and bracket clear of what the tuplets inside it take (top and
    /// bottom), and answers what it takes itself.
    fn draw_tuplet(
        &mut self,
        x: &[f32],
        members: &[usize],
        ratio: Ratio,
        tab: bool,
        inner: (f32, f32),
    ) -> (f32, f32) {
        let role = if tab { color::TAB_RHYTHM } else { color::INK };
        let shape_x = |s: usize| x[self.slots[self.shapes[s].slot].event];
        let group = self.shapes[members[0]].group;
        let nesting = inner.0 <= inner.1;
        let beamed = !nesting
            && group.is_some_and(|g| {
                members.iter().all(|&s| self.shapes[s].group == Some(g))
                    && self.groups[g].shapes.len() == members.len()
            });
        let stems: Vec<bool> = members
            .iter()
            .filter_map(|&s| self.shapes[s].stem.map(|stem| stem.up))
            .collect();
        let above =
            !tab && (stems.is_empty() || 2 * stems.iter().filter(|&&u| u).count() >= stems.len());
        // Outside its own beats and what the other voices have between them.
        let ends = (shape_x(members[0]), shape_x(members[members.len() - 1]));
        let within = self
            .others(members[0], x)
            .filter(|(at, _)| !tab && !beamed && *at >= ends.0 && *at <= ends.1)
            .map(|(_, shape)| shape);
        let covered = members.iter().map(|&s| &self.shapes[s]).chain(within);
        let reach = if above {
            covered.map(|s| s.top).fold(inner.0, f32::min)
        } else {
            covered.map(|s| s.bottom).fold(inner.1, f32::max)
        };
        let digits = tuplet_number(ratio);
        let total: f32 = digits.iter().map(|d| d.width() * TUPLET_SIZE + 0.05).sum();
        let height = digits
            .first()
            .map_or(1.0, |d| d.metrics().bbox[3] * TUPLET_SIZE);
        // The middle of the number.
        let centre_y = if above {
            reach - 0.25 - height / 2.0
        } else {
            reach + 0.25 + height / 2.0
        };
        let stem_x = |s: usize| shape_x(s) + self.shapes[s].stem.map_or(0.0, |stem| stem.x);
        let (x1, x2) = if beamed {
            (stem_x(members[0]), stem_x(members[members.len() - 1]))
        } else {
            (
                shape_x(members[0]) + self.shapes[members[0]].left.min(-0.6),
                shape_x(members[members.len() - 1])
                    + self.shapes[members[members.len() - 1]].right.max(0.6),
            )
        };
        let middle = (x1 + x2) / 2.0;
        let mut pen = middle - total / 2.0;
        for digit in digits {
            self.display
                .glyph(digit, pen, centre_y + height / 2.0, TUPLET_SIZE, role);
            pen += digit.width() * TUPLET_SIZE + 0.05;
        }
        let taken = (centre_y - height / 2.0, centre_y + height / 2.0);
        if beamed {
            return taken;
        }
        let hook = if above { TUPLET_HOOK } else { -TUPLET_HOOK };
        let gap = total / 2.0 + 0.3;
        for (a, b) in [(x1, middle - gap), (middle + gap, x2)] {
            if b > a {
                self.display
                    .line(a, centre_y, b, centre_y, TUPLET_LINE, role);
            }
        }
        for edge in [x1 + TUPLET_LINE / 2.0, x2 - TUPLET_LINE / 2.0] {
            self.display
                .line(edge, centre_y, edge, centre_y + hook, TUPLET_LINE, role);
        }
        taken
    }
}

/// What stands at a tuplet: how many notes, and in the time of how many if that isn't the usual
/// one ("3", "7", but "7:5").
fn tuplet_number(ratio: Ratio) -> Vec<GlyphId> {
    let digits = |n: u8| -> Vec<GlyphId> {
        let digits = n.to_string();
        let digits = digits.chars().filter_map(|c| c.to_digit(10));
        digits.map(tuplet_digit).collect()
    };
    let mut number = digits(ratio.actual);
    if !ratio.is_usual() {
        number.push(GlyphId(Smufl::TupletColon as u16));
        number.extend(digits(ratio.normal));
    }
    number
}

impl End {
    /// The centre line of the notehead: slides in standard notation run there.
    fn centre(self) -> f32 {
        self.y + if self.up { 0.3 } else { -0.3 }
    }
}

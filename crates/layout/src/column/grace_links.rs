// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hammer-ons, pull-offs and slides from and to grace notes (#797). A note connects to the next
//! one on its string; with a grace note there, to that one instead of the next beat's.

use super::slash::slashed;
use super::spanners::{Link, SLIDE_LINE, link, partner};
use super::*;
use crate::curves::tie_height;

/// A beat in the order of its voice, and where it is drawn if it is in this column.
struct Node<'a> {
    beat: &'a Beat,
    place: Place,
}

#[derive(Clone, Copy)]
enum Place {
    /// An index into the shapes.
    Beat(usize),
    /// An index into the grace shapes.
    Grace(usize),
    Before,
    After,
}

/// Where a connection meets a note: its middle, half its width, and how far from the middle a
/// slur is.
#[derive(Clone, Copy)]
struct Meet {
    x: f32,
    y: f32,
    half: f32,
    lift: f32,
}

impl<'a> Builder<'a, '_> {
    /// `runs`: the shapes of each voice on each staff ([`Builder::voice_runs`]).
    pub(super) fn draw_grace_links(&mut self, x: &[f32], width: f32, runs: &[Vec<usize>]) {
        for run in runs {
            let staff = self.shapes[run[0]].staff;
            if self.cx.layout.staves[staff].kind == StaffKind::Slash {
                continue;
            }
            for (i, &s) in run.iter().enumerate() {
                let slot = &self.slots[self.shapes[s].slot];
                let has_before = !slot.graces.is_empty() || !slot.earlier_graces.is_empty();
                let beat_of = |s: usize| self.slots[self.shapes[s].slot].beat;
                let is = |shape: Option<&usize>, beat: Option<&Beat>| {
                    let shape = shape.copied()?;
                    beat.filter(|b| std::ptr::eq(*b, beat_of(shape)))?;
                    Some(Place::Beat(shape))
                };
                let next = is(run.get(i + 1), slot.next);
                let mut chains: Vec<Vec<Node<'a>>> = Vec::new();
                let own = Node {
                    beat: slot.beat,
                    place: Place::Beat(s),
                };
                if has_before {
                    let previous = is(i.checked_sub(1).and_then(|k| run.get(k)), slot.previous);
                    let mut chain: Vec<Node> = Vec::new();
                    chain.extend(slot.previous.map(|beat| Node {
                        beat,
                        place: previous.unwrap_or(Place::Before),
                    }));
                    let graces = slot.earlier_graces.iter().chain(&slot.graces);
                    chain.extend(graces.map(|&beat| {
                        Node {
                            beat,
                            place: self
                                .grace_on(staff, beat)
                                .map_or(Place::Before, Place::Grace),
                        }
                    }));
                    chain.push(own);
                    chains.push(chain);
                }
                // To the next column; what is in this one is drawn with the next beat.
                if next.is_none() && !slot.later_graces.is_empty() {
                    let mut chain = vec![Node {
                        beat: slot.beat,
                        place: Place::Beat(s),
                    }];
                    chain.extend(slot.later_graces.iter().map(|&beat| {
                        Node {
                            beat,
                            place: self
                                .grace_on(staff, beat)
                                .map_or(Place::After, Place::Grace),
                        }
                    }));
                    chain.extend(slot.next.map(|beat| Node {
                        beat,
                        place: Place::After,
                    }));
                    chains.push(chain);
                }
                if chains.is_empty() {
                    continue;
                }
                self.row(staff, Row::Notes);
                self.voice_of(s);
                for chain in chains {
                    self.draw_chain(staff, x, width, &chain);
                }
            }
        }
        self.display.voice = 0;
    }

    /// The connections of a beat, the grace beats after it and the beat after them. The one from
    /// the first beat to the last is drawn with the other links ([`Builder::draw_links`]).
    fn draw_chain(&mut self, staff: usize, x: &[f32], width: f32, chain: &[Node<'a>]) {
        let kind = self.cx.layout.staves[staff].kind;
        for (i, node) in chain.iter().enumerate() {
            let mut links: Vec<(Link, Option<Meet>, Option<Meet>)> = Vec::new();
            for (n, note) in node.beat.notes.iter().enumerate() {
                let found =
                    (i + 1..chain.len()).find_map(|j| partner(note, chain[j].beat).map(|m| (j, m)));
                let Some((j, m)) = found else {
                    continue;
                };
                let to = &chain[j];
                let grace = node.beat.grace.is_some() || to.beat.grace.is_some();
                let link = link(note, &to.beat.notes[m]);
                if !grace
                    || !(link.slur || link.slide)
                    || slashed(node.beat, kind)
                    || slashed(to.beat, kind)
                {
                    continue;
                }
                let ends = (self.meet(node.place, n, x), self.meet(to.place, m, x));
                if ends.0.is_some() || ends.1.is_some() {
                    links.push((link, ends.0, ends.1));
                }
            }
            if kind != StaffKind::Tab {
                // One slur per pair of beats, under the lowest note.
                let y = |l: &(Link, Option<Meet>, Option<Meet>)| l.1.or(l.2).map_or(0.0, |m| m.y);
                let slurs = links.iter().filter(|l| l.0.slur).map(y);
                let lowest = slurs.fold(f32::MIN, f32::max);
                for l in &mut links {
                    l.0.slur &= y(l) == lowest;
                }
            }
            for (link, from, to) in links {
                self.draw_grace_link(kind == StaffKind::Tab, link, from, to, width);
            }
        }
    }

    fn meet(&self, place: Place, note: usize, x: &[f32]) -> Option<Meet> {
        match place {
            Place::Before | Place::After => None,
            Place::Grace(g) => {
                let shape = &self.grace_shapes[g];
                let drawn = shape.notes.iter().find(|n| usize::from(n.note) == note)?;
                let tab = self.cx.layout.staves[shape.staff].kind == StaffKind::Tab;
                Some(Meet {
                    x: x[shape.event] + shape.x,
                    y: drawn.y,
                    half: drawn.half,
                    lift: if tab { -0.62 } else { 0.45 },
                })
            }
            Place::Beat(s) => {
                let shape = &self.shapes[s];
                let at = x[self.slots[shape.slot].event];
                let tab = self.cx.layout.staves[shape.staff].kind == StaffKind::Tab;
                if tab {
                    let mut frets = self.frets[shape.frets.clone()].iter();
                    let fret = frets.find(|f| usize::from(f.note) == note)?;
                    return Some(Meet {
                        x: at,
                        y: fret.y,
                        half: fret.half,
                        lift: -0.85,
                    });
                }
                let mut heads = self.heads[shape.heads.clone()].iter();
                let head = heads.find(|h| usize::from(h.note) == note)?;
                let top = self.cx.layout.staves[shape.staff].top;
                Some(Meet {
                    x: at + head.x + head.width / 2.0,
                    y: top + head.position as f32 * 0.5,
                    half: head.width / 2.0,
                    lift: 0.7,
                })
            }
        }
    }

    /// One link; an end that isn't in this column is at its edge.
    fn draw_grace_link(
        &mut self,
        tab: bool,
        link: Link,
        from: Option<Meet>,
        to: Option<Meet>,
        width: f32,
    ) {
        let role = if tab { color::TAB_NUMBER } else { color::INK };
        if link.slur {
            let at = |m: Meet, side: f32| (m.x + side * m.half * 0.4, m.y + m.lift);
            let (middle, top) = match (from, to) {
                (Some(from), Some(to)) => {
                    let (from, to) = (at(from, 1.0), at(to, -1.0));
                    let height = tie_height(to.0 - from.0);
                    curves::tie(&mut self.display, from, to, height, tab, role);
                    ((from.0 + to.0) / 2.0, from.1.min(to.1) - height)
                }
                (Some(from), None) => {
                    let from = at(from, 1.0);
                    curves::tie_to_edge(&mut self.display, from, width, tab, role);
                    let middle = (from.0 + width.max(from.0 + 0.5)) / 2.0 + 0.2;
                    (middle, from.1 - curves::CROSSING_HEIGHT)
                }
                (None, Some(to)) => {
                    curves::tie_from_edge(&mut self.display, at(to, -1.0), tab, role);
                    return self.grace_slide(tab, link, None, Some(to), width);
                }
                (None, None) => return,
            };
            if let Some(rising) = link.hopo.filter(|_| tab) {
                self.hopo_letter(rising, middle, top);
            }
        }
        self.grace_slide(tab, link, from, to, width);
    }

    fn grace_slide(
        &mut self,
        tab: bool,
        link: Link,
        from: Option<Meet>,
        to: Option<Meet>,
        width: f32,
    ) {
        if !link.slide {
            return;
        }
        let role = if tab { color::TAB_NUMBER } else { color::INK };
        // On a tab the two numbers are on one line: the slide rises or falls between them.
        let rise = match (tab, link.rising) {
            (false, _) => 0.0,
            (true, true) => 0.3,
            (true, false) => -0.3,
        };
        let across = if link.rising { -0.4 } else { 0.4 };
        let start = from.map(|m| (m.x + m.half + 0.12, m.y + rise));
        let end = to.map(|m| (m.x - m.half - 0.12, m.y - rise));
        let (start, end) = match (start, end) {
            (Some(start), Some(end)) => (start, end),
            (Some(start), None) => (start, (width, start.1 + across)),
            (None, Some(end)) => ((0.0, end.1 - across), end),
            (None, None) => return,
        };
        self.display
            .line(start.0, start.1, end.0, end.1, SLIDE_LINE, role);
    }
}

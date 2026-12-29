// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Line breaking for the page view: which columns share a system (plan §11 step 3, #168).
//!
//! **Total fit**, as Knuth and Plass break paragraphs: of all ways to cut the song into
//! systems that fit the width, the one with the least total badness ([`line_cost`]). A greedy
//! breaker fills each system as far as it goes and leaves the last one with what is left;
//! this one moves a bar down where that evens out the systems after it.
//!
//! It is dynamic programming over the **boundaries** between columns: the best way to break
//! the first `j` columns ends with a last system `i..j` after the best way to break the first
//! `i`. Costs are integers, so that adding systems in front of the same tail changes every sum
//! behind it by exactly the same amount. That makes it incremental ([`Breaker::update`]): after
//! an edit it goes on from the edited column only until all boundaries that a later system can
//! start at have moved by one and the same amount and lie behind the edited columns; from there
//! on nothing else can change. The result is always the one a fresh start gives
//! (`tests/breaking.rs`).
//!
//! **Fixed points** ([`BreakRule`], for #147): a boundary can be a forced break or none at all.
//! "N bars per system" is a forced break at every Nth boundary and none in between.

use std::ops::Range;

/// How far the elastic space of a system may stretch: the last system stays closer to its
/// natural width than the others, which have to fill the line.
pub(crate) const MAX_SCALE: f32 = 2.0;
pub(crate) const MAX_SCALE_LAST: f32 = 1.3;

/// Badness is counted in integers, this many for a system stretched to twice its width.
const UNIT: f32 = 1_000_000.0;
/// What an almost empty last system costs, in the badness of a system stretched to twice its
/// width. Enough to loosen the systems before it a little to bring a few bars down, not
/// enough to make them all uneven.
const EMPTY_LAST: f32 = 1.0;
/// A system wider than the view: only when a single bar is, or when the rules want it.
const OVERFULL: f32 = 100.0;
/// Rounding slack when a system is compared with the width it has to fit.
const SLACK: f32 = 1e-3;

/// Whether a system may, must or must not start with a column.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BreakRule {
    /// The breaker decides.
    #[default]
    Free,
    /// A new system starts here, however full the one before it is.
    Always,
    /// The column stays in the system of the one before it, even if that gets too wide.
    Never,
}

/// What breaking has to know of a column.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct Part {
    /// Natural width that doesn't stretch, and that does.
    pub fixed: f32,
    pub elastic: f32,
    /// Width of what a system that starts with this column shows before it (clefs, key).
    pub start: f32,
    pub rule: BreakRule,
}

/// The best way to break the columns before a boundary.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Node {
    /// Total badness.
    cost: i64,
    /// Where the last system before the boundary starts.
    from: u32,
    /// The first boundary that was tried for that: a system from further left can't fit.
    low: u32,
}

/// The factor for the elastic space of a system, `cap` at most, and the width it gets with
/// that.
pub(crate) fn justify(fixed: f32, elastic: f32, width: f32, cap: f32) -> (f32, f32) {
    let scale = if elastic > 0.0 {
        ((width - fixed) / elastic).clamp(1.0, cap)
    } else {
        1.0
    };
    (scale, fixed + elastic * scale)
}

/// The badness of a system: the square of how much its space is stretched, so that two
/// systems stretched a little are better than one that is tight beside one that is loose.
/// The last system may end early; that costs more the emptier it is.
fn line_cost(fixed: f32, elastic: f32, width: f32, last: bool) -> i64 {
    let natural = fixed + elastic;
    let badness = if natural > width + SLACK {
        OVERFULL * (1.0 + (natural / width - 1.0).min(100.0))
    } else {
        let stretch = ((width - natural) / elastic.max(0.01)).max(0.0);
        if last {
            let (_, reached) = justify(fixed, elastic, width, MAX_SCALE_LAST);
            let empty = (1.0 - reached / width).max(0.0);
            stretch.min(MAX_SCALE_LAST - 1.0).powi(2) + EMPTY_LAST * empty * empty
        } else {
            // Beyond the cap the system doesn't even reach the margin: still finite, so
            // that a song of one-bar systems has a best way too.
            stretch.min(20.0).powi(2)
        }
    };
    (badness * UNIT) as i64
}

/// The best breaks of a song, kept up to date.
#[derive(Clone, Debug)]
pub(crate) struct Breaker {
    /// The width of a system.
    width: f32,
    /// The last system fills the width like the others.
    stretch_last: bool,
    parts: Vec<Part>,
    /// Per boundary, one more than there are columns.
    nodes: Vec<Node>,
}

impl Breaker {
    pub(crate) fn new(parts: Vec<Part>, width: f32, stretch_last: bool) -> Breaker {
        let mut breaker = Breaker {
            width,
            stretch_last,
            nodes: Vec::with_capacity(parts.len() + 1),
            parts,
        };
        breaker.nodes.push(Node {
            cost: 0,
            from: 0,
            low: 0,
        });
        for j in 1..=breaker.parts.len() {
            let node = breaker.best(j);
            breaker.nodes.push(node);
        }
        breaker
    }

    /// The best system that ends before column `j`, given the best breaks before it.
    fn best(&self, j: usize) -> Node {
        let last = j == self.parts.len() && !self.stretch_last;
        let (mut fixed, mut elastic) = (0.0, 0.0);
        let mut found: Option<Node> = None;
        let mut low = 0;
        for i in (0..j).rev() {
            let part = &self.parts[i];
            fixed += part.fixed;
            elastic += part.elastic;
            if i > 0 && part.rule == BreakRule::Never {
                continue;
            }
            let start = fixed + part.start;
            let overfull = start + elastic > self.width + SLACK;
            if !(overfull && found.is_some()) {
                let cost = self.nodes[i].cost + line_cost(start, elastic, self.width, last);
                // Of two equal ways the one with the fuller systems first.
                if found.is_none_or(|f| cost < f.cost) {
                    found = Some(Node {
                        cost,
                        from: i as u32,
                        low: 0,
                    });
                }
            }
            if overfull || part.rule == BreakRule::Always {
                low = i as u32;
                break;
            }
        }
        // Column 0 can always start a system, so there is a way.
        let found = found.unwrap_or(Node {
            cost: 0,
            from: 0,
            low: 0,
        });
        Node { low, ..found }
    }

    /// Breaks again after the columns `changed` got the widths `part` gives (it is asked for
    /// the column after them too: what a system shows at its start depends on the bar before).
    /// Returns the boundary up to which it had to go.
    pub(crate) fn update(&mut self, changed: Range<usize>, part: impl Fn(usize) -> Part) -> usize {
        let count = self.parts.len();
        let asked = (changed.end + 1).min(count);
        // Behind the last column that isn't as it was.
        let mut end = changed.start;
        let parts = self.parts.iter_mut().enumerate();
        for (index, slot) in parts.take(asked).skip(changed.start) {
            let new = part(index);
            if *slot != new {
                *slot = new;
                end = index + 1;
            }
        }
        if end == changed.start {
            return end;
        }
        // Since boundary `same`, every total differs from the old one by `delta`.
        let (mut same, mut delta) = (0, 0);
        for j in changed.start + 1..=count {
            let old = self.nodes[j];
            let new = self.best(j);
            self.nodes[j] = new;
            let moved = new.cost - old.cost;
            if moved != delta || new.from != old.from {
                (same, delta) = (j, moved);
            }
            // A system with a changed column in it can differ though no total before it did.
            let free = same.max(end);
            if j < end || j == count || (self.nodes[j + 1].low as usize) < free {
                continue;
            }
            // The systems after `j` start no earlier than `free` (the lower ends hardly ever
            // go back, but the starts differ in width), so they stay as they are.
            if self.nodes[j + 1..].iter().all(|n| n.low as usize >= free) {
                for node in &mut self.nodes[j + 1..] {
                    node.cost += delta;
                }
                return j;
            }
        }
        count
    }

    /// The systems: the columns of each.
    pub(crate) fn lines(&self) -> Vec<Range<usize>> {
        let mut lines = Vec::new();
        let mut end = self.parts.len();
        while end > 0 {
            let from = self.nodes[end].from as usize;
            lines.push(from..end);
            end = from;
        }
        lines.reverse();
        lines
    }

    /// The width before the columns of a system, the factor for its elastic space, and its
    /// width.
    pub(crate) fn measure(&self, line: &Range<usize>) -> (f32, f32, f32) {
        let parts = &self.parts[line.clone()];
        let start = parts.first().map_or(0.0, |p| p.start);
        let fixed = start + parts.iter().map(|p| p.fixed).sum::<f32>();
        let elastic = parts.iter().map(|p| p.elastic).sum();
        let last = line.end == self.parts.len();
        let most = match (last, self.stretch_last) {
            (false, _) => MAX_SCALE,
            (true, false) => MAX_SCALE_LAST,
            // However few bars it has.
            (true, true) => f32::MAX,
        };
        let (scale, width) = justify(fixed, elastic, self.width, most);
        (start, scale, width)
    }
}

#[cfg(test)]
#[path = "tests/breaking.rs"]
mod tests;

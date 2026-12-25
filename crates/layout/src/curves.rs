// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Curves and patterned lines, made of quads: ties, slurs, bend arrows and dashed lines.
//!
//! The renderer draws only straight quads (ADR 0004), so a curve is a chain of short line
//! segments whose thickness swells towards the middle, like an engraved tie (Bravura's
//! engraving defaults: 0.1 staff spaces at the ends, 0.22 in the middle).

use std::f32::consts::PI;

use crate::display::DisplayList;

pub(crate) const TIE_END: f32 = 0.1;
pub(crate) const TIE_MID: f32 = 0.22;

/// An arc from (x1, y1) to (x2, y2) that bulges by `bulge` at its middle (negative =
/// upwards), as `y = line + bulge · sin(π t)`. Only the part from `t0` to `t1` is drawn, so
/// a tie that crosses the edge of a column can be drawn as two halves that meet at its
/// highest point.
#[allow(clippy::too_many_arguments)]
pub(crate) fn arc(
    list: &mut DisplayList,
    (x1, y1): (f32, f32),
    (x2, y2): (f32, f32),
    bulge: f32,
    (t0, t1): (f32, f32),
    (end, mid): (f32, f32),
    color: u8,
) {
    let point = |t: f32| {
        (
            x1 + (x2 - x1) * t,
            y1 + (y2 - y1) * t + bulge * (PI * t).sin(),
        )
    };
    let length = ((x2 - x1).abs() + (y2 - y1).abs()) * (t1 - t0);
    let segments = ((length * 2.5).ceil() as usize).clamp(4, 32);
    let mut previous = point(t0);
    for k in 1..=segments {
        let t = t0 + (t1 - t0) * k as f32 / segments as f32;
        let next = point(t);
        let middle = t - (t1 - t0) / (2.0 * segments as f32);
        let thickness = end + (mid - end) * (PI * middle).sin();
        // Overlap the segments a little, so their joints don't show.
        let (dx, dy) = (next.0 - previous.0, next.1 - previous.1);
        let norm = (dx * dx + dy * dy).sqrt().max(1e-6);
        let overlap = thickness * 0.4 / norm;
        let start = if k == 1 {
            previous
        } else {
            (previous.0 - dx * overlap, previous.1 - dy * overlap)
        };
        list.line(start.0, start.1, next.0, next.1, thickness, color);
        previous = next;
    }
}

/// A tie or slur from one point to another, whole, `height` high in its middle.
pub(crate) fn tie(
    list: &mut DisplayList,
    from: (f32, f32),
    to: (f32, f32),
    height: f32,
    up: bool,
    color: u8,
) {
    let bulge = height * if up { -1.0 } else { 1.0 };
    arc(list, from, to, bulge, (0.0, 1.0), (TIE_END, TIE_MID), color);
}

/// How high a tie of this length rises.
pub(crate) fn tie_height(length: f32) -> f32 {
    (0.35 + 0.07 * length.max(0.0)).min(1.1)
}

/// The highest a tie or slur rises to get over something. What is higher than that it crosses,
/// near its stem mostly: a spike would look worse.
const MOST_HEIGHT: f32 = 2.4;
/// Space between a tie or slur and what it goes over.
const CLEARANCE: f32 = 0.4;

/// How high a tie or slur has to rise to get over `obstacles`, points (x, y) between its ends
/// (under them if it bends down). `natural` if that is enough.
pub(crate) fn height_over(
    from: (f32, f32),
    to: (f32, f32),
    up: bool,
    obstacles: impl Iterator<Item = (f32, f32)>,
    natural: f32,
) -> f32 {
    let length = to.0 - from.0;
    let outwards = if up { -1.0 } else { 1.0 };
    obstacles
        .filter(|(x, _)| *x > from.0 && *x < to.0)
        .map(|(x, y)| {
            let t = (x - from.0) / length;
            let line = from.1 + (to.1 - from.1) * t;
            // Near an end no curve gets over anything.
            ((y - line) * outwards + CLEARANCE) / (PI * t).sin().max(0.3)
        })
        .filter(|&height| height <= MOST_HEIGHT)
        .fold(natural, f32::max)
}

/// The height of a tie or slur that crosses a column edge: both halves must agree on it
/// without knowing the other column, so it doesn't depend on the length.
pub(crate) const CROSSING_HEIGHT: f32 = 0.6;

/// The first half of a tie from `from` that continues in the next column: it ends at
/// `edge`, at its highest point.
pub(crate) fn tie_to_edge(
    list: &mut DisplayList,
    from: (f32, f32),
    edge: f32,
    up: bool,
    color: u8,
) {
    let bulge = CROSSING_HEIGHT * if up { -1.0 } else { 1.0 };
    let to = (from.0 + 2.0 * (edge - from.0).max(0.2), from.1);
    arc(list, from, to, bulge, (0.0, 0.5), (TIE_END, TIE_MID), color);
}

/// The second half of a tie that started in the previous column: from the column's left
/// edge (x = 0), at its highest point, down to `to`.
pub(crate) fn tie_from_edge(list: &mut DisplayList, to: (f32, f32), up: bool, color: u8) {
    let bulge = CROSSING_HEIGHT * if up { -1.0 } else { 1.0 };
    let from = (to.0 - 2.0 * to.0.max(0.2), to.1);
    arc(list, from, to, bulge, (0.5, 1.0), (TIE_END, TIE_MID), color);
}

/// A point where a part of an arch starts or ends: how steep it is there, and how far along the
/// whole arch it is, from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Joint {
    pub x: f32,
    pub y: f32,
    pub slope: f32,
    pub t: f32,
}

impl Joint {
    pub(crate) fn at((x, y): (f32, f32), t: f32) -> Joint {
        Joint {
            x,
            y,
            slope: 0.0,
            t,
        }
    }
}

/// A part of a slur between two of its points, not below `obstacles` where that is possible. Two parts that share a joint
/// go on into each other: same height, slope and thickness.
pub(crate) fn part_of_arch(
    list: &mut DisplayList,
    from: Joint,
    to: Joint,
    obstacles: &[(f32, f32)],
    up: bool,
    color: u8,
) {
    let width = (to.x - from.x).max(0.2);
    let outwards = if up { -1.0 } else { 1.0 };
    let curve = |s: f32| {
        let (s2, s3) = (s * s, s * s * s);
        from.y * (2.0 * s3 - 3.0 * s2 + 1.0)
            + to.y * (3.0 * s2 - 2.0 * s3)
            + width * (from.slope * (s3 - 2.0 * s2 + s) + to.slope * (s3 - s2))
    };
    // Lifts the middle and leaves height and slope at the ends.
    let bump = |s: f32| 16.0 * s * s * (1.0 - s) * (1.0 - s);
    let lift = obstacles
        .iter()
        .map(|&(x, y)| ((x - from.x) / width, y))
        .filter(|(s, _)| *s > 0.0 && *s < 1.0)
        .map(|(s, y)| (y - curve(s)) * outwards / bump(s).max(0.3))
        .filter(|&lift| lift <= MOST_HEIGHT)
        .fold(0.0, f32::max);
    let point = |s: f32| (from.x + width * s, curve(s) + lift * bump(s) * outwards);
    let segments = ((width * 2.5).ceil() as usize).clamp(4, 32);
    let mut previous = point(0.0);
    for k in 1..=segments {
        let next = point(k as f32 / segments as f32);
        let t = from.t + (to.t - from.t) * (k as f32 - 0.5) / segments as f32;
        let thickness = TIE_END + (TIE_MID - TIE_END) * (PI * t).sin();
        let (dx, dy) = (next.0 - previous.0, next.1 - previous.1);
        // Overlap the segments a little, so their joints don't show.
        let overlap = if k == 1 {
            0.0
        } else {
            thickness * 0.4 / (dx * dx + dy * dy).sqrt()
        };
        let start = (previous.0 - dx * overlap, previous.1 - dy * overlap);
        list.line(start.0, start.1, next.0, next.1, thickness, color);
        previous = next;
    }
}

/// The brace that joins the staves of a grand staff, from `top` to `bottom`, its ends at
/// `right` and its point `width` to the left of them, in the middle. Each half is a cubic
/// curve that swells in its middle and is thin at the ends and the point, like the brace
/// of an engraved score; the renderer has no glyph stretched to any height (issue #142).
pub(crate) fn brace(list: &mut DisplayList, right: f32, top: f32, bottom: f32, color: u8) {
    let height = bottom - top;
    let width = brace_width(height);
    let middle = (top + bottom) / 2.0;
    let half = height / 2.0;
    let thickest = (height * 0.03).clamp(0.2, 0.5);
    for direction in [1.0f32, -1.0] {
        let end = if direction > 0.0 { top } else { bottom };
        // From the end (t = 0) to the point (t = 1).
        let controls = [
            (right, end),
            (right - 0.75 * width, end + direction * 0.12 * half),
            (right - 0.35 * width, middle - direction * 0.4 * half),
            (right - width, middle),
        ];
        let point = |t: f32| {
            let u = 1.0 - t;
            let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            controls
                .iter()
                .zip(weights)
                .fold((0.0, 0.0), |(x, y), (c, w)| (x + c.0 * w, y + c.1 * w))
        };
        let segments = ((half * 2.0).ceil() as usize).clamp(8, 48);
        let mut previous = point(0.0);
        for k in 1..=segments {
            let t = k as f32 / segments as f32;
            let next = point(t);
            let middle_t = t - 0.5 / segments as f32;
            let thickness = TIE_END + (thickest - TIE_END) * (PI * middle_t).sin();
            let (dx, dy) = (next.0 - previous.0, next.1 - previous.1);
            let norm = (dx * dx + dy * dy).sqrt().max(1e-6);
            let overlap = thickness * 0.4 / norm;
            let start = if k == 1 {
                previous
            } else {
                (previous.0 - dx * overlap, previous.1 - dy * overlap)
            };
            list.line(start.0, start.1, next.0, next.1, thickness, color);
            previous = next;
        }
    }
}

/// How wide a brace of this height is.
pub(crate) fn brace_width(height: f32) -> f32 {
    (height * 0.07).clamp(0.8, 1.3)
}

/// A jagged line from `from` to `to` that swings by `swing` to both sides, once every `step`.
pub(crate) fn saw_tooth(
    list: &mut DisplayList,
    from: (f32, f32),
    to: (f32, f32),
    swing: f32,
    step: f32,
    color: u8,
) {
    const LINE: f32 = 0.12;
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = (dx * dx + dy * dy).sqrt().max(step);
    let teeth = (length / step).round().max(2.0) as usize;
    let across = (-dy / length * swing, dx / length * swing);
    let mut previous = from;
    for k in 1..=teeth {
        let t = k as f32 / teeth as f32;
        let side = match k % 2 {
            _ if k == teeth => 0.0,
            0 => 1.0,
            _ => -1.0,
        };
        let next = (
            from.0 + dx * t + across.0 * side,
            from.1 + dy * t + across.1 * side,
        );
        list.line(previous.0, previous.1, next.0, next.1, LINE, color);
        previous = next;
    }
}

/// A horizontal dashed line from `x1` to `x2`.
pub(crate) fn dashed(list: &mut DisplayList, x1: f32, x2: f32, y: f32, thickness: f32, color: u8) {
    const DASH: f32 = 0.6;
    const GAP: f32 = 0.4;
    let mut x = x1;
    while x < x2 - 0.05 {
        let end = (x + DASH).min(x2);
        list.line(x, y, end, y, thickness, color);
        x = end + GAP;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::color;

    #[test]
    fn a_tie_is_a_chain_of_segments_that_bulges_and_swells() {
        let mut list = DisplayList::default();
        tie(
            &mut list,
            (0.0, 5.0),
            (4.0, 5.0),
            tie_height(4.0),
            true,
            color::INK,
        );
        let quads = &list.quads;
        assert!(quads.len() >= 4);
        // It starts and ends at the given points and rises in between.
        assert_eq!((quads[0].x1, quads[0].y1), (0.0, 5.0));
        let last = quads.last().unwrap();
        assert!((last.x2 - 4.0).abs() < 1e-4 && (last.y2 - 5.0).abs() < 1e-4);
        let top = quads.iter().map(|q| q.y2).fold(f32::MAX, f32::min);
        assert!((top - (5.0 - tie_height(4.0))).abs() < 0.05, "{top}");
        // Thicker in the middle than at the ends.
        let middle = &quads[quads.len() / 2];
        assert!(middle.thickness > quads[0].thickness);
        assert!(middle.thickness <= TIE_MID + 1e-4);
    }

    #[test]
    fn a_slur_rises_over_what_is_between_its_ends() {
        let (from, to) = ((0.0, 5.0), (8.0, 5.0));
        let over = |up, points: &[(f32, f32)]| {
            height_over(from, to, up, points.iter().copied(), tie_height(8.0))
        };
        let plain = tie_height(8.0);
        assert_eq!(over(true, &[]), plain);
        // Below the slur, or beside it: nothing to do.
        assert_eq!(over(true, &[(4.0, 6.0), (9.0, 0.0)]), plain);
        assert!((over(true, &[(4.0, 3.5)]) - 1.9).abs() < 1e-4);
        assert!((over(false, &[(4.0, 6.5)]) - 1.9).abs() < 1e-4);
        // Away from the middle it has to rise higher to get over the same thing.
        assert!(over(true, &[(2.5, 3.5)]) > 2.0);
        // Too high to get over.
        assert_eq!(over(true, &[(4.0, 0.0)]), plain);
    }

    #[test]
    fn the_halves_of_a_crossing_tie_meet_at_the_edge_at_the_same_height() {
        let mut first = DisplayList::default();
        tie_to_edge(&mut first, (10.0, 3.0), 12.0, false, color::INK);
        let end = first.quads.last().unwrap();
        assert!((end.x2 - 12.0).abs() < 1e-4);
        assert!((end.y2 - (3.0 + CROSSING_HEIGHT)).abs() < 1e-4);
        let mut second = DisplayList::default();
        tie_from_edge(&mut second, (1.5, 3.0), false, color::INK);
        let start = second.quads[0];
        assert!(start.x1.abs() < 1e-4);
        assert!((start.y1 - (3.0 + CROSSING_HEIGHT)).abs() < 1e-4);
        assert!((start.thickness - end.thickness).abs() < 0.02);
    }

    #[test]
    fn a_brace_reaches_from_top_to_bottom_with_its_point_in_the_middle() {
        let mut list = DisplayList::default();
        brace(&mut list, -0.4, 2.0, 22.0, color::INK);
        let quads = &list.quads;
        let ys = quads.iter().flat_map(|q| [q.y1, q.y2]);
        let (low, high) = ys.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        assert!(
            (low - 2.0).abs() < 1e-4 && (high - 22.0).abs() < 1e-4,
            "{low} {high}"
        );
        // Everything left of `right`; the leftmost point is the middle.
        assert!(
            quads
                .iter()
                .all(|q| q.x1 <= -0.4 + 1e-4 && q.x2 <= -0.4 + 1e-4)
        );
        let leftmost = quads
            .iter()
            .flat_map(|q| [(q.x1, q.y1), (q.x2, q.y2)])
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        assert!((leftmost.1 - 12.0).abs() < 0.2, "{leftmost:?}");
        assert!((leftmost.0 - (-0.4 - brace_width(20.0))).abs() < 1e-3);
        // Thin at the ends, thick in between.
        let thickest = quads.iter().map(|q| q.thickness).fold(0.0, f32::max);
        assert!(quads[0].thickness < thickest / 2.0);
    }

    #[test]
    fn dashes_stay_inside_the_line() {
        let mut list = DisplayList::default();
        dashed(&mut list, 1.0, 5.0, 2.0, 0.1, color::INK);
        assert_eq!(list.quads.len(), 4);
        assert!(list.quads.iter().all(|q| q.x1 >= 1.0 && q.x2 <= 5.0));
    }
}

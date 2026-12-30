// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sustain pedal of a part (#238), written after the notes of each measure: it is the
//! instrument's, not a voice's, so it stands below the lowest staff wherever its mark is.

use model::{Pedal, Score, Track};
use timing::Rational;

use crate::directions::{self, Place};
use crate::write::Xml;

/// Writes the marks of a bar that begins with the pedal `down`; `cursor` is where the file is in
/// the measure and `end` how long that is, both in the unit that `units` gives.
/// `staff`: the number of the part's lowest one, if it has several.
pub(crate) fn write(
    xml: &mut Xml,
    (score, track, index): (&Score, &Track, usize),
    staff: Option<usize>,
    down: &mut bool,
    (cursor, end): (i64, i64),
    units: impl Fn(Rational) -> i64,
) {
    if !track.instrument.has_pedal() {
        return;
    }
    let place = Place { voice: None, staff };
    let mut at = cursor;
    let mut go_to = |xml: &mut Xml, to: i64| {
        let kind = if to < at { "backup" } else { "forward" };
        if to != at {
            xml.inside(kind, &[], |xml| xml.text("duration", at.abs_diff(to)));
        }
        at = to;
    };
    for (offset, mark) in score.pedals_in(track, index) {
        if let Some(mark) = mark.from(*down) {
            go_to(xml, units(offset).min(end));
            directions::pedal(xml, mark, place);
            *down = mark.is_down();
        }
    }
    go_to(xml, cursor);
    if *down && index + 1 == score.master_bars.len() {
        directions::pedal(xml, Pedal::Up, place);
        *down = false;
    }
}

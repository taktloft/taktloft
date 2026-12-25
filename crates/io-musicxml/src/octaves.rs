// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Octave signs (`<octave-shift>`, #178) and octave clefs (#177).
//!
//! A `<pitch>` in the file is the one that sounds (but for the part's transposition), as in the
//! model; `type` says which way the notes are moved on paper: "down" is *8va*.

use model::{BarClef, Clef, OctaveSign};

use crate::directions::{Place, direction};
use crate::staves::StaffPlan;
use crate::write::Xml;
use crate::xml::{Node, attribute};

/// The start of a sign (`Some(Some(_))`), its end (`Some(None)`), or one that has no
/// counterpart (`None`, also "continue").
pub(crate) fn read(element: Node) -> Option<Option<OctaveSign>> {
    let octaves = match attribute::<u8>(element, "size").unwrap_or(8) {
        8 => 1,
        15 => 2,
        _ => 0,
    };
    match element.attribute("type") {
        Some("down") => OctaveSign::from_octaves(octaves).map(Some),
        Some("up") => OctaveSign::from_octaves(-octaves).map(Some),
        Some("stop") => Some(None),
        _ => None,
    }
}

pub(crate) fn write(xml: &mut Xml, sign: Option<OctaveSign>, number: usize, place: Place) {
    let placement = if sign.is_none_or(OctaveSign::above) {
        "above"
    } else {
        "below"
    };
    let content = |xml: &mut Xml| {
        xml.inside("direction-type", &[], |xml| shift(xml, sign, number));
    };
    direction(xml, placement, place, content, &[]);
}

/// The `<octave-shift>` alone: the start of a sign or, with `None`, its end.
pub fn shift(xml: &mut Xml, sign: Option<OctaveSign>, number: usize) {
    let octaves = sign.map_or(0, OctaveSign::octaves);
    let kind = match octaves {
        0 => "stop",
        1.. => "down",
        _ => "up",
    };
    let size = if octaves.abs() == 2 { "15" } else { "8" };
    let number = number.to_string();
    let mut attributes = vec![("type", kind), ("number", &number)];
    if sign.is_some() {
        attributes.push(("size", size));
    }
    xml.empty("octave-shift", &attributes);
}

/// The clef of a staff, from what the clef and the part's transposition say about octaves.
/// Guitars and basses can say it either way; the others are shown as they sound, whatever
/// their transposition.
pub(crate) fn clef((clef, octaves): (Clef, i32), transposed: i32, plan: &StaffPlan) -> BarClef {
    let transposed = if plan.octave_up { transposed } else { 0 };
    BarClef::sounding(clef, octaves + transposed, plan.octave_up)
}

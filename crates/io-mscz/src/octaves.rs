// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Octave signs (#178) and octave clefs (#177). The pitch of a note under a MuseScore octave
//! sign is the one that is written: it sounds an octave higher or lower (`Note::ppitch` in
//! MuseScore 4.5), and its string and fret are for the sound. Clefs change nothing.

use io_musicxml::xml::{Node, child, text};
use model::OctaveSign;

use crate::part::StaffKind;
use crate::place::Place;

/// An octave sign over a staff, with the octaves it raises the notes from `from` up to `until`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Raised {
    pub from: Place,
    pub until: Place,
    pub octaves: i32,
}

/// The octaves of an `<Ottava>`: by name, before MuseScore 3 by number.
pub(crate) fn octaves(spanner: Node) -> i32 {
    let kind = child(spanner, "Ottava").map_or("", |o| text(o, "subtype"));
    let old = ["8va", "8vb", "15ma", "15mb", "22ma", "22mb"];
    let kind = kind
        .parse()
        .ok()
        .and_then(|n: usize| old.get(n))
        .copied()
        .unwrap_or(kind);
    match (kind, OctaveSign::from_name(kind)) {
        (_, Some(sign)) => sign.octaves(),
        ("22ma", _) => 3,
        ("22mb", _) => -3,
        _ => 0,
    }
}

/// How many semitones higher the notes at a place sound. `own` are the signs of the staff,
/// `linked` those of the staff that this one shows as tab: they count where it has none.
pub(crate) fn raised(own: &[Raised], linked: &[Raised], place: Place) -> i32 {
    let sum = |signs: &[Raised]| -> i32 {
        let here = signs.iter().filter(|s| s.from <= place && place < s.until);
        here.map(|s| s.octaves * 12).sum()
    };
    match sum(own) {
        0 => sum(linked),
        own => own,
    }
}

/// The sign, line and octaves of a clef; MuseScore's names have the octave in them ("G8vb").
pub(crate) fn clef(kind: &str, staff: StaffKind) -> (&'static str, u8, i32) {
    let octaves = OctaveSign::ALL
        .into_iter()
        .find(|s| kind.contains(s.name()));
    let octaves = octaves.map_or(0, OctaveSign::octaves);
    match kind {
        _ if staff == StaffKind::Tab => ("TAB", 5, 0),
        _ if staff == StaffKind::Drums => ("percussion", 2, 0),
        k if k.starts_with("PERC") => ("percussion", 2, 0),
        k if k.starts_with('F') => ("F", 4, octaves),
        k if k.starts_with("C4") || k.starts_with("C5") => ("C", 4, octaves),
        k if k.starts_with('C') => ("C", 3, octaves),
        _ => ("G", 2, octaves),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use timing::Rational;

    #[test]
    fn a_clef_says_its_octave() {
        let of = |kind| clef(kind, StaffKind::Standard);
        assert_eq!(of("G8vb"), ("G", 2, -1));
        assert_eq!(of("G15ma"), ("G", 2, 2));
        assert_eq!(of("F_8VA"), ("F", 4, 0));
        assert_eq!(of("F8va"), ("F", 4, 1));
        assert_eq!(of("C4"), ("C", 4, 0));
        assert_eq!(clef("G8vb", StaffKind::Tab), ("TAB", 5, 0));
    }

    #[test]
    fn the_signs_of_the_other_staff_count_where_a_tab_has_none() {
        let at = |measure, quarter| Place {
            measure,
            at: Rational::new(quarter, 4),
        };
        let sign = |from, until, octaves| Raised {
            from,
            until,
            octaves,
        };
        let own = [sign(at(1, 0), at(1, 2), -1)];
        let linked = [sign(at(0, 1), at(1, 3), 2)];
        let raise = |place| raised(&own, &linked, place);
        assert_eq!(raise(at(0, 0)), 0);
        assert_eq!(raise(at(0, 1)), 24);
        assert_eq!(raise(at(1, 0)), -12);
        assert_eq!(raise(at(1, 2)), 24);
        assert_eq!(raise(at(1, 3)), 0);
    }
}

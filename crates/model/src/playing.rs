// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Playing techniques of the guitar that are more than a flag (#185): how wide a vibrato is,
//! the rasgueado patterns, and which finger knocks on the top.

use timing::Rational;

use crate::StrokeDirection::{self, Down, Up};

/// A vibrato, by hand ([`crate::NoteEffects::vibrato`]) or with the whammy bar
/// ([`crate::BeatMarks::bar_vibrato`]).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Vibrato {
    Slight,
    Wide,
}

impl Vibrato {
    /// As Guitar Pro names it.
    pub fn name(self) -> &'static str {
        match self {
            Vibrato::Slight => "Slight",
            Vibrato::Wide => "Wide",
        }
    }

    pub fn from_name(name: &str) -> Option<Vibrato> {
        [Vibrato::Slight, Vibrato::Wide]
            .into_iter()
            .find(|v| v.name() == name)
    }
}

/// A knock on the guitar's top (or its tap plate) on a beat, with a finger or the thumb.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Golpe {
    Finger,
    Thumb,
}

impl Golpe {
    /// As Guitar Pro names it.
    pub fn name(self) -> &'static str {
        match self {
            Golpe::Finger => "Finger",
            Golpe::Thumb => "Thumb",
        }
    }

    pub fn from_name(name: &str) -> Option<Golpe> {
        [Golpe::Finger, Golpe::Thumb]
            .into_iter()
            .find(|g| g.name() == name)
    }
}

/// A rasgueado: the beat's notes strummed several times, a finger after the other. Each
/// pattern is named by its fingers (p thumb, i index, m middle, a ring, e little finger), some
/// in two rhythms.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rasgueado {
    Ii,
    Mi,
    MiiTriplet,
    MiiAnapaest,
    PmpTriplet,
    PmpAnapaest,
    PeiTriplet,
    PeiAnapaest,
    PaiTriplet,
    PaiAnapaest,
    AmiTriplet,
    AmiAnapaest,
    Ppp,
    Amii,
    Amip,
    Eami,
    Eamii,
    Peami,
}

/// A row of [`PATTERNS`]: the pattern, Guitar Pro's name for it, and its strokes with their
/// share of the beat.
type Pattern = (Rasgueado, &'static str, &'static [(StrokeDirection, u8)]);

/// The patterns in Guitar Pro's order. `_1` is even (a triplet where there are three
/// strokes), `_2` short-short-long.
const PATTERNS: [Pattern; 18] = [
    (Rasgueado::Ii, "ii_1", &[(Down, 1), (Up, 1)]),
    (Rasgueado::Mi, "mi_1", &[(Down, 1), (Down, 1)]),
    (
        Rasgueado::MiiTriplet,
        "mii_1",
        &[(Down, 1), (Down, 1), (Up, 1)],
    ),
    (
        Rasgueado::MiiAnapaest,
        "mii_2",
        &[(Down, 1), (Down, 1), (Up, 2)],
    ),
    (
        Rasgueado::PmpTriplet,
        "pmp_1",
        &[(Up, 1), (Down, 1), (Down, 1)],
    ),
    (
        Rasgueado::PmpAnapaest,
        "pmp_2",
        &[(Up, 1), (Down, 1), (Down, 2)],
    ),
    (
        Rasgueado::PeiTriplet,
        "pei_1",
        &[(Up, 1), (Down, 1), (Down, 1)],
    ),
    (
        Rasgueado::PeiAnapaest,
        "pei_2",
        &[(Up, 1), (Down, 1), (Down, 2)],
    ),
    (
        Rasgueado::PaiTriplet,
        "pai_1",
        &[(Up, 1), (Down, 1), (Down, 1)],
    ),
    (
        Rasgueado::PaiAnapaest,
        "pai_2",
        &[(Up, 1), (Down, 1), (Down, 2)],
    ),
    (
        Rasgueado::AmiTriplet,
        "ami_1",
        &[(Down, 1), (Down, 1), (Down, 1)],
    ),
    (
        Rasgueado::AmiAnapaest,
        "ami_2",
        &[(Down, 1), (Down, 1), (Down, 2)],
    ),
    (Rasgueado::Ppp, "ppp_1", &[(Up, 1), (Down, 1), (Up, 2)]),
    (
        Rasgueado::Amii,
        "amii_1",
        &[(Down, 1), (Down, 1), (Down, 1), (Up, 3)],
    ),
    (
        Rasgueado::Amip,
        "amip_1",
        &[(Down, 1), (Down, 1), (Down, 1), (Up, 3)],
    ),
    (
        Rasgueado::Eami,
        "eami_1",
        &[(Down, 1), (Down, 1), (Down, 1), (Down, 1)],
    ),
    (
        Rasgueado::Eamii,
        "eamii_1",
        &[(Down, 1), (Down, 1), (Down, 1), (Down, 1), (Up, 1)],
    ),
    (
        Rasgueado::Peami,
        "peami_1",
        &[(Down, 1), (Down, 1), (Down, 1), (Down, 1), (Up, 1)],
    ),
];

impl Rasgueado {
    /// Every pattern, in Guitar Pro's order. The document stores a pattern as its place here:
    /// a new one goes to the end.
    pub const ALL: [Rasgueado; 18] = [
        Rasgueado::Ii,
        Rasgueado::Mi,
        Rasgueado::MiiTriplet,
        Rasgueado::MiiAnapaest,
        Rasgueado::PmpTriplet,
        Rasgueado::PmpAnapaest,
        Rasgueado::PeiTriplet,
        Rasgueado::PeiAnapaest,
        Rasgueado::PaiTriplet,
        Rasgueado::PaiAnapaest,
        Rasgueado::AmiTriplet,
        Rasgueado::AmiAnapaest,
        Rasgueado::Ppp,
        Rasgueado::Amii,
        Rasgueado::Amip,
        Rasgueado::Eami,
        Rasgueado::Eamii,
        Rasgueado::Peami,
    ];

    /// The name Guitar Pro stores: "ami_1".
    pub fn name(self) -> &'static str {
        PATTERNS[self as usize].1
    }

    pub fn from_name(name: &str) -> Option<Rasgueado> {
        PATTERNS.iter().find(|p| p.1 == name).map(|p| p.0)
    }

    /// The fingers without the rhythm: "ami".
    pub fn fingers(self) -> &'static str {
        self.name().split('_').next().unwrap_or_default()
    }

    /// The strokes: which way each one goes, and where it starts and ends as a share of the
    /// beat.
    pub fn strokes(self) -> impl Iterator<Item = (StrokeDirection, Rational, Rational)> {
        let strokes = PATTERNS[self as usize].2;
        let whole: u8 = strokes.iter().map(|s| s.1).sum();
        let mut at = 0;
        strokes.iter().map(move |&(direction, share)| {
            let start = at;
            at += share;
            let part = |x: u8| Rational::new(x.into(), whole.into());
            (direction, part(start), part(at))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_stand_in_the_order_of_the_enum_and_have_names_of_their_own() {
        for (i, pattern) in Rasgueado::ALL.into_iter().enumerate() {
            assert_eq!(pattern as usize, i);
            assert_eq!(Rasgueado::from_name(pattern.name()), Some(pattern));
            let fingers = pattern.fingers();
            assert_eq!(pattern.strokes().count(), fingers.len(), "{fingers}");
            assert!(pattern.name().starts_with(&format!("{fingers}_")));
        }
        assert_eq!(Rasgueado::from_name("ami"), None);
    }

    #[test]
    fn strokes_fill_the_beat_without_gaps() {
        for pattern in Rasgueado::ALL {
            let mut at = Rational::ZERO;
            for (_, start, end) in pattern.strokes() {
                assert_eq!(start, at);
                assert!(end > start);
                at = end;
            }
            assert_eq!(at, Rational::integer(1));
        }
        let part = |quarters| Rational::new(quarters, 4);
        let ami: Vec<_> = Rasgueado::AmiAnapaest.strokes().collect();
        assert_eq!(
            ami,
            [
                (Down, part(0), part(1)),
                (Down, part(1), part(2)),
                (Down, part(2), part(4))
            ]
        );
    }

    #[test]
    fn vibrato_and_golpe_names_are_guitar_pros() {
        assert_eq!(Vibrato::from_name("Slight"), Some(Vibrato::Slight));
        assert_eq!(Vibrato::from_name("Wide"), Some(Vibrato::Wide));
        assert_eq!(Vibrato::from_name("wide"), None);
        assert_eq!(Golpe::from_name("Finger"), Some(Golpe::Finger));
        assert_eq!(Golpe::from_name("Thumb"), Some(Golpe::Thumb));
        assert_eq!(Golpe::from_name(""), None);
    }
}

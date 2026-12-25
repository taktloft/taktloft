// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Octave signs over the notes (#178) and octave clefs (#177).
//!
//! Both only change where notes are *written* on the five lines. A note's pitch is always how
//! it sounds, and a tab staff shows the fret that is played: with *8va* the same note is
//! written an octave lower, so that it sounds an octave above what is written.

use crate::{Bar, Clef};

/// How far the sound is from what is written: *8va*, *8vb*, *15ma* or *15mb*.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OctaveSign {
    /// 8va: sounds an octave higher than written.
    Up8,
    /// 8vb: an octave lower.
    Down8,
    /// 15ma: two octaves higher.
    Up15,
    /// 15mb: two octaves lower.
    Down15,
}

impl OctaveSign {
    pub const ALL: [OctaveSign; 4] = [
        OctaveSign::Up8,
        OctaveSign::Down8,
        OctaveSign::Up15,
        OctaveSign::Down15,
    ];

    /// How many octaves the sound is above what is written.
    pub fn octaves(self) -> i32 {
        match self {
            OctaveSign::Up8 => 1,
            OctaveSign::Down8 => -1,
            OctaveSign::Up15 => 2,
            OctaveSign::Down15 => -2,
        }
    }

    /// The sign for this many octaves; `None` for 0 and what has no sign.
    pub fn from_octaves(octaves: i32) -> Option<OctaveSign> {
        OctaveSign::ALL.into_iter().find(|s| s.octaves() == octaves)
    }

    /// As it is written, and as Guitar Pro names it: "8va".
    pub fn name(self) -> &'static str {
        match self {
            OctaveSign::Up8 => "8va",
            OctaveSign::Down8 => "8vb",
            OctaveSign::Up15 => "15ma",
            OctaveSign::Down15 => "15mb",
        }
    }

    pub fn from_name(name: &str) -> Option<OctaveSign> {
        OctaveSign::ALL.into_iter().find(|s| s.name() == name)
    }

    /// Whether it is written above the notes.
    pub fn above(self) -> bool {
        matches!(self, OctaveSign::Up8 | OctaveSign::Up15)
    }
}

/// The clef of a bar with its octave sign.
///
/// `octave` counts from how the instrument is usually written
/// ([`crate::Instrument::written_octave_up`]): a guitar's treble clef without one has an 8
/// under it already, and with [`OctaveSign::Up8`] it is a plain treble clef. (Guitar Pro stores
/// it the same way.)
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct BarClef {
    pub clef: Clef,
    pub octave: Option<OctaveSign>,
}

impl From<Clef> for BarClef {
    fn from(clef: Clef) -> BarClef {
        BarClef { clef, octave: None }
    }
}

impl BarClef {
    /// Octaves the sound is above what is written: `octave`, and one down for an instrument
    /// that is written an octave up.
    pub fn octaves(self, written_octave_up: bool) -> i32 {
        self.octave.map_or(0, OctaveSign::octaves) - i32::from(written_octave_up)
    }

    /// The clef whose notes sound `octaves` above what is written on this instrument, as close
    /// as there is a sign for.
    pub fn sounding(clef: Clef, octaves: i32, written_octave_up: bool) -> BarClef {
        let octaves = (octaves + i32::from(written_octave_up)).clamp(-2, 2);
        let octave = OctaveSign::from_octaves(octaves).filter(|_| clef != Clef::Neutral);
        BarClef { clef, octave }
    }
}

impl Bar {
    pub fn bar_clef(&self) -> BarClef {
        BarClef {
            clef: self.clef,
            octave: self.clef_octave,
        }
    }

    pub fn set_bar_clef(&mut self, new: BarClef) {
        (self.clef, self.clef_octave) = (new.clef, new.octave);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_have_their_names_and_octaves() {
        let all = OctaveSign::ALL.map(|s| (s.name(), s.octaves(), s.above()));
        let expected = [
            ("8va", 1, true),
            ("8vb", -1, false),
            ("15ma", 2, true),
            ("15mb", -2, false),
        ];
        assert_eq!(all, expected);
        for sign in OctaveSign::ALL {
            assert_eq!(OctaveSign::from_name(sign.name()), Some(sign));
            assert_eq!(OctaveSign::from_octaves(sign.octaves()), Some(sign));
        }
        assert_eq!(OctaveSign::from_name("22ma"), None);
        assert_eq!(OctaveSign::from_octaves(0), None);
        assert_eq!(OctaveSign::from_octaves(3), None);
    }

    #[test]
    fn a_guitar_is_written_an_octave_up_already() {
        let plain = BarClef::from(Clef::Treble);
        assert_eq!((plain.octaves(true), plain.octaves(false)), (-1, 0));
        let up = BarClef {
            octave: Some(OctaveSign::Up8),
            ..plain
        };
        assert_eq!((up.octaves(true), up.octaves(false)), (0, 1));
        for written_octave_up in [true, false] {
            for octaves in -2..=1 {
                let clef = BarClef::sounding(Clef::Bass, octaves, written_octave_up);
                assert_eq!(clef.octaves(written_octave_up), octaves);
                assert_eq!(clef.clef, Clef::Bass);
            }
        }
        assert_eq!(BarClef::sounding(Clef::Treble, -1, true), plain);
        assert_eq!(BarClef::sounding(Clef::Treble, 0, true), up);
        let far = BarClef::sounding(Clef::Treble, 5, true);
        assert_eq!(far.octave, Some(OctaveSign::Up15));
        assert_eq!(
            BarClef::sounding(Clef::Neutral, 1, false),
            Clef::Neutral.into()
        );
    }
}

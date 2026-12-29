// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A TuxGuitar song as its files describe it, whatever their version: TuxGuitar's own units and
//! numbering (strings count from the highest, 1; velocities 15 to 127; key signatures 0 to 14).

use timing::Rational;

/// The bank of a percussion channel.
pub(crate) const PERCUSSION_BANK: i32 = 128;

/// The velocity of a note without one (forte).
pub(crate) const DEFAULT_VELOCITY: i32 = 95;

#[derive(Debug, Default)]
pub(crate) struct Song {
    pub(crate) name: String,
    pub(crate) artist: String,
    pub(crate) album: String,
    pub(crate) author: String,
    pub(crate) date: String,
    pub(crate) copyright: String,
    pub(crate) writer: String,
    pub(crate) transcriber: String,
    pub(crate) comments: String,
    pub(crate) channels: Vec<Channel>,
    pub(crate) headers: Vec<Header>,
    pub(crate) tracks: Vec<Track>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Channel {
    pub(crate) id: i32,
    pub(crate) bank: i32,
    pub(crate) program: i32,
    /// 0 to 127, like the balance (64 is the middle).
    pub(crate) volume: i32,
    pub(crate) balance: i32,
    /// Whether it has chorus, reverb, phaser or tremolo.
    pub(crate) effects: bool,
}

/// What a bar has in common for all tracks.
#[derive(Clone, Debug)]
pub(crate) struct Header {
    pub(crate) numerator: i32,
    pub(crate) denominator: i32,
    pub(crate) tempo: Tempo,
    pub(crate) repeat_open: bool,
    /// How often the bars are repeated after the first time; 0: no repeat ends here.
    pub(crate) repeat_close: i32,
    /// Bit 0 is the first ending.
    pub(crate) endings: u32,
    pub(crate) marker: Option<String>,
    pub(crate) feel: Feel,
}

impl Default for Header {
    fn default() -> Header {
        Header {
            numerator: 4,
            denominator: 4,
            tempo: Tempo::default(),
            repeat_open: false,
            repeat_close: 0,
            endings: 0,
            marker: None,
            feel: Feel::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Feel {
    None,
    Eighth,
    Sixteenth,
}

/// `value` notes of the length 1/`base` (dotted or not) in a minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tempo {
    pub(crate) value: i32,
    pub(crate) base: i32,
    pub(crate) dotted: bool,
}

impl Default for Tempo {
    fn default() -> Tempo {
        Tempo {
            value: 120,
            base: 4,
            dotted: false,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Track {
    pub(crate) name: String,
    pub(crate) channel: i32,
    pub(crate) mute: bool,
    pub(crate) solo: bool,
    /// Semitones added to every note: a capo when positive.
    pub(crate) offset: i32,
    pub(crate) color: [u8; 3],
    /// The highest string first.
    pub(crate) strings: Vec<i32>,
    /// The first bar (from 1) and the text.
    pub(crate) lyrics: Option<(i32, String)>,
    pub(crate) measures: Vec<Measure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Clef {
    Treble,
    Bass,
    Tenor,
    Alto,
}

#[derive(Debug)]
pub(crate) struct Measure {
    pub(crate) clef: Clef,
    /// 0 to 7 sharps, 8 to 14: one to seven flats.
    pub(crate) key: i32,
    pub(crate) beats: Vec<Beat>,
}

#[derive(Debug, Default)]
pub(crate) struct Beat {
    /// When it starts, in whole notes from the start of the song's first bar; the
    /// binary formats don't say it.
    pub(crate) start: Option<Rational>,
    /// Up (or down), and the note value (8 = an eighth) that sets the speed.
    pub(crate) stroke: Option<(bool, i32)>,
    pub(crate) pick_up: Option<bool>,
    pub(crate) chord: Option<Chord>,
    pub(crate) text: String,
    /// Voices without anything here are absent; a voice without notes rests.
    pub(crate) voices: Vec<Option<Voice>>,
}

/// Frets from the highest string on; negative: not played.
#[derive(Debug, Default)]
pub(crate) struct Chord {
    pub(crate) name: String,
    pub(crate) first_fret: i32,
    pub(crate) frets: Vec<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Duration {
    /// 4 is a quarter.
    pub(crate) value: i32,
    pub(crate) dots: u8,
    /// So many notes in the time of so many.
    pub(crate) division: (i32, i32),
}

impl Default for Duration {
    fn default() -> Duration {
        Duration {
            value: 4,
            dots: 0,
            division: (1, 1),
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Voice {
    pub(crate) duration: Duration,
    pub(crate) notes: Vec<Note>,
}

#[derive(Debug, Default)]
pub(crate) struct Note {
    pub(crate) fret: i32,
    /// From 1, the highest.
    pub(crate) string: i32,
    pub(crate) tied: bool,
    pub(crate) velocity: i32,
    pub(crate) effects: Effects,
}

#[derive(Debug, Default)]
pub(crate) struct Effects {
    /// Positions 0 to 12 over the note, values in quarter tones.
    pub(crate) bend: Option<Vec<(i32, i32)>>,
    /// Positions 0 to 12, values in semitones.
    pub(crate) tremolo_bar: Option<Vec<(i32, i32)>>,
    pub(crate) harmonic: Option<(HarmonicKind, i32)>,
    pub(crate) grace: Option<GraceNote>,
    /// The fret it alternates with.
    pub(crate) trill: Option<i32>,
    /// The note value it is picked in (16 = sixteenths).
    pub(crate) tremolo_picking: Option<i32>,
    pub(crate) vibrato: bool,
    pub(crate) dead: bool,
    pub(crate) slide: bool,
    pub(crate) hammer: bool,
    pub(crate) ghost: bool,
    pub(crate) accent: bool,
    pub(crate) heavy_accent: bool,
    pub(crate) palm_mute: bool,
    pub(crate) staccato: bool,
    pub(crate) tapping: bool,
    pub(crate) slapping: bool,
    pub(crate) popping: bool,
    pub(crate) fade_in: bool,
    pub(crate) let_ring: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HarmonicKind {
    Natural,
    Artificial,
    Tapped,
    Pinch,
    Semi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Transition {
    None,
    Slide,
    Bend,
    Hammer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GraceNote {
    pub(crate) fret: i32,
    /// 64, 32 or 16: a sixty-fourth, …
    pub(crate) duration: i32,
    pub(crate) transition: Transition,
    pub(crate) on_beat: bool,
    pub(crate) dead: bool,
}

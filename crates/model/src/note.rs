// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Notes and their effects.

use crate::{DrumPiece, Id, Vibrato};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grace {
    BeforeBeat,
    OnBeat,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Dynamic {
    PPP,
    PP,
    P,
    MP,
    #[default]
    MF,
    F,
    FF,
    FFF,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: Id,
    pub pitch: NotePitch,
    /// This note continues the previous note on the same string or pitch (tie destination).
    pub tied: bool,
    pub effects: NoteEffects,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotePitch {
    /// `string` 0 is the lowest string (first entry of [`Staff::tuning`]).
    Fretted { string: u8, fret: u8 },
    /// MIDI note number.
    Pitched { midi: u8 },
    /// Index into [`Instrument::drum_pieces`].
    Drum { piece: u16 },
}

/// Techniques on a single note. S0 covers the common ones; the importer reports everything
/// else it skips, so we can see what real files need.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoteEffects {
    pub palm_mute: bool,
    pub let_ring: bool,
    /// Dead (muted, "x") note.
    pub dead: bool,
    pub ghost: bool,
    pub vibrato: Option<Vibrato>,
    /// Articulation marks as Guitar Pro's bit flags (staccato, accent, heavy accent, tenuto,
    /// …). S0 keeps them raw; the meaning of each bit is still to be confirmed.
    pub accent_flags: u8,
    /// Hammer-on or pull-off to the next note.
    pub hammer_pull: bool,
    pub tapped: bool,
    /// Slide flags as Guitar Pro stores them (module [`slide`]): shift slide, legato slide,
    /// slide out down/up, slide in from below/above, pick scrape down/up.
    pub slide_flags: u8,
    pub harmonic: Option<Harmonic>,
    pub bend: Option<Bend>,
    /// A trill: the fret (or MIDI note for pitched instruments, as the file gives it) the
    /// note alternates with.
    pub trill: Option<u8>,
    /// Per-hit loudness (the drum grid's velocity); `None`: the beat's dynamic.
    pub dynamic: Option<Dynamic>,
    /// The finger that plays the note on a keyboard (#238): 1 (thumb) to 5 (little finger), in
    /// either hand. Only notes with a pitch of their own show it, not those on a string.
    pub finger: Option<u8>,
}

impl NoteEffects {
    /// The effects of a tied note `own` that continues a note with these effects, for the
    /// sound: what the tied note sets itself stays, the rest of what carries over a tie
    /// (palm mute, let ring, dead, vibrato, harmonic, the hit's dynamic) comes from the note
    /// before. Slides, hammer-ons, bends, accents and trills belong to one attack and don't.
    pub fn continued_by(&self, own: &NoteEffects) -> NoteEffects {
        NoteEffects {
            palm_mute: own.palm_mute || self.palm_mute,
            let_ring: own.let_ring || self.let_ring,
            dead: own.dead || self.dead,
            vibrato: own.vibrato.or(self.vibrato),
            harmonic: own.harmonic.clone().or_else(|| self.harmonic.clone()),
            dynamic: own.dynamic.or(self.dynamic),
            ..own.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Harmonic {
    /// Guitar Pro's harmonic type name, e.g. "Natural", "Artificial", "Pinch".
    pub kind: String,
    pub fret: f32,
}

/// A bend curve with up to four points, as Guitar Pro stores it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bend {
    /// Points as (offset, value): Guitar Pro's origin, middle (twice) and destination points,
    /// raw. S0 doesn't interpret the units yet.
    pub origin: (f32, f32),
    pub middle1: (f32, f32),
    pub middle2: (f32, f32),
    pub destination: (f32, f32),
}

impl Bend {
    /// Semitones for a curve value: the values are 50 per semitone, so 100 is a whole tone.
    pub const VALUE_PER_SEMITONE: f32 = 50.0;

    /// A curve with four of the `points` (offset, value), for files that hold any number of
    /// them: the first two and the last two. `None` without points.
    pub fn from_points(points: &[(f32, f32)]) -> Option<Bend> {
        let (&origin, &destination) = (points.first()?, points.last()?);
        let (middle1, middle2) = match points {
            [_, middle, _] => (*middle, *middle),
            [_, middle1, .., middle2, _] => (*middle1, *middle2),
            _ => (origin, destination),
        };
        Some(Bend {
            origin,
            middle1,
            middle2,
            destination,
        })
    }

    /// The curve as points (offset, value) with offsets in percent of the note's (or beat's)
    /// duration, rising: the origin, the middle points that lie between origin and
    /// destination, and the destination (at 100 % when the file gives none). After the last
    /// point the curve holds its value. This is how both the guitar engine and the playback
    /// compiler read a Guitar Pro curve.
    pub fn points(&self) -> Vec<(f32, f32)> {
        let mut points = vec![self.origin];
        if self.middle1.0 > self.origin.0 || self.middle2.0 > self.origin.0 {
            for m in [self.middle1, self.middle2] {
                if m.0 > points.last().map_or(0.0, |p| p.0) && m.0 < self.destination.0.max(1.0) {
                    points.push(m);
                }
            }
        } else if self.middle1.1 != 0.0 {
            points.push((50.0, self.middle1.1));
        }
        let at = if self.destination.0 > 0.0 {
            self.destination.0
        } else {
            100.0
        };
        points.push((at, self.destination.1));
        points
    }

    /// [`Bend::points`] as (fraction of the duration 0–1, semitones).
    pub fn semitone_points(&self) -> Vec<(f64, f64)> {
        self.points()
            .into_iter()
            .map(|(o, v)| {
                (
                    f64::from(o.clamp(0.0, 100.0)) / 100.0,
                    f64::from(v / Self::VALUE_PER_SEMITONE),
                )
            })
            .collect()
    }
}

/// Guitar Pro's articulation bits (`NoteEffects::accent_flags`; knowledge note
/// `gp-file-format.md`).
pub mod articulation {
    pub const STACCATO: u8 = 0x01;
    pub const HEAVY_ACCENT: u8 = 0x04;
    pub const ACCENT: u8 = 0x08;
    pub const TENUTO: u8 = 0x10;
}

/// Guitar Pro's slide bits (`NoteEffects::slide_flags`).
pub mod slide {
    pub const SHIFT: u8 = 0x01;
    pub const LEGATO: u8 = 0x02;
    pub const OUT_DOWN: u8 = 0x04;
    pub const OUT_UP: u8 = 0x08;
    pub const IN_FROM_BELOW: u8 = 0x10;
    pub const IN_FROM_ABOVE: u8 = 0x20;
    /// A pick scrape: the pick's edge along the string, towards the neck, falling in pitch …
    pub const SCRAPE_DOWN: u8 = 0x40;
    /// … or towards the bridge, rising. Up and down are the pitch's, as with slides (#841).
    pub const SCRAPE_UP: u8 = 0x80;

    /// To the next note: shift or legato.
    pub const TO_NEXT: u8 = 0x03;
    /// Out of the note, down or up.
    pub const OUT: u8 = 0x0C;
    /// Into the note, from below or above.
    pub const IN: u8 = 0x30;
    /// Either pick scrape.
    pub const SCRAPE: u8 = 0xC0;
}

/// The standard drum kit.
pub mod drums {
    use super::DrumPiece;

    /// Guitar Pro 7's default drum kit, one piece per General MIDI note: name, staff line,
    /// MIDI note. Taken from the kit Guitar Pro 7 writes into a new drum track (alphaTab's
    /// `drum-tabs.gp` test file).
    const KIT: &[(&str, i8, u8)] = &[
        ("Kick (hit)", 8, 35),
        ("Kick (hit)", 7, 36),
        ("Snare (side stick)", 3, 37),
        ("Snare (hit)", 3, 38),
        ("Hand Clap (hit)", 3, 39),
        ("Electric Snare (hit)", 3, 40),
        ("Low Floor Tom (hit)", 5, 41),
        ("Hi-Hat (closed)", -1, 42),
        ("Very Low Tom (hit)", 6, 43),
        ("Pedal Hi-Hat (hit)", 9, 44),
        ("Low Tom (hit)", 5, 45),
        ("Hi-Hat (open)", -1, 46),
        ("Mid Tom (hit)", 4, 47),
        ("High Tom (hit)", 2, 48),
        ("Crash high (hit)", -2, 49),
        ("High Floor Tom (hit)", 1, 50),
        ("Ride (middle)", 0, 51),
        ("China (hit)", -3, 52),
        ("Ride (bell)", 0, 53),
        ("Tambourine (hit)", 3, 54),
        ("Splash (hit)", -2, 55),
        ("Cowbell low (hit)", 1, 56),
        ("Crash medium (hit)", -1, 57),
        ("Vibraslap (hit)", 28, 58),
        ("Ride (edge)", 2, 59),
        ("Bongo High (hit)", -4, 60),
        ("Bongo Low (hit)", -7, 61),
        ("Conga high (mute)", 19, 62),
        ("Conga high (hit)", 14, 63),
        ("Conga low (hit)", 17, 64),
        ("Timbale high (hit)", 9, 65),
        ("Timbale low (hit)", 10, 66),
        ("Agogo high (hit)", 11, 67),
        ("Agogo low (hit)", 12, 68),
        ("Cabasa (hit)", 23, 69),
        ("Left Maraca (hit)", -12, 70),
        ("Whistle high (hit)", -17, 71),
        ("Whistle low (hit)", -11, 72),
        ("Guiro (hit)", 38, 73),
        ("Guiro (scrap-return)", 37, 74),
        ("Claves (hit)", 20, 75),
        ("Woodblock high (hit)", -10, 76),
        ("Woodblock low (hit)", -9, 77),
        ("Cuica (mute)", 29, 78),
        ("Cuica (open)", 30, 79),
        ("Triangle (mute)", 26, 80),
        ("Triangle (hit)", 27, 81),
        ("Shaker (hit)", -23, 82),
        ("Castanets (hit)", 21, 85),
        ("Surdo (hit)", 36, 86),
        ("Surdo (mute)", 35, 87),
    ];

    /// The kit of a new drum track.
    pub fn gm_kit() -> Vec<DrumPiece> {
        KIT.iter()
            .map(|&(name, staff_line, midi_note)| DrumPiece {
                name: name.to_string(),
                staff_line,
                midi_note,
            })
            .collect()
    }

    /// The index in [`gm_kit`] of the first piece that plays `midi`.
    pub fn gm_piece_for(midi: u8) -> Option<usize> {
        KIT.iter().position(|&(_, _, note)| note == midi)
    }

    /// The kit importers give a drum track whose file has none: [`gm_kit`] and a last piece
    /// for sounds the kit doesn't know, on the snare line.
    pub fn import_kit() -> Vec<DrumPiece> {
        let mut kit = gm_kit();
        kit.push(DrumPiece {
            name: "Other".to_string(),
            staff_line: 3,
            midi_note: 38,
        });
        kit
    }

    /// The piece of [`import_kit`] for a file's drum note `midi`, and whether the kit knows
    /// it. Some Roland GS sounds below General MIDI's 35 to 81 are their nearest General MIDI
    /// sound (as in alphaTab).
    pub fn import_piece(midi: u8) -> (u16, bool) {
        let midi = match midi {
            27 => 42,
            28 => 60,
            other => other,
        };
        let known = gm_piece_for(midi);
        (known.unwrap_or(KIT.len()) as u16, known.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn harmonic(fret: f32) -> Harmonic {
        Harmonic {
            kind: "Natural".to_string(),
            fret,
        }
    }

    #[test]
    fn a_curve_from_any_number_of_points() {
        let of = |n: usize| {
            let points: Vec<_> = (0..n).map(|i| (i as f32, i as f32 * 10.0)).collect();
            Bend::from_points(&points).map(|b| {
                [b.origin, b.middle1, b.middle2, b.destination].map(|point| point.0 as usize)
            })
        };
        assert_eq!(of(0), None);
        assert_eq!(of(1), Some([0, 0, 0, 0]));
        assert_eq!(of(2), Some([0, 0, 1, 1]));
        assert_eq!(of(3), Some([0, 1, 1, 2]));
        assert_eq!(of(4), Some([0, 1, 2, 3]));
        assert_eq!(of(7), Some([0, 1, 5, 6]));
    }

    #[test]
    fn the_import_kit_has_a_piece_for_every_note() {
        let kit = drums::import_kit();
        let of = |midi| {
            let (index, known) = drums::import_piece(midi);
            (&*kit[usize::from(index)].name, known)
        };
        assert_eq!(of(38), ("Snare (hit)", true));
        assert_eq!(of(27), ("Hi-Hat (closed)", true));
        assert_eq!(of(28), ("Bongo High (hit)", true));
        assert_eq!(of(32), ("Other", false));
        assert_eq!(of(100), ("Other", false));
        // Key 51 is the ride's middle, not its edge (the kit tells them apart).
        assert_eq!(of(51), ("Ride (middle)", true));
        let other = kit.last().unwrap();
        assert_eq!((other.staff_line, other.midi_note), (3, 38));
    }

    #[test]
    fn a_tie_takes_what_the_note_before_has_and_keeps_its_own() {
        let before = NoteEffects {
            palm_mute: true,
            let_ring: true,
            dead: true,
            vibrato: Some(Vibrato::Wide),
            ghost: true,
            accent_flags: 1,
            hammer_pull: true,
            tapped: true,
            slide_flags: 2,
            trill: Some(3),
            harmonic: Some(harmonic(12.0)),
            dynamic: Some(Dynamic::FF),
            ..NoteEffects::default()
        };
        // Nothing of its own: the carried effects, and nothing that belongs to one attack.
        let plain = before.continued_by(&NoteEffects::default());
        assert!(plain.palm_mute && plain.let_ring && plain.dead);
        assert_eq!(plain.vibrato, Some(Vibrato::Wide));
        assert_eq!(plain.harmonic, Some(harmonic(12.0)));
        assert_eq!(plain.dynamic, Some(Dynamic::FF));
        assert!(!plain.ghost && !plain.hammer_pull && !plain.tapped);
        assert_eq!(
            (plain.accent_flags, plain.slide_flags, plain.trill),
            (0, 0, None)
        );
        // Its own settings win.
        let own = NoteEffects {
            vibrato: Some(Vibrato::Slight),
            harmonic: Some(harmonic(7.0)),
            dynamic: Some(Dynamic::PP),
            ..NoteEffects::default()
        };
        let mixed = before.continued_by(&own);
        assert_eq!(mixed.harmonic, Some(harmonic(7.0)));
        assert_eq!(mixed.dynamic, Some(Dynamic::PP));
        assert_eq!(mixed.vibrato, Some(Vibrato::Slight));
        // Each flag comes from either note.
        for pick in 0..4 {
            let flags = |on: bool, i: usize| on && pick == i;
            let a = NoteEffects {
                palm_mute: flags(true, 0),
                let_ring: flags(true, 1),
                dead: flags(true, 2),
                vibrato: flags(true, 3).then_some(Vibrato::Slight),
                ..NoteEffects::default()
            };
            let b = a.continued_by(&NoteEffects::default());
            assert_eq!(b, a.continued_by(&NoteEffects::default()));
            assert_eq!(
                (b.palm_mute, b.let_ring, b.dead, b.vibrato),
                (a.palm_mute, a.let_ring, a.dead, a.vibrato)
            );
            let c = NoteEffects::default().continued_by(&a);
            assert_eq!(
                (c.palm_mute, c.let_ring, c.dead, c.vibrato),
                (a.palm_mute, a.let_ring, a.dead, a.vibrato)
            );
        }
    }
}

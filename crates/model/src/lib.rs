// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Domain types of a score (plan §9).
//!
//! **Status: spike S0.** These are plain structs that importers fill. Spike S1 decides how
//! they map to the CRDT store and the read model, and which ID scheme replaces [`Id`]. Until
//! then nothing here is persisted, and fields are added only when an importer or a spike
//! needs them.
//!
//! Shape (simplified from plan §9):
//!
//! ```text
//! Score
//! ├─ meta, sections, tempo changes
//! ├─ master_bars        shared by all tracks: time and key signature, repeats, endings
//! └─ tracks
//!    └─ staves          a piano has two; tuning and capo are per staff
//!       └─ bars         bars[i] belongs to master_bars[i]
//!          └─ voices    up to 4
//!             └─ beats  duration, grace, dynamic; a beat without notes is a rest
//!                └─ notes   string + fret, pitch, or drum piece; tie; effects
//! ```
//!
//! Every object that can be edited has its own [`Id`]. Content that Guitar Pro stores once
//! and references from many places (identical beats and notes) is expanded into separate
//! objects with separate IDs, so editing one copy never changes another (plan §6, finding 2).

use timing::{Rational, TimeSignature};

/// Stable identity of an object in the score (plan §9, rule 1).
///
/// S0 placeholder: a counter that is unique within one score. Spike S1 replaces it with an
/// ID that is unique across replicas (likely the CRDT's own IDs).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Id(pub u64);

/// Hands out fresh [`Id`]s.
#[derive(Default, Debug)]
pub struct IdGen {
    next: u64,
}

impl IdGen {
    pub fn next_id(&mut self) -> Id {
        let id = Id(self.next);
        self.next += 1;
        id
    }

    /// How many IDs were handed out so far.
    pub fn count(&self) -> u64 {
        self.next
    }
}

#[derive(Clone, Debug, Default)]
pub struct Score {
    pub meta: Meta,
    pub master_bars: Vec<MasterBar>,
    /// Ordered by `first_bar`. A section lasts until the next one starts.
    pub sections: Vec<Section>,
    /// Ordered by position.
    pub tempo_changes: Vec<TempoChange>,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub title: String,
    pub subtitle: String,
    pub artist: String,
    pub album: String,
    pub words: String,
    pub music: String,
    pub copyright: String,
    pub tabber: String,
    pub instructions: String,
    pub notices: String,
}

/// A bar line-to-bar line slice of the song, shared by all tracks.
#[derive(Clone, Debug)]
pub struct MasterBar {
    pub id: Id,
    pub time_signature: TimeSignature,
    pub key_signature: KeySignature,
    pub repeat_start: bool,
    /// Set on the last bar of a repeated range: how many times the range is played in total.
    pub repeat_end: Option<u32>,
    /// Alternate ending: bit `n` set means "played on pass `n + 1`". 0 means no ending.
    pub alternate_endings: u32,
    /// Navigation marks (Segno, Coda, Fine) on this bar.
    pub targets: Vec<DirectionTarget>,
    /// Jumps (D.C., D.S., …) at the end of this bar.
    pub jumps: Vec<DirectionJump>,
    pub triplet_feel: TripletFeel,
    pub double_bar: bool,
    pub free_time: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct KeySignature {
    /// Positive: number of sharps; negative: number of flats.
    pub accidentals: i8,
    pub minor: bool,
}

/// A navigation mark that a jump can go to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DirectionTarget {
    Coda,
    DoubleCoda,
    Segno,
    SegnoSegno,
    Fine,
}

/// A jump instruction, e.g. "D.S. al Coda".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DirectionJump {
    DaCapo,
    DaCapoAlCoda,
    DaCapoAlDoubleCoda,
    DaCapoAlFine,
    DalSegno,
    DalSegnoAlCoda,
    DalSegnoAlDoubleCoda,
    DalSegnoAlFine,
    DalSegnoSegno,
    DalSegnoSegnoAlCoda,
    DalSegnoSegnoAlDoubleCoda,
    DalSegnoSegnoAlFine,
    DaCoda,
    DaDoubleCoda,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TripletFeel {
    #[default]
    None,
    Triplet8th,
    Triplet16th,
    Dotted8th,
    Dotted16th,
    Scottish8th,
    Scottish16th,
}

/// A named block of the song (Verse, Chorus, …): the arranger works on these (plan §2).
#[derive(Clone, Debug)]
pub struct Section {
    pub id: Id,
    /// Index into [`Score::master_bars`].
    pub first_bar: usize,
    /// Short marker such as "A"; often empty.
    pub letter: String,
    pub name: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TempoChange {
    /// Index into [`Score::master_bars`].
    pub bar: usize,
    /// Where in the bar the change happens, from the bar start, in whole notes.
    pub offset: Rational,
    /// Quarter notes per minute.
    pub quarters_per_minute: f64,
    /// Tempo as written: `beats_per_minute` beats of length `beat_unit` (e.g. 120 per dotted
    /// quarter). Playback only needs `quarters_per_minute`.
    pub beats_per_minute: f64,
    pub beat_unit: Rational,
    /// The tempo changes gradually (linearly) from here to the next tempo change.
    pub ramp_to_next: bool,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub id: Id,
    pub name: String,
    pub short_name: String,
    pub color: [u8; 3],
    pub instrument: Instrument,
    pub staves: Vec<Staff>,
}

#[derive(Clone, Debug)]
pub struct Instrument {
    pub kind: InstrumentKind,
    /// Guitar Pro's instrument type, e.g. "electricGuitar", "drumKit". Kept for display and
    /// round trips until we have our own instrument list.
    pub gp_type: String,
    /// General MIDI program (0–127).
    pub midi_program: u8,
    /// For drum kits: the pieces notes refer to by index ([`NotePitch::Drum`]).
    pub drum_pieces: Vec<DrumPiece>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InstrumentKind {
    /// Guitar, bass, …: notes are string + fret; pitch comes from tuning and capo.
    Fretted,
    /// Notes are drum pieces.
    Drums,
    /// Keyboards, synths, voices, …: notes are pitches.
    Pitched,
}

/// One playable sound of a drum kit, e.g. "Snare (side stick)".
#[derive(Clone, Debug)]
pub struct DrumPiece {
    pub name: String,
    /// Line or space on the five-line staff (Guitar Pro's numbering).
    pub staff_line: i8,
    /// General MIDI percussion note it plays.
    pub midi_note: u8,
}

#[derive(Clone, Debug)]
pub struct Staff {
    pub id: Id,
    /// MIDI pitch of each open string, **lowest string first**. Empty for instruments without
    /// strings.
    pub tuning: Vec<u8>,
    pub capo_fret: u8,
    /// One bar per master bar: `bars[i]` belongs to `Score::master_bars[i]`.
    pub bars: Vec<Bar>,
}

#[derive(Clone, Debug)]
pub struct Bar {
    pub id: Id,
    pub clef: Clef,
    /// Only voices that have content, ordered by slot.
    pub voices: Vec<Voice>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Clef {
    #[default]
    Treble,
    Bass,
    Alto,
    Tenor,
    /// Percussion clef.
    Neutral,
}

#[derive(Clone, Debug)]
pub struct Voice {
    pub id: Id,
    /// Voice number 0–3 (Guitar Pro's voices 1–4).
    pub slot: u8,
    pub beats: Vec<Beat>,
}

#[derive(Clone, Debug)]
pub struct Beat {
    pub id: Id,
    pub duration: Duration,
    /// Grace beats are played before or on the following beat and don't fill the bar.
    pub grace: Option<Grace>,
    pub dynamic: Dynamic,
    /// Empty: the beat is a rest.
    pub notes: Vec<Note>,
}

impl Beat {
    pub fn is_rest(&self) -> bool {
        self.notes.is_empty()
    }

    /// How much of the bar this beat fills: zero for grace beats.
    pub fn bar_fill(&self) -> Rational {
        if self.grace.is_some() {
            Rational::ZERO
        } else {
            self.duration.length()
        }
    }
}

/// A written duration: note value, dots and tuplet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Duration {
    pub value: NoteValue,
    pub dots: u8,
    pub tuplet: Option<Tuplet>,
}

impl Duration {
    /// Length in whole notes.
    pub fn length(self) -> Rational {
        let base = self.value.length();
        // Each dot adds half of the previous addition: 1 dot = 3/2, 2 dots = 7/4, …
        let dot_factor = Rational::new((1 << (self.dots + 1)) - 1, 1 << self.dots);
        let tuplet_factor = match self.tuplet {
            Some(t) => Rational::new(i64::from(t.normal), i64::from(t.actual)),
            None => Rational::ONE,
        };
        base * dot_factor * tuplet_factor
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoteValue {
    /// Four whole notes ("longa").
    Long,
    DoubleWhole,
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    OneHundredTwentyEighth,
    TwoHundredFiftySixth,
}

impl NoteValue {
    /// Length in whole notes.
    pub fn length(self) -> Rational {
        match self {
            NoteValue::Long => Rational::integer(4),
            NoteValue::DoubleWhole => Rational::integer(2),
            NoteValue::Whole => Rational::ONE,
            NoteValue::Half => Rational::new(1, 2),
            NoteValue::Quarter => Rational::new(1, 4),
            NoteValue::Eighth => Rational::new(1, 8),
            NoteValue::Sixteenth => Rational::new(1, 16),
            NoteValue::ThirtySecond => Rational::new(1, 32),
            NoteValue::SixtyFourth => Rational::new(1, 64),
            NoteValue::OneHundredTwentyEighth => Rational::new(1, 128),
            NoteValue::TwoHundredFiftySixth => Rational::new(1, 256),
        }
    }
}

/// `actual` notes in the time of `normal` notes: a triplet is 3 in the time of 2.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tuplet {
    pub actual: u8,
    pub normal: u8,
}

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

#[derive(Clone, Debug)]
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
    pub vibrato: bool,
    /// Articulation marks as Guitar Pro's bit flags (staccato, accent, heavy accent, tenuto,
    /// …). S0 keeps them raw; the meaning of each bit is still to be confirmed.
    pub accent_flags: u8,
    /// Hammer-on or pull-off to the next note.
    pub hammer_pull: bool,
    pub tapped: bool,
    /// Slide flags as Guitar Pro stores them (bit set: shift slide, legato slide, slide out
    /// down/up, slide in from below/above, …). S0 keeps them raw.
    pub slide_flags: u8,
    pub harmonic: Option<Harmonic>,
    pub bend: Option<Bend>,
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

impl Score {
    /// Iterates over every bar of every staff of every track.
    pub fn bars(&self) -> impl Iterator<Item = &Bar> {
        self.tracks
            .iter()
            .flat_map(|t| t.staves.iter())
            .flat_map(|s| s.bars.iter())
    }
}

impl Bar {
    pub fn beats(&self) -> impl Iterator<Item = &Beat> {
        self.voices.iter().flat_map(|v| v.beats.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn duration(value: NoteValue, dots: u8, tuplet: Option<(u8, u8)>) -> Duration {
        Duration {
            value,
            dots,
            tuplet: tuplet.map(|(actual, normal)| Tuplet { actual, normal }),
        }
    }

    #[test]
    fn duration_lengths() {
        assert_eq!(
            duration(NoteValue::Quarter, 0, None).length(),
            Rational::new(1, 4)
        );
        assert_eq!(
            duration(NoteValue::Quarter, 1, None).length(),
            Rational::new(3, 8)
        );
        assert_eq!(
            duration(NoteValue::Quarter, 2, None).length(),
            Rational::new(7, 16)
        );
        assert_eq!(
            duration(NoteValue::Eighth, 0, Some((3, 2))).length(),
            Rational::new(1, 12)
        );
        assert_eq!(
            duration(NoteValue::Sixteenth, 0, Some((5, 4))).length(),
            Rational::new(1, 20)
        );
        assert_eq!(
            duration(NoteValue::Long, 0, None).length(),
            Rational::integer(4)
        );
    }

    #[test]
    fn grace_beats_do_not_fill_the_bar() {
        let mut ids = IdGen::default();
        let mut beat = Beat {
            id: ids.next_id(),
            duration: duration(NoteValue::Eighth, 0, None),
            grace: None,
            dynamic: Dynamic::MF,
            notes: Vec::new(),
        };
        assert_eq!(beat.bar_fill(), Rational::new(1, 8));
        assert!(beat.is_rest());
        beat.grace = Some(Grace::BeforeBeat);
        assert_eq!(beat.bar_fill(), Rational::ZERO);
    }

    #[test]
    fn ids_are_unique() {
        let mut ids = IdGen::default();
        let a = ids.next_id();
        let b = ids.next_id();
        assert_ne!(a, b);
        assert_eq!(ids.count(), 2);
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Domain types of a score (plan §9).
//!
//! These are plain structs. Importers fill them, and the `document` crate keeps one `Score`
//! up to date as the **read model** of the CRDT store (plan §9, rule 6; ADR 0003): layout and
//! playback read it, edits go through the document's operations. Fields are added when an
//! importer or a feature needs them; every new field also needs its encoding in
//! `document::codec`.
//!
//! Shape (simplified from plan §9):
//!
//! ```text
//! Score
//! ├─ meta, sections, tempo changes
//! ├─ master_bars        shared by all tracks: time and key signature, repeats, endings
//! └─ tracks
//!    └─ staves          a piano has two; tuning and capo are per staff
//!       ├─ bars         bars[i] belongs to master_bars[i]
//!       │  └─ voices    up to 4
//!       │     └─ beats  duration, grace, dynamic, stroke; a beat without notes is a rest
//!       │        └─ notes   string + fret, pitch, or drum piece; tie; effects
//!       └─ regions      polymeter: own bars for a range of master bars (module `meter`)
//! ```
//!
//! Master bars, sections, tempo changes, tracks, staves, meter regions and their local bars,
//! beats and notes each have their own [`Id`]. A bar has none: it is addressed by its staff
//! and its master bar (or local bar), a voice by its bar and its slot. Content that Guitar Pro
//! stores once and references from many places (identical beats and notes) is expanded into
//! separate objects with separate IDs, so editing one copy never changes another (plan §6,
//! finding 2).

use std::fmt;

use timing::{Rational, TimeSignature};

mod meter;

pub use meter::{LocalBar, MeterRegion, RegionProblem, TimelineBar};

/// Stable identity of an object in the score (plan §9, rule 1), unique across all replicas of
/// a document.
///
/// `origin` says who created the object: 0 for an importer, otherwise the random number a
/// document draws each time it is opened (the CRDT's peer ID). `counter` counts the objects
/// that origin created. Two replicas can therefore create objects at the same time without
/// talking to each other and never produce the same ID (ADR 0003).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Id {
    pub origin: u64,
    pub counter: u32,
}

impl Id {
    /// Parses the text form written by `Display`, e.g. `"1f3a.2c"`.
    pub fn parse(text: &str) -> Option<Id> {
        let (origin, counter) = text.split_once('.')?;
        Some(Id {
            origin: u64::from_str_radix(origin, 16).ok()?,
            counter: u32::from_str_radix(counter, 16).ok()?,
        })
    }
}

/// `origin.counter` in hexadecimal. Used in the names and keys of the CRDT store.
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:x}.{:x}", self.origin, self.counter)
    }
}

/// Hands out fresh [`Id`]s for one origin. The default generator has origin 0 (importers).
#[derive(Default, Debug)]
pub struct IdGen {
    origin: u64,
    next: u32,
}

impl IdGen {
    pub fn new(origin: u64) -> IdGen {
        IdGen { origin, next: 0 }
    }

    /// # Panics
    /// After 2³² IDs from one origin (one session creating four billion objects).
    pub fn next_id(&mut self) -> Id {
        let id = Id {
            origin: self.origin,
            counter: self.next,
        };
        self.next = self.next.checked_add(1).expect("ran out of IDs");
        id
    }

    /// How many IDs were handed out so far.
    pub fn count(&self) -> u64 {
        u64::from(self.next)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Score {
    pub meta: Meta,
    pub master_bars: Vec<MasterBar>,
    /// Ordered by `first_bar`. A section lasts until the next one starts.
    pub sections: Vec<Section>,
    /// Ordered by position.
    pub tempo_changes: Vec<TempoChange>,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq, Eq)]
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
    pub id: Id,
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

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: Id,
    pub name: String,
    pub short_name: String,
    pub color: [u8; 3],
    pub instrument: Instrument,
    pub staves: Vec<Staff>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Instrument {
    pub kind: InstrumentKind,
    /// Guitar Pro's instrument type, e.g. "electricGuitar", "drumKit". Kept for display and
    /// round trips until we have our own instrument list.
    pub gp_type: String,
    /// General MIDI program (0–127).
    pub midi_program: u8,
    /// For drum kits: the pieces notes refer to by index ([`NotePitch::Drum`]).
    pub drum_pieces: Vec<DrumPiece>,
    /// The pickup the built-in guitar engine plays with; `None` leaves it to the engine
    /// (its default for a guitar or a bass). Importers take it from Guitar Pro's sound.
    pub pickup: Option<Pickup>,
    /// The sound Guitar Pro's own engine (RSE) plays the track with, as the file names it.
    pub gp_sound: GpSound,
}

/// Which pickup of an electric guitar or bass sounds. The single coils are a
/// Stratocaster-style set with its five-way switch: three single coils and the two
/// in-between settings, which sound two neighbouring pickups in parallel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pickup {
    BridgeHumbucker,
    NeckHumbucker,
    BridgeSingleCoil,
    /// Bridge and middle single coil together.
    BridgeMiddle,
    MiddleSingleCoil,
    /// Middle and neck single coil together.
    NeckMiddle,
    NeckSingleCoil,
}

impl Pickup {
    /// Every pickup setting with its name (for tools and stored documents).
    pub const ALL: [(&str, Pickup); 7] = [
        ("bridge-humbucker", Pickup::BridgeHumbucker),
        ("neck-humbucker", Pickup::NeckHumbucker),
        ("bridge-single", Pickup::BridgeSingleCoil),
        ("bridge-middle", Pickup::BridgeMiddle),
        ("middle-single", Pickup::MiddleSingleCoil),
        ("neck-middle", Pickup::NeckMiddle),
        ("neck-single", Pickup::NeckSingleCoil),
    ];
}

/// A track's sound in Guitar Pro's sound engine (RSE), kept as plain data: what the file
/// names, not what it means to us. The guitar's pickup ([`Instrument::pickup`]) and the amp
/// (whether the sound is distorted, which amp it uses) are derived from it. Empty strings
/// and lists where the file has nothing (MIDI-only tracks, files without RSE).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GpSound {
    /// The sampled instrument (sound bank patch), e.g. "Strat-Guitar", "Classic-Guitar",
    /// "Sting-Bass", "D-Steel". Guitar Pro 6 and later.
    pub soundbank: String,
    /// The sound's name: the preset in Guitar Pro 7 and 8 (e.g. "Acoustic Guitar (Steel)"),
    /// the effect chain in Guitar Pro 6, the effect preset in Guitar Pro 5 (e.g. "British
    /// Vintage - Screamer Overdrive").
    pub name: String,
    /// Where the sound sits in Guitar Pro's sound library: a path in Guitar Pro 7 and 8
    /// (e.g. "Stringed/Electric Guitars/Distortion Guitar"), the effect preset's category in
    /// Guitar Pro 5 (e.g. "Amp Tones").
    pub category: String,
    /// The pickup selector as Guitar Pro stores it, counted from the neck: 0–4 on a
    /// guitar with three pickups (neck, neck + middle, middle, middle + bridge, bridge),
    /// 0–2 on one with two (neck, both, bridge). `None` if the file doesn't say.
    pub pickup_setting: Option<u8>,
    /// The effect chain in signal order, as Guitar Pro's effect ids, e.g.
    /// "E03_OverdriveScreamer", "A06_StackBritishStack", "E30_EqGEq". The first letter is the
    /// kind: E stomp box, A amp, M studio rack effect. Parameters are not kept.
    pub effects: Vec<String>,
    /// The track's mixer fader at the start, in Guitar Pro's scale: 0.0–1.0 (about 0.8 is
    /// where a new track starts). `None` if the file doesn't say.
    pub mixer_volume: Option<f32>,
    /// The track's pan at the start: -1.0 (left) to 1.0 (right). `None` if the file doesn't
    /// say.
    pub mixer_pan: Option<f32>,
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrumPiece {
    pub name: String,
    /// Line or space on the five-line staff (Guitar Pro's numbering).
    pub staff_line: i8,
    /// General MIDI percussion note it plays.
    pub midi_note: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Staff {
    pub id: Id,
    /// MIDI pitch of each open string, **lowest string first**. Empty for instruments without
    /// strings.
    pub tuning: Vec<u8>,
    pub capo_fret: u8,
    /// One bar per master bar: `bars[i]` belongs to `Score::master_bars[i]`.
    pub bars: Vec<Bar>,
    /// Polymeter: ranges of master bars in which this staff has its own bars. Where a region
    /// applies, its local bars replace `bars` (see [`Score::staff_timeline`]).
    pub regions: Vec<MeterRegion>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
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

#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    /// Voice number 0–3 (Guitar Pro's voices 1–4).
    pub slot: u8,
    pub beats: Vec<Beat>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Beat {
    pub id: Id,
    pub duration: Duration,
    /// Grace beats are played before or on the following beat and don't fill the bar.
    pub grace: Option<Grace>,
    pub dynamic: Dynamic,
    /// A pick-stroke, strum or arpeggio mark, if the beat has one.
    pub stroke: Option<Stroke>,
    /// Marks that colour the whole beat: tremolo picking, fades, slap and pop, whammy bar.
    pub marks: BeatMarks,
    /// Empty: the beat is a rest.
    pub notes: Vec<Note>,
}

/// Marks on a beat that Guitar Pro stores per beat (or per note, but meant for the beat).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BeatMarks {
    /// Tremolo picking: the number of slashes on the stem (1 = eighths, 2 = sixteenths,
    /// 3 = thirty-seconds); 0 for none.
    pub tremolo_picking: u8,
    pub fade: Option<Fade>,
    pub slap: Option<Slap>,
    /// Whammy (tremolo) bar: a curve of the same shape as a bend; values are negative for a
    /// dip.
    pub whammy: Option<Bend>,
}

impl BeatMarks {
    pub fn is_empty(&self) -> bool {
        *self == BeatMarks::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fade {
    In,
    Out,
    VolumeSwell,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slap {
    Tap,
    Slap,
    Pop,
}

/// How the strings of a beat are struck, as marked in the score (Guitar Pro's PickStroke,
/// Brush and Arpeggio). Unmarked beats are left to the player (or the playback compiler).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stroke {
    pub direction: StrokeDirection,
    pub kind: StrokeKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StrokeDirection {
    /// From the lowest string towards the highest.
    Down,
    Up,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StrokeKind {
    /// The pick's direction only.
    Pick,
    /// A strum whose notes are spread over `length` (whole notes, from the first string to
    /// the last); zero when the score doesn't say.
    Brush { length: Rational },
    /// A rolled (arpeggiated) chord.
    Arpeggio,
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
    /// A trill: the fret (or MIDI note for pitched instruments, as the file gives it) the
    /// note alternates with.
    pub trill: Option<u8>,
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
            stroke: None,
            marks: BeatMarks::default(),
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
        // Another origin never collides, even with the same counters.
        let mut other = IdGen::new(0x1f3a);
        assert_ne!(other.next_id(), a);
    }

    #[test]
    fn id_text_form_round_trips() {
        let id = Id {
            origin: 0xfedc_ba98_7654_3210,
            counter: 0x2c,
        };
        assert_eq!(id.to_string(), "fedcba9876543210.2c");
        assert_eq!(Id::parse(&id.to_string()), Some(id));
        assert_eq!(Id::parse("0.0"), Some(IdGen::default().next_id()));
        assert_eq!(Id::parse("12"), None);
        assert_eq!(Id::parse("x.1"), None);
    }
}

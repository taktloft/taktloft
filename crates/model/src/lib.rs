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
//! ├─ meta, sections, tempo changes, automation lanes (volume, pan), stylesheet
//! ├─ master_bars        shared by all tracks: time and key signature, repeats, endings
//! └─ tracks
//!    └─ staves          a piano has two; tuning and capo are per staff
//!       ├─ bars         bars[i] belongs to master_bars[i]
//!       │  └─ voices    up to 4
//!       │     └─ beats  duration, grace, dynamic, stroke; a beat without notes is a rest
//!       │        └─ notes   string + fret, pitch, or drum piece; tie; effects
//!       ├─ regions      polymeter: own bars for a range of master bars (module `meter`)
//!       └─ chords       name and diagram; beats refer to them by ID (module `chord`)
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

mod automation;
mod chord;
mod groove;
mod lyrics;
mod meter;
mod stylesheet;

pub use automation::{
    AutomationLane, AutomationPoint, AutomationTarget, CurveShape, EXPONENTIAL_STEEPNESS,
    VOLUME_MAX_DB, VOLUME_MIN_DB, db_from_gp_fader,
};
pub use chord::{
    Chord, ChordDiagram, Finger, chord_from_notes, chord_qualities, diagram_from_notes,
    name_from_pitches,
};
pub use groove::{Groove, GrooveTemplate, SwingGrid, TemplateStep, TemplateTable};
pub use lyrics::{MAX_LYRIC_LINES, apply_lyrics_text, lyric_line, set_lyric_line, split_lyrics};
pub use meter::{LocalBar, MeterRegion, RegionProblem, TimelineBar};
pub use stylesheet::{
    Align, MAX_LINE_CHARS, MAX_MARGIN_MM, Paper, STAFF_SIZE_MM, StyleField, StyleValue, Stylesheet,
    Switch, TEXT_FIELDS, fill_in,
};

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
    /// Volume and pan lanes (module `automation`), at most one per target, ordered by ID.
    /// Lanes of tracks that don't exist are not listed.
    pub automation: Vec<AutomationLane>,
    pub tracks: Vec<Track>,
    /// What the song says about how it sounds: mixer, plugin inserts, sound choices.
    pub mixer: Mixer,
    /// How it looks on paper and which notation it shows (module `stylesheet`).
    pub stylesheet: Stylesheet,
}

/// One mixer channel: a track's, or the master's (where only `volume_db` counts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelMix {
    /// `-60` and below is silence.
    pub volume_db: f32,
    /// -1.0 (left) to 1.0 (right).
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
}

/// A hash of a blob (plugin state; later audio): SHA-256.
pub type BlobHash = [u8; 32];

/// One plugin insert on a channel's chain.
#[derive(Clone, Debug, PartialEq)]
pub struct InsertSpec {
    /// The plugin's catalog key (format, id, ...), to find it again.
    pub plugin_key: String,
    /// The plugin's name, to say which one is missing.
    pub name: String,
    pub bypass: bool,
    /// The plugin's saved state, as a blob in the file.
    pub state: Option<BlobHash>,
    /// The settings of Taktloft's built-in amp, for an insert that is the amp (plugin key
    /// `builtin:amp`): structured values, not a blob (plan §9, issue #382).
    pub amp: Option<AmpSpec>,
}

/// The settings of the built-in amp insert. Dials go from 0 to 10.
#[derive(Clone, Debug, PartialEq)]
pub struct AmpSpec {
    /// `clean`, `crunch`, `high-gain` or `bass`.
    pub preset: String,
    pub gain: f32,
    /// Output level in dB (0: the preset's level).
    pub volume_db: f32,
    pub bass: f32,
    pub middle: f32,
    pub treble: f32,
}

/// What a track plays on when the user chose it (not left to the player).
#[derive(Clone, Debug, PartialEq)]
pub struct SoundSpec {
    /// `soundfont`, `guitar` (the DI guitar; its amp is an insert), `kit` or `plugin`; songs
    /// from before #382 can also say `guitar-clean`, read as `guitar` without the amp.
    pub kind: String,
    /// The instrument plugin's catalog key (kind `plugin`).
    pub plugin_key: String,
    pub name: String,
    pub state: Option<BlobHash>,
}

/// The mixer, plugin inserts and sound choices of a song (plan §9: "Mixer ... own CRDT
/// container"). Channels are named by track ID, so a removed and restored track keeps its
/// settings. Every list is sorted by key, so two equal mixers compare equal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mixer {
    /// `None` is the master. A track without an entry starts from what the file says.
    pub channels: Vec<(Option<Id>, ChannelMix)>,
    /// `None` is the master's chain; a channel without an entry has no inserts.
    pub chains: Vec<(Option<Id>, Vec<InsertSpec>)>,
    /// Tracks that don't play on automatic.
    pub sounds: Vec<(Id, SoundSpec)>,
    /// Chains written before the built-in amp was an insert (entry version 1): their track's
    /// amp is still implied by its sound (`guitar`, `guitar-clean`, automatic) and gets
    /// migrated when the song opens (issue #382).
    pub legacy_chains: Vec<Option<Id>>,
}

impl Mixer {
    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        self.channels.is_empty() && self.chains.is_empty() && self.sounds.is_empty()
    }

    pub fn channel(&self, track: Option<Id>) -> Option<&ChannelMix> {
        self.channels
            .iter()
            .find(|(t, _)| *t == track)
            .map(|(_, c)| c)
    }

    /// Whether the channel has a chain entry of its own (an empty one counts).
    pub fn has_chain(&self, track: Option<Id>) -> bool {
        self.chains.iter().any(|(t, _)| *t == track)
    }

    pub fn chain(&self, track: Option<Id>) -> &[InsertSpec] {
        self.chains
            .iter()
            .find(|(t, _)| *t == track)
            .map_or(&[], |(_, c)| c)
    }

    pub fn sound(&self, track: Id) -> Option<&SoundSpec> {
        self.sounds
            .iter()
            .find(|(t, _)| *t == track)
            .map(|(_, s)| s)
    }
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

/// One text field of [`Meta`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetaField {
    Title,
    Subtitle,
    Artist,
    Album,
    Words,
    Music,
    Copyright,
    Tabber,
    Instructions,
    Notices,
}

impl MetaField {
    /// Every field, in the order the store lists them.
    pub const ALL: [MetaField; 10] = [
        MetaField::Title,
        MetaField::Subtitle,
        MetaField::Artist,
        MetaField::Album,
        MetaField::Words,
        MetaField::Music,
        MetaField::Copyright,
        MetaField::Tabber,
        MetaField::Instructions,
        MetaField::Notices,
    ];
}

impl Meta {
    pub fn get(&self, field: MetaField) -> &str {
        match field {
            MetaField::Title => &self.title,
            MetaField::Subtitle => &self.subtitle,
            MetaField::Artist => &self.artist,
            MetaField::Album => &self.album,
            MetaField::Words => &self.words,
            MetaField::Music => &self.music,
            MetaField::Copyright => &self.copyright,
            MetaField::Tabber => &self.tabber,
            MetaField::Instructions => &self.instructions,
            MetaField::Notices => &self.notices,
        }
    }

    pub fn set(&mut self, field: MetaField, text: String) {
        let target = match field {
            MetaField::Title => &mut self.title,
            MetaField::Subtitle => &mut self.subtitle,
            MetaField::Artist => &mut self.artist,
            MetaField::Album => &mut self.album,
            MetaField::Words => &mut self.words,
            MetaField::Music => &mut self.music,
            MetaField::Copyright => &mut self.copyright,
            MetaField::Tabber => &mut self.tabber,
            MetaField::Instructions => &mut self.instructions,
            MetaField::Notices => &mut self.notices,
        };
        *target = text;
    }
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

/// Everything about a master bar except its ID (its section and tempo changes live
/// elsewhere).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MasterBarProperties {
    pub time_signature: TimeSignature,
    pub key_signature: KeySignature,
    pub repeat_start: bool,
    pub repeat_end: Option<u32>,
    pub alternate_endings: u32,
    pub targets: Vec<DirectionTarget>,
    pub jumps: Vec<DirectionJump>,
    pub triplet_feel: TripletFeel,
    pub double_bar: bool,
    pub free_time: bool,
}

impl MasterBar {
    pub fn properties(&self) -> MasterBarProperties {
        MasterBarProperties {
            time_signature: self.time_signature,
            key_signature: self.key_signature,
            repeat_start: self.repeat_start,
            repeat_end: self.repeat_end,
            alternate_endings: self.alternate_endings,
            targets: self.targets.clone(),
            jumps: self.jumps.clone(),
            triplet_feel: self.triplet_feel,
            double_bar: self.double_bar,
            free_time: self.free_time,
        }
    }

    pub fn set_properties(&mut self, p: MasterBarProperties) {
        self.time_signature = p.time_signature;
        self.key_signature = p.key_signature;
        self.repeat_start = p.repeat_start;
        self.repeat_end = p.repeat_end;
        self.alternate_endings = p.alternate_endings;
        self.targets = p.targets;
        self.jumps = p.jumps;
        self.triplet_feel = p.triplet_feel;
        self.double_bar = p.double_bar;
        self.free_time = p.free_time;
    }

    /// A master bar with these properties.
    pub fn with_properties(id: Id, p: MasterBarProperties) -> MasterBar {
        MasterBar {
            id,
            time_signature: p.time_signature,
            key_signature: p.key_signature,
            repeat_start: p.repeat_start,
            repeat_end: p.repeat_end,
            alternate_endings: p.alternate_endings,
            targets: p.targets,
            jumps: p.jumps,
            triplet_feel: p.triplet_feel,
            double_bar: p.double_bar,
            free_time: p.free_time,
        }
    }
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
    /// Swing and groove template of the section's bars; it replaces their triplet feel in
    /// playback.
    pub groove: Option<Groove>,
}

impl Score {
    /// The section a master bar belongs to: the last one that starts at or before it.
    pub fn section_at(&self, bar: usize) -> Option<&Section> {
        let n = self.sections.partition_point(|s| s.first_bar <= bar);
        n.checked_sub(1).map(|i| &self.sections[i])
    }
}

#[derive(Clone, PartialEq, Debug)]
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
    /// Text written before the tempo mark ("Allegro", "Half time feel"); often empty.
    pub text: String,
}

/// A tempo without its place: what a tempo change says.
#[derive(Clone, Debug, PartialEq)]
pub struct Tempo {
    pub quarters_per_minute: f64,
    pub beats_per_minute: f64,
    pub beat_unit: Rational,
    pub ramp_to_next: bool,
    pub text: String,
}

impl TempoChange {
    pub fn tempo(&self) -> Tempo {
        Tempo {
            quarters_per_minute: self.quarters_per_minute,
            beats_per_minute: self.beats_per_minute,
            beat_unit: self.beat_unit,
            ramp_to_next: self.ramp_to_next,
            text: self.text.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: Id,
    pub name: String,
    pub short_name: String,
    pub color: [u8; 3],
    pub instrument: Instrument,
    pub staves: Vec<Staff>,
    /// The drum grid's lane setup: its lanes in the order the user set (issue #317) and the
    /// groups shown collapsed (issue #338); `None`: not set, the grid shows the standard kit
    /// and every sound in use. Empty for tracks that aren't drums.
    pub drum_lanes: Option<DrumLanes>,
    /// Which notation the track shows (issue #141).
    pub notation: Notation,
}

/// Which notation a track shows: standard notation (five lines), tab, or both (Guitar Pro's
/// per-track choice, issue #141). Only fretted tracks have tab; the others always show
/// standard notation (or drum notation). A track shows at least one of them: with neither
/// set, it shows standard notation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Notation {
    pub standard: bool,
    pub tab: bool,
}

impl Default for Notation {
    /// Standard notation above the tab, Guitar Pro's default.
    fn default() -> Notation {
        Notation {
            standard: true,
            tab: true,
        }
    }
}

impl Notation {
    pub const TAB_ONLY: Notation = Notation {
        standard: false,
        tab: true,
    };
    pub const STANDARD_ONLY: Notation = Notation {
        standard: true,
        tab: false,
    };

    /// What a staff shows, given whether it has tab at all (a fretted instrument with
    /// strings): `(standard notation, tab)`, at least one of them true.
    pub fn shown(self, fretted: bool) -> (bool, bool) {
        if !fretted {
            return (true, false);
        }
        (self.standard || !self.tab, self.tab)
    }
}

/// The drum grid's lane setup of a track (issues #317, #338).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrumLanes {
    /// The lanes, top to bottom. The groups stand in the order of their first lane.
    pub lanes: Vec<DrumLane>,
    /// The groups shown collapsed, each once.
    pub collapsed: Vec<DrumGroup>,
}

impl DrumLanes {
    /// Lanes without collapsed groups (a setup saved before issue #338).
    pub fn of(lanes: Vec<DrumLane>) -> Self {
        DrumLanes {
            lanes,
            collapsed: Vec::new(),
        }
    }
}

/// The group of the drum grid a sound belongs to: its drum or cymbal (issue #338).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DrumGroup {
    Crash,
    China,
    Splash,
    Ride,
    HiHat,
    Toms,
    Snare,
    Kick,
    /// Sounds without a drum or cymbal of the set.
    Percussion,
}

impl DrumGroup {
    /// Every group, in the order of a drum set top to bottom (#311): the default order.
    pub const ALL: [DrumGroup; 9] = [
        DrumGroup::Crash,
        DrumGroup::China,
        DrumGroup::Splash,
        DrumGroup::Ride,
        DrumGroup::HiHat,
        DrumGroup::Toms,
        DrumGroup::Snare,
        DrumGroup::Kick,
        DrumGroup::Percussion,
    ];

    /// The group's name in the API and the stored code (stable).
    pub fn name(self) -> &'static str {
        match self {
            DrumGroup::Crash => "crash",
            DrumGroup::China => "china",
            DrumGroup::Splash => "splash",
            DrumGroup::Ride => "ride",
            DrumGroup::HiHat => "hiHat",
            DrumGroup::Toms => "toms",
            DrumGroup::Snare => "snare",
            DrumGroup::Kick => "kick",
            DrumGroup::Percussion => "percussion",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.name() == name)
    }

    /// The group of a sound: by its General MIDI note, else by the drum or cymbal its name
    /// mentions (a Guitar Pro kit has pieces on other notes, e.g. a choked crash), else
    /// percussion.
    pub fn of(midi: u8, name: &str) -> Self {
        match midi {
            35 | 36 => return DrumGroup::Kick,
            37 | 38 | 40 => return DrumGroup::Snare,
            41 | 43 | 45 | 47 | 48 | 50 => return DrumGroup::Toms,
            42 | 44 | 46 => return DrumGroup::HiHat,
            49 | 57 => return DrumGroup::Crash,
            52 => return DrumGroup::China,
            55 => return DrumGroup::Splash,
            51 | 53 | 59 => return DrumGroup::Ride,
            _ => {}
        }
        let name = name.to_lowercase();
        let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
        let has = |word: &str| words.contains(&word);
        if has("china") {
            DrumGroup::China
        } else if has("splash") {
            DrumGroup::Splash
        } else if has("crash") {
            DrumGroup::Crash
        } else if has("ride") {
            DrumGroup::Ride
        } else if name.contains("hi-hat") || has("hihat") {
            DrumGroup::HiHat
        } else if has("tom") {
            DrumGroup::Toms
        } else if has("snare") || has("rimshot") {
            DrumGroup::Snare
        } else if has("kick") {
            DrumGroup::Kick
        } else {
            DrumGroup::Percussion
        }
    }
}

/// A lane of the drum grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DrumLane {
    /// A piece of the track's kit (an index into [`Instrument::drum_pieces`]).
    Piece(u16),
    /// A sound of the General MIDI kit (its note) that the track's kit doesn't have yet.
    Sound(u8),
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
    /// The chords beats of this staff can refer to, ordered by ID.
    pub chords: Vec<Chord>,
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
    /// Marks that colour the whole beat: tremolo picking, fades, slap and pop, whammy bar,
    /// hairpins.
    pub marks: BeatMarks,
    /// The chord written above the beat: an entry of [`Staff::chords`]. A reference to a
    /// chord that isn't there (removed by someone else meanwhile) shows nothing.
    pub chord: Option<Id>,
    /// The lyrics sung on the beat: one syllable per lyric line (the index is the line), empty
    /// for no syllable on that line; at most [`MAX_LYRIC_LINES`] lines. A syllable ending in `-`
    /// continues its word on the next sung beat; `_` alone extends the previous syllable.
    pub lyrics: Vec<String>,
    /// Empty: the beat is a rest.
    pub notes: Vec<Note>,
}

/// Everything about a beat except its ID and notes.
#[derive(Clone, Debug, PartialEq)]
pub struct BeatProperties {
    pub duration: Duration,
    pub grace: Option<Grace>,
    pub dynamic: Dynamic,
    pub stroke: Option<Stroke>,
    pub marks: BeatMarks,
    pub chord: Option<Id>,
    pub lyrics: Vec<String>,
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
    /// A crescendo or decrescendo hairpin over the beat. Consecutive beats of a voice with the
    /// same hairpin form one, which leads to the dynamic of the beat after them.
    pub hairpin: Option<Hairpin>,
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

/// Guitar Pro's crescendo and decrescendo hairpins (`<Hairpin>` of a beat).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hairpin {
    /// Louder.
    Crescendo,
    /// Softer.
    Decrescendo,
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
    pub fn properties(&self) -> BeatProperties {
        BeatProperties {
            duration: self.duration,
            grace: self.grace,
            dynamic: self.dynamic,
            stroke: self.stroke,
            marks: self.marks.clone(),
            chord: self.chord,
            lyrics: self.lyrics.clone(),
        }
    }

    pub fn set_properties(&mut self, p: BeatProperties) {
        self.duration = p.duration;
        self.grace = p.grace;
        self.dynamic = p.dynamic;
        self.stroke = p.stroke;
        self.marks = p.marks;
        self.chord = p.chord;
        self.lyrics = p.lyrics;
    }

    /// A rest with these properties.
    pub fn rest(id: Id, p: BeatProperties) -> Beat {
        Beat {
            id,
            duration: p.duration,
            grace: p.grace,
            dynamic: p.dynamic,
            stroke: p.stroke,
            marks: p.marks,
            chord: p.chord,
            lyrics: p.lyrics,
            notes: Vec::new(),
        }
    }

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

impl Duration {
    /// Writes `length` (whole notes) as a sum of durations, longest first: greedy over the
    /// note values from long to short, with at most one dot each. `None` if it can't be
    /// written exactly (a seventh, for example). The tuplet, if any, is given to every part.
    pub fn decompose(length: Rational, tuplet: Option<Tuplet>) -> Option<Vec<Duration>> {
        const VALUES: [NoteValue; 11] = [
            NoteValue::Long,
            NoteValue::DoubleWhole,
            NoteValue::Whole,
            NoteValue::Half,
            NoteValue::Quarter,
            NoteValue::Eighth,
            NoteValue::Sixteenth,
            NoteValue::ThirtySecond,
            NoteValue::SixtyFourth,
            NoteValue::OneHundredTwentyEighth,
            NoteValue::TwoHundredFiftySixth,
        ];
        if length <= Rational::ZERO {
            return None;
        }
        let mut rest = length;
        let mut parts = Vec::new();
        while !rest.is_zero() {
            let mut found = None;
            for value in VALUES {
                for dots in [1u8, 0] {
                    let candidate = Duration {
                        value,
                        dots,
                        tuplet,
                    };
                    if candidate.length() <= rest {
                        found = Some(candidate);
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            let part = found?;
            rest = rest - part.length();
            parts.push(part);
            if parts.len() > 64 {
                return None;
            }
        }
        Some(parts)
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
    /// Per-hit loudness (the drum grid's velocity); `None`: the beat's dynamic.
    pub dynamic: Option<Dynamic>,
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
    fn decomposes_lengths_into_durations() {
        let d = |value, dots| Duration {
            value,
            dots,
            tuplet: None,
        };
        assert_eq!(
            Duration::decompose(Rational::new(3, 8), None),
            Some(vec![d(NoteValue::Quarter, 1)])
        );
        assert_eq!(
            Duration::decompose(Rational::new(5, 16), None),
            Some(vec![d(NoteValue::Quarter, 0), d(NoteValue::Sixteenth, 0)])
        );
        let triplet = Some(Tuplet {
            actual: 3,
            normal: 2,
        });
        assert_eq!(
            Duration::decompose(Rational::new(1, 12), triplet),
            Some(vec![Duration {
                value: NoteValue::Eighth,
                dots: 0,
                tuplet: triplet
            }])
        );
        assert_eq!(Duration::decompose(Rational::new(1, 7), None), None);
        assert_eq!(Duration::decompose(Rational::ZERO, None), None);
        // A whole note and a half.
        assert_eq!(
            Duration::decompose(Rational::new(3, 2), None),
            Some(vec![d(NoteValue::Whole, 1)])
        );
    }

    #[test]
    fn meta_fields_are_read_and_written() {
        let mut meta = Meta::default();
        for (index, field) in MetaField::ALL.into_iter().enumerate() {
            meta.set(field, format!("text {index}"));
        }
        for (index, field) in MetaField::ALL.into_iter().enumerate() {
            assert_eq!(meta.get(field), format!("text {index}"));
        }
        assert_eq!(meta.title, "text 0");
        assert_eq!(meta.notices, "text 9");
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
            chord: None,
            lyrics: Vec::new(),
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

#[cfg(test)]
mod drum_group_tests {
    use super::DrumGroup;

    #[test]
    fn a_sound_belongs_to_its_drum_or_cymbal() {
        assert_eq!(DrumGroup::of(35, "Kick (hit)"), DrumGroup::Kick);
        assert_eq!(DrumGroup::of(53, "Ride (bell)"), DrumGroup::Ride);
        assert_eq!(DrumGroup::of(39, "Hand Clap (hit)"), DrumGroup::Percussion);
        // Guitar Pro pieces on notes outside the General MIDI kit, by their names.
        assert_eq!(DrumGroup::of(93, "Ride (choke)"), DrumGroup::Ride);
        assert_eq!(DrumGroup::of(94, "Crash medium (choke)"), DrumGroup::Crash);
        assert_eq!(DrumGroup::of(91, "Snare (rim shot)"), DrumGroup::Snare);
        assert_eq!(DrumGroup::of(92, "Hi-Hat (half)"), DrumGroup::HiHat);
        assert_eq!(DrumGroup::of(95, "Splash (choke)"), DrumGroup::Splash);
        assert_eq!(DrumGroup::of(96, "China (choke)"), DrumGroup::China);
        assert_eq!(DrumGroup::of(97, "Cymbal"), DrumGroup::Percussion);
        for group in DrumGroup::ALL {
            assert_eq!(DrumGroup::from_name(group.name()), Some(group));
        }
    }
}

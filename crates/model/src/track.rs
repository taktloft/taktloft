// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tracks, their instruments, notation settings and drum lanes.

use crate::{Id, Staff};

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
    /// How much the track's player varies the notes from the page (#606).
    pub humanize: Humanize,
}

/// How much a track's player humanizes, in percent: 0 is machine-exact, 100 the loosest. A
/// track that doesn't say gets [`Humanize::DEFAULT`], half. What it varies depends on the
/// instrument (`guitar::hand` for the guitar engine, `playback::humanize` for the rest).
///
/// A track in Adrian mode (#713) goes up to [`Humanize::ADRIAN_MAX`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Humanize {
    percent: u16,
    adrian: bool,
}

impl Humanize {
    /// The most percent without Adrian mode.
    pub const MAX: u16 = 100;
    /// The most percent in Adrian mode.
    pub const ADRIAN_MAX: u16 = 300;
    pub const FULL: Humanize = Humanize::new(Humanize::MAX);
    pub const NONE: Humanize = Humanize::new(0);
    /// What a track gets that doesn't say (#606).
    pub const DEFAULT: Humanize = Humanize::new(50);

    /// The amount in percent, not in Adrian mode; above [`Humanize::MAX`] counts as that.
    pub const fn new(percent: u16) -> Humanize {
        Humanize {
            percent: if percent > Humanize::MAX {
                Humanize::MAX
            } else {
                percent
            },
            adrian: false,
        }
    }

    /// The same amount with Adrian mode on or off; off, it is at most [`Humanize::MAX`].
    pub fn with_adrian(self, adrian: bool) -> Humanize {
        Humanize { adrian, ..self }.with_percent(self.percent)
    }

    /// Another amount, at most what the mode allows.
    pub fn with_percent(self, percent: u16) -> Humanize {
        Humanize {
            percent: percent.min(self.max()),
            ..self
        }
    }

    pub fn is_adrian(self) -> bool {
        self.adrian
    }

    /// The most percent this track can have.
    pub fn max(self) -> u16 {
        if self.adrian {
            Humanize::ADRIAN_MAX
        } else {
            Humanize::MAX
        }
    }

    pub fn percent(self) -> u16 {
        self.percent
    }

    /// The amount from 0 to 1, in Adrian mode up to 3.
    pub fn amount(self) -> f64 {
        f64::from(self.percent) / 100.0
    }
}

impl Default for Humanize {
    fn default() -> Humanize {
        Humanize::DEFAULT
    }
}

/// Which notation a track shows: standard notation (five lines; a drum track's drum
/// notation), tab, slashes (the rhythm alone, #176), or several of them (Guitar Pro's
/// per-track choice, issue #141). Only fretted tracks have tab. A track shows at least one of
/// them: with none set, it shows standard notation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Notation {
    pub standard: bool,
    pub tab: bool,
    /// A staff above the others with a slash for each beat of the first voice.
    pub slash: bool,
}

impl Default for Notation {
    /// Standard notation above the tab, Guitar Pro's default.
    fn default() -> Notation {
        Notation {
            standard: true,
            tab: true,
            slash: false,
        }
    }
}

impl Notation {
    pub const TAB_ONLY: Notation = Notation {
        standard: false,
        tab: true,
        slash: false,
    };
    pub const STANDARD_ONLY: Notation = Notation {
        standard: true,
        tab: false,
        slash: false,
    };

    /// What a staff shows, given whether it has tab at all (a fretted instrument with
    /// strings): at least one of them.
    pub fn shown(self, fretted: bool) -> Notation {
        let tab = self.tab && fretted;
        Notation {
            standard: self.standard || !(tab || self.slash),
            tab,
            slash: self.slash,
        }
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
    /// Which SoundFont preset plays the track besides its program (#487). On a melodic track
    /// the bank of [`Instrument::midi_program`]: 0 is the General MIDI set, other banks hold
    /// variations of the same program (e.g. Mellow Grand Piano, 8:0). On a drum track the kit:
    /// the program in bank 128 (0 is Standard, 32 Jazz, 40 Brush). Guitar Pro imports and
    /// songs saved before it have 0.
    pub midi_bank: u8,
    /// For drum kits: the pieces notes refer to by index ([`NotePitch::Drum`]).
    pub drum_pieces: Vec<DrumPiece>,
    /// The pickup the built-in guitar engine plays with; `None` leaves it to the engine
    /// (its default for a guitar or a bass). Importers take it from Guitar Pro's sound.
    pub pickup: Option<Pickup>,
    /// The sound Guitar Pro's own engine (RSE) plays the track with, as the file names it.
    pub gp_sound: GpSound,
}

impl Instrument {
    /// Whether its standard notation is written an octave above the sound, with an "8" under
    /// the clef: guitars and basses, by General MIDI program (24–39) or Guitar Pro's type.
    /// Every other instrument with strings (a piano or a violin with tab, #553) is written as
    /// it sounds.
    pub fn written_octave_up(&self) -> bool {
        self.kind == InstrumentKind::Fretted && self.is_guitar_or_bass()
    }

    /// Whether it can have a sustain pedal and fingers 1 to 5 (#238): pianos, and every other
    /// instrument that is neither a guitar, a bass nor drums. Its notes may be frets of a tab
    /// (#553).
    pub fn has_pedal(&self) -> bool {
        self.kind != InstrumentKind::Drums && !self.is_guitar_or_bass()
    }

    fn is_guitar_or_bass(&self) -> bool {
        let gp_type = self.gp_type.to_ascii_lowercase();
        (24..=39).contains(&self.midi_program)
            || gp_type.contains("guitar")
            || gp_type.contains("bass")
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn humanize_is_half_unless_set() {
        assert_eq!(Humanize::default(), Humanize::DEFAULT);
        assert_eq!(Humanize::DEFAULT.percent(), 50);
        assert_eq!(Humanize::new(250).percent(), 100);
        assert_eq!(Humanize::new(40).amount(), 0.4);
        let adrian = Humanize::new(100).with_adrian(true);
        assert!(adrian.is_adrian() && !Humanize::DEFAULT.is_adrian());
        assert_eq!(adrian.percent(), 100);
        assert_eq!(adrian.with_percent(300).amount(), 3.0);
        assert_eq!(adrian.with_percent(400).percent(), 300);
        assert_eq!(adrian.with_percent(250).with_adrian(false), Humanize::FULL);
        assert_eq!(
            adrian.with_percent(40).with_adrian(false),
            Humanize::new(40)
        );
    }

    #[test]
    fn a_track_shows_what_is_chosen_and_never_nothing() {
        for bits in 0..8 {
            let chosen = Notation {
                standard: bits & 1 != 0,
                tab: bits & 2 != 0,
                slash: bits & 4 != 0,
            };
            // With strings, only a track with nothing chosen gets something more.
            let expected = if bits == 0 {
                Notation::STANDARD_ONLY
            } else {
                chosen
            };
            assert_eq!(chosen.shown(true), expected);
            // Without, the tab doesn't count.
            let without = Notation {
                tab: false,
                ..chosen
            };
            assert_eq!(chosen.shown(false), without.shown(true));
        }
    }

    #[test]
    fn everything_but_guitars_basses_and_drums_has_a_pedal() {
        let has = |kind, midi_program, gp_type: &str| {
            let instrument = Instrument {
                kind,
                gp_type: gp_type.to_string(),
                midi_program,
                midi_bank: 0,
                drum_pieces: Vec::new(),
                pickup: None,
                gp_sound: GpSound::default(),
            };
            instrument.has_pedal()
        };
        // A piano has one with and without a tab; the program or the type tells a guitar.
        for kind in [InstrumentKind::Pitched, InstrumentKind::Fretted] {
            assert!(has(kind, 0, "acousticPiano"));
            assert_eq!(
                [23, 24, 39, 40].map(|p| has(kind, p, "")),
                [true, false, false, true]
            );
            assert!(!has(kind, 0, "electricGuitar") && !has(kind, 0, "acousticBass"));
        }
        assert!(!has(InstrumentKind::Drums, 0, ""));
    }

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

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The General MIDI instrument catalogue (issue #483, part of #481): one [`Entry`] for each of
//! the 128 GM programs and one for the drum kit (GM percussion, channel 10), each with what a
//! new track of it looks like: its kind, its staves with their clefs and, for guitars and
//! basses, the tuning.
//!
//! A static table of ids plus rules by program; the entries hold no display names: the UI
//! words them from its message catalog, with the keys [`Entry::message_key`] and
//! [`Family::message_key`] (a test of the engine checks that the catalog has them all). What
//! the sound crates make of an entry (whether the Taktloft DI plays it and with which amp
//! preset) is decided there, from the track an entry makes: `player::instruments`.
//!
//! Layout of the staves (the choices behind the rules are in issues #483 and #553):
//!
//! - every instrument but the drum kit has strings and tab, like in Guitar Pro, so that its
//!   notes can be entered as frets (#553; entry by pitch on a staff without tab is #552);
//! - guitars (24–31): six strings in standard tuning, treble clef;
//! - basses (32–39): four strings in standard tuning, bass clef;
//! - the bowed strings, the fiddle and the banjo: their own strings and tuning;
//! - keyboards played with two hands (pianos 0–7, organs 16–20, harp 46): a grand staff, the
//!   upper staff on guitar strings, the lower one on bass strings;
//! - low instruments (timpani, trombone, tuba, baritone saxophone, bassoon): one staff with
//!   the bass clef, on bass strings;
//! - everything else (the sitar, shamisen and koto included): one staff with the treble clef,
//!   on guitar strings.
//!
//! Strings don't make an instrument a guitar: what plays it (the Taktloft DI or the
//! SoundFont) follows its program, not its strings (`player::sounds`).
//!
//! Notes are written as they sound: transposing instruments (#212) come later.

use crate::drums::gm_kit;
use crate::{Clef, GpSound, Instrument, InstrumentKind};

/// Colours new tracks cycle through.
pub const TRACK_COLORS: [[u8; 3]; 6] = [
    [0xd9, 0x6c, 0x2f],
    [0x3a, 0x8f, 0xb7],
    [0x6a, 0xa8, 0x4f],
    [0xb0, 0x5f, 0xb8],
    [0xc9, 0xa2, 0x27],
    [0xc2, 0x4d, 0x4d],
];

/// The id of the drum kit entry (GM percussion).
pub const DRUM_KIT: &str = "drum-kit";

/// The ids of the 128 General MIDI programs, indexed by program.
const IDS: [&str; 128] = [
    // Piano
    "acoustic-grand-piano",
    "bright-acoustic-piano",
    "electric-grand-piano",
    "honky-tonk-piano",
    "electric-piano-1",
    "electric-piano-2",
    "harpsichord",
    "clavinet",
    // Chromatic percussion
    "celesta",
    "glockenspiel",
    "music-box",
    "vibraphone",
    "marimba",
    "xylophone",
    "tubular-bells",
    "dulcimer",
    // Organ
    "drawbar-organ",
    "percussive-organ",
    "rock-organ",
    "church-organ",
    "reed-organ",
    "accordion",
    "harmonica",
    "tango-accordion",
    // Guitar
    "nylon-guitar",
    "steel-guitar",
    "jazz-guitar",
    "clean-guitar",
    "muted-guitar",
    "overdriven-guitar",
    "distortion-guitar",
    "guitar-harmonics",
    // Bass
    "acoustic-bass",
    "finger-bass",
    "pick-bass",
    "fretless-bass",
    "slap-bass-1",
    "slap-bass-2",
    "synth-bass-1",
    "synth-bass-2",
    // Strings
    "violin",
    "viola",
    "cello",
    "contrabass",
    "tremolo-strings",
    "pizzicato-strings",
    "orchestral-harp",
    "timpani",
    // Ensemble
    "string-ensemble-1",
    "string-ensemble-2",
    "synth-strings-1",
    "synth-strings-2",
    "choir-aahs",
    "voice-oohs",
    "synth-voice",
    "orchestra-hit",
    // Brass
    "trumpet",
    "trombone",
    "tuba",
    "muted-trumpet",
    "french-horn",
    "brass-section",
    "synth-brass-1",
    "synth-brass-2",
    // Reed
    "soprano-sax",
    "alto-sax",
    "tenor-sax",
    "baritone-sax",
    "oboe",
    "english-horn",
    "bassoon",
    "clarinet",
    // Pipe
    "piccolo",
    "flute",
    "recorder",
    "pan-flute",
    "blown-bottle",
    "shakuhachi",
    "whistle",
    "ocarina",
    // Synth lead
    "lead-1-square",
    "lead-2-sawtooth",
    "lead-3-calliope",
    "lead-4-chiff",
    "lead-5-charang",
    "lead-6-voice",
    "lead-7-fifths",
    "lead-8-bass-and-lead",
    // Synth pad
    "pad-1-new-age",
    "pad-2-warm",
    "pad-3-polysynth",
    "pad-4-choir",
    "pad-5-bowed",
    "pad-6-metallic",
    "pad-7-halo",
    "pad-8-sweep",
    // Synth effects
    "fx-1-rain",
    "fx-2-soundtrack",
    "fx-3-crystal",
    "fx-4-atmosphere",
    "fx-5-brightness",
    "fx-6-goblins",
    "fx-7-echoes",
    "fx-8-sci-fi",
    // Ethnic
    "sitar",
    "banjo",
    "shamisen",
    "koto",
    "kalimba",
    "bagpipe",
    "fiddle",
    "shanai",
    // Percussive
    "tinkle-bell",
    "agogo",
    "steel-drums",
    "woodblock",
    "taiko-drum",
    "melodic-tom",
    "synth-drum",
    "reverse-cymbal",
    // Sound effects
    "guitar-fret-noise",
    "breath-noise",
    "seashore",
    "bird-tweet",
    "telephone-ring",
    "helicopter",
    "applause",
    "gunshot",
];

/// The General MIDI families (eight programs each, in order) and the drums.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Piano,
    ChromaticPercussion,
    Organ,
    Guitar,
    Bass,
    Strings,
    Ensemble,
    Brass,
    Reed,
    Pipe,
    SynthLead,
    SynthPad,
    SynthEffects,
    Ethnic,
    Percussive,
    SoundEffects,
    /// Not a General MIDI family: the drum kit.
    Drums,
}

impl Family {
    /// Every family: the 16 of General MIDI in program order, then the drums.
    pub const ALL: [Family; 17] = [
        Family::Piano,
        Family::ChromaticPercussion,
        Family::Organ,
        Family::Guitar,
        Family::Bass,
        Family::Strings,
        Family::Ensemble,
        Family::Brass,
        Family::Reed,
        Family::Pipe,
        Family::SynthLead,
        Family::SynthPad,
        Family::SynthEffects,
        Family::Ethnic,
        Family::Percussive,
        Family::SoundEffects,
        Family::Drums,
    ];

    /// The family's stable id.
    pub fn id(self) -> &'static str {
        match self {
            Family::Piano => "piano",
            Family::ChromaticPercussion => "chromatic-percussion",
            Family::Organ => "organ",
            Family::Guitar => "guitar",
            Family::Bass => "bass",
            Family::Strings => "strings",
            Family::Ensemble => "ensemble",
            Family::Brass => "brass",
            Family::Reed => "reed",
            Family::Pipe => "pipe",
            Family::SynthLead => "synth-lead",
            Family::SynthPad => "synth-pad",
            Family::SynthEffects => "synth-effects",
            Family::Ethnic => "ethnic",
            Family::Percussive => "percussive",
            Family::SoundEffects => "sound-effects",
            Family::Drums => "drums",
        }
    }

    /// The family with this id.
    pub fn from_id(id: &str) -> Option<Family> {
        Family::ALL.into_iter().find(|f| f.id() == id)
    }

    /// The key of the family's name in the UI's message catalog (`gmFamilyPiano`).
    pub fn message_key(self) -> String {
        format!("gmFamily{}", pascal(self.id()))
    }
}

/// One staff of a new track: its clef, and the tuning of a fretted staff (lowest string first).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaffSetup {
    pub clef: Clef,
    /// MIDI pitch of each open string, lowest first; empty for a staff without strings.
    pub tuning: &'static [u8],
}

/// E2 A2 D3 G3 B3 E4: the strings of a guitar, and of most instruments (#553).
pub const GUITAR: [u8; 6] = [40, 45, 50, 55, 59, 64];
/// E1 A1 D2 G2: the strings of a bass, a contrabass and the low instruments.
pub const BASS: [u8; 4] = [28, 33, 38, 43];
/// G3 D4 A4 E5.
const VIOLIN: [u8; 4] = [55, 62, 69, 76];
/// C3 G3 D4 A4.
const VIOLA: [u8; 4] = [48, 55, 62, 69];
/// C2 G2 D3 A3.
const CELLO: [u8; 4] = [36, 43, 50, 57];
/// Open G, as Guitar Pro has it: the short fifth string (g4) first, then D3 G3 B3 D4.
const BANJO: [u8; 5] = [67, 50, 55, 59, 62];

const fn staff(clef: Clef, tuning: &'static [u8]) -> StaffSetup {
    StaffSetup { clef, tuning }
}

const TREBLE: [StaffSetup; 1] = [staff(Clef::Treble, &GUITAR)];
const LOW: [StaffSetup; 1] = [staff(Clef::Bass, &BASS)];
const GRAND: [StaffSetup; 2] = [staff(Clef::Treble, &GUITAR), staff(Clef::Bass, &BASS)];
const GUITAR_STAFF: [StaffSetup; 1] = [staff(Clef::Treble, &GUITAR)];
const BASS_STAFF: [StaffSetup; 1] = [staff(Clef::Bass, &BASS)];
const VIOLIN_STAFF: [StaffSetup; 1] = [staff(Clef::Treble, &VIOLIN)];
const VIOLA_STAFF: [StaffSetup; 1] = [staff(Clef::Treble, &VIOLA)];
const CELLO_STAFF: [StaffSetup; 1] = [staff(Clef::Bass, &CELLO)];
const BANJO_STAFF: [StaffSetup; 1] = [staff(Clef::Treble, &BANJO)];
const DRUM_STAFF: [StaffSetup; 1] = [staff(Clef::Neutral, &[])];

/// One instrument a new track can have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The stable id (`acoustic-grand-piano`, `overdriven-guitar`, [`DRUM_KIT`]).
    pub id: &'static str,
    pub family: Family,
    /// The General MIDI program, 0–127; 0 for the drum kit, which plays on channel 10.
    pub program: u8,
}

impl Entry {
    fn of_program(program: u8) -> Entry {
        Entry {
            id: IDS[usize::from(program)],
            family: Family::ALL[usize::from(program / 8)],
            program,
        }
    }

    /// The drum kit.
    pub fn drum_kit() -> Entry {
        Entry {
            id: DRUM_KIT,
            family: Family::Drums,
            program: 0,
        }
    }

    pub fn is_drum_kit(self) -> bool {
        self.family == Family::Drums
    }

    /// What its notes are: drum pieces, or string and fret (every other instrument, #553).
    pub fn kind(self) -> InstrumentKind {
        if self.is_drum_kit() {
            InstrumentKind::Drums
        } else {
            InstrumentKind::Fretted
        }
    }

    /// The staves of a new track, top to bottom.
    pub fn staves(self) -> &'static [StaffSetup] {
        match self.program {
            _ if self.is_drum_kit() => &DRUM_STAFF,
            24..=31 => &GUITAR_STAFF,
            32..=39 => &BASS_STAFF,
            // Violin and fiddle, viola, cello, contrabass, banjo.
            40 | 110 => &VIOLIN_STAFF,
            41 => &VIOLA_STAFF,
            42 => &CELLO_STAFF,
            43 => &BASS_STAFF,
            105 => &BANJO_STAFF,
            // Pianos, organs (not the accordions and the harmonica) and the harp.
            0..=7 | 16..=20 | 46 => &GRAND,
            // Timpani, trombone, tuba, baritone saxophone, bassoon.
            47 | 57 | 58 | 67 | 70 => &LOW,
            _ => &TREBLE,
        }
    }

    /// Guitar Pro's name for the instrument type (`Instrument::gp_type`, kept for display):
    /// what the guitar engine tells guitars from basses and nylon strings by, else the family.
    pub fn gp_type(self) -> &'static str {
        match self.program {
            _ if self.is_drum_kit() => "drumKit",
            24 => "classicalGuitar",
            25 => "acousticGuitar",
            26..=31 => "electricGuitar",
            32 => "acousticBass",
            33..=37 => "electricBass",
            38 | 39 => "synthBass",
            _ => match self.family {
                Family::Piano => "piano",
                Family::Organ => "organ",
                Family::Strings => "strings",
                Family::Ensemble => "ensemble",
                Family::Brass => "brass",
                Family::Reed | Family::Pipe => "woodwind",
                Family::SynthLead | Family::SynthPad | Family::SynthEffects => "synth",
                Family::ChromaticPercussion | Family::Percussive => "percussion",
                Family::Ethnic => "ethnic",
                Family::SoundEffects => "effects",
                Family::Guitar | Family::Bass | Family::Drums => "other",
            },
        }
    }

    /// The instrument of a new track of this entry.
    pub fn instrument(self) -> Instrument {
        Instrument {
            kind: self.kind(),
            gp_type: self.gp_type().to_string(),
            midi_program: self.program,
            // The SoundFont's bank 0 (or its Standard kit); variations and other kits are
            // chosen in the Track tab (#487).
            midi_bank: 0,
            drum_pieces: if self.is_drum_kit() {
                gm_kit()
            } else {
                Vec::new()
            },
            pickup: None,
            gp_sound: GpSound::default(),
        }
    }

    /// The key of the entry's name in the UI's message catalog (`gmAcousticGrandPiano`).
    pub fn message_key(self) -> String {
        format!("gm{}", pascal(self.id))
    }

    /// The key of the entry's default short name in the UI's message catalog
    /// (`gmShortAcousticGrandPiano`, "Pno."): what a new track of it is abbreviated to beside
    /// the staves after the first system (#573).
    pub fn short_message_key(self) -> String {
        format!("gmShort{}", pascal(self.id))
    }
}

/// `"lead-1-square"` as `"Lead1Square"`.
fn pascal(id: &str) -> String {
    id.split('-')
        .flat_map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_ascii_uppercase())
                .into_iter()
                .chain(chars)
        })
        .collect()
}

/// Every entry: the 128 programs in order, then the drum kit.
pub fn entries() -> impl Iterator<Item = Entry> {
    (0..=127u8)
        .map(Entry::of_program)
        .chain([Entry::drum_kit()])
}

/// The entry with `id`.
pub fn find(id: &str) -> Option<Entry> {
    if id == DRUM_KIT {
        return Some(Entry::drum_kit());
    }
    IDS.iter()
        .position(|&known| known == id)
        .map(|program| Entry::of_program(program as u8))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn one_entry_per_program_and_the_kit() {
        let all: Vec<Entry> = entries().collect();
        assert_eq!(all.len(), 129);
        for (program, entry) in all[..128].iter().enumerate() {
            assert_eq!(usize::from(entry.program), program);
            assert_eq!(entry.family, Family::ALL[program / 8]);
            assert_eq!(find(entry.id), Some(*entry));
        }
        assert_eq!(all[128], Entry::drum_kit());
        let ids: HashSet<&str> = all.iter().map(|e| e.id).collect();
        assert_eq!(ids.len(), 129, "ids are unique");
        let keys: HashSet<String> = all.iter().map(|e| e.message_key()).collect();
        assert_eq!(keys.len(), 129, "message keys are unique");
    }

    #[test]
    fn ids_are_lowercase_words() {
        for entry in entries() {
            assert!(
                entry
                    .id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{}",
                entry.id
            );
        }
        assert_eq!(find("acoustic-grand-piano").unwrap().program, 0);
        assert_eq!(find("overdriven-guitar").unwrap().program, 29);
        assert_eq!(find("gunshot").unwrap().program, 127);
        assert_eq!(find("nonsense"), None);
    }

    #[test]
    fn message_keys() {
        assert_eq!(
            find("lead-8-bass-and-lead").unwrap().message_key(),
            "gmLead8BassAndLead"
        );
        assert_eq!(Entry::drum_kit().message_key(), "gmDrumKit");
        assert_eq!(Family::SynthLead.message_key(), "gmFamilySynthLead");
        assert_eq!(Family::from_id("sound-effects"), Some(Family::SoundEffects));
    }

    #[test]
    fn the_staves_follow_the_rules() {
        let staves = |id: &str| find(id).unwrap().staves();
        let clefs = |id: &str| -> Vec<Clef> { staves(id).iter().map(|s| s.clef).collect() };
        for program in 24..=31 {
            let entry = Entry::of_program(program);
            assert_eq!(entry.kind(), InstrumentKind::Fretted);
            assert_eq!(entry.staves(), &GUITAR_STAFF, "{}", entry.id);
        }
        for program in 32..=39 {
            let entry = Entry::of_program(program);
            assert_eq!(entry.kind(), InstrumentKind::Fretted);
            assert_eq!(entry.staves(), &BASS_STAFF, "{}", entry.id);
        }
        for id in [
            "acoustic-grand-piano",
            "clavinet",
            "church-organ",
            "orchestral-harp",
        ] {
            assert_eq!(clefs(id), [Clef::Treble, Clef::Bass], "{id}");
        }
        for id in [
            "cello",
            "contrabass",
            "trombone",
            "tuba",
            "bassoon",
            "timpani",
        ] {
            assert_eq!(clefs(id), [Clef::Bass], "{id}");
        }
        for id in ["flute", "accordion", "sitar", "shamisen", "koto", "trumpet"] {
            assert_eq!(clefs(id), [Clef::Treble], "{id}");
            assert_eq!(staves(id)[0].tuning, GUITAR, "{id}");
        }
        for id in ["trombone", "tuba", "bassoon", "timpani", "contrabass"] {
            assert_eq!(staves(id)[0].tuning, BASS, "{id}");
        }
        // A grand staff: guitar strings above, bass strings below.
        assert_eq!(staves("acoustic-grand-piano")[0].tuning, GUITAR);
        assert_eq!(staves("acoustic-grand-piano")[1].tuning, BASS);
        // String instruments have their own.
        assert_eq!(staves("violin")[0].tuning, VIOLIN);
        assert_eq!(staves("fiddle")[0].tuning, VIOLIN);
        assert_eq!(staves("viola")[0].tuning, VIOLA);
        assert_eq!(staves("cello")[0].tuning, CELLO);
        assert_eq!(staves("banjo")[0].tuning, BANJO);
        assert_eq!(Entry::drum_kit().kind(), InstrumentKind::Drums);
        assert_eq!(Entry::drum_kit().staves(), &DRUM_STAFF);
        // Every instrument but the drum kit has strings on every staff (#553).
        for entry in entries() {
            let strings = entry.staves().iter().all(|s| !s.tuning.is_empty());
            assert_eq!(strings, !entry.is_drum_kit(), "{}", entry.id);
            assert_eq!(
                entry.kind() == InstrumentKind::Fretted,
                !entry.is_drum_kit(),
                "{}",
                entry.id
            );
        }
    }

    #[test]
    fn the_instrument_of_an_entry() {
        let kit = Entry::drum_kit().instrument();
        assert_eq!(kit.kind, InstrumentKind::Drums);
        assert!(!kit.drum_pieces.is_empty());
        let guitar = find("overdriven-guitar").unwrap().instrument();
        assert_eq!(guitar.midi_program, 29);
        assert_eq!(guitar.gp_type, "electricGuitar");
        assert!(guitar.drum_pieces.is_empty());
        // The guitar engine tells basses and nylon strings from the type.
        assert!(find("fretless-bass").unwrap().gp_type().contains("Bass"));
        assert!(
            find("nylon-guitar")
                .unwrap()
                .gp_type()
                .contains("classical")
        );
    }
}

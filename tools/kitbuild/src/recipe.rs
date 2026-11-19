// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The recipe: which hits become which keys, and how the 16 microphones are mixed. Plain tables;
//! the values are a starting point to tune by ear (ADR 0006 records the final ones).

/// One microphone channel of the source kit in the stereo mix.
pub struct MixChannel {
    pub name: &'static str,
    pub gain_db: f32,
    /// -1 = left to +1 = right, as the drummer sees the kit; constant-power.
    pub pan: f32,
    /// Flip the polarity (the snare's bottom microphone).
    pub invert: bool,
}

/// How many hits of an instrument are kept and how they are cut.
pub struct SourceSpec {
    pub instrument: &'static str,
    pub layers: usize,
    pub round_robins: usize,
    /// Seconds from the onset.
    pub max_len: f32,
    /// Seconds of cosine fade at the end.
    pub fade: f32,
}

/// Which velocity layers of a source a key uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Select {
    /// All layers, each on its own velocity range.
    All,
    /// The n loudest layers, whatever the velocity (their hits are round robins).
    Top(usize),
    /// The n softest layers, whatever the velocity.
    Softest(usize),
}

/// A key: (kit key, General MIDI note it stands for, label).
pub type KeyInfo = (u8, u8, &'static str);

/// Keys played from a source.
pub struct Mapping {
    pub instrument: &'static str,
    pub keys: &'static [KeyInfo],
    pub select: Select,
    /// SFZ opcodes added to every region of these keys.
    pub extra: &'static str,
}

/// A key that plays nothing and switches a choke group off.
pub struct Choke {
    pub key: u8,
    pub gm: u8,
    pub group: u32,
    pub label: &'static str,
}

pub struct Recipe {
    pub name: &'static str,
    /// The source kit's description file, at the root of the zip's kit folder.
    pub kit_xml: &'static str,
    pub mix: &'static [MixChannel],
    /// Velocity from power: `127 * (p / p_max) ^ exponent`.
    pub exponent: f32,
    /// Hits shorter than this (seconds) are skipped.
    pub min_hit: f32,
    /// The loudest hit of the kit peaks at this level (dBFS).
    pub peak_db: f32,
    pub sources: &'static [SourceSpec],
    pub mappings: &'static [Mapping],
    pub chokes: &'static [Choke],
    /// Opcodes in `<global>`.
    pub global: &'static str,
}

const fn ch(name: &'static str, gain_db: f32, pan: f32) -> MixChannel {
    MixChannel {
        name,
        gain_db,
        pan,
        invert: false,
    }
}

pub const MIX: &[MixChannel] = &[
    ch("AmbL", -6.0, -1.0),
    ch("AmbR", -6.0, 1.0),
    ch("Hihat", 0.0, -0.55),
    ch("KdrumL", 0.0, -0.1),
    ch("KdrumR", 0.0, 0.1),
    ch("OHL", -3.0, -0.9),
    ch("OHR", -3.0, 0.9),
    ch("RideL", -2.0, -0.65),
    ch("RideR", -2.0, 0.65),
    // README: the snare's microphones are out of phase.
    MixChannel {
        name: "Snare_bottom",
        gain_db: -8.0,
        pan: 0.0,
        invert: true,
    },
    ch("Snare_top", 0.0, 0.0),
    ch("Tom1", 0.0, -0.35),
    ch("Tom2", 0.0, -0.05),
    ch("Tom3", 0.0, 0.25),
    ch("Tom4", 0.0, 0.6),
    // "Trigger" (the kick triggers) is not mixed.
];

const fn src(
    instrument: &'static str,
    layers: usize,
    round_robins: usize,
    max_len: f32,
    fade: f32,
) -> SourceSpec {
    SourceSpec {
        instrument,
        layers,
        round_robins,
        max_len,
        fade,
    }
}

const DRUM_FADE: f32 = 0.05;
const CYMBAL_FADE: f32 = 0.4;

pub const SOURCES: &[SourceSpec] = &[
    src("KdrumR", 8, 3, 1.0, DRUM_FADE),
    src("KdrumL", 8, 3, 1.0, DRUM_FADE),
    src("Snare", 8, 4, 1.5, DRUM_FADE),
    src("HihatClosed", 8, 3, 0.8, DRUM_FADE),
    src("HihatOpen", 8, 3, 1.85, DRUM_FADE),
    src("Tom1", 5, 2, 2.5, DRUM_FADE),
    src("Tom2", 5, 2, 2.5, DRUM_FADE),
    src("Tom3", 5, 2, 2.5, DRUM_FADE),
    src("Tom4", 5, 2, 3.0, DRUM_FADE),
    src("RideR", 5, 2, 5.0, CYMBAL_FADE),
    src("RideRBell", 4, 2, 5.0, CYMBAL_FADE),
    src("RideL", 4, 2, 5.0, CYMBAL_FADE),
    src("RideLBell", 3, 1, 5.0, CYMBAL_FADE),
    src("CrashL", 4, 2, 5.0, CYMBAL_FADE),
    src("CrashR", 4, 2, 5.0, CYMBAL_FADE),
    src("China", 4, 2, 5.0, CYMBAL_FADE),
];

const fn map(
    instrument: &'static str,
    keys: &'static [KeyInfo],
    select: Select,
    extra: &'static str,
) -> Mapping {
    Mapping {
        instrument,
        keys,
        select,
        extra,
    }
}

// Cymbal groups and the choke groups they listen to (`off_by`).
const RIDE_R: &str = "group=21 off_by=31 note_polyphony=4";
const RIDE_L: &str = "group=22 off_by=32 note_polyphony=4";
const CRASH_L: &str = "group=23 off_by=35 note_polyphony=4";
const CRASH_R: &str = "group=24 off_by=36 note_polyphony=4";
const CHINA: &str = "group=25 off_by=34 note_polyphony=4";

pub const MAPPINGS: &[Mapping] = &[
    map("KdrumR", &[(36, 36, "Bass drum, right")], Select::All, ""),
    map("KdrumL", &[(35, 35, "Bass drum, left")], Select::All, ""),
    map(
        "Snare",
        &[(38, 38, "Snare"), (40, 40, "Snare, electric")],
        Select::All,
        "",
    ),
    map(
        "Snare",
        &[(91, 38, "Snare rim shot (stand-in: the loudest snare hits)")],
        Select::Top(2),
        "volume=2",
    ),
    // The kit's "SnareRest" hits are snare-like (same spectrum, longer ring) and no cross
    // stick, so the side sticks use the softest snare hits (measured 2026-11-19; to be
    // confirmed by ear).
    map(
        "Snare",
        &[
            (37, 37, "Side stick (stand-in: the softest snare hits)"),
            (
                31,
                40,
                "Side stick, electric snare (stand-in: the softest snare hits)",
            ),
        ],
        Select::Softest(2),
        "volume=-6",
    ),
    map(
        "HihatClosed",
        &[(42, 42, "Hi-hat, closed")],
        Select::All,
        "group=1",
    ),
    map(
        "HihatClosed",
        &[(44, 44, "Hi-hat, pedal (stand-in: the softest closed hits)")],
        Select::Softest(2),
        "group=1 volume=-6",
    ),
    map(
        "HihatOpen",
        &[(46, 46, "Hi-hat, open")],
        Select::All,
        "group=2 off_by=1 off_mode=normal ampeg_release=0.08",
    ),
    map(
        "HihatOpen",
        &[(92, 46, "Hi-hat, half open (stand-in: open, shorter)")],
        Select::All,
        "group=2 off_by=1 off_mode=normal ampeg_release=0.08 ampeg_decay=0.45 ampeg_sustain=0",
    ),
    map("Tom1", &[(48, 48, "Tom 1")], Select::All, ""),
    map(
        "Tom1",
        &[(50, 50, "Tom 1, high (stand-in: Tom 1, higher)")],
        Select::All,
        "tune=150",
    ),
    map("Tom2", &[(47, 47, "Tom 2")], Select::All, ""),
    map("Tom3", &[(45, 45, "Tom 3")], Select::All, ""),
    map("Tom4", &[(41, 41, "Floor tom")], Select::All, ""),
    map(
        "Tom4",
        &[(43, 43, "Floor tom, high (stand-in: higher)")],
        Select::All,
        "tune=150",
    ),
    map("RideR", &[(51, 51, "Ride")], Select::All, RIDE_R),
    map(
        "RideR",
        &[(93, 51, "Ride, edge (stand-in: the loudest ride hits)")],
        Select::Top(2),
        "group=21 off_by=31 note_polyphony=4 volume=2",
    ),
    map("RideRBell", &[(53, 53, "Ride bell")], Select::All, RIDE_R),
    map(
        "RideL",
        &[(59, 59, "Ride 2"), (126, 59, "Ride 2, middle")],
        Select::All,
        RIDE_L,
    ),
    map(
        "RideLBell",
        &[(127, 59, "Ride 2, bell")],
        Select::All,
        RIDE_L,
    ),
    map("CrashL", &[(49, 49, "Crash, high")], Select::All, CRASH_L),
    map(
        "CrashL",
        &[(
            55,
            55,
            "Splash (stand-in: the high crash, higher and shorter)",
        )],
        Select::All,
        "group=26 off_by=33 note_polyphony=4 tune=300 ampeg_decay=1.0 ampeg_sustain=0",
    ),
    map("CrashR", &[(57, 57, "Crash, medium")], Select::All, CRASH_R),
    map("China", &[(52, 52, "China")], Select::All, CHINA),
];

pub const CHOKES: &[Choke] = &[
    Choke {
        key: 94,
        gm: 51,
        group: 31,
        label: "Ride, choke",
    },
    Choke {
        key: 29,
        gm: 59,
        group: 32,
        label: "Ride 2, choke",
    },
    Choke {
        key: 95,
        gm: 55,
        group: 33,
        label: "Splash, choke",
    },
    Choke {
        key: 96,
        gm: 52,
        group: 34,
        label: "China, choke",
    },
    Choke {
        key: 97,
        gm: 49,
        group: 35,
        label: "Crash high, choke",
    },
    Choke {
        key: 98,
        gm: 57,
        group: 36,
        label: "Crash medium, choke",
    },
];

pub const ROCK_KIT: Recipe = Recipe {
    name: "Taktloft Rock Kit",
    kit_xml: "MuldjordKit3.xml",
    mix: MIX,
    exponent: 0.5,
    min_hit: 0.05,
    // -3 dBFS, not -1: the rim shot and ride edge stand-ins add 2 dB.
    peak_db: -3.0,
    sources: SOURCES,
    mappings: MAPPINGS,
    chokes: CHOKES,
    global: "loop_mode=one_shot amp_veltrack=25",
};

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The demo song (#849): "Burn the Quiet", an original rock song in E minor, what "Demo song"
//! on the start page opens. It shows what Taktloft can do where the music calls for it:
//! guitar techniques, chord diagrams, lyrics, a repeat with two endings, a bridge with one
//! guitar in 7/8 over the band's 4/4, grooves, tempo changes, amps, a mix and automation.
//!
//! The music is text ([`parts`], in the notation of [`notation`]). Tests don't use it, so it
//! can change freely; they use the small song of [`crate::demo`].

mod notation;
mod parts;

#[cfg(test)]
mod tests;

use model::{
    AmpSpec, AutomationLane, AutomationPoint, AutomationTarget, Bar, ChannelMix, Chord, CurveShape,
    DrumPiece, Fermata, FermataKind, GpSound, Groove, GrooveTemplate, Id, IdGen, InsertSpec,
    Instrument, InstrumentKind, KeySignature, LocalBar, MasterBar, Meta, MeterRegion, Notation,
    Pickup, Score, Section, Staff, TempoChange, Track, TripletFeel, Voice,
};
use timing::{Rational, TimeSignature};

const GUITAR: &[u8] = &[40, 45, 50, 55, 59, 64];
const BASS: &[u8] = &[28, 33, 38, 43];

/// First bar, letter, name, groove template and how much of it.
const SECTIONS: &[(usize, &str, &str, GrooveTemplate, u8)] = &[
    (0, "A", "Intro", GrooveTemplate::Backbeat, 40),
    (8, "B", "Verse 1", GrooveTemplate::LaidBack, 60),
    (16, "C", "Pre-chorus", GrooveTemplate::Backbeat, 40),
    (20, "D", "Chorus", GrooveTemplate::Pushed, 40),
    (28, "A", "Riff", GrooveTemplate::Backbeat, 40),
    (32, "B", "Verse 2", GrooveTemplate::LaidBack, 60),
    (40, "C", "Pre-chorus", GrooveTemplate::Backbeat, 40),
    (44, "D", "Chorus", GrooveTemplate::Pushed, 40),
    (52, "E", "Bridge", GrooveTemplate::LaidBack, 50),
    (60, "F", "Solo", GrooveTemplate::Pushed, 30),
    (68, "D", "Quiet chorus", GrooveTemplate::LaidBack, 50),
    (76, "D", "Last chorus", GrooveTemplate::Pushed, 40),
    (86, "A", "Outro", GrooveTemplate::Backbeat, 40),
];

/// Bar, tempo, whether it leads to the next one gradually, and the words before it.
const TEMPOS: &[(usize, f64, bool, &str)] = &[
    (0, 128.0, false, "With swagger"),
    (52, 122.0, false, "Half-time feel"),
    (58, 122.0, true, ""),
    (60, 132.0, false, ""),
    (68, 126.0, false, "Quietly"),
    (74, 126.0, true, ""),
    (76, 132.0, false, "Everything"),
    (90, 132.0, true, ""),
    (91, 112.0, false, ""),
];

const BARS: usize = 92;
/// The bridge's bars in which guitar 2 plays eight bars of 7/8 over seven of 4/4.
const REGION: (usize, usize) = (52, 58);

/// A track before its notes.
struct Player {
    name: &'static str,
    short: &'static str,
    color: [u8; 3],
    gp_type: &'static str,
    /// General MIDI program, counted from 0.
    program: u8,
    tuning: &'static [u8],
    pickup: Option<Pickup>,
    /// The built-in amp: preset, gain, volume (dB), bass, middle, treble.
    amp: Option<(&'static str, [f32; 5])>,
    volume_db: f32,
    pan: f32,
    notation: Notation,
    text: String,
}

fn players() -> Vec<Player> {
    let guitar = |name, short, color, text| Player {
        name,
        short,
        color,
        gp_type: "electricGuitar",
        program: 29,
        tuning: GUITAR,
        pickup: Some(Pickup::BridgeHumbucker),
        amp: None,
        volume_db: 0.0,
        pan: 0.0,
        notation: Notation::default(),
        text,
    };
    vec![
        // First, because the bass opens the song: the first screen shows its riff.
        Player {
            gp_type: "electricBass",
            program: 34,
            tuning: BASS,
            pickup: None,
            amp: Some(("bass", [6.0, 0.0, 5.5, 6.5, 6.0])),
            volume_db: -3.5,
            ..guitar("Bass", "Bass", [128, 120, 216], parts::bass())
        },
        Player {
            pickup: Some(Pickup::NeckHumbucker),
            amp: Some(("crunch", [4.5, 8.0, 4.0, 7.0, 6.0])),
            volume_db: 2.5,
            notation: Notation::STANDARD_ONLY,
            ..guitar("Vocals", "Voc.", [214, 72, 88], parts::voice())
        },
        Player {
            program: 30,
            amp: Some(("high-gain", [5.0, 8.0, 4.5, 6.5, 6.0])),
            volume_db: -0.5,
            pan: 0.15,
            ..guitar("Lead guitar", "Lead", [232, 142, 52], parts::lead())
        },
        Player {
            amp: Some(("crunch", [6.5, 8.0, 5.0, 6.5, 6.0])),
            volume_db: -3.5,
            pan: -0.7,
            ..guitar("Guitar 1", "Gtr. 1", [204, 176, 52], parts::guitar_1())
        },
        Player {
            pickup: Some(Pickup::BridgeMiddle),
            amp: Some(("crunch", [4.0, 8.0, 4.0, 6.0, 7.0])),
            volume_db: -3.5,
            pan: 0.7,
            ..guitar("Guitar 2", "Gtr. 2", [116, 176, 80], parts::guitar_2())
        },
        Player {
            gp_type: "steelGuitar",
            program: 25,
            pickup: None,
            volume_db: 1.0,
            pan: -0.25,
            ..guitar(
                "Acoustic guitar",
                "Ac. Gtr.",
                [70, 170, 150],
                parts::acoustic(),
            )
        },
        Player {
            gp_type: "organ",
            program: 18,
            tuning: &[],
            pickup: None,
            volume_db: -11.0,
            pan: 0.3,
            notation: Notation::STANDARD_ONLY,
            ..guitar("Organ", "Org.", [84, 148, 212], parts::organ())
        },
    ]
}

#[expect(
    clippy::expect_used,
    reason = "the text is part of the program, and a test reads every bar of it"
)]
pub fn score() -> Score {
    try_score().expect("the demo song's text is right")
}

fn try_score() -> Result<Score, String> {
    let mut ids = IdGen::default();
    let master_bars: Vec<MasterBar> = (0..BARS).map(|i| master_bar(&mut ids, i)).collect();
    let mut score = Score {
        stylesheet: Default::default(),
        mixer: Default::default(),
        automation: Vec::new(),
        meta: Meta {
            title: "Burn the Quiet".into(),
            artist: "Taktloft".into(),
            ..Meta::default()
        },
        master_bars,
        sections: sections(&mut ids),
        tempo_changes: tempos(&mut ids),
        tracks: Vec::new(),
    };
    score.mixer.channels.push((None, channel(1.5, 0.0)));
    for player in players() {
        let mut track = fretted_or_keys(&mut ids, &player)?;
        if player.name == "Vocals" {
            for (bar, line, text) in parts::lyrics() {
                sing(&mut track.staves[0], line, bar, &text);
            }
        }
        if player.name == "Guitar 2" {
            let region = seven_eight(&mut ids, &score.master_bars)?;
            track.staves[0].regions.push(region);
        }
        let channel = channel(player.volume_db, player.pan);
        score.mixer.channels.push((Some(track.id), channel));
        if let Some((preset, dials)) = player.amp {
            let chain = vec![amp(preset, dials)];
            score.mixer.chains.push((Some(track.id), chain));
        }
        score.tracks.push(track);
    }
    let drums = drums(&mut ids)?;
    score
        .mixer
        .channels
        .push((Some(drums.id), channel(4.5, 0.0)));
    score.tracks.push(drums);
    score.automation = automation(&mut ids, &score.tracks);
    Ok(score)
}

/// Puts one syllable on each sung beat from `start_bar` on. Unlike `model::apply_lyrics_text`
/// it keeps a `_`, so a held syllable gets its line, and a second space skips no note.
fn sing(staff: &mut Staff, line: usize, start_bar: usize, text: &str) {
    let bars = staff.bars.iter_mut().skip(start_bar);
    let beats = bars.flat_map(|bar| bar.voices.iter_mut().flat_map(|v| v.beats.iter_mut()));
    let words: Vec<&str> = text.split_whitespace().collect();
    let syllables = model::split_lyrics(&words.join(" "));
    for (beat, syllable) in beats.filter(|beat| beat.is_sung()).zip(syllables) {
        let syllable = if syllable.is_empty() { "_" } else { &syllable };
        model::set_lyric_line(&mut beat.lyrics, line, syllable);
    }
}

fn master_bar(ids: &mut IdGen, bar: usize) -> MasterBar {
    MasterBar {
        id: ids.next_id(),
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        key_signature: KeySignature {
            accidentals: 1,
            minor: true,
        },
        // The last chorus comes twice, with two endings of two bars.
        repeat_start: bar == 76,
        repeat_end: (bar == 83).then_some(2),
        alternate_endings: match bar {
            82 | 83 => 0b01,
            84 | 85 => 0b10,
            _ => 0,
        },
        targets: Vec::new(),
        jumps: Vec::new(),
        triplet_feel: TripletFeel::None,
        double_bar: SECTIONS.iter().any(|s| s.0 == bar + 1),
        free_time: false,
        pickup: false,
        fermatas: if bar + 1 == BARS {
            vec![Fermata::new(Rational::ZERO, FermataKind::Medium)]
        } else {
            Vec::new()
        },
    }
}

fn sections(ids: &mut IdGen) -> Vec<Section> {
    let section = |&(first_bar, letter, name, template, amount): &(_, &str, &str, _, _)| Section {
        id: ids.next_id(),
        first_bar,
        letter: letter.into(),
        name: name.into(),
        groove: Some(Groove {
            template: Some(template),
            amount,
            ..Groove::default()
        }),
    };
    SECTIONS.iter().map(section).collect()
}

fn tempos(ids: &mut IdGen) -> Vec<TempoChange> {
    let tempo = |&(bar, tempo, ramp_to_next, text): &(_, f64, bool, &str)| TempoChange {
        id: ids.next_id(),
        bar,
        offset: Rational::ZERO,
        quarters_per_minute: tempo,
        beats_per_minute: tempo,
        beat_unit: Rational::new(1, 4),
        ramp_to_next,
        text: text.into(),
    };
    TEMPOS.iter().map(tempo).collect()
}

fn channel(volume_db: f32, pan: f32) -> ChannelMix {
    ChannelMix {
        volume_db,
        pan,
        mute: false,
        solo: false,
    }
}

fn amp(preset: &str, [gain, volume_db, bass, middle, treble]: [f32; 5]) -> InsertSpec {
    InsertSpec {
        id: 0,
        plugin_key: "builtin:amp".into(),
        name: "Taktloft Amp".into(),
        bypass: false,
        state: None,
        amp: Some(AmpSpec {
            preset: preset.into(),
            gain,
            volume_db,
            bass,
            middle,
            treble,
        }),
    }
}

fn track(ids: &mut IdGen, player: &Player, kind: InstrumentKind, pieces: Vec<DrumPiece>) -> Track {
    Track {
        drum_lanes: None,
        notation: player.notation,
        humanize: Default::default(),
        id: ids.next_id(),
        name: player.name.into(),
        short_name: player.short.into(),
        color: player.color,
        instrument: Instrument {
            kind,
            gp_type: player.gp_type.into(),
            midi_program: player.program,
            midi_bank: 0,
            drum_pieces: pieces,
            pickup: player.pickup,
            gp_sound: GpSound::default(),
        },
        staves: vec![Staff {
            id: ids.next_id(),
            tuning: player.tuning.to_vec(),
            capo_fret: 0,
            bars: Vec::new(),
            regions: Vec::new(),
            chords: Vec::new(),
        }],
    }
}

fn fretted_or_keys(ids: &mut IdGen, player: &Player) -> Result<Track, String> {
    let kind = if player.tuning.is_empty() {
        InstrumentKind::Pitched
    } else {
        InstrumentKind::Fretted
    };
    let mut track = track(ids, player, kind, Vec::new());
    // The chords the part names (`@Am!n`), with their diagrams.
    let mut names = Vec::new();
    for &(name, shape) in notation::SHAPES {
        let named = |t: &str| {
            let chord = t.strip_prefix('@').and_then(|t| t.split([',', '!']).next());
            chord == Some(name) && t.split_once('!').is_some_and(|m| m.1.contains('n'))
        };
        let mut tokens = player.text.split([' ', '|', ':', '+']);
        if !tokens.any(named) {
            continue;
        }
        let strings = player.tuning.len() as u8;
        let notes: Vec<(u8, u8)> = shape.iter().map(|&(s, f)| (strings - s, f)).collect();
        let (_, diagram) = model::chord_from_notes(player.tuning, 0, &notes);
        let id = ids.next_id();
        track.staves[0].chords.push(Chord {
            id,
            name: name.into(),
            diagram,
            show_diagram: true,
        });
        names.push((name, id));
    }
    let clef = notation::clef(player.tuning, false);
    for (i, text) in player.text.split('|').enumerate() {
        let beats = notation::bar(ids, player.tuning, &names, text)
            .map_err(|e| format!("{}, bar {}: {e}", player.name, i + 1))?;
        track.staves[0].bars.push(bar(clef, beats));
    }
    Ok(track)
}

fn bar(clef: model::Clef, beats: Vec<model::Beat>) -> Bar {
    let voices = if beats.is_empty() {
        Vec::new()
    } else {
        vec![Voice { slot: 0, beats }]
    };
    Bar {
        simile: None,
        clef_octave: None,
        clef,
        voices,
    }
}

fn seven_eight(ids: &mut IdGen, master_bars: &[MasterBar]) -> Result<MeterRegion, String> {
    let clef = notation::clef(GUITAR, false);
    let mut bars = Vec::new();
    for _ in 0..8 {
        bars.push(LocalBar {
            id: ids.next_id(),
            time_signature: TimeSignature {
                numerator: 7,
                denominator: 8,
            },
            bar: bar(clef, notation::bar(ids, GUITAR, &[], parts::SEVEN_EIGHT)?),
        });
    }
    Ok(MeterRegion {
        id: ids.next_id(),
        first_bar: master_bars[REGION.0].id,
        last_bar: master_bars[REGION.1].id,
        bars,
    })
}

fn drums(ids: &mut IdGen) -> Result<Track, String> {
    let kit = Player {
        name: "Drums",
        short: "Dr.",
        color: [150, 150, 160],
        gp_type: "drumKit",
        program: 0,
        tuning: &[],
        pickup: None,
        amp: None,
        volume_db: 0.0,
        pan: 0.0,
        notation: Notation::STANDARD_ONLY,
        text: String::new(),
    };
    let piece = |&(_, name, staff_line, midi_note): &(char, &str, i8, u8)| DrumPiece {
        name: name.into(),
        staff_line,
        midi_note,
    };
    let pieces = notation::DRUMS.iter().map(piece).collect();
    let mut track = track(ids, &kit, InstrumentKind::Drums, pieces);
    let clef = notation::clef(&[], true);
    for (i, text) in parts::drums().into_iter().enumerate() {
        let beats = match text {
            "" => Vec::new(),
            _ => notation::drum_bar(ids, text).map_err(|e| format!("drums, bar {}: {e}", i + 1))?,
        };
        track.staves[0].bars.push(bar(clef, beats));
    }
    Ok(track)
}

/// The organ swells into the choruses, the acoustic guitar is as loud as the band while it
/// carries the quiet chorus alone and steps back after it, the 7/8 guitar wanders from side to side in the bridge,
/// the voice is softer in the quiet chorus, and the lead guitar steps forward for the solo.
fn automation(ids: &mut IdGen, tracks: &[Track]) -> Vec<AutomationLane> {
    let id = |name: &str| tracks.iter().find(|t| t.name == name).map(|t| t.id);
    let mut lanes = Vec::new();
    let mut lane = |target: Option<AutomationTarget>, points: &[(usize, f32, CurveShape)]| {
        let Some(target) = target else { return };
        let point = |&(bar, value, shape): &(usize, f32, CurveShape)| AutomationPoint {
            id: ids.next_id(),
            bar,
            offset: Rational::ZERO,
            value,
            shape,
        };
        let points = points.iter().map(point).collect();
        lanes.push(AutomationLane {
            id: ids.next_id(),
            target,
            points,
        });
    };
    use CurveShape::{Exponential, SCurve, Step};
    let volume = |track: Option<Id>| track.map(AutomationTarget::TrackVolume);
    lane(
        volume(id("Organ")),
        &[
            (0, 0.0, Step),
            (16, -24.0, SCurve),
            (20, 0.0, Step),
            (40, -24.0, SCurve),
            (44, 0.0, Step),
            (72, 0.0, Exponential),
            (76, 3.0, Step),
        ],
    );
    lane(
        volume(id("Acoustic guitar")),
        &[(0, -2.5, Step), (76, -6.0, Step)],
    );
    lane(
        volume(id("Vocals")),
        &[
            (0, 0.0, Step),
            (68, -3.0, Step),
            (74, -3.0, SCurve),
            (76, 1.0, Step),
        ],
    );
    lane(
        volume(id("Lead guitar")),
        &[(0, 0.0, Step), (60, 3.0, Step), (68, 0.0, Step)],
    );
    lane(
        id("Guitar 2").map(AutomationTarget::TrackPan),
        &[
            (0, 0.7, Step),
            (52, 0.7, SCurve),
            (55, -0.7, SCurve),
            (59, 0.7, Step),
        ],
    );
    lanes
}

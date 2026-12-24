// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Guitar Pro's instruments and effects: what a file has to say about the sound of a track
//! besides what Taktloft keeps of it. The instrument of each General MIDI program follows
//! alphaTab's `GpifSoundMapper.ts`; the effects' settings are those of files Guitar Pro wrote.

use model::{Instrument, InstrumentKind};

/// The programs up to this one, their instrument, and the number of its picture.
const PROGRAMS: &[(u8, &str, u8)] = &[
    (1, "Acoustic Piano", 10),
    (2, "Electric Piano", 10),
    (3, "Acoustic Piano", 10),
    (5, "Electric Piano", 10),
    (7, "Harpsichord", 10),
    (8, "Celesta", 17),
    (11, "Vibraphone", 17),
    (13, "Xylophone", 17),
    (14, "Vibraphone", 17),
    (15, "Banjo", 8),
    (21, "Electric Organ", 10),
    (22, "Recorder", 15),
    (23, "Electric Organ", 10),
    (24, "Nylon Guitar", 23),
    (25, "Steel Guitar", 1),
    (31, "Electric Guitar", 4),
    (32, "Acoustic Bass", 6),
    (34, "Electric Bass", 5),
    (35, "Acoustic Bass", 5),
    (37, "Electric Bass", 5),
    (39, "Synth Bass", 12),
    (40, "Violin", 11),
    (41, "Viola", 11),
    (42, "Cello", 11),
    (43, "Contrabass", 11),
    (45, "Violin", 11),
    (46, "Harp", 10),
    (47, "Timpani", 20),
    (51, "Violin", 11),
    (54, "Voice", 16),
    (55, "Pad Synthesizer", 12),
    (56, "Trumpet", 13),
    (57, "Trombone", 13),
    (58, "Tuba", 13),
    (59, "Trumpet", 13),
    (60, "French Horn", 13),
    (63, "Trumpet", 13),
    (67, "Saxophone", 14),
    (68, "Oboe", 14),
    (69, "English Horn", 14),
    (70, "Bassoon", 14),
    (71, "Clarinet", 14),
    (72, "Piccolo", 14),
    (73, "Flute", 15),
    (74, "Recorder", 15),
    (75, "Flute", 15),
    (76, "Recorder", 15),
    (77, "Flute", 15),
    (78, "Recorder", 15),
    (79, "Flute", 15),
    (87, "Lead Synthesizer", 12),
    (99, "Pad Synthesizer", 12),
    (102, "Lead Synthesizer", 21),
    (103, "Trumpet", 21),
    (105, "Banjo", 8),
    (106, "Ukulele", 7),
    (107, "Banjo", 8),
    (108, "Xylophone", 17),
    (109, "Bassoon", 14),
    (110, "Violin", 11),
    (111, "Flute", 15),
    (112, "Xylophone", 17),
    (113, "Celesta", 19),
    (114, "Vibraphone", 17),
    (118, "Xylophone", 20),
    (119, "Celesta", 19),
    (120, "Steel Guitar", 21),
    (126, "Recorder", 21),
    (127, "Timpani", 21),
];

/// The kinds Taktloft names itself (`model::instruments::Entry::gp_type`).
const OURS: [&str; 14] = [
    "acousticGuitar",
    "bass",
    "brass",
    "classicalGuitar",
    "effects",
    "ensemble",
    "ethnic",
    "organ",
    "other",
    "percussion",
    "piano",
    "strings",
    "synth",
    "woodwind",
];

pub(super) const DRUM_KIT: &str = "drumKit";
const DRUM_KIT_ICON: u8 = 18;

/// `"Steel Guitar"` as `"steelGuitar"`.
fn kind_of(name: &str) -> String {
    let mut out: String = name.split(' ').collect();
    if let Some(first) = out.get_mut(..1) {
        first.make_ascii_lowercase();
    }
    out
}

fn of_program(program: u8) -> (&'static str, u8) {
    let found = PROGRAMS.iter().find(|(last, ..)| program <= *last);
    found.map_or(("Electric Guitar", 4), |&(_, name, icon)| (name, icon))
}

/// The instrument that plays a General MIDI program.
pub(super) fn name(program: u8) -> &'static str {
    of_program(program).0
}

/// Guitar Pro's kind of the instrument: the one the track came with, else its program's.
pub(super) fn gp_type(instrument: &Instrument) -> String {
    if instrument.kind == InstrumentKind::Drums {
        return DRUM_KIT.to_string();
    }
    let own = instrument.gp_type.as_str();
    let word = !own.is_empty() && own.chars().all(|c| c.is_ascii_alphanumeric());
    if word && own != DRUM_KIT && !OURS.contains(&own) {
        return own.to_string();
    }
    kind_of(name(instrument.midi_program))
}

/// The name and picture of an instrument of the kind [`gp_type`] gives.
pub(super) fn set_and_icon(instrument: &Instrument) -> (String, u8) {
    if instrument.kind == InstrumentKind::Drums {
        return ("Drums".to_string(), DRUM_KIT_ICON);
    }
    let (own, icon) = of_program(instrument.midi_program);
    let kind = instrument.gp_type.as_str();
    if kind_of(own) == kind {
        return (own.to_string(), icon);
    }
    let known = PROGRAMS.iter().find(|(_, name, _)| kind_of(name) == kind);
    known.map_or_else(
        || (kind.to_string(), icon),
        |&(_, name, icon)| (name.to_string(), icon),
    )
}

/// The settings of an effect as it is when it is added; an unknown one's in the middle.
pub(super) fn effect_settings(id: &str) -> &'static str {
    match id.split('_').next().unwrap_or_default() {
        "A01" => "0.61 0.59 0.38 0.2 0 0 0 0",
        "A05" => "0.85 0.67 0.36 0.66 0.52",
        "A10" => "0.45 0 0 0.63 0.37 0.39 0.39 0.54808",
        "E03" => "0.84 0.5 0.84",
        "E30" => "0.5 0.5 0.5 0.5 0.5 0.5 0.5 0.5",
        "I01" => "0.76 0.5",
        "M01" => "1 0.26 0.35 0.5 0.6 0",
        "M03" => "1 0.6 0.4 0.5 0.2",
        "M04" => "1 0.43 0.4 0.5 0.2",
        "M05" => "1 0.38 0.3 0.5 0.5",
        "M06" => "0 0 0.8 0 0.4 0.6 0.5 0.5",
        "M07" => "0.5 0.5 1",
        "M08" => "0 0 0.5 0.5 0.5 0.5 0.5 0.5 0.5 0.5 0.5 0.5 0.5",
        _ => "0.5 0.5 0.5 0.5 0.5 0.5 0.5 0.5",
    }
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The drums of Guitar Pro 6 (#163): the file has no kit; a note names a part of the track's
//! instrument (its *element*) and how it is played (its *variation*), and a single instrument
//! (claves, a triangle) also the General MIDI note.
//!
//! The tables lead to Guitar Pro 7's articulation numbers: General MIDI's notes, and numbers
//! outside of it for a rim shot or a half-open hi-hat. The drum kit's follows alphaTab
//! (`PercussionMapper.ts`), the other instruments' MuseScore (`gpdrumsetresolver.cpp`); sources
//! and where they disagree are in `knowledge/gp-legacy-formats.md`.

use model::DrumPiece;
use model::drums::{gm_piece_for, import_kit, import_piece};

/// The drum kit: per element the articulations of variations 0 to 2.
const DRUM_KIT: [[u8; 3]; 17] = [
    [35, 35, 35],    // kick
    [38, 91, 37],    // snare: hit, rim shot, side stick
    [99, 100, 99],   // low cowbell: hit, tip
    [56, 100, 56],   // medium cowbell
    [102, 103, 102], // high cowbell
    [43, 43, 43],    // very low tom
    [45, 45, 45],
    [47, 47, 47],
    [48, 48, 48],
    [50, 50, 50], // very high tom
    [42, 92, 46], // hi-hat: closed, half open, open
    [44, 44, 44], // hi-hat pedal
    [57, 98, 57], // medium crash: hit, choke
    [49, 97, 49], // high crash
    [55, 95, 55], // splash
    [51, 93, 53], // ride: middle, edge, bell
    [52, 96, 52], // china
];

/// Element, variation, articulation.
type Part = (u8, u8, u8);

/// The other instruments, by the name in the track's `<Instrument ref="…">`. A variation that isn't here plays the element's first.
const OTHERS: &[(&str, &[Part])] = &[
    ("rvs-cymb", &[(0, 0, 30)]),
    ("snr", &[(0, 0, 37), (1, 0, 38)]),
    ("hclap", &[(0, 0, 39)]),
    ("latinoKit", &[(2, 1, 87), (3, 0, 54), (3, 3, 112)]),
    ("vbrslp", &[(0, 0, 58)]),
    ("agogoKit", &[(0, 0, 67), (1, 0, 68)]),
    (
        "africaKit",
        &[(2, 0, 73), (2, 2, 74), (3, 2, 109), (4, 0, 63), (4, 1, 110)],
    ),
    ("cngKit", CONGAS),
    ("snthdrm", &[(0, 0, 65)]),
    ("tmblKit", &[(0, 0, 66), (1, 0, 65)]),
    ("mldctm", &[(0, 0, 65)]),
    ("taiko", &[(0, 0, 66)]),
    ("cbs", &[(0, 0, 69), (0, 2, 117)]),
    ("mrcs", &[(0, 0, 70), (0, 2, 118)]),
    ("2Mrcs", &[(0, 0, 119)]),
    ("whstlKit", &[(0, 0, 71), (1, 0, 72)]),
    ("guiro", &[(0, 0, 73), (0, 2, 74)]),
    ("clvs", &[(0, 0, 75), (5, 0, 75)]),
    ("wdblckKit", &[(0, 0, 76), (1, 0, 77)]),
    ("cuicaKit", &[(0, 0, 78), (1, 0, 79)]),
    ("trngl", &[(0, 0, 81), (0, 1, 80)]),
    ("shkr", &[(0, 0, 82), (0, 2, 122)]),
    ("jngl-bell", &[(0, 0, 83)]),
    ("bell-tree", &[(0, 0, 84), (0, 2, 123)]),
    ("cstnt", &[(0, 0, 85)]),
    ("surdo", &[(0, 0, 86)]),
    ("cowbell", &[(0, 0, 102)]),
    (
        "sambaKit",
        &[
            (0, 0, 51),
            (0, 1, 93),
            (0, 2, 53),
            (1, 0, 102),
            (2, 0, 56),
            (3, 0, 99),
            (4, 0, 77),
            (5, 0, 76),
            (6, 0, 66),
            (7, 0, 65),
        ],
    ),
    ("bngKit", BONGOS_AND_CONGAS),
    ("conbon", BONGOS_AND_CONGAS),
    (
        "tmbrn",
        &[(0, 0, 54), (0, 2, 111), (0, 3, 112), (0, 4, 113)],
    ),
    ("ptt", &[(0, 0, 114)]),
    ("grcss", &[(0, 0, 115)]),
];

const CONGAS: &[Part] = &[
    (0, 0, 64),
    (0, 1, 108),
    (0, 2, 109),
    (1, 0, 63),
    (1, 1, 110),
    (1, 2, 62),
];

const BONGOS_AND_CONGAS: &[Part] = &[
    (0, 0, 61),
    (0, 1, 107),
    (0, 2, 106),
    (1, 0, 60),
    (1, 1, 105),
    (1, 2, 104),
    (2, 0, 64),
    (2, 1, 108),
    (2, 2, 109),
    (3, 0, 63),
    (3, 1, 110),
    (3, 2, 62),
];

/// The articulations outside of [`import_kit`]: number, name, staff line and the General MIDI
/// note they play, as in the kit Guitar Pro 7 writes (alphaTab's `drum-tabs.gp`).
const ARTICULATIONS: &[(u8, &str, i8, u8)] = &[
    (30, "Reverse Cymbal (hit)", -3, 49),
    (83, "Jingle Bell (hit)", -20, 53),
    (84, "Bell Tree (hit)", -18, 53),
    (91, "Snare (rim shot)", 3, 38),
    (92, "Hi-Hat (half)", -1, 46),
    (93, "Ride (edge)", 0, 51),
    (95, "Splash (choke)", -2, 55),
    (96, "China (choke)", -3, 52),
    (97, "Crash high (choke)", -2, 49),
    (98, "Crash medium (choke)", -1, 57),
    (99, "Cowbell low (hit)", 1, 56),
    (100, "Cowbell low (tip)", 1, 56),
    (102, "Cowbell high (hit)", -1, 56),
    (103, "Cowbell high (tip)", -1, 56),
    (104, "Bongo High (mute)", -5, 60),
    (105, "Bongo High (slap)", -6, 60),
    (106, "Bongo Low (mute)", -8, 61),
    (107, "Bongo Low (slap)", -16, 61),
    (108, "Conga low (slap)", 16, 64),
    (109, "Conga low (mute)", 15, 64),
    (110, "Conga high (slap)", 13, 63),
    (111, "Tambourine (return)", 2, 54),
    (112, "Tambourine (roll)", 1, 54),
    (113, "Tambourine (hand)", -7, 54),
    (114, "Grancassa (hit)", 25, 43),
    (115, "Piatti (hit)", 18, 49),
    (117, "Cabasa (return)", 22, 69),
    (118, "Left Maraca (return)", -13, 70),
    (119, "Right Maraca (hit)", -14, 70),
    (122, "Shaker (return)", -24, 82),
    (123, "Bell Tree (return)", -19, 53),
];

/// The kit of every drum track of a Guitar Pro 6 file.
pub(super) fn kit() -> Vec<DrumPiece> {
    let mut kit = import_kit();
    let more = ARTICULATIONS
        .iter()
        .map(|&(_, name, staff_line, midi_note)| DrumPiece {
            name: name.to_string(),
            staff_line,
            midi_note,
        });
    kit.extend(more);
    kit
}

/// The piece of [`kit`] a note plays on the instrument `name`, and whether it is known.
pub(super) fn piece(name: &str, element: u8, variation: u8, midi: Option<u8>) -> (u16, bool) {
    if let Some(piece) = midi.and_then(gm_piece_for) {
        return (piece as u16, true);
    }
    let number = match OTHERS.iter().find(|(other, _)| *other == name) {
        Some((_, parts)) => {
            let part = |v: u8| parts.iter().find(|p| (p.0, p.1) == (element, v));
            part(variation).or_else(|| part(0)).map(|p| p.2)
        }
        // "drmkt", and what other kits may be called.
        None => DRUM_KIT.get(usize::from(element)).map(|variations| {
            let [first, ..] = variations;
            *variations.get(usize::from(variation)).unwrap_or(first)
        }),
    };
    // A number outside of General MIDI is one of ours.
    let Some(number) = number else {
        return import_piece(u8::MAX);
    };
    match ARTICULATIONS.iter().position(|a| a.0 == number) {
        Some(index) => ((import_kit().len() + index) as u16, true),
        None => import_piece(number),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Name, staff line, General MIDI note, and whether the table knows it.
    type Sound = (String, i8, u8, bool);

    fn of(name: &str, element: u8, variation: u8, midi: Option<u8>) -> Sound {
        let (index, known) = piece(name, element, variation, midi);
        let kit = kit();
        let piece = &kit[usize::from(index)];
        (piece.name.clone(), piece.staff_line, piece.midi_note, known)
    }

    fn is(name: &str, line: i8, midi: u8) -> Sound {
        (name.to_string(), line, midi, true)
    }

    #[test]
    fn every_number_of_the_tables_is_a_piece() {
        for (element, variations) in DRUM_KIT.iter().enumerate() {
            for variation in 0..variations.len() {
                let (_, known) = piece("drmkt", element as u8, variation as u8, None);
                assert!(known, "{element} {variation}");
            }
        }
        for (name, parts) in OTHERS {
            for &(element, variation, number) in *parts {
                let (_, known) = piece(name, element, variation, None);
                assert!(known, "{name} {element} {variation}: {number}");
            }
        }
        // And every articulation is used.
        for (number, name, ..) in ARTICULATIONS {
            let used = DRUM_KIT.iter().flatten().any(|n| n == number)
                || OTHERS
                    .iter()
                    .flat_map(|o| o.1)
                    .any(|part| part.2 == *number);
            assert!(used, "{name}");
        }
    }

    /// The articulations are those of the kit Guitar Pro 7 writes.
    #[test]
    fn articulations_are_guitar_pro_7s() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/alphatab/gp/drum-tabs.gp"
        );
        let import = crate::import(&std::fs::read(path).unwrap()).unwrap();
        let tracks = import.score.tracks.iter();
        let theirs: Vec<&DrumPiece> = tracks.flat_map(|t| &t.instrument.drum_pieces).collect();
        for piece in &kit()[import_kit().len()..] {
            assert!(theirs.contains(&piece), "{piece:?}");
        }
    }

    #[test]
    fn the_drum_kit() {
        assert_eq!(of("drmkt", 0, 0, None), is("Kick (hit)", 8, 35));
        assert_eq!(of("drmkt", 1, 0, None), is("Snare (hit)", 3, 38));
        assert_eq!(of("drmkt", 1, 1, None), is("Snare (rim shot)", 3, 38));
        assert_eq!(of("drmkt", 1, 2, None), is("Snare (side stick)", 3, 37));
        assert_eq!(of("drmkt", 10, 0, None), is("Hi-Hat (closed)", -1, 42));
        assert_eq!(of("drmkt", 10, 1, None), is("Hi-Hat (half)", -1, 46));
        assert_eq!(of("drmkt", 10, 2, None), is("Hi-Hat (open)", -1, 46));
        assert_eq!(of("drmkt", 15, 1, None), is("Ride (edge)", 0, 51));
        // A variation nobody knows is the plain hit.
        assert_eq!(of("drmkt", 9, 7, None), is("High Floor Tom (hit)", 1, 50));
        // Another kit's name: read as a drum kit.
        assert_eq!(of("myKit", 16, 0, None), is("China (hit)", -3, 52));
        let unknown = ("Other".to_string(), 3, 38, false);
        assert_eq!(of("drmkt", 17, 0, None), unknown);
        assert_eq!(of("cngKit", 5, 0, None), unknown);
    }

    #[test]
    fn other_instruments() {
        assert_eq!(of("cngKit", 0, 1, None), is("Conga low (slap)", 16, 64));
        assert_eq!(of("cngKit", 1, 5, None), is("Conga high (hit)", 14, 63));
        assert_eq!(of("trngl", 0, 1, None), is("Triangle (mute)", 26, 80));
        // The General MIDI note of the file wins; one that isn't a drum sound doesn't.
        assert_eq!(of("trngl", 0, 0, Some(80)), is("Triangle (mute)", 26, 80));
        assert_eq!(of("hclap", 0, 0, Some(28)), is("Hand Clap (hit)", 3, 39));
        let (last, _) = piece("bell-tree", 0, 2, None);
        assert_eq!(usize::from(last), kit().len() - 1);
    }
}

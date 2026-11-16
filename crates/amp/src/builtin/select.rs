// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which preset a track gets: from the amp in its Guitar Pro RSE effect chain, else from its
//! General MIDI program (`knowledge/gp-file-format.md`, "RSE effect chain").

use super::Preset;

/// The built-in amp preset for a track, or `None` for no amp (acoustic and nylon guitars,
/// acoustic bass, anything that isn't a guitar or bass).
///
/// `effects` are the ids of the track's RSE effect chain in signal order (e.g.
/// `"E03_OverdriveScreamer"`, `"A06_StackBritishStack"`; empty slots and unknown ids are
/// fine); `midi_program` is its General MIDI program, 0–127 (as in `model::Instrument`).
///
/// 1. The amp (`A..` ids) decides: `A01`/`A02` clean, `A05` crunch, `A06` high gain, `A10`
///    bass. Other amp ids are guessed from their names; an amp with an unknown name falls
///    back to the program, and to clean if the program has no amp.
/// 2. A drive pedal in front (`E..` ids naming overdrive, distortion, fuzz, boost or a
///    screamer) turns a clean amp into crunch.
/// 3. Without an amp in the chain, the program: 26–28 (jazz, clean, muted) and 31
///    (harmonics) clean, 29 (overdriven) crunch, 30 (distortion) high gain, 33–39 (electric
///    basses) bass; 24, 25 (nylon, steel acoustic) and 32 (acoustic bass) no amp.
pub fn preset_for<'a>(
    effects: impl IntoIterator<Item = &'a str>,
    midi_program: u8,
) -> Option<Preset> {
    let mut amp: Option<Option<Preset>> = None;
    let mut drive = false;
    for id in effects {
        let id = id.trim();
        match family(id) {
            Some(('A', number, name)) if amp.is_none() => amp = Some(amp_preset(number, name)),
            Some(('E', _, name)) if amp.is_none() && is_drive(&name) => drive = true,
            _ => {}
        }
    }
    let preset = match amp {
        Some(Some(preset)) => preset,
        Some(None) => from_program(midi_program).unwrap_or(Preset::Clean),
        None => from_program(midi_program)?,
    };
    Some(if drive && preset == Preset::Clean {
        Preset::Crunch
    } else {
        preset
    })
}

/// Splits `"A05_StackBritishVintage"` into `('A', 5, "stackbritishvintage")`.
fn family(id: &str) -> Option<(char, u32, String)> {
    let mut chars = id.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let rest = chars.as_str();
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let number = digits.parse().ok()?;
    let name = rest[digits.len()..]
        .trim_start_matches('_')
        .to_ascii_lowercase();
    Some((letter, number, name))
}

fn amp_preset(number: u32, name: String) -> Option<Preset> {
    match number {
        1 | 2 => return Some(Preset::Clean),
        5 => return Some(Preset::Crunch),
        6 => return Some(Preset::HighGain),
        10 => return Some(Preset::Bass),
        _ => {}
    }
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    if has(&["bass"]) {
        Some(Preset::Bass)
    } else if has(&["clean", "jazz", "acoustic"]) {
        Some(Preset::Clean)
    } else if has(&["metal", "modern", "highgain", "lead", "insane", "hot"]) {
        Some(Preset::HighGain)
    } else if has(&["crunch", "british", "vintage", "plexi"]) {
        Some(Preset::Crunch)
    } else {
        None
    }
}

fn is_drive(name: &str) -> bool {
    [
        "overdrive",
        "distortion",
        "fuzz",
        "boost",
        "screamer",
        "drive",
    ]
    .iter()
    .any(|w| name.contains(w))
}

fn from_program(program: u8) -> Option<Preset> {
    match program {
        26..=28 | 31 => Some(Preset::Clean),
        29 => Some(Preset::Crunch),
        30 => Some(Preset::HighGain),
        33..=39 => Some(Preset::Bass),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amps_seen_in_guitar_pro_files() {
        // The presets of alphaTab's test files (knowledge/gp-file-format.md).
        let cases: [(&[&str], u8, Option<Preset>); 6] = [
            (&["A01_ComboTop30"], 27, Some(Preset::Clean)),
            (
                &["A02_ComboAmericanClean", "E15_ChorusEnsemble"],
                26,
                Some(Preset::Clean),
            ),
            (
                &["E03_OverdriveScreamer", "A05_StackBritishVintage"],
                29,
                Some(Preset::Crunch),
            ),
            (
                &["E03_OverdriveScreamer", "A06_StackBritishStack"],
                30,
                Some(Preset::HighGain),
            ),
            (&["A10_StackClassic", "E31_EqBEq"], 33, Some(Preset::Bass)),
            // Path "Clean Guitar" with the British Stack + Screamer chain: the amp decides.
            (
                &["", "E03_OverdriveScreamer", "A06_StackBritishStack", ""],
                27,
                Some(Preset::HighGain),
            ),
        ];
        for (chain, program, expected) in cases {
            assert_eq!(
                preset_for(chain.iter().copied(), program),
                expected,
                "{chain:?}"
            );
        }
    }

    #[test]
    fn a_drive_pedal_pushes_a_clean_amp_into_crunch() {
        assert_eq!(
            preset_for(["E03_OverdriveScreamer", "A01_ComboTop30"], 27),
            Some(Preset::Crunch)
        );
        // Pedals after the amp don't drive it.
        assert_eq!(
            preset_for(["A01_ComboTop30", "E03_OverdriveScreamer"], 27),
            Some(Preset::Clean)
        );
        // Other stomps don't either.
        assert_eq!(
            preset_for(["E30_EqGEq", "A02_ComboAmericanClean"], 27),
            Some(Preset::Clean)
        );
    }

    #[test]
    fn unknown_amps_are_guessed_from_the_name_or_the_program() {
        assert_eq!(
            preset_for(["A07_StackModernMetal"], 27),
            Some(Preset::HighGain)
        );
        assert_eq!(preset_for(["A11_BassModern"], 27), Some(Preset::Bass));
        assert_eq!(preset_for(["A08_Something"], 30), Some(Preset::HighGain));
        // An amp is there, so never no amp, even on an acoustic program.
        assert_eq!(preset_for(["A09_Something"], 25), Some(Preset::Clean));
    }

    #[test]
    fn without_an_amp_the_program_decides() {
        let none: [&str; 0] = [];
        let expect = [
            (24, None),
            (25, None),
            (26, Some(Preset::Clean)),
            (27, Some(Preset::Clean)),
            (28, Some(Preset::Clean)),
            (29, Some(Preset::Crunch)),
            (30, Some(Preset::HighGain)),
            (31, Some(Preset::Clean)),
            (32, None),
            (33, Some(Preset::Bass)),
            (34, Some(Preset::Bass)),
            (39, Some(Preset::Bass)),
            (40, None),
            (0, None),
        ];
        for (program, preset) in expect {
            assert_eq!(preset_for(none, program), preset, "program {program}");
        }
        // A chain with only stomps and studio effects: still the program.
        assert_eq!(preset_for(["E30_EqGEq", "M01_Reverb"], 25), None);
        assert_eq!(
            preset_for(["E03_OverdriveScreamer"], 27),
            Some(Preset::Crunch)
        );
    }

    #[test]
    fn odd_ids_do_not_panic() {
        for id in [
            "",
            "A",
            "A_",
            "Ax1",
            "é01",
            "A99999999999999999999_X",
            " A05_x ",
        ] {
            let _ = preset_for([id], 27);
        }
        assert_eq!(
            preset_for([" A05_StackBritishVintage "], 0),
            Some(Preset::Crunch)
        );
    }
}

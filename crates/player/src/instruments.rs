// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The General MIDI instrument catalogue as the Add Track dialog needs it (#483): what
//! `model::instruments` lists, plus what the sound crates make of each entry, which only the
//! player (a core above them) can ask: whether the Taktloft DI plays a track of it, and the
//! amp preset it starts with.

use model::instruments::{self, Entry};
use model::{Id, Notation, Staff, Track};

use crate::SoundChoice;
use crate::api::InstrumentEntry;
use crate::sounds::{default_amp, default_choice};

/// The track a new track of `entry` is, with what the sound crates look at.
fn sample_track(entry: Entry) -> Track {
    let id = Id {
        origin: 0,
        counter: 0,
    };
    Track {
        id,
        name: String::new(),
        short_name: String::new(),
        color: [0; 3],
        instrument: entry.instrument(),
        staves: entry
            .staves()
            .iter()
            .map(|staff| Staff {
                id,
                tuning: staff.tuning.to_vec(),
                capo_fret: 0,
                bars: Vec::new(),
                regions: Vec::new(),
                chords: Vec::new(),
            })
            .collect(),
        drum_lanes: None,
        notation: Notation::default(),
        humanize: Default::default(),
    }
}

/// Every entry of the catalogue, in order: the 128 programs, then the drum kit.
pub fn catalogue() -> Vec<InstrumentEntry> {
    instruments::entries()
        .map(|entry| {
            let track = sample_track(entry);
            InstrumentEntry {
                id: entry.id,
                family: entry.family.id(),
                program: entry.program,
                di: default_choice(&track, None) == SoundChoice::Guitar,
                amp: default_amp(&track).map(amp::Preset::name),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str) -> InstrumentEntry {
        catalogue().into_iter().find(|e| e.id == id).unwrap()
    }

    #[test]
    fn lists_every_program_and_the_kit() {
        let all = catalogue();
        assert_eq!(all.len(), 129);
        assert_eq!(all[0].id, "acoustic-grand-piano");
        assert_eq!(all[128].id, "drum-kit");
        assert_eq!(all[128].family, "drums");
    }

    #[test]
    fn electric_guitars_and_basses_are_played_by_the_di_and_get_the_amp_that_preset_for_picks() {
        let amp = |id| entry(id).amp;
        assert_eq!(amp("clean-guitar"), Some("clean"));
        assert_eq!(amp("jazz-guitar"), Some("clean"));
        assert_eq!(amp("muted-guitar"), Some("clean"));
        assert_eq!(amp("overdriven-guitar"), Some("crunch"));
        assert_eq!(amp("distortion-guitar"), Some("high-gain"));
        assert_eq!(amp("finger-bass"), Some("bass"));
        assert_eq!(amp("slap-bass-2"), Some("bass"));
        // Acoustic guitars play the DI through their body, without an amp (#344); the
        // acoustic bass can play the DI, but starts on the SoundFont (#512).
        for id in ["nylon-guitar", "steel-guitar"] {
            assert!(entry(id).di, "{id}");
            assert_eq!(amp(id), None, "{id}");
        }
        assert!(!entry("acoustic-bass").di);
        assert_eq!(amp("acoustic-bass"), None);
    }

    #[test]
    fn everything_else_plays_the_soundfont_or_the_kit() {
        for e in catalogue() {
            let strings = (24..=39).contains(&e.program) && e.family != "drums";
            assert_eq!(e.di, strings && e.program != 32, "{}", e.id);
            if !strings {
                assert_eq!(e.amp, None, "{}", e.id);
            }
        }
        for id in ["banjo", "sitar", "koto", "shamisen", "violin", "drum-kit"] {
            assert!(!entry(id).di, "{id}");
        }
    }

    /// The bundled SoundFont has a preset for every program of the catalogue (bank 0) and for
    /// the drum kit (bank 128, preset 0). Skipped where the font isn't (it isn't in the
    /// repository: `apps/desktop/sounds/` is git-ignored).
    #[test]
    fn the_bundled_soundfont_has_every_instrument() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/desktop/sounds/MuseScore_General.sf3");
        let Some(font) = std::fs::read(path)
            .ok()
            .and_then(|bytes| synth::load_soundfont(&bytes).ok())
        else {
            eprintln!("no SoundFont here; skipped");
            return;
        };
        let presets = synth::presets(&font.font);
        let has =
            |bank: i32, program: i32| presets.iter().any(|&(b, p, _)| b == bank && p == program);
        let missing: Vec<&str> = instruments::entries()
            .filter(|entry| {
                if entry.is_drum_kit() {
                    !has(128, 0)
                } else {
                    !has(0, i32::from(entry.program))
                }
            })
            .map(|entry| entry.id)
            .collect();
        assert!(missing.is_empty(), "no preset for {missing:?}");
    }
}

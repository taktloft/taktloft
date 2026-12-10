// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The SoundFont's presets a track can play (#487): a melodic track its General MIDI program
//! in bank 0 and the variations of that program in other banks (Mellow Grand Piano, violin
//! tremolo, …), a drum track the kits in bank 128. The names are the SoundFont's own, shown
//! as they are (data, like plugin names).
//!
//! The "… Expr." presets of MuseScore General (banks 17, 18, 21, 26, 31, 41 and 51) are left
//! out: MuseScore shapes them with a controller (CC 2), which rustysynth doesn't apply (it
//! reads a SoundFont's modulators but never uses them), so they play exactly like the preset
//! they are made from (measured 2026-12-10, `knowledge/soundfont-sf3.md`).

use model::{InstrumentKind, Track};
use synth::SoundFont;

use crate::api::SoundFontPreset;

/// The bank of the drum kits.
pub const KIT_BANK: u8 = 128;

/// Whether a preset is left out of the lists: one shaped by a controller that the synthesizer
/// ignores (see the module documentation).
pub fn hidden(name: &str) -> bool {
    name.trim_end().ends_with("Expr.")
}

/// Every preset of `font` that can be offered, by bank and program.
pub(crate) fn list(font: &SoundFont) -> Vec<SoundFontPreset> {
    synth::presets(font)
        .into_iter()
        .filter(|(_, _, name)| !hidden(name))
        .filter_map(|(bank, program, name)| {
            Some(SoundFontPreset {
                bank: u8::try_from(bank).ok().filter(|&b| b <= KIT_BANK)?,
                program: u8::try_from(program).ok().filter(|&p| p < 128)?,
                name,
            })
        })
        .collect()
}

/// The presets of `all` that `track` can play: the kits on a drum track, else its program in
/// every bank below the kits (bank 0 first).
pub(crate) fn for_track(all: &[SoundFontPreset], track: &Track) -> Vec<SoundFontPreset> {
    let drums = track.instrument.kind == InstrumentKind::Drums;
    all.iter()
        .filter(|p| {
            if drums {
                p.bank == KIT_BANK
            } else {
                p.bank < KIT_BANK && p.program == track.instrument.midi_program
            }
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expression_presets_are_hidden() {
        assert!(hidden("Violin Expr."));
        assert!(hidden("It. Accordion Expr. "));
        assert!(!hidden("Violins Tremolo"));
        assert!(!hidden("Expression Pad"));
    }

    #[test]
    fn a_track_gets_its_programs_variations_or_the_kits() {
        let preset = |bank, program, name: &str| SoundFontPreset {
            bank,
            program,
            name: name.into(),
        };
        let all = [
            preset(0, 0, "Grand Piano"),
            preset(0, 40, "Violin"),
            preset(8, 0, "Mellow Grand Piano"),
            preset(8, 40, "Slow Violin"),
            preset(128, 0, "Standard"),
            preset(128, 40, "Brush"),
        ];
        let mut score = engine::demo::score();
        let mut piano = score.tracks.remove(0);
        piano.instrument.kind = InstrumentKind::Pitched;
        piano.instrument.midi_program = 0;
        let names = |track: &Track| -> Vec<String> {
            for_track(&all, track).into_iter().map(|p| p.name).collect()
        };
        assert_eq!(names(&piano), ["Grand Piano", "Mellow Grand Piano"]);
        let mut drums = piano.clone();
        drums.instrument.kind = InstrumentKind::Drums;
        assert_eq!(names(&drums), ["Standard", "Brush"]);
    }
}

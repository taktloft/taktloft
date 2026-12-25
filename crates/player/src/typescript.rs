// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The UI's TypeScript types of the player's answers (#444): `ui/src/bridge/sound.gen.ts`,
//! generated from the structs of [`crate::api`] like the engine's (`engine::typescript`,
//! #376). The player can't use the engine's writer (it doesn't depend on the engine), so it
//! gives the parts ([`Part`]) and `docgen` lays them out with the engine's functions and
//! writes the file; `docgen check` (in `./build.sh check`) fails when it is out of date.

use amp::Preset;
use ts_rs::{Config, TS};

use crate::api::*;

/// Where the generated file goes, from the repository's root.
pub const PATH: &str = "ui/src/bridge/sound.gen.ts";

/// The Rust file the types come from, for the file's header.
pub const SOURCE: &str = "crates/player/src/typescript.rs";

/// A part of the generated file.
pub enum Part {
    /// A comment line of its own (`// ---- … ----`).
    Section(&'static str),
    /// `export type Name = "a" | "b";` with a doc comment.
    Union {
        doc: &'static str,
        name: &'static str,
        items: Vec<&'static str>,
    },
    /// A declaration from ts-rs: its doc comment and the declaration.
    Decl { docs: Option<String>, decl: String },
}

fn decl<T: TS + ?Sized>(parts: &mut Vec<Part>, cfg: &Config) {
    parts.push(Part::Decl {
        docs: T::docs(),
        decl: T::decl(cfg),
    });
}

/// The parts of the file, in order.
pub fn parts() -> Vec<Part> {
    let cfg = Config::new().with_large_int("number");
    let mut parts = vec![
        Part::Section("Names (crates/player/src/api.rs and the amp)"),
        Part::Union {
            doc: "What can play a track.",
            name: "SoundKind",
            items: SOUND_KINDS.to_vec(),
        },
        Part::Union {
            doc: "What Taktloft's own guitar sound plays a track as.",
            name: "GuitarModel",
            items: GUITAR_MODELS.to_vec(),
        },
        Part::Union {
            doc: "The built-in amp's presets.",
            name: "AmpPreset",
            items: Preset::ALL.iter().map(|p| p.name()).collect(),
        },
        Part::Section("Answers (crates/player/src/api.rs)"),
    ];
    let p = &mut parts;
    decl::<MeterFrame>(p, &cfg);
    decl::<OutputProblem>(p, &cfg);
    decl::<TrainerStatus>(p, &cfg);
    decl::<PlaybackStatus>(p, &cfg);
    decl::<OutputDevice>(p, &cfg);
    decl::<AudioOutput>(p, &cfg);
    decl::<AudioInput>(p, &cfg);
    decl::<AudioInputs>(p, &cfg);
    decl::<TunerString>(p, &cfg);
    decl::<TunerStatus>(p, &cfg);
    decl::<AudioExportStatus>(p, &cfg);
    decl::<TrackMix>(p, &cfg);
    decl::<MixState>(p, &cfg);
    decl::<PluginEntry>(p, &cfg);
    decl::<PluginList>(p, &cfg);
    decl::<AmpKnobs>(p, &cfg);
    decl::<AmpSettings>(p, &cfg);
    decl::<InsertInfo>(p, &cfg);
    decl::<InsertState>(p, &cfg);
    decl::<InstrumentPlugin>(p, &cfg);
    decl::<TrackPlugin>(p, &cfg);
    decl::<SoundFontPreset>(p, &cfg);
    decl::<SoundFontPresets>(p, &cfg);
    decl::<TrackSound>(p, &cfg);
    decl::<KitInfo>(p, &cfg);
    decl::<SoundState>(p, &cfg);
    decl::<InstrumentEntry>(p, &cfg);
    parts
}

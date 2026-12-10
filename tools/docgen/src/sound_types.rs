// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The UI's `sound.gen.ts` (#444): the player gives the parts of its types
//! ([`player::typescript::parts`]) and the engine's writer lays them out, so both generated
//! files look alike.

use engine::typescript::{decl_text, header, union_text};
use player::typescript::{Part, SOURCE, parts};

/// The text of the file.
pub fn file() -> String {
    let mut out = header(SOURCE, "#444");
    for part in parts() {
        match part {
            Part::Section(title) => out.push_str(&format!("\n// ---- {title} ----\n")),
            Part::Union { doc, name, items } => out.push_str(&union_text(doc, name, items)),
            Part::Decl { docs, decl } => out.push_str(&decl_text(docs.as_deref(), &decl)),
        }
    }
    out
}

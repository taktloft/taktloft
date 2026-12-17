// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The UI's `sound.gen.ts` (#444), and the files of declarations only (#458): the player gives the parts of its types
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

/// The text of a generated file made of declarations only (the downloads' and the workspace's
/// types, #458): each crate gives its source file and the declarations from ts-rs.
pub fn decls_file(
    source: &str,
    decls: impl IntoIterator<Item = (Option<String>, String)>,
) -> String {
    // A new file doesn't carry a personal name (CLAUDE.md); `header` keeps the old files'.
    let mut out = header(source, "#458").replace("Andreas Strasser", "Taktloft contributors");
    for (docs, decl) in decls {
        out.push_str(&decl_text(docs.as_deref(), &decl));
    }
    out
}

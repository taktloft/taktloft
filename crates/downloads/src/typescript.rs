// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The UI's TypeScript types of the download reads (#458): `ui/src/bridge/downloads.gen.ts`,
//! generated from the structs of `crate::answers`. This crate gives the declarations
//! ([`decls`]); `docgen` lays them out with the engine's writer and writes the file, and
//! `docgen check` (in `./build.sh check`) fails when it is out of date.

use ts_rs::{Config, TS};

use crate::answers::*;

/// Where the generated file goes, from the repository's root.
pub const PATH: &str = "ui/src/bridge/downloads.gen.ts";

/// The Rust file the types come from, for the file's header.
pub const SOURCE: &str = "crates/downloads/src/answers.rs";

/// A declaration from ts-rs: its doc comment and the declaration.
pub struct Decl {
    pub docs: Option<String>,
    pub decl: String,
}

fn decl<T: TS + ?Sized>(decls: &mut Vec<Decl>, cfg: &Config) {
    decls.push(Decl {
        docs: T::docs(),
        decl: T::decl(cfg),
    });
}

/// The declarations of the file, in order.
pub fn decls() -> Vec<Decl> {
    let cfg = Config::new().with_large_int("number");
    let mut decls = Vec::new();
    decl::<OfferState>(&mut decls, &cfg);
    decl::<OfferStage>(&mut decls, &cfg);
    decl::<DownloadOffer>(&mut decls, &cfg);
    decl::<DownloadState>(&mut decls, &cfg);
    decls
}

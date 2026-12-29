// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The UI's TypeScript types of the song reads (#458): `ui/src/bridge/songs.gen.ts`, generated
//! from the structs of `crate::answers`. This crate gives the declarations ([`decls`]);
//! `docgen` lays them out with the engine's writer and writes the file, and `docgen check`
//! (in `./build.sh check`) fails when it is out of date.

use ts_rs::{Config, TS};

use crate::answers::*;

/// Where the generated file goes, from the repository's root.
pub const PATH: &str = "ui/src/bridge/songs.gen.ts";

/// The Rust file the types come from, for the file's header.
pub const SOURCE: &str = "crates/workspace/src/answers.rs";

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
    decl::<SongInfo>(&mut decls, &cfg);
    decl::<ImportReport>(&mut decls, &cfg);
    decl::<ImportIssue>(&mut decls, &cfg);
    decl::<SongTabs>(&mut decls, &cfg);
    decl::<LastSessionKind>(&mut decls, &cfg);
    decl::<LastSessionSong>(&mut decls, &cfg);
    decl::<LastSessionSongs>(&mut decls, &cfg);
    decl::<RecentFileEntry>(&mut decls, &cfg);
    decl::<PrintLayout>(&mut decls, &cfg);
    decl::<ExportStart>(&mut decls, &cfg);
    decl::<ExportReport>(&mut decls, &cfg);
    decl::<ExportIssue>(&mut decls, &cfg);
    decls
}

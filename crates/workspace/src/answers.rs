// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the song reads answer, as typed structs (#458): the open song, the tabs, the songs of
//! the last session and the recent files. They are serialized to JSON for the hosts, and the
//! UI's TypeScript types are generated from them into `ui/src/bridge/songs.gen.ts`
//! (`crate::typescript`), so the UI can't drift from them.

use serde::Serialize;
use ts_rs::TS;

/// The open song.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct SongInfo {
    pub id: String,
    /// The file's name, else the song's title; empty for a new song without a title.
    pub name: String,
    /// The Taktloft file it is saved in, if any.
    pub file: Option<String>,
    /// The Guitar Pro file it was imported from, if it is an import.
    pub imported: Option<String>,
    /// It has changes no file has.
    pub dirty: bool,
}

/// The songs of the window, one per tab, in tab order.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct SongTabs {
    /// The song in front: every other request is about it. Null when there are no songs (the
    /// start page).
    pub active: Option<String>,
    pub songs: Vec<SongInfo>,
    /// After restoring the last session: the songs that couldn't come back.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub missing: Option<Vec<String>>,
}

/// Where a song of the last session came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum LastSessionKind {
    File,
    Imported,
    Demo,
    New,
}

/// A song of the last session the start page offers.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct LastSessionSong {
    /// The file name, else the title (empty for a new song without one).
    pub name: String,
    pub kind: LastSessionKind,
    /// Whether it has unsaved changes (they come back from the autosave journal).
    pub unsaved: bool,
}

/// The songs of the last session, in tab order.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LastSessionSongs {
    pub songs: Vec<LastSessionSong>,
    /// The last run ended to install an update (#661): the UI brings the songs back without
    /// asking.
    pub after_update: bool,
}

/// A song opened or saved recently.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(rename = "RecentFile")]
pub struct RecentFileEntry {
    pub path: String,
    pub name: String,
    pub folder: String,
    /// When it was opened or saved last, seconds since 1970 (0: not known).
    pub opened: u64,
    /// False when the file is gone.
    pub exists: bool,
}

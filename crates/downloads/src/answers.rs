// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the download reads answer, as typed structs (#458): serialized to JSON for the hosts,
//! and the UI's TypeScript types are generated from them into `ui/src/bridge/downloads.gen.ts`
//! (`crate::typescript`), so the UI can't drift from them.

use serde::Serialize;
use ts_rs::TS;

/// Where a package's download stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum OfferState {
    Idle,
    Running,
    Done,
    Cancelled,
    Failed,
}

/// What a running install is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum OfferStage {
    Download,
    Unpack,
}

/// A free instrument Taktloft can download.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct DownloadOffer {
    pub id: String,
    pub name: String,
    pub version: String,
    /// Bytes to download, and the same rounded for people.
    pub size: u64,
    pub megabytes: u64,
    /// Installed by Taktloft, in the user's standard plugin folder.
    pub installed: bool,
    /// Its catalog key once the plugin scan found it (also if the user installed it).
    pub key: Option<String>,
    /// The user wants to be asked at start (not "Not now" this run, not "Don't ask again").
    pub ask: bool,
    pub state: OfferState,
    pub stage: Option<OfferStage>,
    pub done: u64,
    pub total: u64,
    pub cancelling: bool,
    pub error: Option<String>,
    /// Paths of other copies of the plugin that Taktloft didn't install and left as they are:
    /// its version may differ. Empty unless it is installed.
    pub others: Vec<String>,
}

/// The offers and whether a plugin scan runs.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct DownloadState {
    /// A plugin scan is running (an install is found once it ends).
    pub scanning: bool,
    pub offers: Vec<DownloadOffer>,
}

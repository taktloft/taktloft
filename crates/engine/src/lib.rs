// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine behind the UI (plan §7; spike S2, ADR 0004): it owns the document and its
//! layout, takes commands that name elements by ID, and answers with display lists.
//!
//! ```text
//!  UI ── edit command (binary) ──▶ Engine::edit ──▶ Document (op, undo) ──▶ changes
//!   ▲                                                                           │
//!   └──────── update (changed columns, offsets) ◀── Layout::relayout_bar ◀──────┘
//! ```
//!
//! The engine knows nothing about how messages travel: the desktop app passes them through
//! Tauri's IPC, `tools/devserver` through HTTP. Both run the same code. The message formats
//! are in [`protocol`].
//!
//! Two views ([`ViewMode`]): the horizontal view sends the natural columns; the page view
//! cuts them into systems of the UI's width ([`layout::SystemBreak`]) and sends each column
//! stretched to its system, plus what a system shows before its first column.

use std::time::Instant;

use document::Document;
use layout::Layout;

pub mod api;
mod audition;
mod automation;
mod change_instrument;
mod chords;
mod commands;
pub mod demo;
mod drums;
pub mod edit;
mod history;
mod inspector;
mod instrument;
mod meter;
pub mod native;
mod open;
mod overview;
mod pages;
mod positions;
pub mod printout;
pub mod protocol;
mod session;
pub mod showcase;
mod status;
pub mod stylesheet;
mod techniques;
mod tracks;
pub mod typescript;
mod view;

pub use document::{Knob, SetKnob};
pub use edit::MAX_FRET;
pub use layout::Checks;
pub use session::MixerChanges;
/// The writers of other programs' formats, for the exports of the window "Print and export".
pub use {io_gp, io_midi, io_musicxml};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Import(#[from] io_gp::Error),
    #[error(transparent)]
    TuxGuitar(#[from] io_tuxguitar::Error),
    #[error(transparent)]
    Midi(#[from] io_midi::Error),
    #[error(transparent)]
    MuseScore(#[from] io_mscz::Error),
    #[error(transparent)]
    MusicXml(#[from] io_musicxml::Error),
    #[error(transparent)]
    Document(#[from] document::Error),
    #[error(transparent)]
    Native(io_native::Error),
    #[error("the command is not valid ({0} bytes)")]
    InvalidCommand(usize),
    #[error("there is nothing to copy")]
    NothingToCopy,
    /// A JSON request that is not valid (the editor panels' API).
    #[error("the request is not valid: {0}")]
    Request(String),
    /// A request the engine refuses: the UI words it from the problem code.
    #[error("refused: {1} ({0:?})")]
    Rejected(edit::Problem, String),
}

impl Error {
    /// Whether the file was made with a newer version of the app (the UI words that
    /// message).
    pub fn is_newer_format(&self) -> bool {
        matches!(
            self,
            Error::Document(document::Error::NewerFormat { .. })
                | Error::Native(
                    io_native::Error::NewerContainer(_) | io_native::Error::NewerFormat(_)
                )
        )
    }
}

impl From<io_native::Error> for Error {
    fn from(error: io_native::Error) -> Error {
        match error {
            io_native::Error::NewerFormat(level) => {
                Error::Document(document::Error::NewerFormat { level })
            }
            other => Error::Native(other),
        }
    }
}

/// What the autosave is told: the engine hands it everything that has to reach the journal.
pub enum JournalEvent {
    /// Updates of the document since the previous event.
    Updates(Vec<u8>),
    /// A blob (a plugin's state) the document names.
    Blob(model::BlobHash, std::sync::Arc<Vec<u8>>),
}

/// Where a song came from, and what the engine kept of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    /// A Taktloft file.
    Native,
    /// Another program's file, and what the import left out or guessed.
    Imported(model::ImportReport),
}

/// The file name extensions of what [`Engine::from_bytes`] imports, without the dot, in the
/// order the open dialogs list them. The UI has the same list (`ui/src/bridge/songs.ts`).
pub const IMPORT_EXTENSIONS: [&str; 13] = [
    "gp", "gpx", "gp5", "gp4", "gp3", "tg", "mid", "midi", "mscz", "mscx", "musicxml", "mxl", "xml",
];

/// How long opening took, in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OpenTimings {
    /// Reading another program's file into a score (0 for the demo).
    pub import: f64,
    /// Building the document store from the score.
    pub document: f64,
}

/// How the score is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    /// One long system.
    #[default]
    Horizontal,
    /// Systems that fill the view's width, one below the other.
    Page,
    /// The systems on pages of the song's paper (`layout::Sheet`).
    Paper,
}

pub struct Engine {
    document: Document,
    layout: Layout,
    mode: ViewMode,
    /// The width of a system in the page view, in staff spaces.
    page_width: f32,
    /// Per column: whether the UI has been sent it since the view started (page view: an edit
    /// sends only what the UI holds).
    sent: Vec<bool>,
    /// The view on paper: the pages whose texts the UI holds, and those that go out with the
    /// next update.
    sent_pages: Vec<bool>,
    pages_out: Vec<usize>,
    /// Columns the UI holds that look different after the last update and that it has to drop:
    /// it asks for them again when they come into view ([`Engine::nearest`]).
    dropped: Vec<usize>,
    /// The horizontal view: whether the line has made room for every column of the song.
    line_fits: bool,
    /// Counts views: a new one starts when the layout is made from scratch. The numbers come
    /// from one counter for all songs ([`next_generation`]), so the UI can tell a view of the
    /// song in another tab from late answers about this one.
    generation: u32,
    open_timings: OpenTimings,
    /// What was copied last (the clipboard of this window).
    clipboard: Option<edit::Clip>,
    entry: edit::EntryState,
    /// The tracks shown in the layout, by ID (None: all), so that adding or removing tracks
    /// doesn't show the wrong ones.
    shown_tracks: Option<Vec<model::Id>>,
    /// Whether the song has changes the file (or the import) doesn't have.
    dirty: bool,
    /// Counts the changes made, so a save that ran while the user kept typing doesn't mark
    /// the newer changes saved.
    revision: u64,
    /// An edit (an undo or redo of an amp's settings) changed the mixer since the last
    /// [`Engine::take_mixer_changed`]: the host hands it to the player.
    mixer_changed: bool,
    /// Where the last edit is heard ([`Engine::take_audition`]).
    audition: Option<model::BeatPlace>,
    /// The mixer as the player knew it before that: what differs from it is what changed.
    player_mixer: model::Mixer,
    /// The routing before a fader of a bus or a trim moved ([`Engine::hold_routing`]).
    held_routing: Option<Vec<(String, String)>>,
    /// While set ([`Engine::join_mixer_to_next_step`]): the number of undo steps recorded when
    /// it was set. The sound and amp the player writes into the song then go into the one
    /// step made after that, so undo takes them back with the edit.
    join_after: Option<u64>,
    /// Where the journal is fed (the autosave); none without one.
    journal: Option<Box<dyn FnMut(JournalEvent) + Send>>,
    /// The blobs the mixer names (plugin states), by hash.
    blobs: std::collections::BTreeMap<model::BlobHash, std::sync::Arc<Vec<u8>>>,
    /// What a file has that this version doesn't know: kept to be written again.
    extras: NativeExtras,
}

/// What a Taktloft file holds that this version doesn't read, to be written back.
#[derive(Clone, Debug, Default)]
pub struct NativeExtras {
    pub manifest: serde_json::Map<String, serde_json::Value>,
    pub entries: Vec<(String, Vec<u8>)>,
}

/// A document error: the thing a request names isn't there.
pub(crate) fn not_found(what: &'static str, id: model::Id) -> Error {
    document::Error::NotFound(what, id).into()
}

/// The number of the next view, counted for all songs of the process.
fn next_generation() -> u32 {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// What the editor needs to know about the engine, as JSON: `{"maxFret": n,
/// "nativeExtension": "taktloft"}`.
pub fn editor_info() -> String {
    use layout::glyphs::{GlyphId, Smufl};
    use layout::notation::{MUSIC_SIZE, TAB_REST_SIZE, rest_glyph};
    // What the view needs to draw the ghost rest at the end slot (issue #333): the atlas glyph
    // of each note value's rest (in the order of `NOTE_VALUES`), of the dot, and their sizes.
    let rests: Vec<String> = edit::NOTE_VALUES
        .iter()
        .map(|&value| GlyphId::from(rest_glyph(value)).0.to_string())
        .collect();
    let widths: Vec<String> = edit::NOTE_VALUES
        .iter()
        .map(|&value| GlyphId::from(rest_glyph(value)).width().to_string())
        .collect();
    format!(
        "{{\"maxFret\":{MAX_FRET},\"nativeExtension\":\"{}\",\"ghostRest\":{{\"rests\":[{}],\"widths\":[{}],\"dot\":{},\"music\":{MUSIC_SIZE},\"tab\":{TAB_REST_SIZE}}}}}",
        io_native::EXTENSION,
        rests.join(","),
        widths.join(","),
        GlyphId::from(Smufl::AugmentationDot).0,
    )
}

/// A read's answer (one of the types of [`api`]) as JSON text.
fn to_json<T: serde::Serialize>(value: &T) -> String {
    // The API's types have string keys and no fallible `Serialize`, so this can't fail.
    serde_json::to_string(value).expect("the API's types serialize to JSON")
}

/// Text as a JSON string literal.
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn micros(since: Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1e6
}

#[cfg(test)]
mod api_tests;
#[cfg(test)]
mod drum_triplet_tests;
#[cfg(test)]
mod meter_tests;
#[cfg(test)]
mod tests;

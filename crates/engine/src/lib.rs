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

use std::ops::Range;
use std::time::Instant;

use document::{BeatRef, Change, Document, NoteRef, Op, VoiceRef};
use layout::{Layout, Options};
use model::{NotePitch, Score};

pub mod api;
mod automation;
mod chords;
pub mod demo;
mod drums;
pub mod edit;
mod inspector;
mod meter;
mod overview;
pub mod protocol;
pub mod stylesheet;
mod techniques;
mod tracks;

pub use edit::MAX_FRET;
use protocol::{
    Command, CommandKind, Extras, FLAG_CAN_REDO, FLAG_CAN_UNDO, FLAG_DIRTY, FLAG_OFFSETS,
    FLAG_RESET, FLAG_TITLE, Timings, Update, decode_command, encode_update, set_total,
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Import(#[from] io_gp::Error),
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    /// A Taktloft file.
    Native,
    /// A Guitar Pro file, imported.
    GuitarPro,
}

/// How long opening took, in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OpenTimings {
    /// Reading the Guitar Pro file into a score (0 for the demo).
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

impl Engine {
    pub fn from_score(score: Score) -> Result<Engine, Error> {
        let started = Instant::now();
        let document = Document::from_score(score)?;
        let document_time = started.elapsed().as_secs_f64() * 1000.0;
        let mut engine = Engine::from_document(document);
        engine.open_timings = OpenTimings {
            import: 0.0,
            document: document_time,
        };
        Ok(engine)
    }

    /// Opens a Guitar Pro file from its bytes.
    pub fn from_gp(bytes: &[u8]) -> Result<Engine, Error> {
        let started = Instant::now();
        let score = io_gp::import(bytes)?.score;
        let import = started.elapsed().as_secs_f64() * 1000.0;
        let mut engine = Engine::from_score(score)?;
        engine.open_timings.import = import;
        Ok(engine)
    }

    /// Opens a song from its bytes: a Taktloft file (sniffed: a ZIP whose first entry is the
    /// `mimetype`) or a Guitar Pro file.
    pub fn from_bytes(bytes: &[u8]) -> Result<(Engine, Opened), Error> {
        if io_native::is_native(bytes) {
            Ok((Engine::from_native(bytes)?, Opened::Native))
        } else {
            Ok((Engine::from_gp(bytes)?, Opened::GuitarPro))
        }
    }

    /// Opens a Taktloft file: the snapshot, the updates after it, the blobs.
    pub fn from_native(bytes: &[u8]) -> Result<Engine, Error> {
        let started = Instant::now();
        let file = io_native::read(bytes)?;
        let mut document = Document::open(&file.snapshot)?;
        for updates in &file.updates {
            document.apply_updates(updates)?;
        }
        // What opening applied is in the file already.
        let _ = document.take_updates();
        let mut engine = Engine::from_document(document);
        engine.open_timings.document = started.elapsed().as_secs_f64() * 1000.0;
        engine.blobs = file
            .blobs
            .into_iter()
            .map(|(hash, data)| (hash, std::sync::Arc::new(data)))
            .collect();
        engine.extras = NativeExtras {
            manifest: file.extra_manifest,
            entries: file.extra_entries,
        };
        Ok(engine)
    }

    /// An engine for a document that was opened or recovered.
    pub fn from_document(mut document: Document) -> Engine {
        document.take_changes();
        let layout = Layout::new(document.score(), Options::default());
        let sent = vec![false; layout.column_count()];
        Engine {
            document,
            layout,
            mode: ViewMode::Horizontal,
            page_width: 0.0,
            sent,
            generation: 0,
            open_timings: OpenTimings::default(),
            clipboard: None,
            entry: edit::EntryState::default(),
            shown_tracks: None,
            dirty: false,
            revision: 0,
            mixer_changed: false,
            journal: None,
            blobs: std::collections::BTreeMap::new(),
            extras: NativeExtras::default(),
        }
    }

    /// The demo song ([`demo`]).
    pub fn demo() -> Engine {
        Engine::from_score(demo::score()).expect("the demo song is valid")
    }

    /// A new, empty song ([`demo::blank`]): one guitar track named `track`.
    pub fn blank(track: &str) -> Engine {
        Engine::from_score(demo::blank(track)).expect("the blank song is valid")
    }

    /// A new, empty song like [`Engine::blank`], with the user's default stylesheet: a JSON
    /// object of stylesheet settings ([`stylesheet`]), applied to the defaults. What can't
    /// be read is ignored.
    pub fn blank_with_stylesheet(track: &str, stylesheet: Option<&str>) -> Engine {
        let mut score = demo::blank(track);
        if let Some(Ok(serde_json::Value::Object(change))) =
            stylesheet.map(serde_json::from_str::<serde_json::Value>)
        {
            score.stylesheet = stylesheet::from_change(&change);
        }
        Engine::from_score(score).expect("the blank song is valid")
    }

    /// Another song of the window takes over from `from` (the user switched tabs): what was
    /// copied there can be pasted here.
    pub fn take_over_from(&mut self, from: &mut Engine) {
        if from.clipboard.is_some() {
            self.clipboard = from.clipboard.take();
        }
    }

    /// Opens another Guitar Pro file in place of the current song: a new document with all
    /// tracks shown, undo history cleared. Views keep counting, so the UI can tell the new
    /// song's messages from late answers about the old one. On error nothing changes.
    pub fn open(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.replace(Engine::from_bytes(bytes)?.0);
        Ok(())
    }

    /// Takes over the song of `other` (opened without holding a lock on this one), like
    /// [`Engine::open`].
    pub fn replace(&mut self, other: Engine) {
        *self = Engine {
            generation: self.generation,
            ..other
        };
    }

    /// Shows only `tracks` (indices into the score's tracks) in the layout, or every track
    /// with `None` ([`Options::tracks`]). The layout starts again; the UI asks for a new
    /// [`Engine::view`]. Playback is not affected: it plays the document.
    pub fn show_tracks(&mut self, tracks: Option<Vec<usize>>) {
        let score = self.document.score();
        self.shown_tracks = tracks.as_ref().map(|indices| {
            indices
                .iter()
                .filter_map(|&i| score.tracks.get(i).map(|t| t.id))
                .collect()
        });
        let options = Options {
            tracks,
            ..self.layout.options().clone()
        };
        if &options != self.layout.options() {
            self.layout = Layout::new(self.document.score(), options);
            self.sent = vec![false; self.layout.column_count()];
        }
    }

    /// Whether the song has changes that no file has (the title shows a mark).
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Counts the changes made since the song was opened ([`Engine::mark_saved`]).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The song was saved as of `revision` (from [`Engine::revision`], taken when the save
    /// began): it is clean unless it changed since.
    pub fn mark_saved(&mut self, revision: u64) {
        if self.revision == revision {
            self.dirty = false;
        }
    }

    /// Takes the changes of the document into account: the song is dirty, and the journal
    /// gets what was written.
    fn changed(&mut self) {
        self.dirty = true;
        self.revision += 1;
        self.flush_journal();
    }

    /// Feeds the journal with the updates written since the last time. Cheap enough for
    /// every keystroke; the worker on the other end does the writing.
    pub fn flush_journal(&mut self) {
        if self.journal.is_none() {
            return;
        }
        match self.document.take_updates() {
            Ok(Some(updates)) => {
                if let Some(journal) = &mut self.journal {
                    journal(JournalEvent::Updates(updates));
                }
            }
            Ok(None) => {}
            Err(error) => eprintln!("the autosave couldn't take the changes: {error}"),
        }
    }

    /// Where the journal is fed from now on. What was written before isn't sent: whoever
    /// sets the journal up starts it from a snapshot ([`Document::store_handle`]).
    pub fn set_journal(&mut self, journal: Option<Box<dyn FnMut(JournalEvent) + Send>>) {
        // What is written before this point is in the snapshot the journal starts from.
        let _ = self.document.take_updates();
        self.journal = journal;
    }

    /// Takes blobs back that a recovered journal held.
    pub fn restore_blobs(&mut self, blobs: Vec<(model::BlobHash, Vec<u8>)>) {
        for (hash, data) in blobs {
            self.blobs.insert(hash, std::sync::Arc::new(data));
        }
    }

    /// Marks the song as having unsaved changes without counting one: for a song that was
    /// recovered from the journal.
    pub fn mark_changed_quiet(&mut self) {
        self.dirty = true;
    }

    /// The blob with this hash (a plugin's state), if the song has it.
    pub fn blob(&self, hash: &model::BlobHash) -> Option<std::sync::Arc<Vec<u8>>> {
        self.blobs.get(hash).cloned()
    }

    /// The blobs the mixer names, to be written to a file.
    pub fn referenced_blobs(&self) -> Vec<(model::BlobHash, Vec<u8>)> {
        let mixer = &self.document.score().mixer;
        let mut hashes: Vec<model::BlobHash> = mixer
            .chains
            .iter()
            .flat_map(|(_, chain)| chain.iter().filter_map(|i| i.state))
            .chain(mixer.sounds.iter().filter_map(|(_, s)| s.state))
            .collect();
        hashes.sort_unstable();
        hashes.dedup();
        hashes
            .into_iter()
            .filter_map(|h| self.blobs.get(&h).map(|b| (h, b.as_ref().clone())))
            .collect()
    }

    /// What the file has that this version doesn't know, to write it back.
    pub fn native_extras(&self) -> &NativeExtras {
        &self.extras
    }

    /// Writes the mixer, inserts and sounds of the song (from the player) into the document,
    /// as far as they differ from what it has, without undo steps. The blobs (plugin states)
    /// are kept and sent to the journal. Marks the song changed unless `quiet` (a migration
    /// of an old settings file doesn't ask the user to save).
    pub fn set_song_state(
        &mut self,
        mixer: &model::Mixer,
        blobs: Vec<(model::BlobHash, Vec<u8>)>,
        quiet: bool,
    ) -> Result<bool, Error> {
        use document::Op;
        for (hash, data) in blobs {
            if !self.blobs.contains_key(&hash) {
                let data = std::sync::Arc::new(data);
                if let Some(journal) = &mut self.journal {
                    journal(JournalEvent::Blob(hash, data.clone()));
                }
                self.blobs.insert(hash, data);
            }
        }
        let current = self.document.score().mixer.clone();
        let mut ops = Vec::new();
        for (track, mix) in &mixer.channels {
            if current.channel(*track) != Some(mix) {
                ops.push(Op::SetChannel {
                    track: *track,
                    mix: *mix,
                });
            }
        }
        for (track, chain) in &mixer.chains {
            // A chain from before the amp was an insert is written again in the new version,
            // also when nothing in it changed (its migration has happened, #382), and so is a
            // chain the song has no entry for, empty or not ("no amp" is a setting too).
            if current.chain(*track) != chain.as_slice()
                || !current.has_chain(*track)
                || current.legacy_chains.contains(track)
            {
                ops.push(Op::SetChain {
                    track: *track,
                    inserts: chain.clone(),
                });
            }
        }
        // A chain that was emptied.
        for (track, chain) in &current.chains {
            if !chain.is_empty() && mixer.chain(*track).is_empty() {
                ops.push(Op::SetChain {
                    track: *track,
                    inserts: Vec::new(),
                });
            }
        }
        for (track, sound) in &mixer.sounds {
            if current.sound(*track) != Some(sound) {
                ops.push(Op::SetSound {
                    track: *track,
                    sound: Some(sound.clone()),
                });
            }
        }
        for (track, _) in &current.sounds {
            if mixer.sound(*track).is_none() {
                ops.push(Op::SetSound {
                    track: *track,
                    sound: None,
                });
            }
        }
        if ops.is_empty() {
            return Ok(false);
        }
        for op in ops {
            self.document.apply_untracked(op)?;
        }
        self.document.take_changes();
        if quiet {
            self.flush_journal();
        } else {
            self.changed();
        }
        Ok(true)
    }

    /// Whether an edit (an undo or a redo) changed the mixer since the last call: the host
    /// then gives the player the song's amp settings (`player::Session::sync_amps`).
    pub fn take_mixer_changed(&mut self) -> bool {
        std::mem::take(&mut self.mixer_changed)
    }

    /// Turns the knobs of the `amp`-th built-in amp (counting only amps) on the chain of
    /// `track` (`None`: the master): one undo step (issue #382). Undo and redo change the
    /// document's mixer; the host then hands the amps' settings to the player
    /// ([`model::Mixer`], `player::Session::sync_amps`). False if nothing changed.
    pub fn set_amp(
        &mut self,
        track: Option<model::Id>,
        amp: u16,
        settings: model::AmpSpec,
    ) -> Result<bool, Error> {
        let current = self
            .document
            .score()
            .mixer
            .chain(track)
            .iter()
            .filter_map(|i| i.amp.as_ref())
            .nth(usize::from(amp));
        if current.is_none_or(|c| *c == settings) {
            return Ok(false);
        }
        self.document.apply(document::Op::SetAmp {
            track,
            amp,
            settings,
        })?;
        self.document.take_changes();
        self.changed();
        Ok(true)
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn open_timings(&self) -> OpenTimings {
        self.open_timings
    }

    /// The current view.
    pub fn mode(&self) -> ViewMode {
        self.mode
    }

    /// Starts a view: everything about the system(s), and the first columns. The horizontal
    /// view sends enough to fill `width` staff spaces; the page view cuts systems of `width`
    /// staff spaces (all columns are laid out for that) and sends the first systems. The rest
    /// comes through [`Engine::columns`].
    pub fn view(&mut self, width: f32, mode: ViewMode) -> Vec<u8> {
        let started = Instant::now();
        self.generation = next_generation();
        self.mode = mode;
        self.page_width = width;
        self.sent = vec![false; self.layout.column_count()];
        let score = self.document.score();
        let mut laid_out = Vec::new();
        match mode {
            ViewMode::Horizontal => {
                self.layout.clear_page();
                let mut x = 0.0;
                let mut next = 0;
                // A few columns at a time until the screen is full.
                while x < width && next < self.layout.column_count() {
                    let end = (next + 4).min(self.layout.column_count());
                    self.layout.lay_out(score, next..end);
                    for index in next..end {
                        x += self.layout.width_or_estimate(index);
                        laid_out.push(index);
                    }
                    next = end;
                }
            }
            ViewMode::Page => {
                self.layout.set_page(score, width);
                let end = self
                    .layout
                    .systems()
                    .get(2)
                    .map_or(self.layout.column_count(), |s| s.end);
                laid_out.extend(0..end);
                self.prepare(&laid_out);
            }
        }
        for &index in &laid_out {
            self.sent[index] = true;
        }
        let layout_time = micros(started);
        self.encode(
            FLAG_RESET | FLAG_OFFSETS,
            &laid_out,
            0.0,
            layout_time,
            started,
            Extras::default(),
        )
    }

    /// The view again, for a UI that kept what it had of view `generation` while the song
    /// was in the back (another tab was in front): if that view is still current (same
    /// generation and mode, and in the page view the same width), the answer has no
    /// `FLAG_RESET`, only the offsets and whatever changed meanwhile (the player's settings
    /// were written into the song when it went to the back), so the UI goes on with the
    /// columns it holds. Otherwise it is a new [`Engine::view`].
    pub fn resume(&mut self, generation: u32, width: f32, mode: ViewMode) -> Vec<u8> {
        let current = generation != 0
            && generation == self.generation
            && mode == self.mode
            && (mode == ViewMode::Horizontal || width == self.page_width);
        if !current {
            return self.view(width, mode);
        }
        let started = Instant::now();
        let (flags, columns) = self.relayout();
        if flags & FLAG_RESET != 0 {
            return self.view(width, mode);
        }
        let layout_time = micros(started);
        self.encode(
            flags,
            &columns,
            0.0,
            layout_time,
            started,
            Extras::default(),
        )
    }

    /// The columns in `range`, laid out now if they aren't yet, with the current offsets.
    pub fn columns(&mut self, range: Range<usize>) -> Vec<u8> {
        let started = Instant::now();
        let range =
            range.start.min(self.layout.column_count())..range.end.min(self.layout.column_count());
        self.layout.lay_out(self.document.score(), range.clone());
        let columns: Vec<usize> = range.collect();
        self.prepare(&columns);
        for &index in &columns {
            self.sent[index] = true;
        }
        let layout_time = micros(started);
        self.encode(
            FLAG_OFFSETS,
            &columns,
            0.0,
            layout_time,
            started,
            Extras::default(),
        )
    }

    /// Performs an edit command in its binary form: the legacy command of [`protocol`] (52
    /// bytes, first byte 1 to 4) or an editor command of [`edit`] (first byte `0xE0`).
    pub fn edit(&mut self, bytes: &[u8]) -> Result<Vec<u8>, Error> {
        if bytes.first() == Some(&edit::MARKER) {
            let command = edit::decode_edit(bytes).ok_or(Error::InvalidCommand(bytes.len()))?;
            return self.edit_v2(&command);
        }
        let command = decode_command(bytes).ok_or(Error::InvalidCommand(bytes.len()))?;
        self.edit_command(&command)
    }

    /// Performs an editor command and answers with the update, including where the cursor
    /// ends up.
    pub fn edit_v2(&mut self, command: &edit::EditCommand) -> Result<Vec<u8>, Error> {
        Ok(self.edit_v2_outcome(command)?.0)
    }

    /// Like [`Engine::edit_v2`], and also says what the command did (for tests and tools).
    pub fn edit_v2_outcome(
        &mut self,
        command: &edit::EditCommand,
    ) -> Result<(Vec<u8>, edit::Outcome), Error> {
        let started = Instant::now();
        let order: Vec<model::Id> = self.layout.model_staves().iter().map(|s| s.id).collect();
        let outcome = edit::perform(
            &mut self.document,
            &mut self.clipboard,
            &mut self.entry,
            &order,
            command,
        )?;
        let operation = micros(started);
        let layout_started = Instant::now();
        let (flags, columns) = self.relayout();
        let layout_time = micros(layout_started);
        let cursor = outcome.cursor.map(|c| {
            let column = self.column_of(c.bar);
            (c, column)
        });
        let problem = outcome
            .problems
            .first()
            .map(|(p, d)| (*p as u32, d.as_str()));
        let message = self.encode(
            flags,
            &columns,
            operation,
            layout_time,
            started,
            Extras {
                cursor,
                selection: outcome.selection.as_ref(),
                problem,
            },
        );
        Ok((message, outcome))
    }

    /// The layout column that shows a bar: its master bar's, or the first one a meter region
    /// covers.
    fn column_of(&self, bar: model::Id) -> u32 {
        let score = self.document.score();
        score
            .master_bar_index(bar)
            .or_else(|| {
                score
                    .tracks
                    .iter()
                    .flat_map(|t| &t.staves)
                    .flat_map(|s| &s.regions)
                    .find(|r| r.bars.iter().any(|b| b.id == bar))
                    .and_then(|r| score.master_bar_index(r.first_bar))
            })
            .unwrap_or(0) as u32
    }

    /// Copies a selection (in the binary form of [`edit`]) into this window's clipboard and
    /// answers with JSON: `{"text": "<ASCII tab>", "bars": n, "staves": n, "kinds": [instrument kind
    /// of each clip staff: 0 fretted, 1 drums, 2 pitched], "pieces": [{"piece": kit index, "name":
    /// text}] (the drum pieces the clip uses)}`. The text is for
    /// the system clipboard; pasting it back into this window pastes the exact copy.
    pub fn copy(&mut self, selection: &[u8]) -> Result<String, Error> {
        let selection =
            edit::decode_selection(selection).ok_or(Error::InvalidCommand(selection.len()))?;
        let clip =
            edit::copy(self.document.score(), &selection).map_err(|_| Error::NothingToCopy)?;
        let bars = if clip.whole_bars {
            clip.master.len()
        } else {
            clip.bar_lines.len() + 1
        };
        let kinds: Vec<String> = clip
            .staves
            .iter()
            .map(|s| (s.kind as u8).to_string())
            .collect();
        let pieces: Vec<String> = clip
            .pieces
            .iter()
            .map(|(piece, name)| format!("{{\"piece\":{piece},\"name\":{}}}", json_string(name)))
            .collect();
        let json = format!(
            "{{\"text\":{},\"bars\":{},\"staves\":{},\"kinds\":[{}],\"pieces\":[{}]}}",
            json_string(&clip.text),
            bars,
            clip.staves.len(),
            kinds.join(","),
            pieces.join(",")
        );
        self.clipboard = Some(clip);
        Ok(json)
    }

    /// The clipboard's contents as text another window can paste (a header line and the clip
    /// in the document's value encoding, base64).
    pub fn clipboard_text(&self) -> Option<String> {
        self.clipboard.as_ref().map(edit::Clip::to_text)
    }

    pub fn edit_command(&mut self, command: &Command) -> Result<Vec<u8>, Error> {
        let started = Instant::now();
        let voice = VoiceRef {
            staff: command.staff,
            bar: command.bar,
            voice: command.voice,
        };
        let beat = BeatRef {
            voice,
            beat: command.beat,
        };
        match (command.kind, command.note) {
            (CommandKind::SetFret, Some(note)) => {
                self.document.apply(Op::SetPitch {
                    note: NoteRef { beat, note },
                    pitch: NotePitch::Fretted {
                        string: command.string,
                        fret: command.fret,
                    },
                })?;
            }
            (CommandKind::SetFret, None) => {
                self.document.apply(Op::AddNote {
                    beat,
                    pitch: NotePitch::Fretted {
                        string: command.string,
                        fret: command.fret,
                    },
                })?;
            }
            (CommandKind::RemoveNote, Some(note)) => {
                self.document.apply(Op::RemoveNote {
                    note: NoteRef { beat, note },
                })?;
            }
            (CommandKind::RemoveNote, None) => {}
            (CommandKind::Undo, _) => {
                self.document.undo()?;
            }
            (CommandKind::Redo, _) => {
                self.document.redo()?;
            }
        }
        let operation = micros(started);

        let layout_started = Instant::now();
        let (flags, columns) = self.relayout();
        let layout_time = micros(layout_started);
        Ok(self.encode(
            flags,
            &columns,
            operation,
            layout_time,
            started,
            Extras::default(),
        ))
    }

    /// The shown tracks as indices into the score's tracks (None: all, also when the tracks
    /// that were shown are gone).
    fn shown_indices(&self) -> Option<Vec<usize>> {
        let ids = self.shown_tracks.as_ref()?;
        let score = self.document.score();
        let indices: Vec<usize> = score
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| ids.contains(&t.id))
            .map(|(i, _)| i)
            .collect();
        (!indices.is_empty()).then_some(indices)
    }

    /// Brings the layout up to date with what the document changed since the last call.
    /// Builds the layout again, for the tracks shown and in the current view mode.
    fn rebuild_layout(&mut self) {
        let options = Options {
            tracks: self.shown_indices(),
            ..self.layout.options().clone()
        };
        self.layout = Layout::new(self.document.score(), options);
        if self.mode == ViewMode::Page {
            self.layout.set_page(self.document.score(), self.page_width);
        }
        self.sent = vec![false; self.layout.column_count()];
        self.generation = next_generation();
    }

    /// Returns the update flags (`FLAG_RESET` if the structure changed, `FLAG_TITLE`,
    /// `FLAG_DIRTY`) and the columns the UI has to get again.
    fn relayout(&mut self) -> (u32, Vec<usize>) {
        let mut columns = Vec::new();
        let mut changed_natural = Vec::new();
        let mut flags = FLAG_OFFSETS;
        let changes = self.document.take_changes();
        if !changes.is_empty() {
            self.changed();
        }
        if changes.contains(&Change::Meta) {
            flags |= FLAG_TITLE;
        }
        if changes.contains(&Change::Mixer) {
            self.mixer_changed = true;
        }
        // A column holds every staff of its bar: one layout per bar, however many staves
        // changed in it (a paste changes all of them).
        let mut laid_out_bars: Vec<model::Id> = Vec::new();
        let mut reset = false;
        for change in changes {
            match change {
                Change::Bar { staff, bar }
                    if self
                        .layout
                        .bar_needs_new_lanes(self.document.score(), staff, bar) =>
                {
                    // The staff's first use of a technique: a lane for it moves the staves.
                    reset = true;
                    break;
                }
                Change::Bar { bar, .. } | Change::MasterBar { bar } => {
                    if laid_out_bars.contains(&bar) {
                        continue;
                    }
                    laid_out_bars.push(bar);
                    let changed = self.layout.relayout_bar(self.document.score(), bar);
                    changed_natural.extend(changed.iter().copied());
                    columns.extend(changed);
                }
                // The tempo marks above the system: the bars that have or had one.
                Change::Tempo => {
                    let changed = self.layout.relayout_tempo(self.document.score());
                    changed_natural.extend(changed.iter().copied());
                    columns.extend(changed);
                }
                Change::Automation | Change::Meta | Change::Mixer => {}
                // The stylesheet's switches change what every column draws.
                Change::Tracks | Change::MasterBars | Change::Staff { .. } | Change::Style => {
                    reset = true;
                    break;
                }
            }
        }
        // The first ending, navigation mark or section, or the last one gone: the lanes above
        // the staves change, which moves every staff.
        if reset || self.layout.system_lanes_outdated(self.document.score()) {
            // A new view. The UI asks for its columns again.
            self.rebuild_layout();
            flags |= FLAG_RESET;
            columns.clear();
            changed_natural.clear();
        }
        if self.mode == ViewMode::Page && !changed_natural.is_empty() {
            columns = self.rebreak(&changed_natural);
        }
        columns.sort_unstable();
        columns.dedup();
        self.prepare(&columns);
        for &index in &columns {
            self.sent[index] = true;
        }
        (flags, columns)
    }

    /// The page view after columns changed: breaks again from the first of them and returns
    /// the columns the UI has to get again: in a system whose breaks or scale are new, all
    /// that the UI holds; in the others the columns that changed.
    fn rebreak(&mut self, changed: &[usize]) -> Vec<usize> {
        let first = changed.iter().copied().min().unwrap_or(0);
        let last = changed.iter().copied().max().unwrap_or(0);
        let old = self.layout.systems().to_vec();
        let updated = self.layout.rebreak(self.document.score(), first..last + 1);
        let mut columns = Vec::new();
        for system in &self.layout.systems()[updated] {
            if old.contains(system) {
                columns.extend(
                    changed
                        .iter()
                        .copied()
                        .filter(|&i| (system.first..system.end).contains(&i)),
                );
            } else {
                columns.extend(
                    (system.first..system.end).filter(|&i| self.sent[i] || changed.contains(&i)),
                );
            }
        }
        columns
    }

    /// Lays out what the page view draws for `columns`: stretched columns, and the start of
    /// each system they begin. Nothing in the horizontal view.
    fn prepare(&mut self, columns: &[usize]) {
        if !self.layout.is_page() {
            return;
        }
        let score = self.document.score();
        self.layout.ensure_shown(score, columns);
        for &index in columns {
            if let Some((_, system)) = self.layout.system_of(index)
                && system.first == index
            {
                self.layout.ensure_start(score, index);
            }
        }
    }

    /// Where the playhead is drawn, in staff spaces from the start of the system, at
    /// `offset` whole notes into master bar `bar`: between the beats around that time,
    /// interpolated linearly. A column not laid out yet is interpolated over its estimated
    /// width.
    pub fn playhead_x(&self, bar: usize, offset: f64) -> Option<f32> {
        let score = self.document.score();
        let length = score
            .master_bars
            .get(bar)?
            .time_signature
            .bar_length()
            .to_f64();
        // In the page view: x within the bar's system, with the column stretched.
        let (left, scale): (f32, f32) = match self.layout.system_of(bar) {
            Some((_, system)) => (self.layout.column_offset(bar), system.scale),
            None => (
                (0..bar).map(|i| self.layout.width_or_estimate(i)).sum(),
                1.0,
            ),
        };
        let fixed = self.layout.column(bar).map_or(0.0, |c| c.fixed);
        let stretch = |x: f32| fixed + (x - fixed) * scale;
        let width = stretch(self.layout.width_or_estimate(bar));
        // (onset in whole notes, x in the column) of every beat drawn in this bar.
        let mut points: Vec<(f64, f32)> = vec![(length, width)];
        if let Some(column) = self.layout.column(bar) {
            let mut onsets = std::collections::HashMap::new();
            for staff in score.tracks.iter().flat_map(|t| &t.staves) {
                // Staves with their own bar lines (meter regions) don't follow master bars.
                if !staff.regions.is_empty() {
                    continue;
                }
                let Some(staff_bar) = staff.bars.get(bar) else {
                    continue;
                };
                for voice in &staff_bar.voices {
                    let mut at = timing::Rational::ZERO;
                    for beat in &voice.beats {
                        onsets.insert(beat.id, at.to_f64());
                        at += beat.bar_fill();
                    }
                }
            }
            points.extend(
                column
                    .beats
                    .iter()
                    .filter_map(|b| onsets.get(&b.beat).map(|&t| (t, stretch(b.x)))),
            );
        }
        // Without beats (a column not laid out yet), from the bar line.
        if points.len() == 1 {
            points.push((0.0, 0.0));
        }
        points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let offset = offset.clamp(0.0, length);
        // The last point at or before the offset (the leftmost beat at a time) and the first
        // point after it.
        let i = points.partition_point(|p| p.0 <= offset).max(1) - 1;
        let (t0, x0) = points[i];
        let (t1, x1) = points[i + 1..]
            .iter()
            .copied()
            .find(|p| p.0 > t0)
            .unwrap_or((length, width));
        let x0 = points[..=i]
            .iter()
            .filter(|p| p.0 == t0)
            .map(|p| p.1)
            .fold(x0, f32::min);
        let fraction = if t1 > t0 {
            ((offset - t0) / (t1 - t0)) as f32
        } else {
            0.0
        };
        Some(left + x0 + (x1 - x0) * fraction)
    }

    /// Where beat `beat` starts in master bar `bar`: whole notes from the bar's start (for a
    /// play from that beat). None if no staff that follows the master bars has the beat there
    /// (a staff with its own bar lines, a beat that is gone).
    pub fn beat_onset(&self, bar: usize, beat: model::Id) -> Option<f64> {
        let score = self.document.score();
        for staff in score.tracks.iter().flat_map(|t| &t.staves) {
            if !staff.regions.is_empty() {
                continue;
            }
            for voice in &staff.bars.get(bar)?.voices {
                let mut at = timing::Rational::ZERO;
                for b in &voice.beats {
                    if b.id == beat {
                        return Some(at.to_f64());
                    }
                    at += b.bar_fill();
                }
            }
        }
        None
    }

    /// The beat of voice `voice` of staff `staff` that plays at `offset` whole notes into
    /// master bar `bar`: the last one that starts at or before it (or the first, if none
    /// does). None if the staff has no beats there or its own bar lines.
    pub fn beat_at(
        &self,
        bar: usize,
        offset: f64,
        staff: model::Id,
        voice: u8,
    ) -> Option<model::Id> {
        let score = self.document.score();
        let staff = score
            .tracks
            .iter()
            .flat_map(|t| &t.staves)
            .find(|s| s.id == staff && s.regions.is_empty())?;
        let voice = staff
            .bars
            .get(bar)?
            .voices
            .iter()
            .find(|v| v.slot == voice)?;
        let mut at = timing::Rational::ZERO;
        let mut found = voice.beats.first()?.id;
        for b in &voice.beats {
            if at.to_f64() > offset + 1e-9 {
                break;
            }
            found = b.id;
            at += b.bar_fill();
        }
        Some(found)
    }

    fn encode(
        &self,
        flags: u32,
        columns: &[usize],
        operation: f32,
        layout: f32,
        started: Instant,
        extras: Extras,
    ) -> Vec<u8> {
        let encoding_started = Instant::now();
        let mut flags = flags;
        if self.dirty {
            flags |= FLAG_DIRTY;
        }
        if self.document.can_undo() {
            flags |= FLAG_CAN_UNDO;
        }
        if self.document.can_redo() {
            flags |= FLAG_CAN_REDO;
        }
        let mut message = encode_update(&Update {
            flags,
            generation: self.generation,
            timings: Timings {
                operation,
                layout,
                encoding: 0.0,
                total: 0.0,
            },
            score: self.document.score(),
            layout: &self.layout,
            columns,
            extras,
        });
        set_total(&mut message, micros(started), micros(encoding_started));
        message
    }
}

/// A document error: the thing a request names isn't there.
pub(crate) fn not_found(what: &'static str, id: model::Id) -> Error {
    document::Error::NotFound(what, id).into()
}

/// What the editor needs to know about the engine, as JSON: `{"maxFret": n,
/// "nativeExtension": "taktloft"}`.
/// The number of the next view, counted for all songs of the process.
fn next_generation() -> u32 {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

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

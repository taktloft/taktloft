// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The score as a collaborative document (plan §9; spike S1, ADR 0003).
//!
//! A [`Document`] keeps two representations of the same score:
//!
//! - the **store**, a [Loro](https://loro.dev) CRDT document. It is the source of truth: it
//!   is what gets saved, synced between band members and merged, and it carries the history;
//! - the **read model**, a plain [`model::Score`] that layout and playback read. It is never
//!   edited directly: after every change to the store (a local operation, an undo, updates
//!   from another replica) the document re-reads exactly the parts the store reports as
//!   changed.
//!
//! ```text
//!   Op ──▶ Document::apply ──▶ store (Loro) ──change events──▶ read model (Score)
//!                                ▲    │                            │
//!        updates from others ────┘    └──▶ snapshot, updates       └──▶ layout, playback
//! ```
//!
//! Edits are [`Op`]s that name what they change by ID, never by position (rule 1), so an
//! operation made on one replica means the same on every other. Each operation is one undo
//! step; undo only takes back this replica's own operations (see `ops.rs`).
//!
//! How the score is laid out in the store is described in `schema.rs`; how objects are
//! packed into values in [`codec`].
//!
//! **Format level.** The store records the format level of whoever wrote to it
//! ([`FORMAT_LEVEL`]; the `format` root map holds a key `level:<n>` for every level a writer
//! has reached, and the document's level is the largest). A change to the format that
//! older readers cannot read bumps the constant in the same commit, and an app refuses to
//! open a document whose level is above its own ([`Error::NewerFormat`]) instead of
//! misreading it. Concurrent writers merge to the union of the keys, so the level never goes
//! down.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use loro::event::{ContainerDiff, Diff};
use loro::{ContainerID, ExportMode, LoroDoc, Subscription, VersionVector};
use model::{Bar, Clef, Id, IdGen, Score, Section, Staff};

pub mod codec;
mod merge;
mod mixer;
mod ops;
mod schema;
mod style;

pub use merge::Override;
use ops::Action;
pub use ops::{
    BeatRef, NewStaff, NewTrack, NoteRef, Op, PointAt, SectionText, TrackProperty, VoiceRef,
};

/// The format level this version of the app writes and the newest it can read (see the
/// module documentation and `codec.rs`).
pub const FORMAT_LEVEL: u32 = 3;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// An operation names something that isn't in the document (any more).
    #[error("the {0} {1} does not exist")]
    NotFound(&'static str, Id),
    /// Something that was to be put back is already there.
    #[error("the {0} {1} exists already")]
    AlreadyExists(&'static str, Id),
    #[error("voice {0} does not exist: a bar has voices 0 to 3")]
    InvalidVoice(u8),
    #[error("this score can't become a document: {0}")]
    InvalidScore(String),
    #[error("the document is damaged: unexpected content where a {0} should be")]
    Damaged(&'static str),
    #[error(transparent)]
    Decode(#[from] codec::DecodeError),
    #[error("the document store failed: {0}")]
    Store(String),
    /// A note already sits on that string, pitch or drum piece of the target beat; nothing
    /// was changed.
    #[error("the target beat has a note there already")]
    Occupied,
    /// A track's only staff can't be removed.
    #[error("a track keeps at least one staff")]
    LastStaff,
    /// The document was written by a newer version of the app.
    #[error("the document was written by a newer version of the app (format level {level})")]
    NewerFormat { level: u32 },
}

// Loro's own error types are large and belong to Loro; callers only need the message.
impl From<loro::LoroError> for Error {
    fn from(error: loro::LoroError) -> Error {
        Error::Store(error.to_string())
    }
}

impl From<loro::LoroEncodeError> for Error {
    fn from(error: loro::LoroEncodeError) -> Error {
        Error::Store(error.to_string())
    }
}

/// What changed in the read model, for whoever keeps something derived from it (layout,
/// playback). Collected by the document and handed out by [`Document::take_changes`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Change {
    /// Tracks were added, removed or reordered, or a track's properties or staves changed.
    Tracks,
    /// Master bars were inserted, deleted, moved or changed (time signature, repeats,
    /// section, …). Bar indices and positions of everything may have shifted.
    MasterBars,
    /// One master bar's properties (repeats, directions, triplet feel, …) or its section
    /// changed; its time and key signature and the bar list did not. Only this bar and its
    /// neighbours need a new layout.
    MasterBar {
        bar: Id,
    },
    Tempo,
    /// An automation lane was added, removed or changed, or a track or master bar change
    /// moved or hid some of its points. Nothing in the layout.
    Automation,
    Meta,
    /// The mixer, the plugin inserts or the sound choices changed. Nothing in the layout.
    Mixer,
    /// The stylesheet changed.
    Style,
    /// Tuning, capo, meter regions or chords of a staff changed.
    Staff {
        staff: Id,
    },
    /// The content of one bar of one staff changed (notes, durations, clef). `bar` is a
    /// master bar ID or a local bar ID.
    Bar {
        staff: Id,
        bar: Id,
    },
}

/// A part of the store that changed and has to be read again. The variants are in the order
/// they must be handled in: tracks before their staves, bars before their voices.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Dirty {
    Tracks,
    Track(Id),
    MasterBars,
    Tempo,
    Automation,
    Meta,
    Mixer,
    Style,
    StaffProperties(Id),
    Regions(Id),
    Chords(Id),
    Clef { staff: Id, bar: Id },
    Voice { staff: Id, bar: Id, voice: u8 },
}

/// One replica of a score.
pub struct Document {
    store: LoroDoc,
    score: Score,
    /// Master bar ID → index in `score.master_bars`.
    bar_index: HashMap<Id, usize>,
    ids: IdGen,
    /// What takes back this replica's operations, oldest first. A step is one operation or
    /// one group; its actions are stored in the order they must be performed in.
    undo_steps: Vec<Vec<Action>>,
    /// What brings back the steps that were undone; emptied by every new operation.
    redo_steps: Vec<Vec<Action>>,
    /// Filled by the store's change events, emptied by `refresh`.
    dirty: Arc<Mutex<Vec<Dirty>>>,
    changes: Vec<Change>,
    /// The IDs the latest operation created, in order (see [`Document::created`]).
    last_created: Vec<Id>,
    /// While [`Document::group`] runs: what takes back the operations so far, in the order
    /// they were applied.
    group: Option<Vec<Action>>,
    /// Whether this session has made sure the store names the format level.
    level_written: bool,
    /// What [`Document::take_updates`] has handed out so far.
    taken: VersionVector,
    /// Keeps the event subscription alive for as long as the document.
    _subscription: Subscription,
}

impl Document {
    /// Turns an imported score into a new document. The score becomes the read model as it
    /// is; its objects keep their IDs.
    pub fn from_score(mut score: Score) -> Result<Document, Error> {
        check_score(&score)?;
        normalize(&mut score);
        let store = LoroDoc::new();
        store.set_record_timestamp(true);
        schema::write_score(&store, &score)?;
        schema::write_format_level(&store, FORMAT_LEVEL)?;
        store.commit();
        Ok(Document::new(store, score))
    }

    /// Opens a document from a snapshot written by [`Document::snapshot`] or
    /// [`Document::compact_snapshot`].
    pub fn open(snapshot: &[u8]) -> Result<Document, Error> {
        let store = LoroDoc::from_snapshot(snapshot)?;
        check_level(&store)?;
        let score = schema::read_score(&store)?;
        Ok(Document::new(store, score))
    }

    /// Like [`Document::open`], but with a session number of the caller's choice instead of
    /// a random one, so that a test with several replicas runs the same way every time
    /// (which of two simultaneous changes wins depends on the session numbers).
    ///
    /// Only for tests: two sessions that ever use the same number corrupt the document.
    #[doc(hidden)]
    pub fn open_as_session(snapshot: &[u8], session: u64) -> Result<Document, Error> {
        let store = LoroDoc::from_snapshot(snapshot)?;
        store.set_peer_id(session)?;
        check_level(&store)?;
        let score = schema::read_score(&store)?;
        Ok(Document::new(store, score))
    }

    fn new(store: LoroDoc, score: Score) -> Document {
        // Changes carry the time they were made, for the version history (plan §14.1).
        store.set_record_timestamp(true);
        let dirty = Arc::new(Mutex::new(Vec::new()));
        let sink = dirty.clone();
        let subscription = store.subscribe_root(Arc::new(move |event| {
            // A poisoned lock means another thread panicked while holding it; nothing
            // sensible is left to do with the document then.
            if let Ok(mut sink) = sink.lock() {
                for diff in &event.events {
                    collect_dirty(diff, &mut sink);
                }
            }
        }));

        let taken = store.oplog_vv();
        Document {
            taken,
            // Every session gets a fresh random peer ID from Loro; it doubles as the origin
            // of the IDs this session creates.
            ids: IdGen::new(store.peer_id()),
            bar_index: schema::index_master_bars(&score.master_bars),
            store,
            score,
            undo_steps: Vec::new(),
            redo_steps: Vec::new(),
            dirty,
            changes: Vec::new(),
            last_created: Vec::new(),
            group: None,
            level_written: false,
            _subscription: subscription,
        }
    }

    /// This replica's session number: the origin of the IDs it creates, and what an
    /// [`Override`] names as `lost` and `replaced_by`.
    pub fn session(&self) -> u64 {
        self.store.peer_id()
    }

    /// The read model: the score as it is now.
    pub fn score(&self) -> &Score {
        &self.score
    }

    /// Reads the whole score from the store again. The result always equals [`score`]
    /// (the tests check that after every kind of change); reading everything is far slower
    /// than keeping the read model up to date, so this is for tests and diagnostics.
    ///
    /// [`score`]: Document::score
    pub fn read_from_store(&self) -> Result<Score, Error> {
        schema::read_score(&self.store)
    }

    /// What changed in the read model since the last call, without duplicates.
    pub fn take_changes(&mut self) -> Vec<Change> {
        let mut changes = std::mem::take(&mut self.changes);
        changes.sort();
        changes.dedup();
        changes
    }

    /// The IDs the latest [`apply`](Document::apply), [`apply_group`](Document::apply_group),
    /// undo or redo created, in the order the operations created them: beats and then their
    /// notes for `InsertBeats`, bars for `InsertMasterBars`, the track and then its staves
    /// for `AddTrack`. (`SetVoice` gives its beats fresh IDs too, but doesn't list them.)
    pub fn created(&self) -> &[Id] {
        &self.last_created
    }

    /// Applies one editing operation: one undo step. Returns the ID of the object the
    /// operation created, if it creates one (the first of [`created`](Document::created)).
    ///
    /// On an error nothing was changed.
    pub fn apply(&mut self, op: Op) -> Result<Option<Id>, Error> {
        self.last_created.clear();
        let (created, undo) = self.perform_and_refresh(Action::Op(op))?;
        match &mut self.group {
            Some(group) => group.push(undo),
            None => self.push_undo_step(vec![undo]),
        }
        Ok(created)
    }

    /// Runs `work`, which applies operations one after the other (and can look at the result
    /// of each, for instance at [`Document::created`]), as a single undo step. If an
    /// operation fails, the ones before it stay applied, as one undo step, and the error is
    /// returned. Groups don't nest: inside a group, another one is just part of it.
    pub fn group<R>(
        &mut self,
        work: impl FnOnce(&mut Document) -> Result<R, Error>,
    ) -> Result<R, Error> {
        if self.group.is_some() {
            return work(self);
        }
        self.group = Some(Vec::new());
        let result = work(self);
        let mut step = self.group.take().unwrap_or_default();
        if !step.is_empty() {
            // Taking back happens in the opposite order.
            step.reverse();
            self.push_undo_step(step);
        }
        result
    }

    /// Applies several operations as a single undo step (a paste, for example).
    ///
    /// If an operation fails, the ones before it stay applied, as one undo step, and the
    /// error is returned.
    pub fn apply_group(&mut self, ops: Vec<Op>) -> Result<(), Error> {
        self.last_created.clear();
        let mut step = Vec::with_capacity(ops.len());
        let mut result = Ok(());
        for op in ops {
            match self.perform_and_refresh(Action::Op(op)) {
                Ok((_, undo)) => step.push(undo),
                Err(error) => {
                    result = Err(error);
                    break;
                }
            }
        }
        if !step.is_empty() {
            match &mut self.group {
                // The group reverses everything once, at its end.
                Some(group) => group.extend(step),
                None => {
                    // Taking back happens in the opposite order.
                    step.reverse();
                    self.push_undo_step(step);
                }
            }
        }
        result
    }

    /// Takes back this replica's latest operation. Operations of other replicas stay, also
    /// those made after it. Returns `false` if there is nothing to undo.
    ///
    /// Parts of the operation that others have made pointless in the meantime are skipped:
    /// a fret can't be set back on a note that somebody deleted.
    pub fn undo(&mut self) -> Result<bool, Error> {
        self.last_created.clear();
        let Some(step) = self.undo_steps.pop() else {
            return Ok(false);
        };
        let redo = self.perform_step(step)?;
        self.redo_steps.push(redo);
        Ok(true)
    }

    /// Applies the latest undone operation again. Returns `false` if there is nothing to
    /// redo.
    pub fn redo(&mut self) -> Result<bool, Error> {
        self.last_created.clear();
        let Some(step) = self.redo_steps.pop() else {
            return Ok(false);
        };
        let undo = self.perform_step(step)?;
        self.undo_steps.push(undo);
        Ok(true)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_steps.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_steps.is_empty()
    }

    /// Performs one action, commits it and brings the read model up to date, so that the
    /// next action sees its effect.
    fn perform_and_refresh(&mut self, action: Action) -> Result<(Option<Id>, Action), Error> {
        self.ensure_format_level()?;
        let outcome = self.perform(action)?;
        self.store.commit();
        self.refresh()?;
        Ok(outcome)
    }

    /// The first local change of a session writes the format level into the store, in the
    /// same commit as the change, if it isn't there yet (documents made before levels
    /// existed, or by an older version of the app).
    fn ensure_format_level(&mut self) -> Result<(), Error> {
        if !self.level_written {
            if !schema::has_format_level(&self.store, FORMAT_LEVEL) {
                schema::write_format_level(&self.store, FORMAT_LEVEL)?;
            }
            self.level_written = true;
        }
        Ok(())
    }

    /// Writes a format level into the store, as a writer of a newer version would. Only for
    /// tests of [`Error::NewerFormat`].
    #[doc(hidden)]
    pub fn write_format_level_for_tests(&mut self, level: u32) -> Result<(), Error> {
        schema::write_format_level(&self.store, level)?;
        self.store.commit();
        Ok(())
    }

    /// The format level the store names: the largest level any of its writers reached.
    pub fn format_level(&self) -> u32 {
        schema::read_format_level(&self.store)
    }

    /// Performs the actions of an undo or redo step and returns the step that takes them
    /// back again.
    fn perform_step(&mut self, step: Vec<Action>) -> Result<Vec<Action>, Error> {
        let mut inverse = Vec::with_capacity(step.len());
        for action in step {
            match self.perform_and_refresh(action) {
                Ok((_, undo)) => inverse.push(undo),
                // Somebody else's change got there first: nothing to take back here.
                Err(Error::NotFound(..) | Error::AlreadyExists(..) | Error::Occupied) => {}
                Err(error) => return Err(error),
            }
        }
        inverse.reverse();
        Ok(inverse)
    }

    /// Records how to take back an operation that was just applied.
    fn push_undo_step(&mut self, step: Vec<Action>) {
        self.redo_steps.clear();
        self.undo_steps.push(step);
        if self.undo_steps.len() > MAX_UNDO_STEPS {
            self.undo_steps.remove(0);
        }
    }

    /// The whole document with its history: what a native file stores.
    pub fn snapshot(&self) -> Result<Vec<u8>, Error> {
        Ok(self.store.export(ExportMode::Snapshot)?)
    }

    /// The document as it is now, without its history: about half the size, but it can no
    /// longer be merged with replicas that haven't seen everything in it.
    pub fn compact_snapshot(&self) -> Result<Vec<u8>, Error> {
        let now = self.store.oplog_frontiers();
        Ok(self.store.export(ExportMode::shallow_snapshot(&now))?)
    }

    /// Writes a mixer setting (`SetChannel`, `SetChain`, `SetSound`) that is not an undo step:
    /// moving a fader is not something Undo takes back (as in Guitar Pro), and the redo stack
    /// is kept.
    pub fn apply_untracked(&mut self, op: Op) -> Result<(), Error> {
        if !op.is_mixer() {
            return Err(Error::InvalidScore(
                "only mixer settings can be written without an undo step".into(),
            ));
        }
        self.last_created.clear();
        self.perform_and_refresh(Action::Op(op))?;
        Ok(())
    }

    /// What has been written since the last call (or since the document was opened or made),
    /// as updates for [`Store::import`] or [`Document::apply_updates`]; `None` if nothing.
    /// This is what the autosave journals: small, and cheap enough to call after every edit.
    pub fn take_updates(&mut self) -> Result<Option<Vec<u8>>, Error> {
        let now = self.store.oplog_vv();
        if now == self.taken {
            return Ok(None);
        }
        let updates = self.store.export(ExportMode::updates(&self.taken))?;
        self.taken = now;
        Ok(Some(updates))
    }

    /// Which changes this replica has seen. Send it to another replica and it can answer
    /// with exactly the updates that are missing here ([`Document::updates_since`]).
    pub fn version(&self) -> Vec<u8> {
        self.store.oplog_vv().encode()
    }

    /// Everything this replica has that a replica at `version` lacks.
    pub fn updates_since(&self, version: &[u8]) -> Result<Vec<u8>, Error> {
        let version = VersionVector::decode(version)?;
        Ok(self.store.export(ExportMode::updates(&version))?)
    }

    /// Merges updates from another replica. Applying the same updates twice, or in a
    /// different order than they were made, is harmless.
    ///
    /// Returns the changes the merge threw away: where this replica and the sender changed
    /// the same beat without having seen each other's change, one change replaced the
    /// other; where one changed a beat the other deleted, the change is gone (see
    /// [`Override`]). Empty when the sender had seen everything here.
    pub fn apply_updates(&mut self, updates: &[u8]) -> Result<Vec<Override>, Error> {
        let before = self.before_merge();
        self.store.import(updates)?;
        // The read model still shows the state before the merge here; the overrides are
        // judged against it and, after the refresh, against the merged one.
        let candidates = self.find_conflicts(&before);
        self.refresh()?;
        Ok(self.judge(candidates?))
    }

    // ---- Keeping the read model up to date ------------------------------------------------

    /// Re-reads from the store whatever its change events reported since the last call.
    fn refresh(&mut self) -> Result<(), Error> {
        let mut dirty = match self.dirty.lock() {
            Ok(mut dirty) => std::mem::take(&mut *dirty),
            Err(_) => return Err(Error::Store("the change list is poisoned".to_string())),
        };
        // Sorting puts the entries in the order they must be handled in (see `Dirty`).
        dirty.sort();
        dirty.dedup();
        for entry in dirty {
            match entry {
                Dirty::Tracks => self.reload_track_list()?,
                Dirty::Track(track) => self.reload_track(track)?,
                Dirty::MasterBars => self.reload_master_bars()?,
                Dirty::Tempo => self.reload_tempo()?,
                Dirty::Automation => self.reload_automation()?,
                Dirty::Meta => {
                    self.score.meta = schema::read_meta(&self.store)?;
                    self.changes.push(Change::Meta);
                }
                Dirty::Mixer => {
                    self.score.mixer = mixer::read_mixer(&self.store);
                    self.changes.push(Change::Mixer);
                }
                Dirty::Style => {
                    self.score.stylesheet = style::read_stylesheet(&self.store);
                    self.changes.push(Change::Style);
                }
                Dirty::StaffProperties(staff) => {
                    let (tuning, capo_fret) = schema::read_staff_properties(&self.store, staff)?;
                    if let Some(target) = self.staff_mut(staff) {
                        target.tuning = tuning;
                        target.capo_fret = capo_fret;
                        self.changes.push(Change::Staff { staff });
                    }
                }
                Dirty::Regions(staff) => {
                    let regions = schema::read_regions(&self.store, staff)?;
                    if let Some(target) = self.staff_mut(staff) {
                        target.regions = regions;
                        self.changes.push(Change::Staff { staff });
                    }
                }
                Dirty::Chords(staff) => {
                    let chords = schema::read_chords(&self.store, staff)?;
                    if let Some(target) = self.staff_mut(staff) {
                        target.chords = chords;
                        self.changes.push(Change::Staff { staff });
                    }
                }
                Dirty::Clef { staff, bar } => {
                    let clef = schema::read_clef(&self.store, staff, bar)?;
                    self.update_clef(staff, bar, clef);
                }
                Dirty::Voice { staff, bar, voice } => {
                    let beats = schema::read_voice(&self.store, staff, bar, voice)?;
                    if let Some(target) = self.bar_mut(staff, bar) {
                        schema::set_voice(target, voice, beats);
                        self.changes.push(Change::Bar { staff, bar });
                    }
                }
            }
        }
        Ok(())
    }

    /// The clef of a master-grid bar. Local bars keep their clef in their region, which is
    /// re-read as a whole.
    fn update_clef(&mut self, staff: Id, bar: Id, clef: Clef) {
        let Some(&index) = self.bar_index.get(&bar) else {
            return;
        };
        if let Some(target) = self.staff_mut(staff) {
            target.bars[index].clef = clef;
            self.changes.push(Change::Bar { staff, bar });
        }
    }

    /// The list of tracks changed: keep the tracks we have, read the new ones.
    fn reload_track_list(&mut self) -> Result<(), Error> {
        let ids = schema::read_track_ids(&self.store)?;
        let mut known: HashMap<Id, model::Track> = std::mem::take(&mut self.score.tracks)
            .into_iter()
            .map(|track| (track.id, track))
            .collect();
        for id in ids {
            let track = match known.remove(&id) {
                Some(track) => track,
                None => {
                    schema::read_track(&self.store, id, &self.score.master_bars, &self.bar_index)?
                }
            };
            self.score.tracks.push(track);
        }
        self.changes.push(Change::Tracks);
        // Lanes of removed tracks are hidden, and back with the track (undo).
        self.reload_automation()
    }

    /// A track's properties or its list of staves changed.
    fn reload_track(&mut self, id: Id) -> Result<(), Error> {
        let Some(position) = self.score.tracks.iter().position(|track| track.id == id) else {
            // Not in the track list (deleted, or not listed yet): nothing to show.
            return Ok(());
        };
        let (mut track, staff_ids) = schema::read_track_properties(&self.store, id)?;
        let mut known: HashMap<Id, Staff> = std::mem::take(&mut self.score.tracks[position].staves)
            .into_iter()
            .map(|staff| (staff.id, staff))
            .collect();
        for staff_id in staff_ids {
            let staff = match known.remove(&staff_id) {
                Some(staff) => staff,
                None => schema::read_staff(
                    &self.store,
                    staff_id,
                    &self.score.master_bars,
                    &self.bar_index,
                )?,
            };
            track.staves.push(staff);
        }
        self.score.tracks[position] = track;
        self.changes.push(Change::Tracks);
        Ok(())
    }

    /// The list of master bars changed. Every staff keeps the bars it has, in the new order,
    /// and reads the ones that are new (inserted, or back after an undo).
    fn reload_master_bars(&mut self) -> Result<(), Error> {
        let (master_bars, sections) = schema::read_master_bars(&self.store)?;
        let same_bars = master_bars.len() == self.score.master_bars.len()
            && master_bars
                .iter()
                .zip(&self.score.master_bars)
                .all(|(new, old)| new.id == old.id);
        if !same_bars {
            let old_ids: Vec<Id> = self.score.master_bars.iter().map(|bar| bar.id).collect();
            for track in &mut self.score.tracks {
                for staff in &mut track.staves {
                    let mut known: HashMap<Id, Bar> = old_ids
                        .iter()
                        .copied()
                        .zip(std::mem::take(&mut staff.bars))
                        .collect();
                    for master in &master_bars {
                        let bar = match known.remove(&master.id) {
                            Some(bar) => bar,
                            None => schema::read_bar(&self.store, staff.id, master.id)?,
                        };
                        staff.bars.push(bar);
                    }
                }
            }
            self.bar_index = schema::index_master_bars(&master_bars);
        }
        if same_bars {
            self.report_master_bar_changes(&master_bars, &sections);
        } else {
            self.changes.push(Change::MasterBars);
        }
        self.score.master_bars = master_bars;
        self.score.sections = sections;
        // Tempo changes and automation points are anchored to master bars by ID; their bar
        // indices follow.
        self.reload_tempo()?;
        self.reload_automation()
    }

    /// The master bars are the same ones as before: a changed time or key signature moves
    /// everything ([`Change::MasterBars`]); any other change concerns its own bar only.
    fn report_master_bar_changes(
        &mut self,
        master_bars: &[model::MasterBar],
        sections: &[Section],
    ) {
        let mut reset = false;
        let mut changed = Vec::new();
        for (new, old) in master_bars.iter().zip(&self.score.master_bars) {
            if new.time_signature != old.time_signature || new.key_signature != old.key_signature {
                reset = true;
            } else if new != old {
                changed.push(new.id);
            }
        }
        // A section that differs from the one at the same bar, in either list.
        for (list, other) in [
            (sections, &self.score.sections[..]),
            (&self.score.sections[..], sections),
        ] {
            for section in list {
                if !other.contains(section)
                    && let Some(bar) = master_bars.get(section.first_bar)
                {
                    changed.push(bar.id);
                }
            }
        }
        if reset {
            self.changes.push(Change::MasterBars);
        } else {
            self.changes
                .extend(changed.into_iter().map(|bar| Change::MasterBar { bar }));
        }
    }

    fn reload_tempo(&mut self) -> Result<(), Error> {
        self.score.tempo_changes = schema::read_tempo(&self.store, &self.bar_index)?;
        self.changes.push(Change::Tempo);
        Ok(())
    }

    fn reload_automation(&mut self) -> Result<(), Error> {
        let tracks: Vec<Id> = self.score.tracks.iter().map(|track| track.id).collect();
        let lanes = schema::read_automation(&self.store, &self.bar_index, &tracks)?;
        if lanes != self.score.automation {
            self.score.automation = lanes;
            self.changes.push(Change::Automation);
        }
        Ok(())
    }

    fn staff(&self, id: Id) -> Option<&Staff> {
        self.score
            .tracks
            .iter()
            .flat_map(|track| track.staves.iter())
            .find(|staff| staff.id == id)
    }

    fn staff_mut(&mut self, id: Id) -> Option<&mut Staff> {
        self.score
            .tracks
            .iter_mut()
            .flat_map(|track| track.staves.iter_mut())
            .find(|staff| staff.id == id)
    }

    /// A bar of a staff by the ID of its master bar or local bar.
    fn bar_mut(&mut self, staff: Id, bar: Id) -> Option<&mut Bar> {
        let index = self.bar_index.get(&bar).copied();
        let staff = self.staff_mut(staff)?;
        match index {
            Some(index) => staff.bars.get_mut(index),
            None => schema::local_bar_mut(staff, bar),
        }
    }
}

/// How many operations can be undone.
const MAX_UNDO_STEPS: usize = 1000;

/// Translates one change event of the store into the parts of the read model to re-read.
fn collect_dirty(diff: &ContainerDiff, dirty: &mut Vec<Dirty>) {
    let ContainerID::Root { name, .. } = diff.target else {
        return;
    };
    let Some(container) = schema::parse_container_name(name) else {
        return;
    };
    match container {
        schema::Container::Meta => dirty.push(Dirty::Meta),
        schema::Container::MasterBars => dirty.push(Dirty::MasterBars),
        schema::Container::Tempo => dirty.push(Dirty::Tempo),
        schema::Container::Automation => dirty.push(Dirty::Automation),
        schema::Container::Tracks => dirty.push(Dirty::Tracks),
        // The format level is read when a document is opened and written by `perform`.
        schema::Container::Format => {}
        schema::Container::Mixer => dirty.push(Dirty::Mixer),
        schema::Container::Style => dirty.push(Dirty::Style),
        schema::Container::Track(track) => dirty.push(Dirty::Track(track)),
        schema::Container::Voice { staff, bar, voice } => {
            dirty.push(Dirty::Voice { staff, bar, voice });
        }
        schema::Container::Staff(staff) => {
            let Diff::Map(delta) = &diff.diff else {
                return;
            };
            for key in delta.updated.keys() {
                match schema::parse_staff_key(key) {
                    Some(schema::StaffKey::Tuning | schema::StaffKey::Capo) => {
                        dirty.push(Dirty::StaffProperties(staff));
                    }
                    Some(schema::StaffKey::Bar(bar)) => dirty.push(Dirty::Clef { staff, bar }),
                    Some(schema::StaffKey::Voice { bar, voice }) => {
                        dirty.push(Dirty::Voice { staff, bar, voice });
                    }
                    Some(schema::StaffKey::Region(_)) => dirty.push(Dirty::Regions(staff)),
                    Some(schema::StaffKey::Chord(_)) => dirty.push(Dirty::Chords(staff)),
                    // Written once, when the track is added; no operation changes it.
                    Some(schema::StaffKey::DefaultClef) | None => {}
                }
            }
        }
    }
}

/// Refuses a store that a newer version of the app has written to.
fn check_level(store: &LoroDoc) -> Result<(), Error> {
    let level = schema::read_format_level(store);
    if level > FORMAT_LEVEL {
        Err(Error::NewerFormat { level })
    } else {
        Ok(())
    }
}

/// Checks what [`Document::from_score`] relies on. Importers produce scores that pass; a
/// failure here is a bug in an importer, reported instead of stored.
pub fn check_score(score: &Score) -> Result<(), Error> {
    let invalid = |message: String| Err(Error::InvalidScore(message));
    let bar_count = score.master_bars.len();
    for (index, section) in score.sections.iter().enumerate() {
        if section.first_bar >= bar_count {
            return invalid(format!("section {index} starts after the last bar"));
        }
        if index > 0 && score.sections[index - 1].first_bar >= section.first_bar {
            return invalid(format!(
                "section {index} doesn't start after the section before it"
            ));
        }
        if section.groove.is_some_and(|g| !g.is_valid()) {
            return invalid(format!("the groove of section {index} is out of range"));
        }
    }
    for (index, change) in score.tempo_changes.iter().enumerate() {
        if change.bar >= bar_count {
            return invalid(format!("tempo change {index} is after the last bar"));
        }
    }
    for lane in &score.automation {
        if let Some(track) = lane.target.track()
            && !score.tracks.iter().any(|t| t.id == track)
        {
            return invalid(format!("the automation lane {} is of no track", lane.id));
        }
        if score
            .automation
            .iter()
            .any(|other| other.id != lane.id && other.target == lane.target)
        {
            return invalid(format!(
                "two automation lanes have the target of {}",
                lane.id
            ));
        }
        for point in &lane.points {
            if point.bar >= bar_count {
                return invalid(format!("a point of lane {} is after the last bar", lane.id));
            }
            if !lane.target.accepts(point.value) {
                return invalid(format!("a point of lane {} is out of range", lane.id));
            }
        }
    }
    for (track_index, track) in score.tracks.iter().enumerate() {
        for staff in &track.staves {
            if staff.bars.len() != bar_count {
                return invalid(format!(
                    "a staff of track {track_index} has {} bars, the score has {bar_count}",
                    staff.bars.len()
                ));
            }
            for chord in &staff.chords {
                check_chord(chord)?;
            }
            let local_bars = staff
                .regions
                .iter()
                .flat_map(|region| region.bars.iter())
                .map(|local| &local.bar);
            for bar in staff.bars.iter().chain(local_bars) {
                for (index, voice) in bar.voices.iter().enumerate() {
                    if voice.slot >= schema::VOICES_PER_BAR {
                        return invalid(format!(
                            "track {track_index} has a voice {}; a bar has voices 0 to 3",
                            voice.slot
                        ));
                    }
                    if bar.voices[..index].iter().any(|v| v.slot == voice.slot) {
                        return invalid(format!(
                            "track {track_index} has a bar with voice {} twice",
                            voice.slot
                        ));
                    }
                    if voice
                        .beats
                        .iter()
                        .any(|beat| check_lyrics(&beat.lyrics).is_err())
                    {
                        return invalid(format!(
                            "track {track_index} has a beat with too many lyric lines"
                        ));
                    }
                    if voice.beats.iter().any(|beat| beat.notes.len() > 255) {
                        return invalid(format!(
                            "track {track_index} has a beat with more than 255 notes"
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Refuses lyrics the codec can't store: more lines than a beat has.
pub(crate) fn check_lyrics(lyrics: &[String]) -> Result<(), Error> {
    if lyrics.len() > model::MAX_LYRIC_LINES {
        return Err(Error::InvalidScore(format!(
            "a beat can't have more than {} lyric lines",
            model::MAX_LYRIC_LINES
        )));
    }
    Ok(())
}

/// The most strings, fingers and barres a chord diagram can have.
const MAX_CHORD_STRINGS: usize = 32;

/// Refuses a chord the codec can't store.
pub(crate) fn check_chord(chord: &model::Chord) -> Result<(), Error> {
    let d = &chord.diagram;
    if d.frets.len() > MAX_CHORD_STRINGS
        || d.fingers.len() > MAX_CHORD_STRINGS
        || d.barres.len() > MAX_CHORD_STRINGS
        || d.frets.iter().flatten().any(|&fret| fret == u8::MAX)
    {
        return Err(Error::InvalidScore(
            "a chord diagram has too many strings or frets".to_string(),
        ));
    }
    Ok(())
}

/// Brings a score into the form the read model always has, so that a document made from a
/// score equals the same document opened from its snapshot.
fn normalize(score: &mut Score) {
    score
        .tempo_changes
        .sort_by_key(|change| (change.bar, change.offset, change.id));
    score.automation.sort_by_key(|lane| lane.id);
    score.automation.iter_mut().for_each(|lane| lane.sort());
    for staff in score.tracks.iter_mut().flat_map(|t| t.staves.iter_mut()) {
        staff.regions.sort_by_key(|region| region.id);
        staff.chords.sort_by_key(|chord| chord.id);
        let local_bars = staff
            .regions
            .iter_mut()
            .flat_map(|region| region.bars.iter_mut())
            .map(|local| &mut local.bar);
        for bar in staff.bars.iter_mut().chain(local_bars) {
            bar.voices.retain(|voice| !voice.beats.is_empty());
            bar.voices.sort_by_key(|voice| voice.slot);
        }
    }
}

/// A copy of a document's store without a read model: it takes in updates and writes
/// snapshots. The autosave keeps one on its own thread, so that saving never has to touch
/// the document that is being edited.
pub struct Store {
    store: LoroDoc,
}

impl Store {
    /// A store from a snapshot of [`Document::snapshot`].
    pub fn from_snapshot(snapshot: &[u8]) -> Result<Store, Error> {
        let store = LoroDoc::from_snapshot(snapshot)?;
        check_level(&store)?;
        Ok(Store { store })
    }

    /// Merges updates from [`Document::take_updates`].
    pub fn import(&mut self, updates: &[u8]) -> Result<(), Error> {
        self.store.import(updates)?;
        Ok(())
    }

    /// The whole store with its history, like [`Document::snapshot`].
    pub fn snapshot(&self) -> Result<Vec<u8>, Error> {
        Ok(self.store.export(ExportMode::Snapshot)?)
    }
}

impl Document {
    /// A handle on this document's store that another thread can export a snapshot from (it
    /// shares the store: the export waits for a moment where nothing is being written). The
    /// autosave takes its first snapshot this way, so that opening a song doesn't wait for it.
    pub fn store_handle(&self) -> Store {
        Store {
            store: self.store.clone(),
        }
    }
}

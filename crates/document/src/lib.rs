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

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use loro::{ExportMode, LoroDoc, Subscription, VersionVector};
use model::{Bar, Beat, Id, IdGen, Score, Staff};

mod check;
pub mod codec;
mod footprint;
mod history;
mod merge;
mod mixer;
mod mixsteps;
mod ops;
mod order;
mod patch;
mod refresh;
mod schema;
mod step;
mod store;
mod style;

pub use check::check_score;
pub(crate) use check::{check_chord, check_lyrics};
use footprint::Footprint;
pub use history::StepInfo;
pub use merge::Override;
use ops::Action;
pub use ops::{
    BeatRef, Knob, NewStaff, NewTrack, NoteRef, Op, PointAt, SectionText, SetKnob, TrackProperty,
    VoiceRef,
};
use refresh::{Dirty, collect_dirty};
pub use step::{Replay, StepKind, Touched};
use step::{Step, value_of};
pub use store::Store;

/// The format level this version of the app writes and the newest it can read (see the
/// module documentation and `codec.rs`). Level 5: automation lanes of a drum's volume, and
/// volumes down to -100 dB (#695). Level 4: instruments store their SoundFont bank or drum kit
/// (#487).
pub const FORMAT_LEVEL: u32 = 5;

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

/// One replica of a score.
pub struct Document {
    store: LoroDoc,
    /// Held from an edit's first write until the read model has it, and by another thread's
    /// export ([`Document::store_handle`]). An export commits what has been written so far and
    /// then reports the change on its own thread: without taking turns, that can be after
    /// `refresh` has looked, and the edit would be missing from the read model (#939).
    turn: Arc<Mutex<()>>,
    score: Score,
    /// Master bar ID → index in `score.master_bars`.
    bar_index: HashMap<Id, usize>,
    ids: IdGen,
    /// What takes back this replica's operations, oldest first. A step is one operation or
    /// one group; its actions are stored in the order they must be performed in.
    undo_steps: Vec<Step>,
    /// How many undo steps were ever recorded: tells whether a step is the one a caller
    /// expects to be the latest ([`Document::apply_to_latest_step`]).
    steps_recorded: u64,
    /// What brings back the steps that were undone; emptied by every new operation.
    redo_steps: Vec<Step>,
    /// What the latest undo or redo did ([`Document::take_replay`]).
    replay: Option<Replay>,
    /// The knobs for the player to set ([`Document::take_set_knobs`]).
    set_knobs: Vec<SetKnob>,
    /// Filled by the store's change events, emptied by `refresh`.
    dirty: Arc<Mutex<Vec<Dirty>>>,
    changes: Vec<Change>,
    /// The voices that changed, as they were before (see [`Document::take_replaced_voices`]).
    replaced: BTreeMap<(Id, Id, u8), Vec<Beat>>,
    /// The IDs the latest operation created, in order (see [`Document::created`]).
    last_created: Vec<Id>,
    /// While [`Document::group`] runs: what takes back the operations so far, in the order
    /// they were applied.
    group: Option<Vec<Action>>,
    /// What the step being recorded is called: the weightiest of its operations so far.
    recording: Option<StepKind>,
    /// What the step being recorded has changed so far.
    footprint: Footprint,
    /// The order of what was taken from the lists.
    orders: order::Orders,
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
            turn: Arc::default(),
            score,
            undo_steps: Vec::new(),
            steps_recorded: 0,
            redo_steps: Vec::new(),
            replay: None,
            set_knobs: Vec::new(),
            dirty,
            changes: Vec::new(),
            replaced: BTreeMap::new(),
            last_created: Vec::new(),
            group: None,
            footprint: Footprint::default(),
            orders: order::Orders::default(),
            recording: None,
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

    /// The voices that changed since the last call, by (staff, bar, voice), each with the beats
    /// it had before the first of those changes. A voice of a bar that is new since then (a
    /// whole staff or bar read for the first time) is not listed.
    pub fn take_replaced_voices(&mut self) -> BTreeMap<(Id, Id, u8), Vec<Beat>> {
        std::mem::take(&mut self.replaced)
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
        let (created, undo) = self.perform_recorded(op)?;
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
        if step.is_empty() {
            self.recording = None;
            self.footprint = Footprint::default();
        } else {
            // Taking back happens in the opposite order.
            step.reverse();
            self.push_undo_step(step);
        }
        result
    }

    /// Like [`group`](Document::group), but if `work` fails, what it applied is taken back at
    /// once: the score and the undo and redo steps are as before. (Inside a group, it is just
    /// part of that group.)
    pub fn group_or_nothing<R, E: From<Error>>(
        &mut self,
        work: impl FnOnce(&mut Document) -> Result<R, E>,
    ) -> Result<R, E> {
        if self.group.is_some() {
            return work(self);
        }
        self.group = Some(Vec::new());
        let result = work(self);
        let mut step = self.group.take().unwrap_or_default();
        // Taking back happens in the opposite order.
        step.reverse();
        if result.is_err() {
            // Nobody undid anything: no step, and no place to go to.
            self.footprint = Footprint::default();
            let replay = self.replay.take();
            let kind = self.recording.take().unwrap_or(StepKind::BeatProperties);
            self.perform_step(
                Step {
                    id: 0,
                    kind,
                    actions: step,
                    footprint: Footprint::default(),
                    with: None,
                },
                true,
            )?;
            self.replay = replay;
        } else if !step.is_empty() {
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
            match self.perform_recorded(op) {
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

    pub fn can_undo(&self) -> bool {
        !self.undo_steps.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_steps.is_empty()
    }

    /// Performs an operation and notes, for the step being recorded, what it is and changed.
    fn perform_recorded(&mut self, op: Op) -> Result<(Option<Id>, Action), Error> {
        let kind = StepKind::of(&op);
        let mut footprint = Footprint::default();
        footprint.before(self, &op);
        let (created, undo) = self.perform_and_refresh(Action::Op(op))?;
        footprint.add(self, &undo);
        self.footprint.append(footprint);
        self.recording = self.recording.max(Some(kind));
        Ok((created, undo))
    }

    /// Performs one action, commits it and brings the read model up to date, so that the
    /// next action sees its effect.
    fn perform_and_refresh(&mut self, action: Action) -> Result<(Option<Id>, Action), Error> {
        let turn = self.turn.clone();
        let _turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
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
    /// back again. What it did is noted for [`Document::take_replay`].
    fn perform_step(&mut self, step: Step, undone: bool) -> Result<Step, Error> {
        let mut inverse = Vec::with_capacity(step.actions.len());
        let mut touched = Touched::default();
        let single = (step.actions.len() == 1).then(|| step.actions.first().and_then(value_of));
        for action in step.actions {
            let mut named = Touched::default();
            named.add(&action);
            match self.perform_and_refresh(action) {
                Ok((_, undo)) => {
                    named.add(&undo);
                    named.add_replaced(&undo);
                    touched.append(named);
                    inverse.push(undo);
                }
                // Somebody else's change got there first: nothing to take back here.
                Err(Error::NotFound(..) | Error::AlreadyExists(..) | Error::Occupied) => {}
                Err(error) => return Err(error),
            }
        }
        inverse.reverse();
        let before = inverse.first().and_then(value_of);
        self.replay = Some(Replay {
            step: step.id,
            undone,
            kind: step.kind,
            values: before.zip(single.flatten()),
            touched,
            also: 0,
        });
        Ok(Step {
            id: step.id,
            kind: step.kind,
            actions: inverse,
            footprint: step.footprint,
            with: step.with,
        })
    }

    /// What the latest undo or redo did, once: `None` if there was none since the last call.
    pub fn take_replay(&mut self) -> Option<Replay> {
        self.replay.take()
    }

    /// Records how to take back an operation that was just applied.
    fn push_undo_step(&mut self, step: Vec<Action>) {
        self.redo_steps.clear();
        self.steps_recorded += 1;
        self.footprint.complete();
        // What was undone and made again together goes one by one once there is something new.
        self.undo_steps.iter_mut().for_each(|step| step.with = None);
        self.undo_steps.push(Step {
            id: next_step(),
            kind: self.recording.take().unwrap_or(StepKind::BeatProperties),
            actions: step,
            footprint: std::mem::take(&mut self.footprint),
            with: None,
        });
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

    /// Notes a change of a channel's volume or pan as an undo step, after it was made without
    /// one ([`Document::apply_untracked`]): moving a fader is heard and written as it moves, and
    /// is one step when it is let go (#863). `volume_db` and `pan` are the values before; mute
    /// and solo are never part of it. Returns `false`, and notes nothing, if the channel has
    /// these values now or isn't in the mixer.
    pub fn record_levels(
        &mut self,
        track: Option<Id>,
        volume_db: Option<f32>,
        pan: Option<f32>,
    ) -> bool {
        let Some(now) = self.score.mixer.channel(track) else {
            return false;
        };
        let volume_db = volume_db.filter(|v| v.is_finite() && *v != now.volume_db);
        let pan = pan.filter(|v| v.is_finite() && *v != now.pan);
        if volume_db.is_none() && pan.is_none() {
            return false;
        }
        let back = Op::SetLevels {
            track,
            volume_db,
            pan,
        };
        self.record_back(back);
        true
    }

    /// Notes an undo step that `back` takes back, for what has been done already.
    fn record_back(&mut self, back: Op) {
        self.recording = Some(StepKind::of(&back));
        let mut footprint = Footprint::default();
        footprint.before(self, &back);
        self.footprint = footprint;
        self.push_undo_step(vec![Action::Op(back)]);
    }

    /// The number of the latest step that can be undone, 0 without one (see [`Replay::step`]).
    /// The numbers grow, over all documents of the process, so a step that wasn't there before
    /// has a higher one than every step known.
    pub fn latest_step(&self) -> u64 {
        self.undo_steps.last().map_or(0, |step| step.id)
    }

    /// How many undo steps this document has recorded so far. Compare it before and after an
    /// edit to learn whether the edit made a step ([`Document::apply_to_latest_step`]).
    pub fn steps_recorded(&self) -> u64 {
        self.steps_recorded
    }

    /// The operations that make what undo takes back of the mixer as it is in `next`, one by one
    /// (#867): for [`Document::apply_group`] or [`Document::apply_to_latest_step`]. What undo
    /// doesn't take back (mute and solo, a plugin's state) still differs afterwards.
    pub fn mixer_steps(&self, next: &model::Mixer) -> Vec<Op> {
        let live = |id: Id| self.score.tracks.iter().any(|t| t.id == id);
        mixsteps::steps(&self.score.mixer, next, &live)
    }

    /// Notes what has changed in the routing since it was `before` as an undo step, after it was
    /// written without one: a bus's fader was let go (see [`Document::record_levels`]). Returns
    /// `false`, and notes nothing, if nothing did that undo takes back.
    pub fn record_routing(&mut self, before: &[(String, String)]) -> bool {
        let entries = mixsteps::routes_back(before, &self.score.mixer);
        if entries.is_empty() {
            return false;
        }
        let now = (entries.iter())
            .map(|(key, _)| {
                let value = self.score.mixer.route(key).map(str::to_string);
                (key.clone(), value)
            })
            .collect();
        let back = Op::SetRouting { entries };
        self.recording = Some(StepKind::of(&back));
        let mut footprint = Footprint::default();
        footprint.before(self, &Op::SetRouting { entries: now });
        footprint.before(self, &back);
        self.footprint = footprint;
        self.push_undo_step(vec![Action::Op(back)]);
        true
    }

    /// Writes a mixer setting (`SetChannel`, `SetChain`, `SetSound`) into the latest undo step,
    /// when that is the `step`-th one recorded ([`Document::steps_recorded`] after it was
    /// made): undo and redo then take it back together with the edit that made the step.
    /// A mixer setting is otherwise not an undo step ([`Document::apply_untracked`]).
    /// Returns `false`, and writes nothing, if a later step exists or the step is gone.
    pub fn apply_to_latest_step(&mut self, step: u64, op: Op) -> Result<bool, Error> {
        if !op.is_mixer() {
            return Err(Error::InvalidScore(
                "only mixer settings can be added to an undo step".into(),
            ));
        }
        if self.steps_recorded != step || self.undo_steps.is_empty() {
            return Ok(false);
        }
        self.last_created.clear();
        let mut footprint = Footprint::default();
        footprint.before(self, &op);
        let (_, undo) = self.perform_and_refresh(Action::Op(op))?;
        footprint.add(self, &undo);
        // The step is taken back in order, newest change first.
        if let Some(latest) = self.undo_steps.last_mut() {
            latest.actions.insert(0, undo);
            latest.footprint.append(footprint);
        }
        Ok(true)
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
        let turn = self.turn.clone();
        let _turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
        let before = self.before_merge();
        self.store.import(updates)?;
        // The read model still shows the state before the merge here; the overrides are
        // judged against it and, after the refresh, against the merged one.
        let candidates = self.find_conflicts(&before);
        self.refresh()?;
        Ok(self.judge(candidates?))
    }

    fn staff(&self, id: Id) -> Option<&Staff> {
        self.score
            .tracks
            .iter()
            .flat_map(|track| track.staves.iter())
            .find(|staff| staff.id == id)
    }

    /// The track a staff belongs to.
    fn track_of(&self, staff: Id) -> Option<Id> {
        let has = |track: &&model::Track| track.staves.iter().any(|s| s.id == staff);
        self.score.tracks.iter().find(has).map(|track| track.id)
    }

    fn voice_beats(&self, voice: VoiceRef) -> &[model::Beat] {
        let bar = self.staff(voice.staff).and_then(|staff| {
            let index = self.bar_index.get(&voice.bar);
            let local = staff.regions.iter().flat_map(|region| &region.bars);
            match index {
                Some(&index) => staff.bars.get(index),
                None => local
                    .map(|l| (l.id, &l.bar))
                    .find(|(id, _)| *id == voice.bar)
                    .map(|(_, bar)| bar),
            }
        });
        let found = bar.and_then(|bar| bar.voices.iter().find(|v| v.slot == voice.voice));
        found.map_or(&[], |voice| &voice.beats)
    }

    /// The bar the staff plays before this one.
    fn bar_before(&self, staff: Id, bar: Id) -> Option<Id> {
        let timeline = self.score.staff_timeline(self.staff(staff)?);
        let index = timeline.iter().position(|b| b.id == bar)?;
        Some(timeline.get(index.checked_sub(1)?)?.id)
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

/// The number of the next undo step, counted for all documents of the process.
fn next_step() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// How many operations can be undone.
const MAX_UNDO_STEPS: usize = 1000;

/// Refuses a store that a newer version of the app has written to.
fn check_level(store: &LoroDoc) -> Result<(), Error> {
    let level = schema::read_format_level(store);
    if level > FORMAT_LEVEL {
        Err(Error::NewerFormat { level })
    } else {
        Ok(())
    }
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

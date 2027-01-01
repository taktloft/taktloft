// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The state of the song as a file and a session: unsaved changes, the journal, blobs, native
//! extras, and the mixer settings the engine keeps for the player.

use crate::edit::Problem;
use crate::{Engine, Error, JournalEvent, NativeExtras};

/// Which sounds, chains and levels of the mixer changed ([`Engine::take_mixer_changed`]); a track can
/// be named twice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MixerChanges {
    /// The tracks with another sound.
    pub sounds: Vec<model::Id>,
    /// The tracks (`None`: the master) with another chain.
    pub chains: Vec<Option<model::Id>>,
    /// The tracks (`None`: the master) with another volume or pan (#863).
    pub levels: Vec<Option<model::Id>>,
    /// The settings of the routing with another value, by key.
    pub routing: Vec<String>,
    /// What is to be set in the plugins themselves (#923), in this order.
    pub knobs: Vec<document::SetKnob>,
}

/// A channel's volume and pan.
fn levels(mixer: &model::Mixer, track: Option<model::Id>) -> Option<(f32, f32)> {
    mixer.channel(track).map(|c| (c.volume_db, c.pan))
}

/// The settings of the routing that differ.
fn routes(before: &model::Mixer, now: &model::Mixer) -> Vec<String> {
    let all = before.routing.iter().chain(&now.routing);
    let mut keys: Vec<String> = all
        .map(|(key, _)| key)
        .filter(|key| before.route(key) != now.route(key))
        .cloned()
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

impl Engine {
    /// Whether the song has changes that no file has (the title shows a mark).
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Counts the changes made since the song was opened ([`Engine::mark_saved`]).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Refuses a change worked out from an older state of the song (issues #901, #904).
    pub(crate) fn unchanged_since(&self, revision: Option<u64>) -> Result<(), Error> {
        match revision {
            Some(known) if known != self.revision() => {
                Err(Error::Rejected(Problem::SongChanged, String::new()))
            }
            _ => Ok(()),
        }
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
    pub(crate) fn changed(&mut self) {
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
        self.keep_blobs(blobs);
        let joined = match self.join_after {
            Some(after) => self.join_steps(after + 1, mixer)?,
            None => false,
        };
        let written = self.write_rest(mixer)?;
        self.song_state_written(joined || written, quiet);
        Ok(joined || written)
    }

    /// [`Engine::set_song_state`] after the user changed something in the mixer: what undo
    /// takes back of it becomes one undo step (#867), or a part of the step it is joined to
    /// ([`Engine::join_mixer_to_next_step`]). Answers with the number of the step made.
    pub fn set_song_state_as_step(
        &mut self,
        mixer: &model::Mixer,
        blobs: Vec<(model::BlobHash, Vec<u8>)>,
    ) -> Result<Option<u64>, Error> {
        if self.join_after.is_some() {
            self.set_song_state(mixer, blobs, false)?;
            return Ok(None);
        }
        self.record_held_routing();
        self.keep_blobs(blobs);
        let steps = self.document.mixer_steps(mixer);
        let recorded = self.document.steps_recorded();
        if let Err(error) = self.document.apply_group(steps) {
            // What the step doesn't have is written below all the same.
            eprintln!("an undo step of the mixer: {error}");
        }
        let made = self.document.steps_recorded() != recorded;
        let written = self.write_rest(mixer)?;
        self.song_state_written(made || written, false);
        Ok(made.then(|| self.document.latest_step()))
    }

    /// The user turned knobs in a plugin's own window: one undo step (#923). `insert` names the
    /// insert, `None` the sound of `track`. Answers with the number of the step made.
    pub fn record_knobs(
        &mut self,
        track: Option<model::Id>,
        insert: Option<u64>,
        knobs: Vec<document::Knob>,
    ) -> Option<u64> {
        if !self.document.record_knobs(track, insert, knobs) {
            return None;
        }
        // The plugin's state is another one now, which the player tells before the song is saved.
        self.song_state_written(true, false);
        Some(self.document.latest_step())
    }

    /// A bus's fader or an input's trim starts to move: what [`Engine::set_song_state`] writes
    /// of the routing from now on is one undo step, made by [`Engine::record_held_routing`].
    pub fn hold_routing(&mut self) {
        if self.held_routing.is_none() {
            self.held_routing = Some(self.document.score().mixer.routing.clone());
        }
    }

    /// The fader was let go. Answers with the number of the step made, or `None` if nothing
    /// changed.
    pub fn record_held_routing(&mut self) -> Option<u64> {
        let before = self.held_routing.take()?;
        self.document
            .record_routing(&before)
            .then(|| self.document.latest_step())
    }

    fn song_state_written(&mut self, written: bool, quiet: bool) {
        if !written {
            return;
        }
        self.document.take_changes();
        self.player_knows_mixer();
        if quiet {
            self.flush_journal();
        } else {
            self.changed();
        }
    }

    /// What undo takes back of the change to `mixer` goes into the undo step `step`, if that is
    /// the latest.
    fn join_steps(&mut self, step: u64, mixer: &model::Mixer) -> Result<bool, Error> {
        let mut joined = false;
        for op in self.document.mixer_steps(mixer) {
            joined |= self.document.apply_to_latest_step(step, op)?;
        }
        Ok(joined)
    }

    fn keep_blobs(&mut self, blobs: Vec<(model::BlobHash, Vec<u8>)>) {
        for (hash, data) in blobs {
            if !self.blobs.contains_key(&hash) {
                let data = std::sync::Arc::new(data);
                if let Some(journal) = &mut self.journal {
                    journal(JournalEvent::Blob(hash, data.clone()));
                }
                self.blobs.insert(hash, data);
            }
        }
    }

    /// Writes what of `mixer` the document doesn't have, without an undo step.
    fn write_rest(&mut self, mixer: &model::Mixer) -> Result<bool, Error> {
        use document::Op;
        let current = self.document.score().mixer.clone();
        // The document keeps the settings of a track that was removed, so that undoing its
        // removal gives them back (#579); `mixer` has none for it, which is no change.
        let live = |track: &Option<model::Id>| {
            track.is_none_or(|id| self.document.score().tracks.iter().any(|t| t.id == id))
        };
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
            if live(track) && !chain.is_empty() && mixer.chain(*track).is_empty() {
                ops.push(Op::SetChain {
                    track: *track,
                    inserts: Vec::new(),
                });
            }
        }
        let gone = (current.routing.iter().map(|(key, _)| key)).filter(|key| {
            mixer.route(key).is_none() && model::Mixer::route_tracks(key).all(|id| live(&Some(id)))
        });
        let set = (mixer.routing.iter())
            .filter(|(key, value)| current.route(key) != Some(value))
            .map(|(key, value)| (key.clone(), Some(value.clone())));
        let entries: Vec<_> = gone.map(|key| (key.clone(), None)).chain(set).collect();
        if !entries.is_empty() {
            ops.push(Op::SetRouting { entries });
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
            if live(&Some(*track)) && mixer.sound(*track).is_none() {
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
        Ok(true)
    }

    /// Starts (`true`) or ends (`false`) joining the song's mixer settings to the next undo
    /// step: while it is on, what [`Engine::set_song_state`] writes (the track's sound, the
    /// amp insert) goes into the undo step the next edit makes, so one undo takes both back
    /// (#523). If that edit makes no step, or another follows it, the settings are written
    /// without one, as always. The host turns it on, makes the edit, lets the player change
    /// the sound and amp, and turns it off.
    pub fn join_mixer_to_next_step(&mut self, on: bool) {
        self.join_after = on.then(|| self.document.steps_recorded());
    }

    /// Notes a change of a channel's volume or pan as an undo step, after it was made (a fader
    /// was let go, #863): `volume_db` and `pan` are the values before it. Answers with the
    /// step's number, or `None` if nothing changed.
    pub fn record_levels(
        &mut self,
        track: Option<model::Id>,
        volume_db: Option<f32>,
        pan: Option<f32>,
    ) -> Option<u64> {
        self.document
            .record_levels(track, volume_db, pan)
            .then(|| self.document.latest_step())
    }

    /// The sounds, chains and levels that an edit (an undo or a redo) changed since the last
    /// call: the host then gives the player the song's (`player::Session::sync_sounds`,
    /// `sync_inserts`, `sync_levels`, `sync_routing`).
    /// Only these, so what the player has just changed on other tracks stays (#859).
    pub fn take_mixer_changed(&mut self) -> Option<MixerChanges> {
        if !std::mem::take(&mut self.mixer_changed) {
            return None;
        }
        let now = self.document.score().mixer.clone();
        let before = std::mem::replace(&mut self.player_mixer, now);
        let now = &self.player_mixer;
        let sounds = before.sounds.iter().chain(&now.sounds).map(|(id, _)| *id);
        let chains = before.chains.iter().chain(&now.chains).map(|(id, _)| *id);
        Some(MixerChanges {
            sounds: sounds
                .filter(|id| before.sound(*id) != now.sound(*id))
                .collect(),
            chains: chains
                .filter(|id| before.chain(*id) != now.chain(*id))
                .collect(),
            levels: now
                .channels
                .iter()
                .map(|(id, _)| *id)
                .filter(|id| levels(&before, *id) != levels(now, *id))
                .collect(),
            routing: routes(&before, now),
            knobs: self.document.take_set_knobs(),
        })
    }

    /// The song's mixer is what the player has, unless a change is still to be taken.
    fn player_knows_mixer(&mut self) {
        if !self.mixer_changed {
            self.player_mixer = self.document.score().mixer.clone();
        }
    }

    /// Whether [`Engine::take_mixer_changed`] has something: the player is still to get it.
    pub fn mixer_changed(&self) -> bool {
        self.mixer_changed
    }
}

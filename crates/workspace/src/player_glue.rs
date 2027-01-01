// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The song and the player, both ways: the song's mixer, inserts and sounds go into the
//! player when the song opens, and what the user changes in the player goes back into the
//! song (where the autosave and the file pick it up).

use std::collections::HashMap;
use std::path::Path;

use player::{SavedSong, Session, SongKey};

use crate::{Source, Workspace};

impl Workspace {
    /// Takes the song into the player: its mixer, plugin inserts and sound choices (plugins
    /// load with their state, which can take a moment). A Guitar Pro song that has no
    /// settings of its own yet gets those of the old settings file in `old_settings` once
    /// (`old_key` names the file they were saved for; by default the imported file), and the
    /// song doesn't count as changed for it.
    pub fn open_in_player(
        &mut self,
        session: &mut Session,
        old_settings: Option<&Path>,
        old_key: Option<SongKey>,
    ) {
        self.take_old_settings(old_settings, old_key);
        let (score, saved) = self.for_player();
        session.open_song(&score, saved);
    }

    /// The first half of [`Workspace::open_in_player`]: an imported song takes over what was
    /// saved for it before the native format.
    pub fn take_old_settings(&mut self, old_settings: Option<&Path>, old_key: Option<SongKey>) {
        if let (Some(dir), Source::Imported(path)) = (old_settings, self.source().clone()) {
            let key = old_key.or_else(|| {
                std::fs::read(&path).ok().map(|bytes| SongKey {
                    path: std::fs::canonicalize(&path)
                        .unwrap_or_else(|_| path.clone())
                        .display()
                        .to_string(),
                    hash: player::hash_bytes(&bytes),
                })
            });
            if let Some(key) = key
                && let Some((mixer, blobs)) =
                    player::migrate_old_settings(self.engine.document().score(), dir, &key)
                && let Err(error) = self.engine.set_song_state(&mixer, blobs, true)
            {
                eprintln!("taking over the old settings: {error}");
            }
        }
    }

    /// The score and the plugin states that [`Session::sync_sounds`] and
    /// [`Session::sync_mixer`] need for `changes`.
    pub fn mixer_for_player(
        &self,
        changes: &engine::MixerChanges,
    ) -> (model::Score, HashMap<model::BlobHash, Vec<u8>>) {
        let score = self.engine.document().score().clone();
        let sounds = (score.mixer.sounds.iter())
            .filter(|(track, _)| changes.sounds.contains(track))
            .filter_map(|(_, s)| s.state);
        let inserts = (score.mixer.chains.iter())
            .filter(|(track, _)| changes.chains.contains(track))
            .flat_map(|(_, chain)| chain.iter().filter_map(|i| i.state));
        let blobs = sounds
            .chain(inserts)
            .filter_map(|hash| Some((hash, self.engine.blob(&hash)?.as_ref().clone())))
            .collect();
        (score, blobs)
    }

    /// What [`Session::open_song`] needs to play this song: the score and its mixer, inserts
    /// and sounds. For hosts that let go of the song before they take the player.
    pub fn for_player(&self) -> (model::Score, Option<SavedSong>) {
        let score = self.engine.document().score().clone();
        let saved = player::saved::from_mixer(&score, &|hash| {
            self.engine.blob(hash).map(|b| b.as_ref().clone())
        });
        (score, saved)
    }

    /// Writes the settings of a song from before #922 in the way they are stored now, without
    /// marking the song as changed (see [`Session::take_migrated`]).
    pub fn take_migrated(&mut self, settings: &SavedSong) {
        let (mixer, blobs) = player::saved::to_mixer(self.engine.document().score(), settings);
        if let Err(error) = self.engine.set_song_state(&mixer, blobs, true) {
            eprintln!("storing the mixer in the new way: {error}");
        }
    }

    /// Writes what the user changed in the player into the song, as an undo step as far as undo
    /// takes it back (#867). Answers with the step's number, if it made one.
    pub fn take_player_step(&mut self, changed: &SavedSong) -> Option<u64> {
        let (mixer, blobs) = player::saved::to_mixer(self.engine.document().score(), changed);
        match self.engine.set_song_state_as_step(&mixer, blobs) {
            Ok(step) => step,
            Err(error) => {
                eprintln!("saving the mixer into the song: {error}");
                None
            }
        }
    }

    /// Writes what the player changed into the song (see [`Session::take_changed`]). Returns
    /// whether the song changed.
    pub fn take_player_changes(&mut self, changed: &SavedSong) -> bool {
        let (mixer, blobs) = player::saved::to_mixer(self.engine.document().score(), changed);
        match self.engine.set_song_state(&mixer, blobs, false) {
            Ok(changed) => changed,
            Err(error) => {
                eprintln!("saving the mixer into the song: {error}");
                false
            }
        }
    }
}

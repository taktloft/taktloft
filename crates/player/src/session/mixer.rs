// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The mixer of the open song.

use model::{Id, Score};

use crate::{MixState, MixUpdate, initial_mix};

use super::Session;

impl Session {
    /// Another song has been opened: its mixer starts from its file again, and its plugin
    /// inserts start empty.
    pub fn reset_mixer(&mut self) {
        self.mix = None;
        self.console = Default::default();
        self.unheard = Default::default();
        self.migrated = false;
        self.mix_set = false;
        self.early.clear();
        self.sounds.clear();
        if let Some(player) = &mut self.player {
            player.reset_inserts();
            // What was turned in them belongs to the song that closes. Once the host thread
            // answers, they are unloaded and no more comes.
            player.inserts().open_editors();
            player.inserts().take_turned(false);
        }
    }

    /// The mixer of `score`: what the file says until it has been changed.
    ///
    /// `score` can have other tracks than the player knows: an edit has changed the song and
    /// [`Session::follow_tracks`] is still to come, or `score` was copied before the edit
    /// (#848). Then the answer is put together by the tracks' IDs, and what the player holds
    /// stays as it is.
    pub fn mixer(&mut self, score: &Score) -> MixState {
        let ids = track_ids(score);
        let fresh = initial_mix(score);
        if !self.tracks_changed(&ids) {
            let mix = self.mix.get_or_insert_with(|| fresh.clone());
            if mix.tracks.len() != score.tracks.len() {
                *mix = fresh;
            }
            return mix.clone();
        }
        let mut answer = self.reordered(&ids, fresh);
        self.apply_early(&ids, &mut answer);
        answer
    }

    /// The mixer the player holds for the tracks `ids`; a track it doesn't know has `fresh`'s.
    fn reordered(&self, ids: &[Id], fresh: MixState) -> MixState {
        let Some(held) = &self.mix else {
            return fresh;
        };
        let tracks = ids
            .iter()
            .zip(&fresh.tracks)
            .map(|(id, fresh)| {
                let at = self.track_ids.iter().position(|known| known == id);
                at.and_then(|at| held.tracks.get(at)).unwrap_or(fresh)
            })
            .copied()
            .collect();
        MixState {
            tracks,
            ..held.clone()
        }
    }

    /// Applies the changes to tracks the player didn't know yet to `mix`, the mixer of `ids`.
    pub(super) fn apply_early(&self, ids: &[Id], mix: &mut MixState) {
        for (id, update) in &self.early {
            if let Some(track) = ids.iter().position(|i| i == id) {
                mix.update(Some(track), update);
            }
        }
    }

    /// Changes the mixer of `score` (see [`MixState::update`]); heard at once if playing, and
    /// kept for every later play. Doesn't wait for the SoundFont.
    ///
    /// The metronome's level is the user's, not the song's: changing only that is heard and
    /// kept, but the song's settings don't change (the UI sets it after every song opens, and
    /// the song must stay clean for it, #462).
    ///
    /// `score` can have other tracks than the player knows (see [`Session::mixer`]): the
    /// change goes to the track with the same ID, or waits for [`Session::follow_tracks`]
    /// if the player doesn't know the track yet.
    pub fn set_mixer(&mut self, score: &Score, track: Option<usize>, update: &MixUpdate) {
        let ids = track_ids(score);
        let mix = if self.tracks_changed(&ids) {
            let mut mix = self.mix.clone().unwrap_or_else(|| {
                let fresh = initial_mix(score);
                let of = |id| ids.iter().position(|i| i == id);
                let held = |id| of(id).and_then(|at| fresh.tracks.get(at)).copied();
                MixState {
                    tracks: self
                        .track_ids
                        .iter()
                        .map(|id| held(id).unwrap_or_default())
                        .collect(),
                    ..fresh.clone()
                }
            });
            let id = track.and_then(|track| ids.get(track));
            let known = id.and_then(|id| self.track_ids.iter().position(|k| k == id));
            mix.update(known, update);
            if let (Some(id), None) = (id, known) {
                // Only what is the track's: the master and the metronome have theirs above.
                let update = MixUpdate {
                    master_db: None,
                    metronome_db: None,
                    ..*update
                };
                self.early.push((*id, update));
            }
            mix
        } else {
            let mut mix = self.mixer(score);
            mix.update(track, update);
            mix
        };
        if let Some(player) = &mut self.player {
            player.set_mix(&mix);
        }
        self.mix = Some(mix);
        if update.volume_db.is_some()
            || update.pan.is_some()
            || update.mute.is_some()
            || update.solo.is_some()
            || update.master_db.is_some()
        {
            self.mix_set = true;
            self.write_settings();
        }
    }

    /// Brings the volumes and pans of `channels` (`None`: the master) to what the song's mixer
    /// has (after an undo or redo of a fader, #863); the others may be newer than the song's. Mute and solo stay: they are no part of the undo history. The song's
    /// tracks must be the player's ([`Session::follow_tracks`]).
    pub fn sync_levels(&mut self, score: &Score, channels: &[Option<Id>]) {
        let mut mix = self.mixer(score);
        let before = mix.clone();
        if let Some(master) = score.mixer.channel(None)
            && channels.contains(&None)
        {
            mix.master_db = master.volume_db;
        }
        for (track, levels) in score.tracks.iter().zip(&mut mix.tracks) {
            if let Some(channel) = score.mixer.channel(Some(track.id))
                && channels.contains(&Some(track.id))
            {
                levels.volume_db = channel.volume_db;
                levels.pan = channel.pan;
            }
        }
        if mix == before {
            return;
        }
        if let Some(player) = &mut self.player {
            player.set_mix(&mix);
        }
        self.mix = Some(mix);
        self.mix_set = true;
        self.write_settings();
    }
}

/// The IDs of the tracks of `score`, in their order.
fn track_ids(score: &Score) -> Vec<Id> {
    score.tracks.iter().map(|t| t.id).collect()
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! After an undo or a redo the player takes over what it changed in the song's mixer (#867):
//! inserts by their ID, the routing setting by setting. Everything else stays as the player has
//! it, which can be newer than the song's.

use std::collections::BTreeMap;

use audio::{BUS_BASE, BUS_COUNT, MASTER};
use model::{Id, Score};

use super::{Console, Font, Session};
use crate::ampinsert::AmpSettings;
use crate::saved::{SavedInsert, SavedSong, SavedSound};

const _: () = assert!(model::MAX_INSERTS == audio::MAX_INSERTS && model::BUS_BASE == BUS_BASE);

/// As many plugins that were taken out keep what was last set in them.
const MOST_LEFT: usize = 32;

/// Plugins that were taken out, as they were then: the song can have an older state (a knob in
/// the plugin's own window turned since), and an undo or redo brings them back.
#[derive(Default)]
pub(super) struct Left {
    inserts: Vec<SavedInsert>,
    sounds: Vec<(Id, SavedSound)>,
}

impl Left {
    pub fn note_insert(&mut self, insert: SavedInsert) {
        self.inserts.retain(|i| i.id != insert.id);
        self.inserts.push(insert);
        if self.inserts.len() > MOST_LEFT {
            self.inserts.remove(0);
        }
    }

    pub fn note_sound(&mut self, track: Id, sound: SavedSound) {
        self.sounds
            .retain(|(t, s)| (*t, &s.choice) != (track, &sound.choice));
        self.sounds.push((track, sound));
        if self.sounds.len() > MOST_LEFT {
            self.sounds.remove(0);
        }
    }

    /// Gives `insert` the state it had when it was taken out.
    fn recall(&self, insert: &mut SavedInsert) {
        if let Some(last) = self.inserts.iter().find(|i| i.id == insert.id)
            && last.state.is_some()
        {
            insert.state.clone_from(&last.state);
        }
    }

    pub fn recall_sound(&self, track: Id, sound: &mut SavedSound) {
        let last = (self.sounds.iter()).find(|(t, s)| (*t, &s.choice) == (track, &sound.choice));
        if let Some((_, last)) = last
            && last.state.is_some()
        {
            sound.state.clone_from(&last.state);
        }
    }
}

impl Session {
    /// Brings the inserts of `chains` (`None`: the master, with the buses) to what the song
    /// has in `saved` ([`crate::saved::from_mixer`] of `score`), and the settings `routing` (by
    /// key) to what they are in `score`. An insert that is there already keeps its plugin with
    /// what is set in it. Returns whether anything changed.
    pub fn sync_mixer(
        &mut self,
        score: &Score,
        saved: Option<SavedSong>,
        chains: &[Option<Id>],
        routing: &[String],
    ) -> bool {
        let mut inserts = saved.map(|s| s.inserts).unwrap_or_default();
        Session::unpack_bus_inserts(&mut inserts);
        let mut channels: Vec<usize> = (score.tracks.iter().enumerate())
            .filter(|(_, t)| chains.contains(&Some(t.id)))
            .map(|(track, _)| track)
            .collect();
        if chains.contains(&None) {
            channels.push(MASTER);
            channels.extend(BUS_BASE..BUS_BASE + BUS_COUNT);
        }
        inserts.retain(|i| channels.contains(&i.track));

        let mut changed = self.take_out(&channels, &inserts);
        // A bus comes before its inserts, a sidechain's send after them.
        changed |= self.sync_routing(score, routing);
        let come = self.bring_back(score, &inserts);
        if come && !routing.is_empty() {
            self.sync_routing(score, routing);
        }
        changed |= come;
        changed |= self.arrange(&channels, &inserts);
        if changed {
            self.save_settings();
        }
        changed
    }

    /// Removes the inserts of `channels` that aren't among `wanted`.
    fn take_out(&mut self, channels: &[usize], wanted: &[SavedInsert]) -> bool {
        let stays = |id: u64| wanted.iter().any(|i| i.id == id);
        let before = self.kept.len();
        self.kept
            .retain(|i| !channels.contains(&i.track) || stays(i.id));
        let mut changed = self.kept.len() != before;
        // What couldn't be loaded is only remembered: as the song has it.
        for kept in &mut self.kept {
            if let Some(insert) = wanted.iter().find(|i| i.id == kept.id)
                && insert != kept
            {
                kept.clone_from(insert);
                changed = true;
            }
        }
        let Some(player) = &self.player else {
            return changed;
        };
        let gone: Vec<(usize, u64)> = (channels.iter())
            .flat_map(|&track| {
                let chain = player.inserts().view(track, &[]);
                chain.into_iter().map(move |insert| (track, insert.id))
            })
            .filter(|(_, id)| !stays(*id))
            .collect();
        for (track, id) in gone {
            let Some(player) = &mut self.player else {
                break;
            };
            let last = player.inserts().export_selected(Some(track), Some(id));
            last.into_iter().for_each(|i| self.left.note_insert(i));
            if player.remove_insert(id) {
                self.unlink(id);
                changed = true;
            }
        }
        changed
    }

    /// Loads the inserts of `wanted` that aren't there, at the end of their chains.
    fn bring_back(&mut self, score: &Score, wanted: &[SavedInsert]) -> bool {
        let there = |id: u64| {
            let loaded = (self.player.as_ref()).is_some_and(|p| p.inserts().find(id).is_some());
            loaded || self.kept.iter().any(|i| i.id == id)
        };
        let mut come: Vec<SavedInsert> = wanted.iter().filter(|i| !there(i.id)).cloned().collect();
        for insert in &mut come {
            self.left.recall(insert);
        }
        let any = !come.is_empty();
        self.restore_inserts(score, come);
        any
    }

    /// Puts the inserts of `channels` into the order of `wanted`, with its bypass and amps.
    fn arrange(&mut self, channels: &[usize], wanted: &[SavedInsert]) -> bool {
        let Some(player) = &mut self.player else {
            return false;
        };
        let mut changed = false;
        for &track in channels {
            let mut at = 0;
            for insert in wanted.iter().filter(|i| i.track == track) {
                let chain = player.inserts().view(track, &[]);
                let Some(now) = chain.iter().position(|i| i.id == insert.id) else {
                    continue;
                };
                if now != at {
                    changed |= player.move_insert(insert.id, at);
                }
                at += 1;
                let view = &chain[now];
                if view.bypass != insert.bypass && !view.crashed {
                    changed |= player.set_insert_bypass(insert.id, insert.bypass);
                }
                if let Some(amp) = insert
                    .amp
                    .filter(|amp: &AmpSettings| view.amp != Some(*amp))
                {
                    changed |= player.set_amp(insert.id, amp).is_ok();
                }
            }
        }
        changed
    }

    fn sync_routing(&mut self, score: &Score, keys: &[String]) -> bool {
        if keys.is_empty() {
            return false;
        }
        let ids: Vec<Id> = score.tracks.iter().map(|t| t.id).collect();
        let before = self.song_routing();
        let mut entries: BTreeMap<String, String> = before.entries(&ids);
        for key in keys {
            match score.mixer.route(key) {
                Some(value) => entries.insert(key.clone(), value.to_string()),
                None => entries.remove(key),
            };
        }
        let entries = entries.iter().map(|(k, v)| (k.as_str(), v.as_str()));
        let mut next = Console::from_entries(entries, &ids);
        if matches!(self.font, Font::Failed(_)) {
            // Nothing plays: the song's routing is only remembered.
            self.unheard = next;
            return self.song_routing() != before;
        }
        if let Some(player) = &self.player {
            let there = |id, on| player.inserts().find(id).is_some_and(|(t, _)| t == on);
            self.unheard = next.split_off_unheard(there);
        }
        if next == self.console {
            return self.song_routing() != before;
        }
        if self.apply_console(next.clone()).is_ok() {
            return true;
        }
        // The music's queue is full, say: the next play builds the graph with it.
        if let Some(player) = &mut self.player {
            player.release_engine();
        }
        self.apply_console(next).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SoundChoice;

    fn insert(id: u64, state: Option<u8>) -> SavedInsert {
        SavedInsert {
            id,
            track: 0,
            name: "P".into(),
            key: "clap:p".into(),
            bypass: false,
            state: state.map(|s| vec![s]),
            amp: None,
        }
    }

    #[test]
    fn plugins_taken_out_are_remembered_as_they_were() {
        let mut left = Left::default();
        left.note_insert(insert(1, Some(1)));
        left.note_insert(insert(1, Some(2)));
        left.note_insert(insert(2, None));
        let recalled = |left: &Left, id| {
            let mut i = insert(id, Some(9));
            left.recall(&mut i);
            i.state
        };
        assert_eq!(recalled(&left, 1), Some(vec![2]));
        // It said nothing, or was never here: the song's stays.
        assert_eq!(recalled(&left, 2), Some(vec![9]));
        assert_eq!(recalled(&left, 3), Some(vec![9]));
        for id in 10..10 + MOST_LEFT as u64 {
            left.note_insert(insert(id, Some(3)));
        }
        assert_eq!(left.inserts.len(), MOST_LEFT);
        assert_eq!(recalled(&left, 1), Some(vec![9]));
    }

    #[test]
    fn instruments_are_remembered_by_track_and_plugin() {
        let id = |counter| Id { origin: 1, counter };
        let sound = |key: &str, state: u8| SavedSound {
            track: 0,
            choice: SoundChoice::Plugin(key.into()),
            name: String::new(),
            state: Some(vec![state]),
        };
        let mut left = Left::default();
        left.note_sound(id(1), sound("a", 1));
        left.note_sound(id(1), sound("a", 2));
        left.note_sound(id(1), sound("b", 3));
        let recalled = |track, key| {
            let mut s = sound(key, 9);
            left.recall_sound(id(track), &mut s);
            s.state
        };
        assert_eq!(recalled(1, "a"), Some(vec![2]));
        assert_eq!(recalled(1, "b"), Some(vec![3]));
        assert_eq!(recalled(2, "a"), Some(vec![9]));
    }
}

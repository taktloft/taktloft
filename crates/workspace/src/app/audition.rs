// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hearing edits (#768): after an edit that changes what sounds in one place, that place is
//! played once on its track, while the setting is on and no music plays.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use model::BeatPlace;

use super::{App, lock};

impl App {
    /// An edit is heard at `place` ([`engine::Engine::take_audition`]). Another thread plays
    /// it: the edit's answer waits for neither the player nor the sound. While one waits for
    /// the player, a later place takes the earlier one's turn.
    pub(super) fn audition_soon(self: &Arc<Self>, place: Option<BeatPlace>) {
        let Some(place) = place else {
            return;
        };
        if !self.hear_edits.load(Ordering::Relaxed)
            || lock(&self.audition_next).replace(place).is_some()
        {
            return;
        }
        let app = Arc::clone(self);
        std::thread::spawn(move || app.audition());
    }

    /// What [`App::audition_soon`] does.
    fn audition(&self) {
        drop(lock(&self.player));
        let Some(place) = lock(&self.audition_next).take() else {
            return;
        };
        if self.playing.load(Ordering::Relaxed) {
            return;
        }
        let read = |song: &mut crate::Workspace| {
            player::Audition::of(song.engine.document().score(), &place)
        };
        let Ok((Some(audition), mut player)) = self.in_step(read) else {
            return;
        };
        self.tell_song(&mut player);
        let number = player.audition(&audition);
        drop(player);
        match number {
            Ok(Some(number)) => {
                std::thread::sleep(audition.duration());
                lock(&self.player).end_audition(number);
            }
            Ok(None) => {}
            Err(error) => self.print(&format!("playing the edit: {error}")),
        }
    }
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Knobs turned in the plugins' own windows become undo steps of the song (#923). The plugins
//! tell the player; the song hears of it whenever the player is asked for its inserts or sounds
//! (the UI does so regularly while a plugin's window is open) and before every edit.

use std::time::{Duration, Instant};

use super::App;
use crate::Workspace;
use engine::edit::EditCode;

/// What [`App::take_knobs_now`] comes before.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Before {
    /// An edit or a look at the history: a knob that moves may go on.
    Other,
    Undo,
}

impl Before {
    /// What an edit command is (its second byte, `engine::edit`).
    pub(super) fn command(body: &[u8]) -> Before {
        match body.get(1).and_then(|code| EditCode::from_u8(*code)) {
            Some(EditCode::Undo | EditCode::Redo) => Before::Undo,
            _ => Before::Other,
        }
    }
}

impl App {
    /// Takes the knobs turned since the last time into the song in front, as undo steps.
    /// Answers with the number of the latest.
    pub(super) fn take_knobs(&self, session: &mut player::Session) -> Option<u64> {
        self.knobs_into_song(session, false, true)
    }

    /// `at_once`: [`player::Session::take_turned`]. With `follow`, the player follows the song first
    /// if that has just changed, which can load plugins; without, the knobs wait for the next time
    /// then.
    fn knobs_into_song(
        &self,
        session: &mut player::Session,
        at_once: bool,
        follow: bool,
    ) -> Option<u64> {
        let turned = session.take_turned(at_once);
        if turned.is_empty() {
            return None;
        }
        for _ in 0..3 {
            let mut step = None;
            if self.write_with(session, |song| step = song.record_knobs(&turned)) {
                return step;
            }
            if !follow || !matches!(self.follow_song(session, &mut |_| ()), Ok(true)) {
                break;
            }
        }
        session.untaken(turned);
        None
    }

    /// [`App::take_knobs`] before something that comes after them in the history. It doesn't wait
    /// for the player (#336): while that is busy they come later. Only an undo or redo waits a
    /// moment, for the player and for knobs that moved just now, because a step that comes after it
    /// leaves nothing to redo.
    pub(super) fn take_knobs_now(&self, before: Before) {
        let most = match before {
            Before::Other => Duration::ZERO,
            Before::Undo => Duration::from_millis(100),
        };
        let start = Instant::now();
        loop {
            if let Ok(mut session) = self.player.try_lock() {
                self.knobs_into_song(&mut session, before == Before::Undo, false);
                return;
            }
            if start.elapsed() >= most {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

impl Workspace {
    fn record_knobs(&mut self, turned: &[player::Turned]) -> Option<u64> {
        let steps = turned.iter().filter_map(|all| {
            let knobs = all.turns.iter().map(|turn| engine::Knob {
                param: turn.param,
                name: turn.name.clone(),
                from: turn.from,
                to: turn.to,
            });
            let knobs = knobs.collect();
            self.engine.record_knobs(all.track, all.insert, knobs)
        });
        steps.last()
    }
}

/// What the player is to set of the knobs that an undo or redo changed.
pub(super) fn settings(knobs: Vec<engine::SetKnob>) -> impl Iterator<Item = player::KnobSetting> {
    knobs.into_iter().map(|knob| player::KnobSetting {
        track: knob.track,
        insert: knob.insert,
        plugin: knob.plugin,
        param: knob.param,
        value: knob.value,
    })
}

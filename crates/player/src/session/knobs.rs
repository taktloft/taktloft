// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Knobs turned in the plugins' own windows (#923): which plugin of the song they belong to,
//! and setting them back in it.

use model::Id;
use plugins::Turn;

use super::Session;

/// As many knobs wait for plugins that were taken out.
const MOST_WAITING: usize = 512;

/// Knobs that were turned in one movement, in the window of an insert or (`None`) of the
/// instrument plugin of `track`. `track` is `None` for the master and the buses.
#[derive(Clone, Debug, PartialEq)]
pub struct Turned {
    pub track: Option<Id>,
    pub insert: Option<u64>,
    pub turns: Vec<Turn>,
}

/// A parameter to set in the plugin of an insert or (`None`) in the instrument `plugin` (its
/// catalog key) of `track`.
#[derive(Clone, Debug, PartialEq)]
pub struct KnobSetting {
    pub track: Option<Id>,
    pub insert: Option<u64>,
    pub plugin: String,
    pub param: u32,
    pub value: f64,
}

impl Session {
    /// The knobs that the user turned since the last call, as far as they rest; `at_once`: also
    /// those that moved just now (an edit comes after them). Doesn't wait for a plugin.
    pub fn take_turned(&mut self, at_once: bool) -> Vec<Turned> {
        let mut all = std::mem::take(&mut self.turned);
        let Some(player) = &mut self.player else {
            return all;
        };
        player.inserts_mut().idle();
        let inserts = player.inserts();
        for (id, turns) in inserts.take_turned(at_once) {
            let sound = (inserts.instrument_tracks().into_iter())
                .find(|t| inserts.instrument(*t, &[]).is_some_and(|i| i.id == id));
            let channel = sound.or_else(|| inserts.find(id).map(|(channel, _)| channel));
            let Some(channel) = channel else {
                // The plugin is gone by now.
                continue;
            };
            all.push(Turned {
                track: self.track_ids.get(channel).copied(),
                insert: sound.is_none().then_some(id),
                turns,
            });
        }
        all
    }

    /// What [`Session::take_turned`] gave couldn't be written into the song: the next call
    /// gives it again.
    pub fn untaken(&mut self, turned: Vec<Turned>) {
        self.turned = turned;
    }

    /// Sets knobs in the plugins (an undo or redo). Those of a plugin that isn't there wait for
    /// it: it comes back with what was last set in it.
    pub fn set_knobs(&mut self, knobs: impl IntoIterator<Item = KnobSetting>) {
        let mut waiting = std::mem::take(&mut self.waiting_knobs);
        let before = waiting.len();
        waiting.extend(knobs);
        let any = waiting.len() > before;
        waiting.retain(|knob| !self.set_knob(knob));
        if any
            && let Some(player) = &mut self.player
            && player.inserts().any_parked()
        {
            // Once the host thread answers something else, it has passed them on.
            player.inserts().open_editors();
            player.inserts_mut().idle();
        }
        waiting.drain(..waiting.len().saturating_sub(MOST_WAITING));
        self.waiting_knobs = waiting;
    }

    fn set_knob(&self, knob: &KnobSetting) -> bool {
        let Some(player) = &self.player else {
            return false;
        };
        let inserts = player.inserts();
        let id = knob.insert.or_else(|| {
            let track = self
                .track_ids
                .iter()
                .position(|id| Some(*id) == knob.track)?;
            let plugin = inserts.instrument(track, &[])?;
            (plugin.key == knob.plugin).then_some(plugin.id)
        });
        id.is_some_and(|id| inserts.set_parameter(id, knob.param, knob.value))
    }
}

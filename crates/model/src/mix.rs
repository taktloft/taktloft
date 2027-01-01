// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The mixer: levels, sounds and effect chains per track and the master (plan §9).

use crate::Id;

/// One mixer channel: a track's, or the master's (where only `volume_db` counts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelMix {
    /// `-100` and below is silence.
    pub volume_db: f32,
    /// -1.0 (left) to 1.0 (right).
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
}

/// A hash of a blob (plugin state; later audio): SHA-256.
pub type BlobHash = [u8; 32];

/// What the plugin key of a bus's insert starts with ([`InsertSpec::bus`]).
pub const BUS_KEY: &str = "builtin:bus/";

/// The player's number for the first bus; a strip's is its slot behind it.
pub const BUS_BASE: usize = 1_000_000;

/// How many inserts a track, a bus or the master takes.
pub const MAX_INSERTS: usize = 8;

/// One plugin insert on a channel's chain.
#[derive(Clone, Debug, PartialEq)]
pub struct InsertSpec {
    /// Names this insert for good, also after it has moved or an undo has brought it back
    /// (#922); below 2^53, so the UI can hold it. 0: an insert from before inserts had one; the
    /// player gives it one.
    pub id: u64,
    /// The plugin's catalog key (format, id, ...), to find it again.
    pub plugin_key: String,
    /// The plugin's name, to say which one is missing.
    pub name: String,
    pub bypass: bool,
    /// The plugin's saved state, as a blob in the file.
    pub state: Option<BlobHash>,
    /// The settings of Taktloft's built-in amp, for an insert that is the amp (plugin key
    /// `builtin:amp`): structured values, not a blob (plan §9, issue #382).
    pub amp: Option<AmpSpec>,
}

impl InsertSpec {
    /// The bus an insert in the master's chain belongs to (the player's number for it), if it
    /// isn't the master's own: the buses' inserts are there as well, with the bus in the key.
    pub fn bus(&self) -> Option<usize> {
        let (bus, _) = self.plugin_key.strip_prefix(BUS_KEY)?.split_once('/')?;
        bus.parse().ok()
    }
}

/// The settings of the built-in amp insert. Dials go from 0 to 10.
#[derive(Clone, Debug, PartialEq)]
pub struct AmpSpec {
    /// `clean`, `crunch`, `high-gain` or `bass`.
    pub preset: String,
    pub gain: f32,
    /// Output level in dB (0: the preset's level).
    pub volume_db: f32,
    pub bass: f32,
    pub middle: f32,
    pub treble: f32,
}

/// What a track plays on when the user chose it (not left to the player).
#[derive(Clone, Debug, PartialEq)]
pub struct SoundSpec {
    /// `soundfont`, `guitar` (the DI guitar; its amp is an insert), `kit` or `plugin`; songs
    /// from before #382 can also say `guitar-clean`, read as `guitar` without the amp.
    pub kind: String,
    /// The instrument plugin's catalog key (kind `plugin`).
    pub plugin_key: String,
    pub name: String,
    pub state: Option<BlobHash>,
}

/// The mixer, plugin inserts and sound choices of a song (plan §9: "Mixer ... own CRDT
/// container"). Channels are named by track ID, so a removed and restored track keeps its
/// settings. Every list is sorted by key, so two equal mixers compare equal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mixer {
    /// `None` is the master. A track without an entry starts from what the file says.
    pub channels: Vec<(Option<Id>, ChannelMix)>,
    /// `None` is the master's chain; a channel without an entry has no inserts.
    pub chains: Vec<(Option<Id>, Vec<InsertSpec>)>,
    /// Tracks that don't play on automatic.
    pub sounds: Vec<(Id, SoundSpec)>,
    /// The routing: buses, sends, outputs, input trims, strip styles, drum faders and plugin
    /// automation, one setting per entry (#922). The player reads and writes the values (JSON);
    /// a key's parts are divided by `/`, and the track, bus and insert it is about are parts of
    /// their own (`player::session::routing::stored`).
    pub routing: Vec<(String, String)>,
    /// Chains written before the built-in amp was an insert (entry version 1): their track's
    /// amp is still implied by its sound (`guitar`, `guitar-clean`, automatic) and gets
    /// migrated when the song opens (issue #382).
    pub legacy_chains: Vec<Option<Id>>,
}

impl Mixer {
    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
            && self.chains.is_empty()
            && self.sounds.is_empty()
            && self.routing.is_empty()
    }

    pub fn channel(&self, track: Option<Id>) -> Option<&ChannelMix> {
        self.channels
            .iter()
            .find(|(t, _)| *t == track)
            .map(|(_, c)| c)
    }

    /// Whether the channel has a chain entry of its own (an empty one counts).
    pub fn has_chain(&self, track: Option<Id>) -> bool {
        self.chains.iter().any(|(t, _)| *t == track)
    }

    pub fn chain(&self, track: Option<Id>) -> &[InsertSpec] {
        self.chains
            .iter()
            .find(|(t, _)| *t == track)
            .map_or(&[], |(_, c)| c)
    }

    /// The tracks the key of a routing setting names: as a strip (`t:<ID>`) or by an output of
    /// its instrument (`p:<ID>:<pair>`).
    pub fn route_tracks(key: &str) -> impl Iterator<Item = Id> + '_ {
        key.split('/').filter_map(|part| {
            let id = part.strip_prefix("t:").or_else(|| {
                let (id, _) = part.strip_prefix("p:")?.split_once(':')?;
                Some(id)
            })?;
            Id::parse(id)
        })
    }

    /// The player's number for the strip of a bus (`b:<slot>`) or of an instrument's output
    /// (`p:<ID>:<pair>`), if `strip` is one.
    pub fn bus_number(&self, strip: &str) -> Option<usize> {
        let slot = match strip.strip_prefix("b:") {
            Some(slot) => slot,
            None if strip.starts_with("p:") => self.route(&format!("bus/{strip}/slot"))?,
            None => return None,
        };
        slot.parse::<usize>().ok()?.checked_add(BUS_BASE)
    }

    /// A setting of the routing.
    pub fn route(&self, key: &str) -> Option<&str> {
        self.routing
            .binary_search_by(|(k, _)| k.as_str().cmp(key))
            .ok()
            .and_then(|at| self.routing.get(at))
            .map(|(_, value)| value.as_str())
    }

    pub fn sound(&self, track: Id) -> Option<&SoundSpec> {
        self.sounds
            .iter()
            .find(|(t, _)| *t == track)
            .map(|(_, s)| s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buses_and_outputs_of_instruments_have_a_number() {
        let output = |id: &str, slot: &str| (format!("bus/p:{id}:1/slot"), slot.to_string());
        let mixer = Mixer {
            // A track has no number, even if the routing says so.
            routing: vec![
                output("1.2", "7"),
                output("1.3", "x"),
                ("bus/t:1.2/slot".into(), "5".into()),
            ],
            ..Mixer::default()
        };
        let number = |strip| mixer.bus_number(strip);
        assert_eq!(number("b:3"), Some(BUS_BASE + 3));
        assert_eq!(number("p:1.2:1"), Some(BUS_BASE + 7));
        for none in ["p:1.3:1", "p:1.4:1", "b:x", "t:1.2", "master"] {
            assert_eq!(number(none), None, "{none}");
        }
    }

    #[test]
    fn a_mixer_with_anything_in_it_is_not_empty() {
        let empty = Mixer::default;
        assert!(empty().is_empty());
        let track = Id {
            origin: 1,
            counter: 1,
        };
        let channel = ChannelMix {
            volume_db: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
        };
        let sound = SoundSpec {
            kind: "kit".into(),
            plugin_key: String::new(),
            name: String::new(),
            state: None,
        };
        let filled: [fn(&mut Mixer, Id, ChannelMix, SoundSpec); 4] = [
            |m, _, channel, _| m.channels.push((None, channel)),
            |m, _, _, _| m.chains.push((None, Vec::new())),
            |m, track, _, sound| m.sounds.push((track, sound)),
            |m, _, _, _| m.routing.push(("bus/b:0/db".into(), "0.0".into())),
        ];
        for fill in filled {
            let mut mixer = empty();
            fill(&mut mixer, track, channel, sound.clone());
            assert!(!mixer.is_empty());
        }
    }
}

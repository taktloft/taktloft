// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A removed track's part of the routing, for when an undo brings the track back: its trim,
//! drum faders, strip style, separate outputs, sends and parameter lanes. The song holds the
//! routing as one value by track position, which the removal has already written without the
//! track, so the session keeps the routing of before instead (as long as the undo lives).

use std::collections::HashMap;
use std::sync::Arc;

use audio::is_bus;
use model::Id;

use super::{Console, Input, Link, MAIN, ParameterLane, Port, Session, channel};

/// The routing as it was before a track was removed.
struct Before {
    /// The tracks it counts by position.
    ids: Vec<Id>,
    console: Console,
    /// Where each insert the routing names was: a restored plugin gets another ID.
    places: HashMap<u64, (usize, usize)>,
}

/// The routing of before, by the track that was removed.
#[derive(Default)]
pub(in crate::session) struct Removed(HashMap<Id, Arc<Before>>);

impl Session {
    /// Keeps the routing as it is for the tracks in `gone`, which leave the song `ids`. Before
    /// anything moves.
    pub(in crate::session) fn keep_removed_routing(&mut self, ids: &[Id], gone: &[Id]) {
        if gone.is_empty() {
            return;
        }
        let console = self.console.clone();
        let named = (console.parameters.iter().filter_map(|p| p.insert))
            .chain(console.sends.iter().filter_map(|a| a.key));
        let places = self.player.as_ref().map_or_else(HashMap::new, |p| {
            named
                .filter_map(|id| Some((id, p.inserts().find(id)?)))
                .collect()
        });
        let before = Arc::new(Before {
            ids: ids.to_vec(),
            console,
            places,
        });
        for id in gone {
            self.removed.0.insert(*id, before.clone());
        }
    }

    /// Gives the tracks in `back` (their positions now) the routing they were removed with.
    /// `restored` are their inserts, in order, as [`Session::restore_inserts`] says.
    pub(in crate::session) fn return_routing(
        &mut self,
        back: &[usize],
        restored: &[(usize, Option<u64>)],
    ) {
        for &track in back {
            let Some(before) = (self.track_ids.get(track)).and_then(|id| self.removed.0.remove(id))
            else {
                continue;
            };
            let find = |id| {
                let player = self.player.as_ref()?;
                player.inserts().find(id).map(|(on, _)| on)
            };
            let insert = |id: u64, on: usize| {
                if find(id) == Some(on) {
                    return Some(id);
                }
                let (_, position) = before.places.get(&id)?;
                restored
                    .iter()
                    .filter(|(t, _)| *t == on)
                    .nth(*position)
                    .and_then(|(_, id)| *id)
            };
            self.console
                .take_back(track, &self.track_ids, &before, &insert);
        }
    }
}

impl Console {
    /// Adds what `before` has for the track that is at `track` of `ids` now. `insert` finds the
    /// insert that had an ID then on the channel it was on. What the user has made since stays.
    fn take_back(
        &mut self,
        track: usize,
        ids: &[Id],
        before: &Before,
        insert: &dyn Fn(u64, usize) -> Option<u64>,
    ) {
        let Some(was) = before.ids.iter().position(|id| *id == ids[track]) else {
            return;
        };
        let old = &before.console;
        // The strips of its instrument, by the ID they had.
        let mut strips = Vec::new();
        for bus in &old.buses {
            let Some(port) = bus.port.as_ref().filter(|p| p.track == was) else {
                continue;
            };
            let port = Some(Port {
                track,
                ..port.clone()
            });
            match self.buses.iter_mut().find(|b| b.id == bus.id) {
                // One with effects stayed as a bus of its own when its instrument went.
                Some(left) if left.port.is_none() => left.port = port,
                // Another instrument's strip by now.
                Some(_) => continue,
                None => self.buses.push(super::Bus {
                    port,
                    ..bus.clone()
                }),
            }
            strips.push(bus.id);
        }
        let own = |id: usize| id == was || strips.contains(&id);
        let buses: Vec<usize> = self.buses.iter().map(|b| b.id).collect();
        let now = |id: usize| {
            if is_bus(id) {
                buses.contains(&id).then_some(id)
            } else if id >= MAIN {
                Some(id)
            } else {
                let track = before.ids.get(id)?;
                ids.iter().position(|i| i == track)
            }
        };
        for style in old.styles.iter().filter(|v| own(v.id)) {
            if let Some(id) = now(style.id)
                && !self.styles.iter().any(|v| v.id == id)
            {
                let mut style = style.clone();
                style.id = id;
                self.styles.push(style);
            }
        }
        for drum in old.drums.iter().filter(|d| d.track == was) {
            if !(self.drums.iter()).any(|d| d.track == track && d.key == drum.key) {
                let mut drum = drum.clone();
                drum.track = track;
                self.drums.push(drum);
            }
        }
        for input in old.inputs.iter().filter(|i| own(i.id)) {
            if let Some(id) = now(input.id)
                && !self.inputs.iter().any(|i| i.id == id)
            {
                self.inputs.push(Input {
                    id,
                    ..input.clone()
                });
            }
        }
        for lane in old.parameters.iter().filter(|p| own(p.track)) {
            let Some(on) = now(lane.track) else { continue };
            let id = lane.insert.and_then(|id| insert(id, on));
            if id.is_none() && lane.insert.is_some()
                || (self.parameters.iter())
                    .any(|p| p.track == on && p.insert == id && p.param == lane.param)
            {
                continue;
            }
            self.parameters.push(ParameterLane {
                track: on,
                insert: id,
                ..lane.clone()
            });
        }
        for send in (old.sends.iter()).filter(|a| own(a.from) || own(a.to)) {
            let (Some(from), Some(to)) = (now(send.from), now(send.to)) else {
                continue;
            };
            let key = send.key.and_then(|id| insert(id, channel(to)));
            if key.is_none() && send.key.is_some()
                || (self.sends.iter()).any(|a| {
                    a.from == from && (a.to == to && a.key == key || a.group && send.group)
                })
            {
                continue;
            }
            self.sends.push(Link {
                from,
                to,
                key,
                ..send.clone()
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saved;
    use crate::session::Font;

    fn routing(s: &Session) -> serde_json::Value {
        serde_json::from_str(&s.console.json()).unwrap()
    }

    /// Everything a track has in the routing comes back with an undo of its removal, also
    /// when another track has moved to its place, and nothing of it stays while it is gone.
    #[test]
    fn a_removed_track_comes_back_with_its_routing() {
        let score = engine::demo::score();
        let drums = (score.tracks.iter())
            .position(|t| t.instrument.kind == model::InstrumentKind::Drums)
            .unwrap();
        let other = usize::from(drums == 0);
        let (bus, strip) = (audio::BUS_BASE, audio::BUS_BASE + 16);
        let mut s = Session::new(None, Default::default());
        s.font = Font::Ready(crate::tests::swells::sine_font());
        s.open_song(&score, None);
        let point = serde_json::json!([{"time": 0.0, "value": 0.25, "shape": "step"}]);
        let full = serde_json::json!({
            "parameters": [{"track": strip, "insert": null, "plugin": "builtin:pan", "param": 0,
                "name": "Pan", "points": point}],
            "inputs": [{"id": drums, "db": 2.5, "invert": true}, {"id": other, "db": -1.0, "invert": false},
                {"id": strip, "db": 1.0, "invert": false}],
            "styles": [{"id": drums, "color": "#6c70ad", "notes": true}],
            "drums": [{"track": drums, "key": 38, "db": -9.0, "mute": false, "solo": false}],
            "buses": [{"id": bus, "name": "FX", "fx": true, "db": 0.0, "pan": 0.0, "mute": false},
                {"id": strip, "port": {"track": drums, "pair": 128 + 38, "label": "Snare"},
                    "name": "Snare", "db": -4.0, "pan": 0.5, "mute": true}],
            "sends": [{"from": drums, "to": bus, "key": null, "db": -6.0, "group": false, "pre": true},
                {"from": other, "to": bus, "key": null, "db": -3.0, "group": false},
                {"from": strip, "to": drums, "key": null, "db": 0.0, "group": true}],
        });
        s.set_routing(&score, &full.to_string()).unwrap();
        let before = routing(&s);
        let (mixer, blobs) = saved::to_mixer(&score, &s.full_state());
        let mut song = score.clone();
        song.mixer = mixer;
        let load = |song: &model::Score| {
            saved::from_mixer(song, &|h| {
                blobs.iter().find(|x| &x.0 == h).map(|x| x.1.clone())
            })
        };
        let mut fewer = song.clone();
        fewer.tracks.remove(drums);
        assert!(s.follow_tracks(&fewer, load(&fewer)));
        let gone = routing(&s);
        assert_eq!(gone["sends"].as_array().unwrap().len(), 1, "{gone}");
        assert_eq!(gone["buses"].as_array().unwrap().len(), 1, "{gone}");
        assert!(gone.get("drums").is_none() && gone.get("parameters").is_none());

        assert!(s.follow_tracks(&song, load(&song)));
        let sorted = |mut v: serde_json::Value| {
            for list in v.as_object_mut().unwrap().values_mut() {
                (list.as_array_mut().unwrap()).sort_by_key(ToString::to_string);
            }
            v
        };
        assert_eq!(sorted(routing(&s)), sorted(before));
        // Again (redo, undo), without a second set of anything.
        assert!(s.follow_tracks(&fewer, load(&fewer)));
        assert!(s.follow_tracks(&song, load(&song)));
        assert_eq!(routing(&s)["sends"].as_array().unwrap().len(), 3);
        // Another song knows nothing of it.
        s.open_song(&fewer, None);
        assert!(s.removed.0.is_empty());
    }

    /// A lane and a key input name an insert by an ID that a restored plugin doesn't keep.
    #[test]
    fn what_names_an_insert_finds_it_again() {
        let id = |counter| Id { origin: 1, counter };
        let ids = [id(1), id(2)];
        let old: Console = serde_json::from_value(serde_json::json!({
            "parameters": [
                {"track": 1, "insert": 7, "plugin": "a", "param": 3, "name": "A", "points": []},
                {"track": 1, "insert": 8, "plugin": "b", "param": 3, "name": "B", "points": []}],
            "buses": [],
            "sends": [
                {"from": 0, "to": 1, "key": 7, "db": 0.0, "group": false},
                {"from": 1, "to": 0, "key": 9, "db": 0.0, "group": false}],
        }))
        .unwrap();
        let before = Before {
            ids: ids.to_vec(),
            console: old,
            places: HashMap::new(),
        };
        // The tracks have changed places: 7 is 70 now, 8 couldn't be loaded, 9 stayed.
        let mut now = Console::default();
        now.take_back(
            0,
            &[id(2), id(1)],
            &before,
            &|insert, on| match (insert, on) {
                (7, 0) => Some(70),
                (9, 1) => Some(9),
                _ => None,
            },
        );
        let lanes: Vec<_> = now.parameters.iter().map(|p| (p.track, p.insert)).collect();
        assert_eq!(lanes, [(0, Some(70))]);
        let sends: Vec<_> = now.sends.iter().map(|a| (a.from, a.to, a.key)).collect();
        assert_eq!(sends, [(1, 0, Some(70)), (0, 1, Some(9))]);
    }
}

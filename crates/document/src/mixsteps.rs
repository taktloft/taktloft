// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What of a change of the mixer is an undo step (#867): the player tells its whole state, and
//! this finds the operations that lead there, one for each insert that came, went, moved or
//! changed, so that undo takes back these and nothing that happened beside them.
//!
//! Volume and pan of the tracks and the master are steps of their own
//! ([`crate::Document::record_levels`]). Mute and solo are for listening and never undone, nor
//! is what only folds or shows a strip's parts; they go and come back with their bus. A
//! plugin's state that differs isn't an action of the user by itself.

use std::collections::{BTreeMap, HashMap, HashSet};

use model::{Id, InsertSpec, Mixer};

use crate::ops::Op;
use crate::step::StepKind;

/// A setting of the routing, by the parts of its key (`player::session::routing::stored`).
#[derive(Clone, Copy)]
pub(crate) struct Route<'a> {
    /// `bus`, `send`, `input`, `style`, `drum` or `lane`.
    pub item: &'a str,
    /// What it is about: a strip, for a send the strip it comes from.
    pub strip: &'a str,
    /// The parts between the strip and the field.
    rest: &'a str,
    pub field: &'a str,
}

impl<'a> Route<'a> {
    pub fn parse(key: &'a str) -> Option<Route<'a>> {
        let (item, rest) = key.split_once('/')?;
        let (strip, rest) = rest.split_once('/')?;
        let (rest, field) = rest.rsplit_once('/').unwrap_or(("", rest));
        Some(Route {
            item,
            strip,
            rest,
            field,
        })
    }

    /// The strip a send goes to.
    pub fn target(&self) -> Option<&'a str> {
        (self.item == "send").then(|| self.rest.split('/').next())?
    }

    /// The strips it names.
    pub fn strips(&self) -> impl Iterator<Item = &'a str> {
        std::iter::once(self.strip).chain(self.target())
    }

    /// The insert it names: one with a sidechain or an automated parameter.
    pub fn insert(&self) -> Option<u64> {
        let named = self.rest.split('/').find_map(|p| p.strip_prefix("i:"))?;
        named.parse().ok()
    }

    /// Whether the setting alone is for listening or looking.
    fn aside(&self) -> bool {
        matches!(self.field, "mute" | "solo" | "collapsed" | "notes")
    }

    /// Whether it comes and goes as a whole: without its other settings there is no bus.
    fn whole(&self) -> bool {
        matches!(self.item, "bus" | "send" | "lane")
    }

    pub fn kind(&self) -> StepKind {
        match (self.item, self.field) {
            ("lane", _) => StepKind::Automation,
            ("bus" | "drum", "db") => StepKind::Volume,
            ("bus", "pan") => StepKind::Pan,
            ("bus", _) => StepKind::Bus,
            ("send", "group") => StepKind::Output,
            ("send", _) => StepKind::Send,
            ("input", "invert") => StepKind::Polarity,
            ("input", _) => StepKind::InputGain,
            _ => StepKind::Strip,
        }
    }
}

/// What an undo step that sets `entries` is called after. A send and an output are stored
/// alike, and a new bus brings all its settings: its name is the weightiest.
pub(crate) fn kind_of(entries: &[(String, Option<String>)]) -> StepKind {
    let routes = || {
        entries
            .iter()
            .filter_map(|(k, v)| Some((Route::parse(k)?, v)))
    };
    let group = |r: &Route| {
        routes().any(|(o, v)| {
            (o.strip, o.rest, o.field) == (r.strip, r.rest, "group")
                && v.as_deref() == Some("false")
        })
    };
    let kind = |(r, _): (Route, _)| match r.kind() {
        // Going, it says nothing of what it was; the strip then gets another output.
        StepKind::Output if group(&r) => StepKind::Send,
        kind => kind,
    };
    routes().map(kind).max().unwrap_or(StepKind::Strip)
}

/// The strips that a step which sets `entries` is about: a new bus, not what goes there.
pub(crate) fn about(entries: &[(String, Option<String>)]) -> impl Iterator<Item = String> {
    let bus = kind_of(entries) == StepKind::Bus;
    entries
        .iter()
        .filter_map(|(key, _)| Route::parse(key))
        .filter(move |route| !bus || route.item == "bus")
        .map(|route| route.strip.to_string())
}

/// A setting that isn't there is as it would be by default.
fn plain(value: Option<&str>) -> Option<&str> {
    value.filter(|v| *v != "false" && *v != "null" && v.parse::<f64>() != Ok(0.0))
}

/// The settings of the routing that undo takes back, of those that differ.
fn routes(now: &Mixer, next: &Mixer) -> Vec<(String, Option<String>)> {
    let mut all: BTreeMap<&str, [Option<&str>; 2]> = BTreeMap::new();
    for (side, mixer) in [now, next].into_iter().enumerate() {
        for (key, value) in &mixer.routing {
            all.entry(key).or_default()[side] = Some(value);
        }
    }
    fn item(key: &str) -> &str {
        key.rsplit_once('/').map_or(key, |(item, _)| item)
    }
    let mut sides: HashMap<&str, [bool; 2]> = HashMap::new();
    for (key, values) in &all {
        let has = sides.entry(item(key)).or_default();
        has[0] |= values[0].is_some();
        has[1] |= values[1].is_some();
    }
    let counts = |key: &str, [old, new]: [Option<&str>; 2]| {
        let Some(route) = Route::parse(key) else {
            return false;
        };
        let comes_or_goes = sides.get(item(key)).is_some_and(|[a, b]| a != b);
        if route.whole() && comes_or_goes {
            return true;
        }
        old != new && !route.aside() && (route.whole() || plain(old) != plain(new))
    };
    all.into_iter()
        .filter(|(key, values)| counts(key, *values))
        .map(|(key, [_, new])| (key.to_string(), new.map(str::to_string)))
        .collect()
}

/// The places of a longest part of `places` that is in order already.
fn in_order(places: &[usize]) -> HashSet<usize> {
    let mut best: Vec<Vec<usize>> = Vec::with_capacity(places.len());
    for &place in places {
        let mut run = (best.iter())
            .filter(|run| run.last().is_some_and(|last| *last < place))
            .max_by_key(|run| run.len())
            .cloned()
            .unwrap_or_default();
        run.push(place);
        best.push(run);
    }
    let longest = best.into_iter().max_by_key(Vec::len);
    longest.unwrap_or_default().into_iter().collect()
}

fn chain(out: &mut Vec<Op>, track: Option<Id>, now: &[InsertSpec], next: &[InsertSpec]) {
    let named = |chain: &[InsertSpec]| {
        let ids: HashSet<u64> = chain.iter().map(|i| i.id).collect();
        ids.len() == chain.len() && !ids.contains(&0)
    };
    // From before inserts had an ID: nothing to tell them by.
    if !named(now) || !named(next) {
        return;
    }
    let place = |id: u64| now.iter().position(|i| i.id == id);
    for gone in now.iter().filter(|i| next.iter().all(|n| n.id != i.id)) {
        out.push(Op::RemoveInsert {
            track,
            insert: gone.id,
        });
    }
    let places: Vec<usize> = next.iter().filter_map(|i| place(i.id)).collect();
    let stay = in_order(&places);
    let mut before = None;
    for insert in next.iter().rev() {
        match place(insert.id) {
            None => out.push(Op::PutInsert {
                track,
                insert: Box::new(insert.clone()),
                before,
            }),
            Some(at) if !stay.contains(&at) => out.push(Op::MoveInsert {
                track,
                insert: insert.id,
                before,
            }),
            Some(_) => {}
        }
        before = Some(insert.id);
        let Some(old) = place(insert.id).and_then(|at| now.get(at)) else {
            continue;
        };
        if old.bypass != insert.bypass {
            out.push(Op::SetBypass {
                track,
                insert: insert.id,
                bypass: insert.bypass,
            });
        }
        if let Some(settings) = insert.amp.clone().filter(|_| old.amp != insert.amp) {
            out.push(Op::SetAmp {
                track,
                insert: insert.id,
                settings,
            });
        }
    }
}

/// The operations that make what undo takes back of the mixer `now` as it is in `next`. Of a
/// track that isn't `live` (any more) `next` says nothing, which is no change.
pub(crate) fn steps(now: &Mixer, next: &Mixer, live: &dyn Fn(Id) -> bool) -> Vec<Op> {
    let mut out = Vec::new();
    let here = |track: &Id| live(*track);
    let sounds: std::collections::BTreeSet<Id> = (now.sounds.iter().chain(&next.sounds))
        .map(|(track, _)| *track)
        .filter(here)
        .collect();
    for track in sounds {
        let (old, new) = (now.sound(track), next.sound(track));
        let plays =
            |s: Option<&model::SoundSpec>| s.map(|s| (s.kind.clone(), s.plugin_key.clone()));
        if plays(old) != plays(new) {
            out.push(Op::SetSound {
                track,
                sound: new.cloned(),
            });
        }
    }
    let chains: std::collections::BTreeSet<Option<Id>> = (now.chains.iter().chain(&next.chains))
        .map(|(track, _)| *track)
        .filter(|track| track.as_ref().is_none_or(here) && !now.legacy_chains.contains(track))
        .collect();
    for track in chains {
        chain(&mut out, track, now.chain(track), next.chain(track));
    }
    let mut entries = routes(now, next);
    entries.retain(|(key, _)| Mixer::route_tracks(key).all(live));
    if !entries.is_empty() {
        out.push(Op::SetRouting { entries });
    }
    out
}

/// The entries that set what differs between the routing `before` and that of `now` back.
pub(crate) fn routes_back(
    before: &[(String, String)],
    now: &Mixer,
) -> Vec<(String, Option<String>)> {
    let mut old = Mixer {
        routing: before.to_vec(),
        ..Mixer::default()
    };
    old.routing.sort();
    routes(now, &old)
}

/// Whether a send that `entries` bring would lead back to where it comes from: a send was
/// taken back after the strips were connected the other way round.
pub(crate) fn makes_a_loop(mixer: &Mixer, entries: &[(String, Option<String>)]) -> bool {
    let send = |key: &str| {
        let route = Route::parse(key).filter(|r| r.field == "group")?;
        Some((route.strip.to_string(), route.target()?.to_string()))
    };
    let new: Vec<_> = (entries.iter())
        .filter(|(key, value)| value.is_some() && mixer.route(key).is_none())
        .filter_map(|(key, _)| send(key))
        .collect();
    if new.is_empty() {
        return false;
    }
    let gone = |key: &String| entries.iter().any(|(k, v)| k == key && v.is_none());
    let mut all: Vec<_> = (mixer.routing.iter())
        .filter(|(key, _)| !gone(key))
        .filter_map(|(key, _)| send(key))
        .collect();
    all.extend(new.iter().cloned());
    new.iter().any(|(from, to)| {
        let mut reached = HashSet::from([to]);
        let mut next = vec![to];
        while let Some(strip) = next.pop() {
            for (_, to) in all.iter().filter(|(from, _)| from == strip) {
                if reached.insert(to) {
                    next.push(to);
                }
            }
        }
        reached.contains(from)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings by key; `None`: removed.
    type Entries<'a> = &'a [(&'a str, Option<&'a str>)];

    fn entries(list: Entries) -> Vec<(String, Option<String>)> {
        list.iter()
            .map(|(k, v)| (k.to_string(), v.map(str::to_string)))
            .collect()
    }

    fn mixer(list: &[(&str, &str)]) -> Mixer {
        Mixer {
            routing: (list.iter())
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            ..Mixer::default()
        }
    }

    #[test]
    fn a_step_is_called_after_what_it_sets() {
        let on = Some("true");
        let off = Some("false");
        let db = Some("-3.0");
        let cases: [(Entries, StepKind); 15] = [
            (&[("bus/b:0/db", db)], StepKind::Volume),
            (&[("drum/t:1/0/db", db)], StepKind::Volume),
            (&[("bus/b:0/pan", db)], StepKind::Pan),
            (&[("bus/b:0/fx", on)], StepKind::Bus),
            (
                &[("bus/b:0/db", db), ("bus/b:0/name", Some("\"A\""))],
                StepKind::Bus,
            ),
            (
                &[("bus/b:0/name", None), ("send/t:1/b:0/-/db", None)],
                StepKind::Bus,
            ),
            (&[("send/t:1/b:0/-/db", db)], StepKind::Send),
            (&[("send/t:1/b:0/-/pre", on)], StepKind::Send),
            (
                &[("send/t:1/b:0/-/db", db), ("send/t:1/b:0/-/group", off)],
                StepKind::Send,
            ),
            (
                &[("send/t:1/b:0/-/db", db), ("send/t:1/b:0/-/group", on)],
                StepKind::Output,
            ),
            (
                &[
                    ("send/t:1/b:0/-/group", None),
                    ("send/t:1/b:1/-/group", off),
                ],
                StepKind::Output,
            ),
            (&[("input/master/invert", on)], StepKind::Polarity),
            (&[("input/master/db", db)], StepKind::InputGain),
            (&[("style/master/color", on)], StepKind::Strip),
            (&[("lane/t:1/i:7/2/points", on)], StepKind::Automation),
        ];
        for (list, kind) in cases {
            assert_eq!(kind_of(&entries(list)), kind, "{list:?}");
        }
        assert_eq!(kind_of(&[]), StepKind::Strip);
    }

    #[test]
    fn a_step_is_about_the_strip_that_was_changed() {
        let strips = |list: Entries| {
            let mut all: Vec<String> = about(&entries(list)).collect();
            all.dedup();
            all
        };
        let gone = [("bus/b:0/name", None), ("send/t:1/b:0/-/db", None)];
        assert_eq!(strips(&gone), ["b:0"]);
        assert_eq!(strips(&gone[1..]), ["t:1"]);
        let named = |key| Route::parse(key).unwrap().insert();
        assert_eq!(named("send/t:1/b:0/i:9/db"), Some(9));
        assert_eq!(named("send/t:1/b:0/-/db"), None);
        let strips = |key| Route::parse(key).unwrap().strips().collect::<Vec<_>>();
        assert_eq!(strips("send/t:1/b:0/i:9/db"), ["t:1", "b:0"]);
        assert_eq!(strips("input/b:0/db"), ["b:0"]);
        assert!(Route::parse("bus").is_none() && Route::parse("bus/b:0").is_none());
    }

    #[test]
    fn mute_and_solo_and_what_is_as_by_default_are_no_step() {
        let bus = [
            ("bus/b:0/db", "0.0"),
            ("bus/b:0/mute", "false"),
            ("bus/b:0/name", "\"A\""),
        ];
        let changed = |next: &[(&str, &str)]| {
            let all = routes(&mixer(&bus), &mixer(next));
            all.into_iter().map(|(key, _)| key).collect::<Vec<_>>()
        };
        assert!(changed(&bus).is_empty());
        let mut next = bus;
        next[1].1 = "true";
        assert!(changed(&next).is_empty(), "mute");
        next[0].1 = "-1.0";
        assert_eq!(changed(&next), ["bus/b:0/db"]);
        assert_eq!(changed(&[]), ["bus/b:0/db", "bus/b:0/mute", "bus/b:0/name"]);
        let with = |entry| {
            let mut next = bus.to_vec();
            next.push(entry);
            next
        };
        for plain in [
            ("input/b:0/db", "0.0"),
            ("input/b:0/invert", "false"),
            ("style/b:0/rank", "null"),
        ] {
            assert!(changed(&with(plain)).is_empty(), "{plain:?}");
        }
        assert!(changed(&with(("style/b:0/collapsed", "true"))).is_empty());
        assert_eq!(changed(&with(("input/b:0/db", "1.0"))), ["input/b:0/db"]);
        // Another bus stays: the muted one goes as a whole.
        let two = with(("bus/b:1/name", "\"B\""));
        let gone: Vec<_> = routes(&mixer(&two), &mixer(&two[3..]))
            .into_iter()
            .collect();
        assert_eq!(gone.len(), 3);
        // A bus that has lost one of its settings has changed, whatever it was.
        assert_eq!(changed(&bus[1..]), ["bus/b:0/db"]);
        let back = routes_back(&mixer(&bus).routing, &mixer(&next));
        assert_eq!(back, entries(&[("bus/b:0/db", Some("0.0"))]));
    }

    #[test]
    fn as_little_as_possible_moves() {
        let sorted = |places: &[usize]| {
            let mut stay: Vec<usize> = in_order(places).into_iter().collect();
            stay.sort_unstable();
            stay
        };
        assert_eq!(sorted(&[]), [0usize; 0]);
        assert_eq!(sorted(&[3, 0, 1, 2]), [0, 1, 2]);
        assert_eq!(sorted(&[1, 2, 3, 0]), [1, 2, 3]);
        assert_eq!(sorted(&[0, 1, 2]), [0, 1, 2]);
        assert_eq!(sorted(&[5, 5, 5, 1, 2]), [1, 2], "each place once");

        let insert = |id| InsertSpec {
            id,
            plugin_key: "clap:x".into(),
            name: String::new(),
            bypass: false,
            state: None,
            amp: None,
        };
        let ops = |now: &[u64], next: &[u64]| {
            let list = |ids: &[u64]| ids.iter().map(|id| insert(*id)).collect::<Vec<_>>();
            let mut out = Vec::new();
            chain(&mut out, None, &list(now), &list(next));
            out
        };
        let to_the_end = Op::MoveInsert {
            track: None,
            insert: 1,
            before: None,
        };
        assert_eq!(ops(&[1, 2, 3], &[2, 3, 1]), [to_the_end]);
        assert!(ops(&[1, 2], &[1, 2]).is_empty());
        // Nothing to tell them by.
        assert!(ops(&[0], &[]).is_empty());
        assert!(ops(&[1], &[2, 2]).is_empty());

        // A chain of a track that is gone, and one from before amps were inserts, stay.
        let track = Id::parse("1.4").unwrap();
        let next = Mixer {
            chains: vec![(Some(track), vec![insert(1)])],
            ..Mixer::default()
        };
        let old = Mixer {
            legacy_chains: vec![Some(track)],
            ..Mixer::default()
        };
        assert_eq!(steps(&Mixer::default(), &next, &|_| true).len(), 1);
        assert!(steps(&Mixer::default(), &next, &|_| false).is_empty());
        assert!(steps(&old, &next, &|_| true).is_empty());
    }

    #[test]
    fn a_circle_of_sends_is_found() {
        let sends = mixer(&[
            ("send/b:0/b:1/-/group", "false"),
            ("send/b:1/b:2/-/group", "true"),
        ]);
        let adds = |list: Entries| makes_a_loop(&sends, &entries(list));
        assert!(adds(&[("send/b:2/b:0/-/group", Some("false"))]));
        assert!(adds(&[("send/b:2/b:2/-/group", Some("false"))]));
        assert!(!adds(&[("send/b:2/b:3/-/group", Some("false"))]));
        assert!(!adds(&[("send/b:0/b:2/-/group", Some("false"))]));
        // One that is there already is no new circle, and one that goes opens it.
        assert!(!adds(&[("send/b:0/b:1/-/group", Some("true"))]));
        assert!(!adds(&[
            ("send/b:0/b:1/-/group", None),
            ("send/b:2/b:0/-/group", Some("false")),
        ]));
        // Another one that goes doesn't open it.
        assert!(adds(&[
            ("send/b:5/b:6/-/group", None),
            ("send/b:2/b:0/-/group", Some("false")),
        ]));
        // Only what comes can close a circle.
        let circle = mixer(&[
            ("send/b:0/b:1/-/group", "false"),
            ("send/b:1/b:0/-/group", "false"),
        ]);
        let change = entries(&[("send/b:0/b:1/-/group", Some("true"))]);
        assert!(!makes_a_loop(&circle, &change));
    }
}

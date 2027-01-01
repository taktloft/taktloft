// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The order of what was in a list, with what is gone from it: undo puts two beats that were
//! deleted one after the other back where they were, whichever comes back first (#865).

use std::collections::{HashMap, HashSet};

use model::Id;

use crate::ops::VoiceRef;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum List {
    MasterBars,
    Tracks,
    Voice(VoiceRef),
    /// The inserts of a channel (`None`: the master), by `insert_id`.
    Chain(Option<Id>),
}

/// An insert's ID, for a list.
pub(crate) fn insert_id(insert: u64) -> Id {
    Id {
        origin: insert,
        counter: 0,
    }
}

/// For each list something was taken from: all that was ever in it, in order.
///
/// Moving something makes another order of the same things. What was taken out before the move
/// can only come back once the move is taken back, so each arrangement has an order of its own.
#[derive(Default)]
pub(crate) struct Orders {
    known: HashMap<(List, u32), Vec<Id>>,
    /// The arrangement each list is in; 0 before the first move.
    now: HashMap<List, u32>,
    latest: u32,
}

impl Orders {
    /// Notes what `list` has now.
    pub fn note(&mut self, list: List, now: &[Id]) {
        let known = self
            .known
            .entry((list, self.arrangement(list)))
            .or_default();
        // The usual case: nothing new.
        let mut rest = known.iter();
        if now.iter().all(|id| rest.any(|k| k == id)) {
            return;
        }
        let places: HashMap<Id, usize> = known.iter().enumerate().map(|(i, k)| (*k, i)).collect();
        let at: Vec<usize> = now
            .iter()
            .filter_map(|id| places.get(id).copied())
            .collect();
        if !at.is_sorted() {
            // Somebody else moved things: what is gone has no place among them any more.
            *known = now.to_vec();
            return;
        }
        // What is new goes right behind the one in front of it.
        let mut merged = Vec::with_capacity(known.len() + now.len());
        let mut old = known.iter().copied();
        for id in now {
            if places.contains_key(id) {
                for k in old.by_ref() {
                    merged.push(k);
                    if k == *id {
                        break;
                    }
                }
            } else {
                merged.push(*id);
            }
        }
        merged.extend(old);
        *known = merged;
    }

    /// The first of `now` that comes after `id`: `None` if the order doesn't know `id`,
    /// `Some(None)` if it goes to the end.
    pub fn next(&self, list: List, id: Id, now: &[Id]) -> Option<Option<Id>> {
        let known = self.known.get(&(list, self.arrangement(list)))?;
        let at = known.iter().position(|k| *k == id)?;
        let now: HashSet<Id> = now.iter().copied().collect();
        Some(known.iter().skip(at + 1).copied().find(|k| now.contains(k)))
    }

    /// Everything from `first` to `last`, also what is gone; `now` is what the list has.
    pub fn between(&self, list: List, first: Id, last: Id, now: &[Id]) -> Vec<Id> {
        let part = |ids: &[Id]| {
            let from = ids.iter().position(|id| *id == first)?;
            let to = ids.iter().position(|id| *id == last)?;
            Some(ids.get(from..=to)?.to_vec())
        };
        let mut found = part(now).unwrap_or_default();
        let known = self.known.get(&(list, self.arrangement(list)));
        found.extend(known.and_then(|known| part(known)).unwrap_or_default());
        found
    }

    fn arrangement(&self, list: List) -> u32 {
        self.now.get(&list).copied().unwrap_or(0)
    }

    /// The list is rearranged: to the arrangement `to`, which it had before, or to a new one.
    /// Returns the one it had.
    pub fn rearrange(&mut self, list: List, to: Option<u32>) -> u32 {
        let before = self.arrangement(list);
        let to = to.unwrap_or_else(|| {
            self.latest += 1;
            self.latest
        });
        self.now.insert(list, to);
        before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(numbers: &[u32]) -> Vec<Id> {
        let id = |&counter| Id { origin: 1, counter };
        numbers.iter().map(id).collect()
    }

    fn next(orders: &Orders, id: u32, now: &[u32]) -> Option<Option<u32>> {
        let found = orders.next(List::Tracks, ids(&[id])[0], &ids(now));
        found.map(|next| next.map(|id| id.counter))
    }

    #[test]
    fn what_is_gone_keeps_its_place() {
        let mut orders = Orders::default();
        assert_eq!(next(&orders, 2, &[1, 3]), None);
        orders.note(List::Tracks, &ids(&[1, 2, 3]));
        orders.note(List::Tracks, &ids(&[1, 3]));
        assert_eq!(next(&orders, 2, &[1, 3]), Some(Some(3)));
        assert_eq!(next(&orders, 1, &[3]), Some(Some(3)));
        assert_eq!(next(&orders, 2, &[1]), Some(None));
        assert_eq!(next(&orders, 1, &[1, 3]), Some(Some(3)));
        // Something new, behind the one in front of it: 1 4 2 3 5.
        orders.note(List::Tracks, &ids(&[1, 4, 3, 5]));
        assert_eq!(next(&orders, 1, &[2, 3, 4, 5]), Some(Some(4)));
        assert_eq!(next(&orders, 4, &[2, 3]), Some(Some(2)));
        assert_eq!(next(&orders, 3, &[1, 2, 4, 5]), Some(Some(5)));
    }

    #[test]
    fn between_two_is_also_what_is_gone() {
        let mut orders = Orders::default();
        let all = ids(&[1, 2, 3, 4]);
        let between = |orders: &Orders, now: &[u32]| {
            let mut found = orders.between(List::Tracks, all[1], all[3], &ids(now));
            found.sort();
            found.dedup();
            found
        };
        assert_eq!(between(&orders, &[1, 2, 5, 4]), ids(&[2, 4, 5]));
        orders.note(List::Tracks, &all);
        assert_eq!(between(&orders, &[1, 2, 5, 4]), ids(&[2, 3, 4, 5]));
        assert_eq!(between(&orders, &[1, 4, 2]), all[1..]);
        orders.rearrange(List::Tracks, None);
        assert_eq!(between(&orders, &[1, 2, 5, 4]), ids(&[2, 4, 5]));
    }

    #[test]
    fn a_list_in_another_order_starts_anew() {
        let mut orders = Orders::default();
        orders.note(List::Tracks, &ids(&[1, 2, 3]));
        orders.note(List::Tracks, &ids(&[3, 1]));
        assert_eq!(next(&orders, 2, &[3, 1]), None);
        assert_eq!(next(&orders, 3, &[1]), Some(Some(1)));
    }

    #[test]
    fn each_arrangement_has_its_order() {
        let mut orders = Orders::default();
        orders.note(List::Tracks, &ids(&[1, 2, 3]));
        assert_eq!(orders.rearrange(List::Tracks, None), 0);
        assert_eq!(next(&orders, 1, &[3]), None);
        orders.note(List::Tracks, &ids(&[3, 1, 2]));
        assert_eq!(next(&orders, 1, &[2, 3]), Some(Some(2)));
        assert_eq!(orders.rearrange(List::Tracks, None), 1);
        assert_eq!(orders.rearrange(List::Tracks, Some(0)), 2);
        assert_eq!(next(&orders, 2, &[1, 3]), Some(Some(3)));
        assert_eq!(orders.rearrange(List::Tracks, Some(1)), 0);
        assert_eq!(next(&orders, 2, &[1, 3]), Some(None));
    }
}

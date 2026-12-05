// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable identities of objects in the score.

use std::fmt;

/// Stable identity of an object in the score (plan §9, rule 1), unique across all replicas of
/// a document.
///
/// `origin` says who created the object: 0 for an importer, otherwise the random number a
/// document draws each time it is opened (the CRDT's peer ID). `counter` counts the objects
/// that origin created. Two replicas can therefore create objects at the same time without
/// talking to each other and never produce the same ID (ADR 0003).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Id {
    pub origin: u64,
    pub counter: u32,
}

impl Id {
    /// Parses the text form written by `Display`, e.g. `"1f3a.2c"`.
    pub fn parse(text: &str) -> Option<Id> {
        let (origin, counter) = text.split_once('.')?;
        Some(Id {
            origin: u64::from_str_radix(origin, 16).ok()?,
            counter: u32::from_str_radix(counter, 16).ok()?,
        })
    }
}

/// `origin.counter` in hexadecimal. Used in the names and keys of the CRDT store.
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:x}.{:x}", self.origin, self.counter)
    }
}

/// Hands out fresh [`Id`]s for one origin. The default generator has origin 0 (importers).
#[derive(Default, Debug)]
pub struct IdGen {
    origin: u64,
    next: u32,
}

impl IdGen {
    pub fn new(origin: u64) -> IdGen {
        IdGen { origin, next: 0 }
    }

    /// # Panics
    /// After 2³² IDs from one origin (one session creating four billion objects).
    pub fn next_id(&mut self) -> Id {
        let id = Id {
            origin: self.origin,
            counter: self.next,
        };
        self.next = self.next.checked_add(1).expect("ran out of IDs");
        id
    }

    /// How many IDs were handed out so far.
    pub fn count(&self) -> u64 {
        u64::from(self.next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique() {
        let mut ids = IdGen::default();
        let a = ids.next_id();
        let b = ids.next_id();
        assert_ne!(a, b);
        assert_eq!(ids.count(), 2);
        // Another origin never collides, even with the same counters.
        let mut other = IdGen::new(0x1f3a);
        assert_ne!(other.next_id(), a);
    }

    #[test]
    fn id_text_form_round_trips() {
        let id = Id {
            origin: 0xfedc_ba98_7654_3210,
            counter: 0x2c,
        };
        assert_eq!(id.to_string(), "fedcba9876543210.2c");
        assert_eq!(Id::parse(&id.to_string()), Some(id));
        assert_eq!(Id::parse("0.0"), Some(IdGen::default().next_id()));
        assert_eq!(Id::parse("12"), None);
        assert_eq!(Id::parse("x.1"), None);
    }
}

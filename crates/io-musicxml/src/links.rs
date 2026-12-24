// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What joins a note to a later one: ties, slides, hammer-ons and pull-offs. Taktloft marks
//! them on one of the two notes, MusicXML on both.

use std::collections::{HashMap, HashSet};

use model::{Id, NotePitch, Score, Staff, slide};

/// How a note is joined to the one before it on its string.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Link {
    HammerOn,
    PullOff,
    Slide { legato: bool },
}

/// One end of a [`Link`], with the number that tells links at the same time apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct End {
    pub link: Link,
    pub number: u8,
}

#[derive(Default)]
pub(crate) struct Links {
    /// Notes that a later one continues with a tie.
    pub tied_on: HashSet<Id>,
    /// By the note a link starts on.
    pub starts: HashMap<Id, Vec<End>>,
    /// By the note a link ends on.
    pub stops: HashMap<Id, Vec<End>>,
}

/// A note that wants a later one: its ID, its links' flags and the fret or pitch.
#[derive(Clone, Copy)]
struct Open {
    id: Id,
    hammer: bool,
    slide: u8,
    height: u8,
}

impl Links {
    pub fn of(score: &Score, staff: &Staff) -> Links {
        let mut links = Links::default();
        let timeline = score.staff_timeline(staff);
        for slot in 0..4 {
            // By string (or pitch): the last note there, and the one that is still open.
            let mut last: HashMap<(bool, u8), Id> = HashMap::new();
            let mut strings: HashMap<u8, Open> = HashMap::new();
            let mut pitches: Vec<Open> = Vec::new();
            let voices = timeline.iter().flat_map(|bar| &bar.bar.voices);
            for beat in voices.filter(|v| v.slot == slot).flat_map(|v| &v.beats) {
                let mut now: Vec<Open> = Vec::new();
                let mut before = std::mem::take(&mut pitches);
                for note in &beat.notes {
                    let (key, height) = match note.pitch {
                        NotePitch::Fretted { string, fret } => ((true, string), fret),
                        NotePitch::Pitched { midi } => ((false, midi), midi),
                        NotePitch::Drum { .. } => continue,
                    };
                    let earlier = last.insert(key, note.id);
                    if note.tied
                        && let Some(earlier) = earlier
                    {
                        links.tied_on.insert(earlier);
                    }
                    let effects = &note.effects;
                    let open = Open {
                        id: note.id,
                        hammer: effects.hammer_pull,
                        slide: effects.slide_flags & (slide::SHIFT | slide::LEGATO),
                        height,
                    };
                    let from = if key.0 {
                        strings.remove(&key.1)
                    } else {
                        // The nearest pitch of the beat before.
                        let nearest = before.iter().enumerate();
                        let nearest = nearest.min_by_key(|(_, o)| o.height.abs_diff(height));
                        nearest.map(|(i, _)| i).map(|i| before.swap_remove(i))
                    };
                    if let Some(from) = from {
                        links.join(from, note.id, height, key);
                    }
                    if open.hammer || open.slide != 0 {
                        if key.0 {
                            strings.insert(key.1, open);
                        } else {
                            now.push(open);
                        }
                    }
                }
                if !beat.notes.is_empty() {
                    before.drain(..).for_each(|open| links.leave(open));
                }
                pitches = if beat.notes.is_empty() { before } else { now };
            }
            let left = strings.into_values().chain(pitches);
            left.for_each(|open| links.leave(open));
        }
        links
    }

    /// A note that no later one answers.
    fn leave(&mut self, from: Open) {
        let mut add = |link: Link| {
            let end = End { link, number: 1 };
            self.starts.entry(from.id).or_default().push(end);
        };
        if from.hammer {
            add(Link::HammerOn);
        }
        if from.slide != 0 {
            let legato = from.slide & slide::LEGATO != 0;
            add(Link::Slide { legato });
        }
    }

    fn join(&mut self, from: Open, to: Id, height: u8, key: (bool, u8)) {
        let number = key.1 % 6 + 1;
        let mut add = |link: Link| {
            let end = End { link, number };
            self.starts.entry(from.id).or_default().push(end);
            self.stops.entry(to).or_default().push(end);
        };
        if from.hammer {
            add(if height >= from.height {
                Link::HammerOn
            } else {
                Link::PullOff
            });
        }
        if from.slide != 0 {
            add(Link::Slide {
                legato: from.slide & slide::LEGATO != 0,
            });
        }
    }
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bends of MuseScore 4.2 and later: a line from a note to another one that has the pitch the
//! string is bent to. Taktloft, like Guitar Pro, has one note that is bent, tied to itself.

use std::collections::BTreeMap;

use crate::chord::{Event, Note};
use crate::staff::{Measure, VOICES};

/// The kinds of `guitarBendType`; anything else is a bend to the next note.
const PRE_BEND: u8 = 1;
const GRACE_BEND: u8 = 2;
const SLIGHT_BEND: u8 = 3;

/// A slight bend is a quarter tone.
const SLIGHT: f32 = 0.5;
/// A bend from a grace note takes this much of the note, in percent.
const QUICK: f32 = 15.0;
/// How many chords after the start of a bend its end can be; grace notes may be between.
const REACH: usize = 8;

/// The string a note is really played on, and how far that is bent when the note starts.
#[derive(Clone, Copy, Debug)]
struct Held {
    pitch: i32,
    place: Option<(u8, u8)>,
    /// Semitones.
    bent: f32,
    /// It sounds on from the note before.
    on: bool,
    quick_from: Option<f32>,
}

pub(crate) fn apply(measures: &mut [Measure]) {
    let used = |m: &Measure| {
        let notes = m.voices.iter().flatten().flat_map(|e| &e.notes);
        notes.into_iter().any(|n| !n.bend_starts.is_empty())
    };
    if !measures.iter().any(used) {
        return;
    }
    for voice in 0..VOICES {
        let events = measures.iter_mut().filter_map(|m| m.voices.get_mut(voice));
        let mut events: Vec<&mut Event> = events.flatten().collect();
        voice_bends(&mut events);
        for measure in measures.iter_mut() {
            if let Some(events) = measure.voices.get_mut(voice) {
                // A grace note that was only where a bend starts.
                events.retain(|e| e.grace.is_none() || !e.notes.is_empty());
            }
        }
    }
}

fn voice_bends(events: &mut [&mut Event]) {
    // By the index of the event and of the note.
    let mut held: BTreeMap<(usize, usize), Held> = BTreeMap::new();
    // The notes of the event before with the pitch that is written.
    let mut before: Vec<(i32, Held)> = Vec::new();
    let mut gone: Vec<(usize, usize)> = Vec::new();
    for index in 0..events.len() {
        let Some(event) = events.get(index) else {
            continue;
        };
        let grace = event.grace.is_some();
        let notes: Vec<Note> = event.notes.clone();
        let mut now: Vec<(i32, Held)> = Vec::new();
        for (k, note) in notes.iter().enumerate() {
            let tied = before.iter().find(|(p, _)| note.tied && *p == note.pitch);
            let own = held.get(&(index, k)).copied();
            // Where a bend ends it has brackets, because it is not played again.
            let brackets = note.ghost && own.is_none();
            let own = own.or(tied.map(|(_, h)| Held {
                on: true,
                quick_from: None,
                ..*h
            }));
            let mut start = own.unwrap_or(Held {
                pitch: note.pitch,
                place: note.place,
                bent: 0.0,
                on: false,
                quick_from: None,
            });
            let mut curve = vec![(0.0, start.quick_from.unwrap_or(start.bent))];
            if start.quick_from.is_some() {
                curve.push((QUICK, start.bent));
            }
            let mut changed = own.is_some();
            for bend in &note.bend_starts {
                if bend.kind == SLIGHT_BEND {
                    curve.push((bend.from, start.bent));
                    curve.push((bend.until, start.bent + SLIGHT));
                    changed = true;
                    continue;
                }
                let Some((at, target, pitch)) = target(events, index, &held) else {
                    continue;
                };
                let bent = (pitch - start.pitch).clamp(-24, 24) as f32;
                let mut end = Held {
                    bent,
                    on: true,
                    quick_from: None,
                    ..start
                };
                match bend.kind {
                    PRE_BEND | GRACE_BEND if grace => {
                        end.on = start.on;
                        end.quick_from = (bend.kind == GRACE_BEND).then_some(start.bent);
                        gone.push((index, k));
                    }
                    _ => {
                        curve.push((bend.from, start.bent));
                        curve.push((bend.until, bent));
                        changed = true;
                    }
                }
                held.insert((at, target), end);
            }
            let written = note.pitch;
            if let Some(note) = events.get_mut(index).and_then(|e| e.notes.get_mut(k))
                && changed
            {
                note.pitch = start.pitch;
                note.place = start.place;
                note.tied = start.on;
                note.ghost = brackets;
                if curve.iter().any(|p| p.1 != 0.0) {
                    let end = curve.last().map_or(0.0, |p| p.1);
                    curve.push((100.0, end));
                    note.bend = curve;
                }
            }
            if changed {
                if note.bend_starts.is_empty() {
                    start.quick_from = None;
                }
                now.push((written, start));
            }
        }
        if !grace {
            before = now;
        }
    }
    for (index, k) in gone.into_iter().rev() {
        if let Some(event) = events.get_mut(index)
            && k < event.notes.len()
        {
            event.notes.remove(k);
        }
    }
}

/// The next note after an event that a bend ends at and that no other one has: its event, its
/// number and its pitch.
fn target(
    events: &[&mut Event],
    from: usize,
    held: &BTreeMap<(usize, usize), Held>,
) -> Option<(usize, usize, i32)> {
    let later = events.iter().enumerate().skip(from + 1).take(REACH);
    let mut ends = later.flat_map(|(index, event)| {
        let notes = event.notes.iter().enumerate();
        let ends = notes.filter(|(_, n)| n.bend_ends > 0);
        ends.map(move |(k, n)| (index, k, n.pitch))
    });
    ends.find(|&(index, k, _)| !held.contains_key(&(index, k)))
}

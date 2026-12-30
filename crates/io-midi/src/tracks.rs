// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the chunks of a MIDI file say about its tracks: which instrument plays which notes. A
//! chunk is a track; one with several instruments (a file of format 0 has only one chunk)
//! becomes one track per channel.

use std::collections::{BTreeMap, HashMap, VecDeque};

use model::instruments::{Entry, Family, entries};

use crate::bends::Wheels;
use crate::smf::{DRUM_CHANNEL, Event, File, Kind, control, meta};
use crate::song::text;

/// A note in ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Raw {
    pub start: u64,
    pub end: u64,
    pub key: u8,
    pub velocity: u8,
    pub channel: u8,
}

/// The notes of one staff and what else its chunk says.
#[derive(Default)]
pub(crate) struct Source {
    pub name: String,
    /// The chunk it comes from.
    pub chunk: usize,
    pub port: u8,
    pub channel: u8,
    pub drums: bool,
    pub program: u8,
    pub bank: u8,
    /// By start, then key.
    pub notes: Vec<Raw>,
    pub wheels: Wheels,
    /// Changes of the volume and the pan controller, in ticks.
    pub volume: Vec<(u64, u8)>,
    pub pan: Vec<(u64, u8)>,
    pub lyrics: Vec<(u64, String)>,
    /// Other programs come later.
    pub program_changes: usize,
    /// Values of the sustain pedal, in ticks.
    pub pedal: Vec<(u64, u8)>,
}

/// The sources of a file, and how many lyrics no notes belong to.
pub(crate) fn sources(file: &File) -> (Vec<Source>, usize) {
    // Some files set the instruments of all tracks up in the first one.
    let mut programs: HashMap<u8, u8> = HashMap::new();
    for event in file.tracks.iter().flatten() {
        if let Kind::Program { channel, program } = event.kind {
            programs.entry(channel).or_insert(program);
        }
    }
    let mut found = Vec::new();
    let mut unsung = 0;
    for (index, events) in file.tracks.iter().enumerate() {
        let mut chunk = chunk(index, events, &programs, file.format == 0);
        if chunk.is_empty() {
            unsung += lyrics(events).len();
        }
        found.append(&mut chunk);
    }
    (found, unsung)
}

/// The notes of a chunk by channel.
fn notes(events: &[Event]) -> BTreeMap<u8, Vec<Raw>> {
    let mut notes: BTreeMap<u8, Vec<Raw>> = BTreeMap::new();
    let mut open: HashMap<(u8, u8), VecDeque<usize>> = HashMap::new();
    for event in events {
        match event.kind {
            Kind::On {
                channel,
                key,
                velocity,
            } => {
                let of = notes.entry(channel).or_default();
                open.entry((channel, key)).or_default().push_back(of.len());
                of.push(Raw {
                    start: event.at,
                    end: u64::MAX,
                    key,
                    velocity,
                    channel,
                });
            }
            Kind::Off { channel, key } => {
                let first = open.get_mut(&(channel, key)).and_then(VecDeque::pop_front);
                let of = notes.get_mut(&channel);
                if let Some(note) = first.and_then(|i| of?.get_mut(i)) {
                    note.end = event.at;
                }
            }
            _ => {}
        }
    }
    // What is never let go sounds until the chunk ends.
    let end = events.last().map_or(0, |e| e.at);
    for note in notes.values_mut().flatten() {
        if note.end == u64::MAX {
            note.end = end;
        }
    }
    notes
}

fn chunk(
    index: usize,
    events: &[Event],
    programs: &HashMap<u8, u8>,
    one_chunk: bool,
) -> Vec<Source> {
    let mut by_channel = notes(events);
    if by_channel.is_empty() {
        // A track without notes that has an instrument is one all the same.
        let set = events.iter().find_map(|e| match e.kind {
            Kind::Program { channel, .. } => Some(channel),
            _ => None,
        });
        match set {
            Some(channel) if !one_chunk => by_channel.insert(channel, Vec::new()),
            _ => return Vec::new(),
        };
    }
    let program_of = |channel: u8, before: u64| {
        let of = events.iter().filter_map(|e| match e.kind {
            Kind::Program {
                channel: c,
                program,
            } if c == channel => Some((e.at, program)),
            _ => None,
        });
        let first = of.clone().next().map(|(_, program)| program);
        let set = of.take_while(|(at, _)| *at <= before).last();
        set.map(|(_, program)| program)
            .or(first)
            .or(programs.get(&channel).copied())
            .unwrap_or(0)
    };
    let mut groups: Vec<(u8, u8, Vec<Raw>)> = Vec::new();
    for (channel, notes) in by_channel {
        let program = program_of(channel, notes.first().map_or(0, |n| n.start));
        // Channels of one instrument in one chunk are the same track: a second one is for bends.
        let same = groups.iter_mut().find(|g| {
            !one_chunk && channel != DRUM_CHANNEL && g.0 != DRUM_CHANNEL && g.1 == program
        });
        match same {
            Some(group) => group.2.extend(notes),
            None => groups.push((channel, program, notes)),
        }
    }
    let label = |kind: u8| {
        let mut texts = events.iter().filter_map(move |e| match &e.kind {
            Kind::Meta { kind: k, data } if *k == kind => Some(text(data).trim().to_string()),
            _ => None,
        });
        texts.find(|t| !t.is_empty())
    };
    let name = if one_chunk {
        None
    } else {
        label(meta::NAME).or_else(|| label(meta::INSTRUMENT))
    };
    let port = events.iter().find_map(|e| match &e.kind {
        Kind::Meta { kind, data } if *kind == meta::PORT => data.first().copied(),
        _ => None,
    });
    let single = groups.len() == 1;
    let mut lyrics = lyrics(events);
    let sources = groups.into_iter().map(|(channel, program, mut notes)| {
        notes.sort_by_key(|n| (n.start, n.key));
        let first = notes.first().map_or(0, |n| n.start);
        let last = notes.last().map_or(0, |n| n.start);
        let values = |wanted: u8| -> Vec<(u64, u8)> {
            let of = events.iter().filter_map(|e| match e.kind {
                Kind::Control {
                    channel: c,
                    controller,
                    value,
                } if c == channel && controller == wanted => Some((e.at, value)),
                _ => None,
            });
            of.collect()
        };
        let later = events.iter().filter(|e| {
            matches!(e.kind, Kind::Program { channel: c, program: p }
                if c == channel && p != program && e.at > first && e.at <= last)
        });
        let drums = channel == DRUM_CHANNEL;
        let own = name.clone().filter(|_| single || !drums);
        Source {
            name: own.unwrap_or_else(|| instrument_name(program, drums)),
            chunk: index,
            port: port.unwrap_or(0),
            channel,
            drums,
            program,
            bank: values(control::BANK).first().map_or(0, |v| v.1),
            wheels: if drums {
                Wheels::default()
            } else {
                Wheels::read(events)
            },
            volume: values(control::VOLUME),
            pan: values(control::PAN),
            // Everyone sings what the first instrument sings.
            lyrics: std::mem::take(&mut lyrics),
            program_changes: later.count(),
            pedal: values(control::PEDAL),
            notes,
        }
    });
    sources.collect()
}

/// The syllables of a chunk as Taktloft has them: `-` at the end where a word goes on. In a MIDI
/// file a syllable may end with that hyphen, or a word with a space.
fn lyrics(events: &[Event]) -> Vec<(u64, String)> {
    let found: Vec<(u64, String)> = events
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Meta { kind, data } if *kind == meta::LYRIC => Some((e.at, text(data))),
            _ => None,
        })
        .collect();
    let spaced = found
        .iter()
        .any(|(_, t)| t.trim() != "" && (t.ends_with(' ') || t.starts_with(' ')));
    let mut syllables = Vec::with_capacity(found.len());
    for (index, (at, raw)) in found.iter().enumerate() {
        let trimmed = raw.trim_matches(|c: char| c.is_whitespace() || c == '/' || c == '\\');
        if trimmed.is_empty() {
            continue;
        }
        let next = found.get(index + 1).map(|(_, t)| t.as_str());
        let goes_on = spaced
            && !raw.ends_with(char::is_whitespace)
            && !trimmed.ends_with('-')
            && next.is_some_and(|n| n.starts_with(char::is_alphanumeric));
        let hyphen = if goes_on { "-" } else { "" };
        syllables.push((*at, format!("{trimmed}{hyphen}")));
    }
    syllables
}

/// The instrument catalogue's entry of a General MIDI program.
pub(crate) fn entry(program: u8) -> Entry {
    let mut all = entries();
    all.nth(usize::from(program))
        .unwrap_or_else(Entry::drum_kit)
}

/// "Acoustic Grand Piano" for the program 0.
fn instrument_name(program: u8, drums: bool) -> String {
    if drums {
        return "Drums".to_string();
    }
    let id = entry(program).id;
    let words = id.split('-').map(|word| {
        let mut letters = word.chars();
        let first = letters.next().map(|c| c.to_ascii_uppercase());
        first.into_iter().chain(letters).collect::<String>()
    });
    words.collect::<Vec<_>>().join(" ")
}

/// Whether the instrument is written on two staves if its notes reach far enough.
pub(crate) fn has_two_staves(program: u8) -> bool {
    matches!(program, 16..=20 | 46) || entry(program).family == Family::Piano
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(at: u64, kind: Kind) -> Event {
        Event { at, kind }
    }

    fn on(at: u64, channel: u8, key: u8) -> Event {
        let velocity = 80;
        event(
            at,
            Kind::On {
                channel,
                key,
                velocity,
            },
        )
    }

    fn off(at: u64, channel: u8, key: u8) -> Event {
        event(at, Kind::Off { channel, key })
    }

    fn program(channel: u8, program: u8) -> Event {
        event(0, Kind::Program { channel, program })
    }

    fn meta_event(at: u64, kind: u8, data: &str) -> Event {
        let data = data.as_bytes().to_vec();
        event(at, Kind::Meta { kind, data })
    }

    fn file(format: u16, tracks: Vec<Vec<Event>>) -> File {
        File {
            format,
            division: 96,
            tracks,
        }
    }

    fn names(file: &File) -> Vec<(String, u8, usize)> {
        let (found, _) = sources(file);
        let found = found.iter();
        found
            .map(|s| (s.name.clone(), s.program, s.notes.len()))
            .collect()
    }

    #[test]
    fn one_chunk_with_many_instruments_is_many_tracks() {
        let events = vec![
            meta_event(0, meta::NAME, "Song"),
            program(0, 25),
            program(1, 25),
            on(0, 0, 60),
            on(0, 1, 60),
            on(0, 9, 36),
            off(10, 0, 60),
        ];
        let of = |name: &str, program| (name.to_string(), program, 1);
        assert_eq!(
            names(&file(0, vec![events.clone()])),
            [
                of("Steel Guitar", 25),
                of("Steel Guitar", 25),
                of("Drums", 0)
            ]
        );
        // In a file with several chunks the two channels are one guitar.
        assert_eq!(
            names(&file(1, vec![events])),
            [("Song".to_string(), 25, 2), of("Drums", 0)]
        );
    }

    #[test]
    fn notes_end_with_the_first_note_off() {
        let events = [
            on(0, 0, 60),
            on(5, 0, 60),
            off(7, 0, 60),
            off(9, 0, 60),
            on(9, 0, 61),
            off(20, 1, 1),
        ];
        let ends: Vec<u64> = notes(&events)[&0].iter().map(|n| n.end).collect();
        assert_eq!(ends, [7, 9, 20]);
    }

    #[test]
    fn syllables_get_their_hyphens() {
        let of = |texts: &[&str]| -> Vec<String> {
            let events: Vec<Event> = texts
                .iter()
                .map(|t| meta_event(0, meta::LYRIC, t))
                .collect();
            lyrics(&events).into_iter().map(|(_, t)| t).collect()
        };
        assert_eq!(of(&["Hel", "lo ", "world "]), ["Hel-", "lo", "world"]);
        assert_eq!(of(&["Hel-", "lo ", "\r", "you"]), ["Hel-", "lo", "you"]);
        assert_eq!(of(&["la", "la"]), ["la", "la"]);
        assert_eq!(of(&["/Oh", " yes"]), ["Oh", "yes"]);
    }

    #[test]
    fn instruments_set_up_in_the_first_chunk_count() {
        let tracks = vec![vec![program(3, 33)], vec![on(0, 3, 40), off(9, 3, 40)]];
        let (found, _) = sources(&file(1, tracks));
        assert_eq!(found[1].program, 33);
    }
}

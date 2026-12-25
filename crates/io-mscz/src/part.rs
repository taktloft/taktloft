// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The instruments: `<Part>` with its staves, strings, drum kit and sound.

use std::collections::BTreeMap;

use io_musicxml::xml::{Node, attribute, child, children, content, number, text};
use model::{ImportIssue, ImportReport};

use crate::text;

const MAX_STRINGS: usize = 12;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DrumSound {
    pub name: String,
    /// In half spaces from the top line down.
    pub line: i32,
}

/// Who plays the notes of a part.
#[derive(Clone, Debug, Default)]
pub(crate) struct Player {
    pub drums: bool,
    /// A guitar or something like it.
    pub plucked: bool,
    /// The open strings, lowest first.
    pub strings: Vec<u8>,
    pub kit: BTreeMap<u8, DrumSound>,
}

impl Player {
    /// The string (1 is the highest) and fret of a note, if its pitch is there. A harmonic
    /// sounds higher than its fret; that one is found by [`Player::pitch`].
    pub fn place(&self, string: Option<u8>, fret: Option<u8>, pitch: i32) -> Option<(u8, u8)> {
        let place = (string?.checked_add(1)?, fret?);
        (self.pitch(Some(place))? == pitch).then_some(place)
    }

    /// Sets the strings to how they sound. Files that began as a Guitar Pro file have them an
    /// octave higher, as a guitar is written, and with a capo the notes sound higher than the
    /// strings: where most notes differ by the same amount, that is it.
    pub fn tune<'a>(&mut self, staves: impl Iterator<Item = Node<'a>>, transpose: i32) {
        if self.strings.is_empty() {
            return;
        }
        let mut differences: BTreeMap<i32, usize> = BTreeMap::new();
        let mut all = 0;
        let notes = staves.flat_map(|s| s.descendants().filter(|n| n.has_tag_name("Note")));
        for note in notes.filter(|n| !text(*n, "head").starts_with("diamond")) {
            let string = number::<u8>(note, "string").and_then(|s| s.checked_add(1));
            let open = self.pitch(string.zip(number(note, "fret")));
            if let (Some(open), Some(pitch)) = (open, number::<i32>(note, "pitch")) {
                *differences.entry(pitch.saturating_sub(open)).or_default() += 1;
                all += 1;
            }
        }
        let most = differences.iter().max_by_key(|(_, count)| **count);
        let by = match most {
            Some((by, count)) if count * 2 > all => *by,
            Some(_) => return,
            None => transpose,
        };
        let moved = self
            .strings
            .iter()
            .map(|s| u8::try_from(i32::from(*s).saturating_add(by)));
        let moved: Result<Vec<u8>, _> = moved.collect();
        if let Ok(moved) = moved
            && moved.iter().all(|s| *s <= 127)
        {
            self.strings = moved;
        }
    }

    /// The pitch at a string and fret.
    pub fn pitch(&self, place: Option<(u8, u8)>) -> Option<i32> {
        let (string, fret) = place?;
        let index = self.strings.len().checked_sub(string.into())?;
        Some(i32::from(*self.strings.get(index)?) + i32::from(fret))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StaffKind {
    Standard,
    Tab,
    Drums,
}

/// A staff of a part.
#[derive(Clone, Debug)]
pub(crate) struct StaffInfo {
    pub id: String,
    pub kind: StaffKind,
    pub lines: Option<u8>,
    pub clef: String,
    /// It shows the notes of a staff before it.
    pub linked: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Part {
    pub name: String,
    pub short: String,
    pub player: Player,
    pub program: Option<u8>,
    /// 0 to 1.
    pub volume: Option<f32>,
    /// -1 to 1.
    pub pan: Option<f32>,
    pub staves: Vec<StaffInfo>,
    /// Semitones from the written to the sounding pitch.
    pub transpose: i32,
}

pub(crate) fn read(part: Node, report: &mut ImportReport) -> Part {
    let instrument = child(part, "Instrument");
    let of = |name| instrument.map_or("", |i| text(i, name));
    let long = instrument.and_then(|i| child(i, "longName"));
    let names = [
        long.map(text::plain).unwrap_or_default(),
        text(part, "trackName").to_string(),
        of("trackName").to_string(),
    ];
    let mut out = Part {
        name: names
            .into_iter()
            .find(|n| !n.is_empty())
            .unwrap_or_default(),
        short: instrument
            .and_then(|i| child(i, "shortName"))
            .map(text::plain)
            .unwrap_or_default(),
        transpose: of("transposeChromatic")
            .parse::<i32>()
            .unwrap_or(0)
            .clamp(-60, 60),
        ..Part::default()
    };
    if out.transpose % 12 != 0 {
        report.add(ImportIssue::Transposition);
    }
    let mut clefs: BTreeMap<usize, String> = BTreeMap::new();
    if let Some(instrument) = instrument {
        for name in ["clef", "concertClef"] {
            for clef in children(instrument, name) {
                let staff = attribute(clef, "staff").unwrap_or(1);
                clefs.insert(staff, content(clef).to_string());
            }
        }
        channel(instrument, &mut out);
        out.player.kit = kit(instrument);
        out.player.drums = text(instrument, "useDrumset") == "1";
        if let Some(data) = child(instrument, "StringData") {
            let strings = children(data, "string").take(MAX_STRINGS);
            let open = strings.map(|s| content(s).parse::<u8>().unwrap_or(0).min(127));
            out.player.strings = open.collect();
        }
    }
    for (index, staff) in children(part, "Staff").enumerate() {
        let kind = child(staff, "StaffType");
        let kind_is = |group: &str| kind.and_then(|k| k.attribute("group")) == Some(group);
        let usual = || clefs.get(&(index + 1)).cloned().unwrap_or_default();
        let clef = child(staff, "defaultClef").map(|c| content(c).to_string());
        out.staves.push(StaffInfo {
            id: staff.attribute("id").unwrap_or_default().to_string(),
            kind: match () {
                _ if kind_is("tablature") => StaffKind::Tab,
                _ if kind_is("percussion") || out.player.drums => StaffKind::Drums,
                _ => StaffKind::Standard,
            },
            lines: kind.and_then(|k| number(k, "lines")),
            clef: clef.unwrap_or_else(usual),
            linked: child(staff, "linkedTo").is_some(),
        });
    }
    out.player.plucked = plucked(&out, instrument);
    if !out.player.plucked {
        // Violins have strings too, but nobody writes their frets.
        out.player.strings.clear();
    }
    out
}

fn plucked(part: &Part, instrument: Option<Node>) -> bool {
    if part.player.strings.is_empty() || part.player.drums {
        return false;
    }
    let id = instrument.map_or("", |i| text(i, "instrumentId"));
    let words = ["pluck.", "guitar", "ukulele", "banjo", "mandolin", "lute"];
    part.staves.iter().any(|s| s.kind == StaffKind::Tab)
        || words.iter().any(|word| id.contains(word))
        || matches!(part.program, Some(24..=31 | 33..=39 | 105..=107))
}

/// The sound: the first channel is the one for normal notes, others are for pizzicato, mutes...
fn channel(instrument: Node, part: &mut Part) {
    let Some(channel) = child(instrument, "Channel") else {
        return;
    };
    let program = child(channel, "program").and_then(|p| attribute::<u8>(p, "value"));
    part.program = program.filter(|p| *p <= 127);
    let controller = |wanted: u8| {
        let mut all = children(channel, "controller");
        let found = all.find(|c| attribute::<u8>(*c, "ctrl") == Some(wanted))?;
        attribute::<u8>(found, "value").map(|v| f32::from(v.min(127)))
    };
    part.volume = controller(7).map(|v| v / 127.0);
    part.pan = controller(10).map(|v| ((v - 64.0) / 63.0).clamp(-1.0, 1.0));
    if part.pan.is_some_and(|pan| pan.abs() < 0.02) {
        // 63 and 64 are both the middle.
        part.pan = None;
    }
}

fn kit(instrument: Node) -> BTreeMap<u8, DrumSound> {
    let drums = children(instrument, "Drum").filter_map(|drum| {
        let pitch = attribute::<u8>(drum, "pitch").filter(|p| *p <= 127)?;
        let sound = DrumSound {
            name: model::one_line(text(drum, "name")),
            line: number(drum, "line").unwrap_or(3).clamp(-20, 30),
        };
        Some((pitch, sound))
    });
    drums.collect()
}

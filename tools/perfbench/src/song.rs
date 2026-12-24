// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The songs the performance CI measures: made up, the same on every run, and as big as the
//! private files the budgets were set with (plan §6): the benchmark song (7 tracks, 363
//! bars, about 25,000 notes) and the monster (28 tracks, 726 bars, about 200,000 notes).
//!
//! They are Guitar Pro 7 files, so importing is measured too. As in Guitar Pro's own files,
//! equal notes and beats are stored once and shared; bars and voices are objects of their own.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use anyhow::Result;

/// Which song.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Size {
    /// About 25,000 notes.
    Benchmark,
    /// About 200,000 notes.
    Monster,
}

impl Size {
    pub fn name(self) -> &'static str {
        match self {
            Size::Benchmark => "benchmark",
            Size::Monster => "monster",
        }
    }

    fn tracks(self) -> usize {
        match self {
            Size::Benchmark => 7,
            Size::Monster => 28,
        }
    }

    fn bars(self) -> usize {
        match self {
            Size::Benchmark => 363,
            Size::Monster => 726,
        }
    }
}

/// What a track plays. The song's tracks repeat this band.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Riff,
    Arpeggio,
    Lead,
    Bass,
    Drums,
}

const BAND: [(&str, Part); 7] = [
    ("Rhythm guitar 1", Part::Riff),
    ("Rhythm guitar 2", Part::Riff),
    ("Clean guitar", Part::Arpeggio),
    ("Lead guitar", Part::Lead),
    ("Acoustic guitar", Part::Arpeggio),
    ("Bass", Part::Bass),
    ("Drums", Part::Drums),
];

/// Six meters, as in the owner's benchmark song.
const METERS: [(u32, u32); 6] = [(4, 4), (7, 8), (3, 4), (5, 4), (6, 8), (4, 4)];

/// Rhythms by number: name, length in 16ths.
const EIGHTH: usize = 0;
const SIXTEENTH: usize = 1;
const QUARTER: usize = 2;
const RHYTHMS: [(&str, u32); 3] = [("Eighth", 2), ("16th", 1), ("Quarter", 4)];

/// A small fixed random generator (SplitMix64), so the songs never change by themselves.
struct Random(u64);

impl Random {
    fn next(&mut self, below: u32) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % u64::from(below)) as u32
    }
}

/// Objects stored once each: their XML without the ID, in ID order.
#[derive(Default)]
struct Pool {
    ids: HashMap<String, usize>,
    items: Vec<String>,
}

impl Pool {
    fn id(&mut self, body: String) -> usize {
        if let Some(&id) = self.ids.get(&body) {
            return id;
        }
        let id = self.items.len();
        self.items.push(body.clone());
        self.ids.insert(body, id);
        id
    }

    fn write(&self, name: &str, out: &mut String) {
        let _ = writeln!(out, "<{name}s>");
        for (id, body) in self.items.iter().enumerate() {
            let _ = writeln!(out, "<{name} id=\"{id}\">{body}</{name}>");
        }
        let _ = writeln!(out, "</{name}s>");
    }
}

/// The song as the bytes of a `.gp` file.
pub fn guitar_pro_file(size: Size) -> Result<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in [("VERSION", "7.0"), ("Content/score.gpif", &gpif(size))] {
        zip.start_file(name, options)?;
        zip.write_all(content.as_bytes())?;
    }
    Ok(zip.finish()?.into_inner())
}

fn gpif(size: Size) -> String {
    let (tracks, bars) = (size.tracks(), size.bars());
    let mut notes = Pool::default();
    let mut beats = Pool::default();
    let (mut master_bars, mut bar_items, mut voices) =
        (String::new(), String::new(), String::new());
    let mut next = 0;
    for bar in 0..bars {
        // A meter lasts eight bars; the sections are about as long.
        let (numerator, denominator) = METERS[(bar / 8) % METERS.len()];
        let mut ids = String::new();
        for track in 0..tracks {
            let part = BAND[track % BAND.len()].1;
            let mut random = Random((track * 100_003 + bar) as u64);
            let sixteenths = numerator * 16 / denominator;
            let list = bar_beats(part, bar, sixteenths, &mut random, &mut notes, &mut beats);
            let clef = match part {
                Part::Bass => "F4",
                Part::Drums => "Neutral",
                _ => "G2",
            };
            let _ = writeln!(
                bar_items,
                "<Bar id=\"{next}\"><Clef>{clef}</Clef><Voices>{next} -1 -1 -1</Voices></Bar>"
            );
            let _ = writeln!(
                voices,
                "<Voice id=\"{next}\"><Beats>{}</Beats></Voice>",
                join(&list)
            );
            let _ = write!(ids, "{next} ");
            next += 1;
        }
        let section = if bar % 9 == 0 {
            format!(
                "<Section><Letter></Letter><Text>Part {}</Text></Section>",
                bar / 9 + 1
            )
        } else {
            String::new()
        };
        let _ = writeln!(
            master_bars,
            "<MasterBar><Key><AccidentalCount>1</AccidentalCount><Mode>Minor</Mode></Key>\
             <Time>{numerator}/{denominator}</Time>{section}<Bars>{}</Bars></MasterBar>",
            ids.trim_end()
        );
    }

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<GPIF>\n<GPVersion>8.0.0</GPVersion>\n\
         <GPRevision required=\"12024\" recommended=\"13000\">13001</GPRevision>\n\
         <Score><Title>Performance test</Title></Score>\n<MasterTrack><Tracks>",
    );
    out.push_str(&join(&(0..tracks).collect::<Vec<_>>()));
    out.push_str("</Tracks><Automations>");
    for bar in (0..bars).step_by(24) {
        let _ = write!(
            out,
            "<Automation><Type>Tempo</Type><Linear>false</Linear><Bar>{bar}</Bar>\
             <Position>0</Position><Visible>true</Visible><Value>{} 2</Value></Automation>",
            110 + bar % 7 * 5
        );
    }
    out.push_str("</Automations></MasterTrack>\n<Tracks>\n");
    for track in 0..tracks {
        write_track(track, &mut out);
    }
    let _ = write!(
        out,
        "</Tracks>\n<MasterBars>\n{master_bars}</MasterBars>\n<Bars>\n{bar_items}</Bars>\n\
         <Voices>\n{voices}</Voices>\n"
    );
    beats.write("Beat", &mut out);
    notes.write("Note", &mut out);
    out.push_str("<Rhythms>\n");
    for (id, (name, _)) in RHYTHMS.iter().enumerate() {
        let _ = writeln!(
            out,
            "<Rhythm id=\"{id}\"><NoteValue>{name}</NoteValue></Rhythm>"
        );
    }
    out.push_str("</Rhythms>\n</GPIF>\n");
    out
}

fn write_track(track: usize, out: &mut String) {
    let (name, part) = BAND[track % BAND.len()];
    let _ = write!(
        out,
        "<Track id=\"{track}\"><Name>{name} {}</Name>",
        track / BAND.len() + 1
    );
    let tuning = match part {
        Part::Drums => {
            out.push_str("<InstrumentSet><Type>drumKit</Type><Elements>");
            for (piece, line, midi) in [("Kick", 7, 36), ("Snare", 3, 38), ("Hi-hat", -1, 42)] {
                let _ = write!(
                    out,
                    "<Element><Name>{piece}</Name><Type>{piece}</Type><Articulations>\
                     <Articulation><Name>{piece}</Name><StaffLine>{line}</StaffLine>\
                     <OutputMidiNumber>{midi}</OutputMidiNumber></Articulation>\
                     </Articulations></Element>"
                );
            }
            out.push_str("</Elements></InstrumentSet>");
            "0 0 0 0 0 0"
        }
        Part::Bass => {
            out.push_str(
                "<InstrumentSet><Type>electricBass</Type></InstrumentSet>\
                 <Sounds><Sound><MIDI><Program>33</Program></MIDI></Sound></Sounds>",
            );
            "28 33 38 43"
        }
        _ => {
            out.push_str(
                "<InstrumentSet><Type>electricGuitar</Type></InstrumentSet>\
                 <Sounds><Sound><MIDI><Program>29</Program></MIDI></Sound></Sounds>",
            );
            "40 45 50 55 59 64"
        }
    };
    let _ = writeln!(
        out,
        "<Staves><Staff><Properties><Property name=\"Tuning\"><Pitches>{tuning}</Pitches>\
         </Property></Properties></Staff></Staves></Track>"
    );
}

/// The beats of one bar, `sixteenths` long, as beat IDs.
fn bar_beats(
    part: Part,
    bar: usize,
    sixteenths: u32,
    random: &mut Random,
    notes: &mut Pool,
    beats: &mut Pool,
) -> Vec<usize> {
    let root = [0, 3, 5, 7][(bar / 2) % 4];
    let mut list = Vec::new();
    let mut at = 0;
    while at < sixteenths {
        let left = sixteenths - at;
        let wanted = match part {
            Part::Riff if random.next(3) == 0 => SIXTEENTH,
            Part::Lead if random.next(4) == 0 => QUARTER,
            Part::Lead if random.next(2) == 0 => SIXTEENTH,
            _ => EIGHTH,
        };
        let rhythm = if RHYTHMS[wanted].1 <= left {
            wanted
        } else {
            SIXTEENTH
        };
        let ids: Vec<usize> = match part {
            Part::Riff if random.next(3) == 0 => vec![
                notes.id(fretted(0, root, "")),
                notes.id(fretted(1, root + 2, "")),
                notes.id(fretted(2, root + 2, "")),
            ],
            Part::Riff => vec![notes.id(fretted(0, root, PALM_MUTE))],
            Part::Arpeggio => vec![notes.id(fretted(1 + random.next(5), root + 2, LET_RING))],
            Part::Lead if random.next(8) == 0 => Vec::new(),
            Part::Lead => {
                let effect = ["", "", HAMMER, VIBRATO, BEND, SLIDE][random.next(6) as usize];
                vec![notes.id(fretted(
                    3 + random.next(3),
                    7 + root + random.next(6),
                    effect,
                ))]
            }
            Part::Bass => vec![notes.id(fretted(random.next(2), root + random.next(3), ""))],
            Part::Drums => {
                let mut hits = vec![notes.id(drum(2, 42))];
                match (at / 4) % 2 {
                    0 if at.is_multiple_of(4) => hits.push(notes.id(drum(0, 36))),
                    1 if at.is_multiple_of(4) => hits.push(notes.id(drum(1, 38))),
                    _ => {}
                }
                hits
            }
        };
        let content = if ids.is_empty() {
            String::new()
        } else {
            format!("<Notes>{}</Notes>", join(&ids))
        };
        list.push(beats.id(format!(
            "<Dynamic>F</Dynamic><Rhythm ref=\"{rhythm}\" />{content}"
        )));
        at += RHYTHMS[rhythm].1;
    }
    list
}

const PALM_MUTE: &str = "<Property name=\"PalmMuted\"><Enable /></Property>";
const HAMMER: &str = "<Property name=\"HopoOrigin\"><Enable /></Property>";
const SLIDE: &str = "<Property name=\"Slide\"><Flags>2</Flags></Property>";
const BEND: &str = "<Property name=\"Bended\"><Enable /></Property>\
    <Property name=\"BendOriginValue\"><Float>0</Float></Property>\
    <Property name=\"BendDestinationOffset\"><Float>60</Float></Property>\
    <Property name=\"BendDestinationValue\"><Float>100</Float></Property>";
// These two are elements beside the properties.
const LET_RING: &str = "<LetRing />";
const VIBRATO: &str = "<Vibrato>Slight</Vibrato>";

fn fretted(string: u32, fret: u32, effect: &str) -> String {
    let (element, property) = if effect.starts_with("<Property") {
        ("", effect)
    } else {
        (effect, "")
    };
    format!(
        "{element}<InstrumentArticulation>0</InstrumentArticulation><Properties>\
         <Property name=\"Fret\"><Fret>{fret}</Fret></Property>\
         <Property name=\"String\"><String>{string}</String></Property>{property}</Properties>"
    )
}

fn drum(articulation: u32, midi: u32) -> String {
    format!(
        "<InstrumentArticulation>{articulation}</InstrumentArticulation><Properties>\
         <Property name=\"Midi\"><Number>{midi}</Number></Property></Properties>"
    )
}

fn join(ids: &[usize]) -> String {
    ids.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_benchmark_song_is_as_big_as_the_budgets_say_and_never_changes() {
        let file = guitar_pro_file(Size::Benchmark).unwrap();
        let engine = engine::Engine::from_gp(&file).unwrap();
        let score = engine.document().score();
        assert_eq!((score.tracks.len(), score.master_bars.len()), (7, 363));
        let notes: usize = score
            .bars()
            .flat_map(|b| b.beats())
            .map(|b| b.notes.len())
            .sum();
        // Exact: another number means another song, whose times can't be compared.
        assert_eq!(notes, 25_878);
    }
}

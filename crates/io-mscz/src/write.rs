// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The song as MusicXML.

use std::collections::BTreeMap;

use io_musicxml::xml::{Node, attribute, child, children, content, text};
use io_musicxml::{Xml, parse, techniques};
use model::{ImportIssue, ImportReport, OctaveSign, Ratio};
use timing::Rational;

use crate::chord::{Curve, Event, Grace, NATURAL, Note};
use crate::octaves;
use crate::part::{self, Part, Player, StaffInfo, StaffKind};
use crate::staff::{self, Bar, ChordName, Frame, Mark, Measure, Placed, VOICES};
use crate::{Error, Result, damaged, text as words};

/// The parts of a quarter note times are counted in: enough for 128th notes in triplets,
/// quintuplets, septuplets and elevens.
const DIVISIONS: i64 = 443_520;

const MAX_PARTS: usize = 256;
const MAX_MEASURES: usize = 20_000;
/// The most staves of a part the MusicXML import takes.
const MAX_STAVES: usize = 8;
/// The longest text to make.
const MAX_SIZE: usize = 128 * 1024 * 1024;

fn units(at: Rational) -> i64 {
    (at.to_f64() * (DIVISIONS * 4) as f64).round() as i64
}

/// The major version of MuseScore's format: `version="4.20"` is 4.
fn version(root: Node) -> Result<f32> {
    let version: f32 = attribute(root, "version").unwrap_or(0.0);
    if version < 3.0 {
        return Err(Error::TooOld(match version {
            v if v < 1.0 => "0".to_string(),
            v => format!("{}", v.trunc()),
        }));
    }
    Ok(version)
}

pub(crate) fn to_musicxml(source: &str) -> Result<(String, ImportReport)> {
    let document = parse(source)?;
    let root = document.root_element();
    if !root.has_tag_name("museScore") {
        return Err(Error::NotMuseScore);
    }
    let old = version(root)? < 4.0;
    let score = child(root, "Score").ok_or_else(|| damaged("it has no score"))?;
    let mut report = ImportReport::default();
    let mut parts: Vec<Part> = children(score, "Part")
        .take(MAX_PARTS + 1)
        .map(|part| part::read(part, &mut report))
        .collect();
    if parts.len() > MAX_PARTS {
        return Err(damaged("it has too many parts"));
    }
    let staves: Vec<Node> = children(score, "Staff").collect();
    let staff_of = |info: &StaffInfo, number: usize| {
        // By its ID, or by its place where it has none.
        let own = staves
            .iter()
            .find(|s| !info.id.is_empty() && s.attribute("id") == Some(&info.id));
        own.or(staves.get(number)).copied()
    };
    let mut before = 0;
    for part in &mut parts {
        let nodes: Vec<Node> = (before..)
            .zip(&part.staves)
            .filter_map(|(number, info)| staff_of(info, number))
            .collect();
        before += part.staves.len();
        let octave = if old { 0 } else { part.transpose };
        part.player.tune(nodes.into_iter(), octave);
    }
    let first = staves.first().ok_or_else(|| damaged("it has no staves"))?;
    let bars = staff::bars(*first)?;
    if bars.len() > MAX_MEASURES {
        return Err(damaged("it has too many measures"));
    }
    let lengths: Vec<Rational> = bars.iter().map(|bar| bar.length).collect();
    let concert = child(score, "Style").is_some_and(|s| text(s, "concertPitch") == "1");

    let mut xml = Xml::new("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.start("score-partwise", &[("version", "4.0")]);
    heading(&mut xml, score, *first);
    xml.start("part-list", &[]);
    for (index, part) in parts.iter().enumerate() {
        part_info(&mut xml, index, part);
    }
    xml.end();
    let mut number = 0;
    for (index, part) in parts.iter().enumerate() {
        let id = part_id(index);
        xml.start("part", &[("id", &id)]);
        let mut content = Vec::new();
        let mut raised = Vec::new();
        for info in &part.staves {
            let node = staff_of(info, number);
            number += 1;
            if content.len() == MAX_STAVES {
                report.add(ImportIssue::Notes);
                break;
            }
            let Some(node) = node else { continue };
            let linked = if info.linked { &raised[..] } else { &[] };
            let (measures, own) =
                staff::read(node, &part.player, &lengths, (old, linked), &mut report)?;
            if !info.linked {
                raised = own;
            }
            let keys = keys(node, if old && !concert { part.transpose } else { 0 });
            content.push(Content {
                info,
                measures,
                keys,
            });
        }
        let writer = PartWriter {
            index,
            part,
            staves: &content,
            bars: &bars,
        };
        writer.write(&mut xml)?;
        xml.end();
    }
    Ok((xml.finish(), report))
}

struct Content<'a> {
    info: &'a StaffInfo,
    measures: Vec<Measure>,
    /// By measure: sharps, and whether it is minor.
    keys: BTreeMap<usize, (i32, bool)>,
}

/// The key signatures, as they sound: MuseScore 3 has the written ones of a transposing
/// instrument.
fn keys(staff: Node, transpose: i32) -> BTreeMap<usize, (i32, bool)> {
    let mut keys = BTreeMap::new();
    for (index, measure) in staff::measures(staff).enumerate() {
        let sign = children(measure, "voice").find_map(|v| child(v, "KeySig"));
        let Some(sign) = sign else { continue };
        let written = ["concertKey", "accidental"].map(|name| text(sign, name));
        let fifths = written.iter().find_map(|t| t.parse::<i32>().ok());
        let fifths = fifths.unwrap_or(0).clamp(-7, 7);
        let sounding = match transpose.rem_euclid(12) {
            0 => fifths,
            _ => {
                let moved = (fifths + transpose * 7).rem_euclid(12);
                if moved > 6 { moved - 12 } else { moved }
            }
        };
        keys.insert(index, (sounding, text(sign, "mode") == "minor"));
    }
    keys
}

fn part_id(index: usize) -> String {
    format!("P{}", index + 1)
}

// ---- The song and its instruments ------------------------------------------------------------

/// Title, authors and rights: from the score's properties, else from the texts at the top.
fn heading(xml: &mut Xml, score: Node, staff: Node) {
    let texts = children(staff, "VBox").next();
    let texts: Vec<Node> = texts.iter().flat_map(|b| children(*b, "Text")).collect();
    let of = |tags: &[&str], style: &str| -> String {
        let mut tags = tags.iter().map(|tag| {
            let mut all = children(score, "metaTag");
            let found = all.find(|t| t.attribute("name") == Some(tag));
            found.map(content).unwrap_or_default()
        });
        if let Some(found) = tags.find(|t| !t.is_empty()) {
            return model::one_line(found);
        }
        let mut texts = texts.iter();
        let found = texts.find(|t| text(**t, "style").eq_ignore_ascii_case(style));
        found.map(|t| words::of(*t)).unwrap_or_default()
    };
    xml.inside("work", &[], |xml| {
        xml.text("work-title", of(&["workTitle"], "title"));
    });
    xml.inside("identification", &[], |xml| {
        let people = [
            ("composer", of(&["composer"], "composer")),
            ("lyricist", of(&["lyricist", "poet"], "lyricist")),
            ("arranger", of(&["arranger"], "")),
        ];
        for (kind, name) in people.iter().filter(|(_, name)| !name.is_empty()) {
            xml.text_with("creator", &[("type", kind)], name);
        }
        let rights = of(&["copyright"], "");
        if !rights.is_empty() {
            xml.text("rights", rights);
        }
        let subtitle = of(&["subtitle"], "subtitle");
        if !subtitle.is_empty() {
            xml.inside("miscellaneous", &[], |xml| {
                let name = [("name", "subtitle")];
                xml.text_with("miscellaneous-field", &name, subtitle);
            });
        }
    });
}

fn drum_id(part: usize, pitch: i32) -> String {
    format!("P{}-I{pitch}", part + 1)
}

fn part_info(xml: &mut Xml, index: usize, part: &Part) {
    let id = part_id(index);
    xml.start("score-part", &[("id", &id)]);
    xml.text("part-name", &part.name);
    if !part.short.is_empty() {
        xml.text("part-abbreviation", &part.short);
    }
    let mixer = |xml: &mut Xml| {
        if let Some(program) = part.program {
            xml.text("midi-program", u16::from(program) + 1);
        }
    };
    let sound = |xml: &mut Xml| {
        if let Some(volume) = part.volume {
            xml.text("volume", volume * 100.0);
        }
        if let Some(pan) = part.pan {
            xml.text("pan", pan * 90.0);
        }
    };
    if part.player.drums {
        // Every MIDI note: a kit that isn't in the file is the usual one.
        for pitch in 0..=127u8 {
            let id = drum_id(index, pitch.into());
            let known = part.player.kit.get(&pitch);
            xml.inside("score-instrument", &[("id", &id)], |xml| {
                xml.text("instrument-name", known.map_or("", |k| &k.name));
            });
        }
        for pitch in 0..=127u8 {
            let id = drum_id(index, pitch.into());
            xml.inside("midi-instrument", &[("id", &id)], |xml| {
                xml.text("midi-channel", 10);
                mixer(xml);
                xml.text("midi-unpitched", u16::from(pitch) + 1);
                sound(xml);
            });
        }
    } else {
        let id = format!("P{}-I1", index + 1);
        xml.inside("score-instrument", &[("id", &id)], |xml| {
            xml.text("instrument-name", &part.name);
        });
        xml.inside("midi-instrument", &[("id", &id)], |xml| {
            mixer(xml);
            sound(xml);
        });
    }
    xml.end();
}

// ---- The measures ----------------------------------------------------------------------------

struct PartWriter<'a> {
    index: usize,
    part: &'a Part,
    staves: &'a [Content<'a>],
    bars: &'a [Bar],
}

fn step(pitch: i32) -> (&'static str, i32, i32) {
    let names = [
        ("C", 0),
        ("C", 1),
        ("D", 0),
        ("E", -1),
        ("E", 0),
        ("F", 0),
        ("F", 1),
        ("G", 0),
        ("A", -1),
        ("A", 0),
        ("B", -1),
        ("B", 0),
    ];
    let index = usize::try_from(pitch.rem_euclid(12)).unwrap_or(0);
    let (name, alter) = names.get(index).copied().unwrap_or(("C", 0));
    (name, alter, pitch.div_euclid(12) - 1)
}

impl PartWriter<'_> {
    /// A guitar can also be written an octave up by its transposition.
    fn clef(&self, kind: &str, content: &Content) -> (&'static str, u8, i32) {
        let (sign, line, octaves) = octaves::clef(kind, content.info.kind);
        let written_up = self.part.player.plucked && self.part.transpose % 12 == 0;
        let more = if written_up {
            self.part.transpose / 12
        } else {
            0
        };
        (sign, line, octaves + more)
    }

    fn write(&self, xml: &mut Xml) -> Result<()> {
        for (index, bar) in self.bars.iter().enumerate() {
            let number = (index + 1).to_string();
            let mut attributes = vec![("number", number.as_str())];
            if bar.irregular {
                attributes.push(("implicit", "yes"));
            }
            xml.start("measure", &attributes);
            self.measure(xml, index, bar);
            xml.end();
            if xml.size() > MAX_SIZE {
                return Err(damaged("it is too large"));
            }
        }
        Ok(())
    }

    fn measure(&self, xml: &mut Xml, index: usize, bar: &Bar) {
        if bar.repeat_start || bar.endings.is_some() {
            xml.inside("barline", &[("location", "left")], |xml| {
                if let Some(endings) = &bar.endings {
                    xml.empty("ending", &[("number", endings), ("type", "start")]);
                }
                if bar.repeat_start {
                    xml.empty("repeat", &[("direction", "forward")]);
                }
            });
        }
        self.attributes(xml, index, bar);
        let mut written = false;
        for (staff, content) in self.staves.iter().enumerate() {
            let Some(measure) = content.measures.get(index) else {
                continue;
            };
            for placed in &measure.marks {
                mark(xml, placed, staff);
            }
            for (at, kind) in measure.clefs.iter().filter(|(at, _)| !at.is_zero()) {
                // Between the notes there is no place for it here: it stands at its time.
                forward(xml, units(*at));
                xml.inside("attributes", &[], |xml| {
                    write_clef(xml, staff, self.clef(kind, content));
                });
                backup(xml, units(*at));
            }
            for (voice, events) in measure.voices.iter().enumerate() {
                if events.is_empty() {
                    continue;
                }
                let mut at = 0;
                for event in events {
                    let start = units(event.at);
                    if start > at {
                        forward(xml, start - at);
                    } else {
                        backup(xml, at - start);
                    }
                    self.event(xml, event, staff, voice);
                    let next = event.at + event.length;
                    at = units(next);
                }
                backup(xml, at);
                written = true;
            }
        }
        if !written {
            xml.inside("note", &[], |xml| {
                xml.empty("rest", &[("measure", "yes")]);
                xml.text("duration", units(bar.length));
                xml.text("voice", 1);
                xml.text("staff", 1);
            });
        }
        if bar.double || bar.repeat_end.is_some() {
            xml.inside("barline", &[("location", "right")], |xml| {
                if bar.double {
                    xml.text("bar-style", "light-light");
                }
                if let Some(times) = bar.repeat_end {
                    let times = times.clamp(2, 99).to_string();
                    xml.empty("repeat", &[("direction", "backward"), ("times", &times)]);
                }
            });
        }
    }

    fn attributes(&self, xml: &mut Xml, index: usize, bar: &Bar) {
        let start = index == 0;
        // The staves of a part have one key; the first one says it.
        let key = self.staves.first().and_then(|s| s.keys.get(&index));
        let clefs = |content: &Content| {
            let measure = content.measures.get(index);
            let clefs = measure.map_or(&[][..], |m| &m.clefs);
            let first = clefs.iter().find(|(at, _)| at.is_zero());
            first.map(|(_, kind)| kind.clone())
        };
        let changes = self.staves.iter().any(|s| clefs(s).is_some());
        let sign = |content: &Content, index: usize| content.measures.get(index)?.simile;
        let signs = |content: &Content| {
            let before = index.checked_sub(1).and_then(|i| sign(content, i));
            (before, sign(content, index))
        };
        let similes = self
            .staves
            .iter()
            .map(signs)
            .any(|(before, now)| before != now);
        if !(start || key.is_some() || bar.time.is_some() || changes || similes) {
            return;
        }
        xml.start("attributes", &[]);
        if start {
            xml.text("divisions", DIVISIONS);
        }
        if let Some((fifths, minor)) = key {
            xml.inside("key", &[], |xml| {
                xml.text("fifths", fifths);
                xml.text("mode", if *minor { "minor" } else { "major" });
            });
        }
        if let Some((beats, kind)) = bar.time {
            xml.inside("time", &[], |xml| {
                xml.text("beats", beats);
                xml.text("beat-type", kind);
            });
        }
        if start {
            xml.text("staves", self.staves.len().max(1));
        }
        for (staff, content) in self.staves.iter().enumerate() {
            let own = clefs(content).or(start.then(|| content.info.clef.clone()));
            if let Some(kind) = own {
                write_clef(xml, staff, self.clef(&kind, content));
            }
        }
        if start {
            for (staff, content) in self.staves.iter().enumerate() {
                staff_details(xml, staff, content.info, &self.part.player);
            }
        }
        for (staff, content) in self.staves.iter().enumerate() {
            let (before, now) = signs(content);
            io_musicxml::similes(xml, Some(staff), before, now);
        }
        xml.end();
    }

    fn event(&self, xml: &mut Xml, event: &Event, staff: usize, voice: usize) {
        // Every staff has voices of its own.
        let voice = staff * VOICES + voice + 1;
        let around = |xml: &mut Xml, notes: &dyn Fn(&mut Xml)| {
            if event.grace.is_none() {
                xml.text("duration", units(event.at + event.length) - units(event.at));
            }
            notes(xml);
            xml.text("voice", voice);
            if let Some(value) = event.value {
                xml.text("type", value.name);
                for _ in 0..value.dots {
                    xml.empty("dot", &[]);
                }
            }
            if let Some(tuplet) = event.tuplet {
                let outer = tuplet.outer.unwrap_or(Ratio::new(1, 1));
                let both = |a: u8, b: u8| u32::from(a) * u32::from(b);
                xml.inside("time-modification", &[], |xml| {
                    xml.text("actual-notes", both(tuplet.actual, outer.actual));
                    xml.text("normal-notes", both(tuplet.normal, outer.normal));
                });
            }
        };
        if event.notes.is_empty() {
            if event.grace.is_none() {
                xml.start("note", &[]);
                xml.empty("rest", &[]);
                around(xml, &|_| {});
                xml.text("staff", staff + 1);
                xml.start("notations", &[]);
                slurs(xml, event);
                nested(xml, event);
                if let Some(shape) = event.play.fermata {
                    xml.text("fermata", shape);
                }
                xml.end();
                lyrics(xml, event);
                xml.end();
            }
            return;
        }
        for (k, note) in event.notes.iter().enumerate() {
            xml.start("note", &[]);
            match event.grace {
                Some(Grace::Short) => xml.empty("grace", &[("slash", "yes")]),
                Some(Grace::Long) => xml.empty("grace", &[("slash", "no")]),
                None => {}
            }
            if k > 0 {
                xml.empty("chord", &[]);
            }
            self.pitch(xml, note);
            around(xml, &|xml| {
                if note.tied {
                    xml.empty("tie", &[("type", "stop")]);
                }
                if self.part.player.drums {
                    let id = drum_id(self.index, note.pitch);
                    xml.empty("instrument", &[("id", &id)]);
                }
            });
            let head = if note.slash {
                "slash"
            } else if note.dead || (note.cross && self.part.player.drums) {
                "x"
            } else {
                "normal"
            };
            let brackets = if note.ghost { "yes" } else { "no" };
            xml.text_with("notehead", &[("parentheses", brackets)], head);
            xml.text("staff", staff + 1);
            notations(xml, event, note, k == 0);
            if k == 0 {
                lyrics(xml, event);
            }
            if event.play.palm_mute {
                xml.inside("play", &[], |xml| xml.text("mute", "palm"));
            }
            xml.end();
        }
    }

    fn pitch(&self, xml: &mut Xml, note: &Note) {
        if self.part.player.drums {
            let sound = u8::try_from(note.pitch).ok();
            let sound = sound.and_then(|p| self.part.player.kit.get(&p));
            // Without a kit in the file its place is not known; the usual one has it.
            let Some(sound) = sound else {
                xml.inside("unpitched", &[], |_| {});
                return;
            };
            // The top line is F5, 38 steps above C0.
            let steps = 38 - sound.line;
            let names = ["C", "D", "E", "F", "G", "A", "B"];
            let index = usize::try_from(steps.rem_euclid(7)).unwrap_or(0);
            xml.inside("unpitched", &[], |xml| {
                xml.text("display-step", names.get(index).copied().unwrap_or("C"));
                xml.text("display-octave", steps.div_euclid(7));
            });
            return;
        }
        let (name, alter, octave) = step(note.pitch);
        xml.inside("pitch", &[], |xml| {
            xml.text("step", name);
            if alter != 0 {
                xml.text("alter", alter);
            }
            xml.text("octave", octave);
        });
    }
}

fn forward(xml: &mut Xml, by: i64) {
    if by > 0 {
        xml.inside("forward", &[], |xml| xml.text("duration", by));
    }
}

fn backup(xml: &mut Xml, by: i64) {
    if by > 0 {
        xml.inside("backup", &[], |xml| xml.text("duration", by));
    }
}

fn write_clef(xml: &mut Xml, staff: usize, (sign, line, octaves): (&str, u8, i32)) {
    let number = (staff + 1).to_string();
    xml.inside("clef", &[("number", &number)], |xml| {
        xml.text("sign", sign);
        xml.text("line", line);
        if octaves != 0 {
            xml.text("clef-octave-change", octaves);
        }
    });
}

fn staff_details(xml: &mut Xml, staff: usize, info: &StaffInfo, player: &Player) {
    if player.strings.is_empty() {
        return;
    }
    let number = (staff + 1).to_string();
    xml.inside("staff-details", &[("number", &number)], |xml| {
        let lines = match info.kind {
            StaffKind::Tab => player.strings.len(),
            _ => usize::from(info.lines.unwrap_or(5)),
        };
        xml.text("staff-lines", lines);
        for (line, open) in player.strings.iter().enumerate() {
            let line = (line + 1).to_string();
            let (name, alter, octave) = step(i32::from(*open));
            xml.inside("staff-tuning", &[("line", &line)], |xml| {
                xml.text("tuning-step", name);
                if alter != 0 {
                    xml.text("tuning-alter", alter);
                }
                xml.text("tuning-octave", octave);
            });
        }
    });
}

fn lyrics(xml: &mut Xml, event: &Event) {
    for (line, syllabic, text) in &event.lyrics {
        let line = line.to_string();
        xml.inside("lyric", &[("number", &line)], |xml| {
            xml.text("syllabic", syllabic);
            xml.text("text", text);
        });
    }
}

// ---- How it is played ------------------------------------------------------------------------

/// Which two tuplets a note is in: brackets over it alone say that, for the import.
fn nested(xml: &mut Xml, event: &Event) {
    let Some((own, outer)) = event.tuplet.and_then(|t| Some((t.inner(), t.outer?))) else {
        return;
    };
    for (number, ratio) in [("1", outer), ("2", own)] {
        xml.inside("tuplet", &[("type", "start"), ("number", number)], |xml| {
            for (name, notes) in [
                ("tuplet-actual", ratio.actual),
                ("tuplet-normal", ratio.normal),
            ] {
                xml.inside(name, &[], |xml| {
                    xml.text("tuplet-number", notes);
                });
            }
        });
    }
    for number in ["2", "1"] {
        xml.empty("tuplet", &[("type", "stop"), ("number", number)]);
    }
}

/// Slurs for legato playing go from beat to beat: the import joins them.
fn slurs(xml: &mut Xml, event: &Event) {
    // Above the numbers of slides.
    const NUMBER: &str = "7";
    for (is, kind) in [
        (event.play.slur_stops, "stop"),
        (event.play.legato, "start"),
    ] {
        if is {
            xml.empty("slur", &[("type", kind), ("number", NUMBER)]);
        }
    }
}

fn notations(xml: &mut Xml, event: &Event, note: &Note, first: bool) {
    let play = &event.play;
    xml.start("notations", &[]);
    if first {
        slurs(xml, event);
        nested(xml, event);
    }
    if let Some(shape) = play.fermata.filter(|_| first) {
        xml.text("fermata", shape);
    }
    if note.tied {
        xml.empty("tied", &[("type", "stop")]);
    }
    if play.let_ring {
        xml.empty("tied", &[("type", "let-ring")]);
    }
    if let Some(legato) = note.slide {
        let string = note.place.map_or(1, |(string, _)| string).to_string();
        let start = [("type", "start"), ("number", string.as_str())];
        if legato {
            xml.empty("slur", &start);
        }
        xml.empty("slide", &start);
    }
    xml.start("ornaments", &[]);
    if play.trill && first {
        xml.empty("trill-mark", &[]);
    }
    if let Some(glyph) = play.vibrato {
        for kind in ["start", "stop"] {
            let mut attributes = vec![("type", kind)];
            attributes.extend(glyph.map(|glyph| ("smufl", glyph)));
            xml.empty("wavy-line", &attributes);
        }
    }
    if play.tremolo > 0 && first {
        xml.text_with("tremolo", &[("type", "single")], play.tremolo);
    }
    xml.end();
    xml.start("technical", &[]);
    if let Some((string, fret)) = note.place {
        xml.text("string", string);
        xml.text("fret", fret);
    }
    if let Some(finger) = &note.finger {
        xml.text("fingering", finger);
    }
    if note.hammer {
        xml.empty("hammer-on", &[("type", "start")]);
    }
    if let Some(harmonic) = note.harmonic {
        let natural = harmonic.kind == NATURAL;
        xml.inside("harmonic", &[], |xml| {
            xml.empty(if natural { "natural" } else { "artificial" }, &[]);
        });
        if !natural {
            let exact = format!(
                "{}{} {}",
                techniques::HARMONIC,
                harmonic.kind,
                harmonic.above
            );
            xml.text("other-technical", exact);
        }
    }
    bend(xml, &note.bend, false);
    if play.scrape {
        xml.text("other-technical", techniques::SCRAPE_DOWN);
    }
    if note.slash && note.dead {
        xml.text("other-technical", techniques::DEAD);
    }
    if first {
        bend(xml, &play.whammy, true);
        for name in &play.technical {
            xml.empty(name, &[]);
        }
        for text in &play.other {
            xml.text("other-technical", text);
        }
    }
    xml.end();
    xml.start("articulations", &[]);
    for name in play.articulations.iter().chain(&note.lines) {
        xml.empty(name, &[]);
    }
    xml.end();
    if let Some(down) = play.arpeggio.filter(|_| first) {
        let direction = if down { "down" } else { "up" };
        xml.empty("arpeggiate", &[("direction", direction)]);
    }
    xml.end();
}

/// A bend for every part of the curve that goes up or down.
fn bend(xml: &mut Xml, curve: &Curve, bar: bool) {
    let Some(first) = curve.first().filter(|_| curve.iter().any(|p| p.1 != 0.0)) else {
        return;
    };
    let mut write = |attributes: &[(&str, &str)], alter: f32, before: bool| {
        xml.inside("bend", attributes, |xml| {
            xml.text("bend-alter", alter);
            if before {
                xml.empty("pre-bend", &[]);
            } else if alter < 0.0 && !bar {
                xml.empty("release", &[]);
            }
            if bar {
                xml.empty("with-bar", &[]);
            }
        });
    };
    if first.1 != 0.0 {
        write(&[], first.1, true);
    }
    for (a, b) in curve.iter().zip(curve.iter().skip(1)) {
        if a.1 != b.1 {
            let (from, to) = (a.0.to_string(), b.0.to_string());
            write(
                &[("first-beat", &from), ("last-beat", &to)],
                b.1 - a.1,
                false,
            );
        }
    }
}

// ---- Around the notes ------------------------------------------------------------------------

fn mark(xml: &mut Xml, placed: &Placed, staff: usize) {
    let offset = units(placed.at);
    let voice = staff * VOICES + placed.voice + 1;
    if let Mark::Chord(chord) = &placed.mark {
        return harmony(xml, chord, offset, staff);
    }
    xml.start("direction", &[]);
    let kind = |xml: &mut Xml, content: &dyn Fn(&mut Xml)| {
        xml.inside("direction-type", &[], |xml| content(xml));
    };
    let mut sound: Vec<(&str, String)> = Vec::new();
    let mut swing = None;
    match &placed.mark {
        Mark::Words(text) => kind(xml, &|xml| xml.text("words", text)),
        Mark::Rehearsal(text) => kind(xml, &|xml| xml.text("rehearsal", text)),
        Mark::Dynamic(name) => {
            let known = !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase());
            if known {
                kind(xml, &|xml| {
                    xml.inside("dynamics", &[], |xml| xml.empty(name, &[]));
                });
            }
        }
        Mark::Wedge(start, number) => {
            let name = match start {
                Some(true) => "crescendo",
                Some(false) => "diminuendo",
                None => "stop",
            };
            let number = number.to_string();
            kind(xml, &|xml| {
                xml.empty("wedge", &[("type", name), ("number", &number)]);
            });
        }
        Mark::Pedal(down) => {
            let name = if *down { "start" } else { "stop" };
            kind(xml, &|xml| xml.empty("pedal", &[("type", name)]));
        }
        Mark::Octave(octaves, number) => {
            let sign = OctaveSign::from_octaves(*octaves);
            kind(xml, &|xml| io_musicxml::octave_shift(xml, sign, *number));
        }
        Mark::Tempo { text, quarters } => {
            if let Some(text) = text {
                if !text.words.is_empty() {
                    kind(xml, &|xml| xml.text("words", &text.words));
                }
                if let Some((unit, dot)) = text.unit {
                    kind(xml, &|xml| metronome(xml, unit, dot, *quarters));
                }
            }
            sound.push(("tempo", quarters.to_string()));
        }
        Mark::Swing(pair) => swing = Some(*pair),
        Mark::Segno(count) | Mark::Coda(count) => {
            let segno = matches!(placed.mark, Mark::Segno(_));
            let name = if segno { "segno" } else { "coda" };
            kind(xml, &|xml| (0..*count).for_each(|_| xml.empty(name, &[])));
        }
        Mark::Jump(text, name) => {
            kind(xml, &|xml| xml.text("words", text));
            sound.push((name, "yes".to_string()));
        }
        Mark::Chord(_) => {}
    }
    if offset > 0 {
        xml.text_with("offset", &[("sound", "yes")], offset);
    }
    xml.text("voice", voice);
    xml.text("staff", staff + 1);
    let sound: Vec<(&str, &str)> = sound.iter().map(|(n, v)| (*n, v.as_str())).collect();
    match swing {
        Some(pair) => xml.inside("sound", &[], |xml| {
            xml.inside("swing", &[], |xml| match pair {
                None => xml.empty("straight", &[]),
                Some((first, second, unit)) => {
                    xml.text("first", first);
                    xml.text("second", second);
                    xml.text("swing-type", unit);
                }
            });
        }),
        None if !sound.is_empty() => xml.empty("sound", &sound),
        None => {}
    }
    xml.end();
}

fn metronome(xml: &mut Xml, unit: &str, dot: bool, quarters: f64) {
    let lengths = [
        ("breve", 8.0),
        ("whole", 4.0),
        ("half", 2.0),
        ("quarter", 1.0),
        ("eighth", 0.5),
        ("16th", 0.25),
        ("32nd", 0.125),
    ];
    let length = lengths.iter().find(|(name, _)| *name == unit);
    let length = length.map_or(1.0, |(_, l)| *l) * if dot { 1.5 } else { 1.0 };
    xml.inside("metronome", &[], |xml| {
        xml.text("beat-unit", unit);
        if dot {
            xml.empty("beat-unit-dot", &[]);
        }
        let beats = (quarters / length * 100.0).round() / 100.0;
        xml.text("per-minute", beats);
    });
}

fn harmony(xml: &mut Xml, chord: &ChordName, offset: i64, staff: usize) {
    let shown = if chord.frame.is_some() { "yes" } else { "no" };
    xml.start("harmony", &[("print-frame", shown)]);
    let name = |xml: &mut Xml, of: &'static str, names: [&str; 2], tone: (char, i32)| {
        xml.inside(of, &[], |xml| {
            let [step, alter] = names;
            xml.text(step, tone.0);
            if tone.1 != 0 {
                xml.text(alter, tone.1);
            }
        });
    };
    match chord.root {
        Some(root) => name(xml, "root", ["root-step", "root-alter"], root),
        None => xml.inside("root", &[], |xml| {
            xml.text_with("root-step", &[("text", "")], "C");
        }),
    }
    xml.text_with("kind", &[("text", &chord.kind)], "other");
    if let Some(bass) = chord.bass {
        name(xml, "bass", ["bass-step", "bass-alter"], bass);
    }
    if let Some(frame) = &chord.frame {
        write_frame(xml, frame);
    }
    if offset > 0 {
        xml.text("offset", offset);
    }
    xml.text("staff", staff + 1);
    xml.end();
}

fn write_frame(xml: &mut Xml, frame: &Frame) {
    xml.start("frame", &[]);
    xml.text("frame-strings", frame.strings);
    xml.text("frame-frets", frame.frets);
    if frame.offset > 0 {
        xml.text("first-fret", frame.offset + 1);
    }
    for string in (1..=frame.strings).rev() {
        let dot = frame.dots.iter().find(|(s, _)| *s == string);
        let barre = frame
            .barres
            .iter()
            .find(|(from, to, _)| (*to..=*from).contains(&string));
        let open = frame.open.contains(&string).then_some(0);
        let fret = dot.map(|(_, f)| *f).or(barre.map(|b| b.2)).or(open);
        let Some(fret) = fret else { continue };
        xml.inside("frame-note", &[], |xml| {
            xml.text("string", string);
            xml.text("fret", fret);
            if let Some((from, to, held)) = barre
                && *held == fret
                && from != to
            {
                if string == *from {
                    xml.empty("barre", &[("type", "start")]);
                } else if string == *to {
                    xml.empty("barre", &[("type", "stop")]);
                }
            }
        });
    }
    xml.end();
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the measures of a part: the notes with their place in the measure, and the marks
//! around them. What belongs to the whole song goes into a [`Song`](crate::song::Song).

use std::collections::{BTreeMap, BTreeSet};

use model::{
    ChordDiagram, Clef, Duration, Dynamic, Golpe, Grace, Hairpin, ImportIssue, ImportReport,
    KeySignature, NoteValue, OctaveSign, Simile, Tuplet, articulation,
};
use timing::Rational;

use crate::marks::{self, Lines, Marks};
use crate::notes::TYPES;
use crate::similes::Running;
use crate::slurs::Slurs;
use crate::song::Song;
use crate::tuplets::{Brackets, merged};
use crate::xml::{Node, attribute, child, children, content, elements, number, text};
use crate::{Result, damaged, directions, harmony, octaves};

/// A measure longer than this many whole notes is a damaged file.
const MAX_MEASURE: i64 = 64;
/// Times with larger denominators than this don't come from note values.
const MAX_DENOMINATOR: i64 = 100_000_000;
/// The most staves of a part.
const MAX_STAVES: usize = 8;

/// What a note sounds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Sound {
    Pitch(i32),
    /// The `id` of the drum sound and where the note is written, in steps above C0.
    Drum {
        id: Option<String>,
        step: Option<i32>,
        cross: bool,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Heard {
    pub sound: Sound,
    pub tied: bool,
    pub marks: Marks,
    /// The `dynamics` of the note itself, in percent.
    pub percent: Option<f32>,
}

/// A rest, a note or a chord.
#[derive(Clone, Debug)]
pub(crate) struct Event {
    pub at: Rational,
    /// Its place in the file: grace notes are at the time of the note after them.
    pub order: usize,
    pub length: Rational,
    /// The note value as it is written.
    pub written: Option<Duration>,
    /// How exact `at` and `length` can be: one division.
    pub unit: Rational,
    pub grace: Option<Grace>,
    pub notes: Vec<Heard>,
    /// By the name of their line.
    pub lyrics: Vec<(String, String)>,
    /// A slur goes on from here to the next one.
    pub legato: bool,
    pub golpe: Option<Golpe>,
}

#[derive(Clone, Debug)]
pub(crate) enum MarkKind {
    Text(String),
    Dynamic(Dynamic),
    Accent,
    /// The start of a hairpin or its end, with its number.
    Wedge(Option<Hairpin>, String),
    /// The start of an octave sign or its end, with its number.
    Octave(Option<OctaveSign>, String),
    Chord {
        name: String,
        diagram: ChordDiagram,
        shown: bool,
    },
}

/// Something above or below the notes.
#[derive(Clone, Debug)]
pub(crate) struct Mark {
    pub at: Rational,
    pub order: usize,
    /// 0-based.
    pub staff: usize,
    pub voice: Option<String>,
    pub kind: MarkKind,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PartMeasure {
    /// By staff (0-based) and the name of the voice.
    pub voices: BTreeMap<(usize, String), Vec<Event>>,
    pub marks: Vec<Mark>,
    /// When the sustain pedal goes down (`true`) and comes up, in the order of the file.
    pub pedal: Vec<(Rational, bool)>,
    /// With the octaves that the notes sound above the written ones, by the clef alone.
    pub clefs: Vec<(Clef, i32)>,
    /// The octaves of the part's transposition.
    pub octaves: i32,
    pub key: KeySignature,
    /// The simile signs by staff; staves without any can be missing.
    pub similes: Vec<Option<Simile>>,
    /// The staves whose notes are slashes in it.
    pub slashes: BTreeSet<usize>,
}

/// The strings of a staff, lowest first.
#[derive(Clone, Debug, Default)]
pub(crate) struct Strings {
    pub tab: bool,
    pub lines: Option<usize>,
    pub tuning: BTreeMap<usize, u8>,
    pub capo: u8,
}

#[derive(Default)]
pub(crate) struct PartData {
    pub measures: Vec<PartMeasure>,
    pub strings: Vec<Strings>,
}

/// Where the reader is, and what goes on from measure to measure.
struct Reader<'s> {
    song: &'s mut Song,
    report: &'s mut ImportReport,
    data: PartData,
    divisions: i64,
    /// Semitones from the written to the sounding pitch.
    transpose: i32,
    /// The whole octaves of it that are given as such.
    octaves: i32,
    clefs: Vec<(Clef, i32)>,
    /// Clefs in the middle of a measure count from the next one on.
    next_clefs: Vec<Option<(Clef, i32)>>,
    key: KeySignature,
    lines: Lines,
    similes: Running,
    /// The staves whose notes are slashes from here on (`<slash>`).
    slashes: BTreeSet<usize>,
    slurs: Slurs,
    // In the measure:
    index: usize,
    cursor: Rational,
    /// The end of what is in it.
    end: Rational,
    /// The last note, for the ones above it: its staff and voice, its place, whether it is a
    /// grace note.
    last: Option<(Rational, bool)>,
    measure: PartMeasure,
    /// The open tuplets by staff and voice.
    brackets: BTreeMap<(usize, String), Brackets>,
}

/// The reading of one part: `measures` are its `<measure>` elements.
pub(crate) fn read(
    measures: &[Node],
    song: &mut Song,
    report: &mut ImportReport,
) -> Result<PartData> {
    let mut reader = Reader {
        song,
        report,
        data: PartData {
            measures: Vec::with_capacity(measures.len()),
            strings: vec![Strings::default()],
        },
        divisions: 1,
        transpose: 0,
        octaves: 0,
        clefs: vec![(Clef::Treble, 0)],
        next_clefs: Vec::new(),
        key: KeySignature::default(),
        lines: Lines::default(),
        similes: Running::default(),
        slashes: BTreeSet::new(),
        slurs: Slurs::default(),
        index: 0,
        cursor: Rational::ZERO,
        end: Rational::ZERO,
        last: None,
        measure: PartMeasure::default(),
        brackets: BTreeMap::new(),
    };
    for (index, &measure) in measures.iter().enumerate() {
        reader.measure(index, measure)?;
    }
    Ok(reader.data)
}

/// The key of the sounding pitches of an instrument that is written `transpose` semitones off.
fn sounding_key(fifths: i32, transpose: i32) -> i32 {
    if transpose.rem_euclid(12) == 0 {
        return fifths.clamp(-7, 7);
    }
    let shifted = (fifths + transpose * 7).rem_euclid(12);
    if shifted > 6 { shifted - 12 } else { shifted }
}

fn clef_of(clef: Node) -> Option<(Clef, i32)> {
    let line = number(clef, "line").unwrap_or(0);
    let octaves: i32 = number(clef, "clef-octave-change").unwrap_or(0);
    let clef = match text(clef, "sign") {
        "G" => Some(Clef::Treble),
        "F" => Some(Clef::Bass),
        "C" if line == 4 => Some(Clef::Tenor),
        "C" => Some(Clef::Alto),
        "percussion" => Some(Clef::Neutral),
        _ => None,
    };
    Some((clef?, octaves.clamp(-3, 3)))
}

fn semitones(step: &str) -> Option<i32> {
    let (_, semitones) = [
        ("C", 0),
        ("D", 2),
        ("E", 4),
        ("F", 5),
        ("G", 7),
        ("A", 9),
        ("B", 11),
    ]
    .into_iter()
    .find(|(name, _)| *name == step)?;
    Some(semitones)
}

/// The MIDI note of a step, its alteration and its octave.
fn midi(step: &str, alter: f32, octave: i32) -> Option<i32> {
    let alter = alter.clamp(-3.0, 3.0).round() as i32;
    Some(semitones(step)? + alter + 12 * (octave.clamp(-1, 10) + 1))
}

impl Reader<'_> {
    fn measure(&mut self, index: usize, node: Node) -> Result<()> {
        self.index = index;
        self.cursor = Rational::ZERO;
        self.end = Rational::ZERO;
        self.last = None;
        for (clef, next) in self.clefs.iter_mut().zip(self.next_clefs.drain(..)) {
            *clef = next.unwrap_or(*clef);
        }
        let implicit = node.attribute("implicit") == Some("yes");
        for element in elements(node) {
            match element.tag_name().name() {
                "note" => self.note(element)?,
                "backup" => {
                    let back = self.duration(element)?;
                    self.cursor = (self.cursor - back).max(Rational::ZERO);
                }
                "forward" => {
                    let forward = self.duration(element)?;
                    self.advance(forward)?;
                }
                "attributes" => self.attributes(element)?,
                "direction" => self.direction(element),
                "harmony" => self.harmony(element),
                "barline" => self.song.barline(index, element, self.report),
                "sound" => {
                    self.sound_changes(element);
                    let at = self.cursor;
                    self.damper(at, element);
                    self.song.sound(index, at, element);
                }
                _ => {}
            }
        }
        let mut measure = std::mem::take(&mut self.measure);
        measure.clefs.clone_from(&self.clefs);
        measure.octaves = self.octaves;
        measure.key = self.key;
        measure.similes = self.similes.signs(index, self.report);
        measure.slashes.clone_from(&self.slashes);
        self.data.measures.push(measure);
        self.song.length(index, self.end, implicit);
        Ok(())
    }

    fn unit(&self) -> Rational {
        Rational::new(1, self.divisions * 4)
    }

    fn duration(&self, node: Node) -> Result<Rational> {
        let units: f64 = number(node, "duration").unwrap_or(0.0);
        let most = (MAX_MEASURE * self.divisions * 4) as f64;
        if !(0.0..=most).contains(&units) {
            return Err(damaged("a note is too long"));
        }
        // Whole numbers, as the format wants them.
        Ok(Rational::new(units.round() as i64, self.divisions * 4))
    }

    fn advance(&mut self, by: Rational) -> Result<()> {
        let to = self.cursor + by;
        if to > Rational::integer(MAX_MEASURE) || to.den() > MAX_DENOMINATOR {
            return Err(damaged("a measure is too long"));
        }
        self.cursor = to;
        self.end = self.end.max(to);
        Ok(())
    }

    fn staff(&mut self, node: Node) -> usize {
        let staff = number::<usize>(node, "staff").unwrap_or(1);
        let staff = staff.clamp(1, MAX_STAVES);
        self.add_staves(staff);
        staff - 1
    }

    fn add_staves(&mut self, count: usize) {
        let count = count.min(MAX_STAVES);
        if self.data.strings.len() < count {
            self.data.strings.resize(count, Strings::default());
        }
        if self.clefs.len() < count {
            self.clefs.resize(count, (Clef::Treble, 0));
        }
    }

    fn sound_changes(&mut self, sound: Node) {
        if child(sound, "midi-instrument").is_some() || child(sound, "instrument-change").is_some()
        {
            self.report.add(ImportIssue::SoundChanges);
        }
    }

    /// The sustain pedal of a `<sound>`: yes, no or how far down it is in percent.
    fn damper(&mut self, at: Rational, sound: Node) {
        let down = match sound.attribute("damper-pedal") {
            None => return,
            Some("yes") => true,
            Some(value) => value
                .trim()
                .parse::<f32>()
                .is_ok_and(|percent| percent > 0.0),
        };
        self.measure.pedal.push((at, down));
    }

    /// A written pedal mark. A `continue` and the like say nothing new.
    fn pedal(&mut self, at: Rational, kind: &str) {
        match kind {
            "start" => self.measure.pedal.push((at, true)),
            "stop" => self.measure.pedal.push((at, false)),
            "change" => self.measure.pedal.extend([(at, false), (at, true)]),
            "sostenuto" => self.report.add(ImportIssue::Pedal),
            _ => {}
        }
    }

    // ---- Attributes -------------------------------------------------------------------------

    fn attributes(&mut self, node: Node) -> Result<()> {
        if let Some(divisions) = child(node, "divisions") {
            let value: f64 = content(divisions).parse().unwrap_or(0.0);
            if !(1.0..=1e6).contains(&value) {
                return Err(damaged("the divisions of a quarter note are out of range"));
            }
            self.divisions = value.round() as i64;
        }
        if let Some(staves) = number(node, "staves") {
            self.add_staves(staves);
        }
        if let Some(transpose) = child(node, "transpose") {
            let of = |name| number::<i32>(transpose, name).unwrap_or(0).clamp(-60, 60);
            self.octaves = of("octave-change").clamp(-5, 5);
            self.transpose = of("chromatic") + 12 * self.octaves;
            if self.transpose % 12 != 0 {
                self.report.add(ImportIssue::Transposition);
            }
        }
        if let Some(key) = child(node, "key") {
            match number::<i32>(key, "fifths") {
                Some(fifths) => {
                    self.key = KeySignature {
                        accidentals: sounding_key(fifths.clamp(-7, 7), self.transpose) as i8,
                        minor: matches!(text(key, "mode"), "minor" | "aeolian"),
                    };
                    // A key in the middle of a measure counts for the whole of it.
                    self.song.key(self.index, self.key, self.report);
                }
                None => self.report.add(ImportIssue::TrackKeys),
            }
        }
        for clef in children(node, "clef") {
            let staff = attribute::<usize>(clef, "number").unwrap_or(1);
            let staff = staff.clamp(1, MAX_STAVES);
            self.add_staves(staff);
            if let Some(strings) = self.data.strings.get_mut(staff - 1) {
                strings.tab |= matches!(text(clef, "sign"), "TAB");
            }
            let Some(found) = clef_of(clef) else { continue };
            if self.cursor.is_zero() {
                if let Some(clef) = self.clefs.get_mut(staff - 1) {
                    *clef = found;
                }
            } else {
                self.next_clefs.resize(self.clefs.len(), None);
                if let Some(clef) = self.next_clefs.get_mut(staff - 1) {
                    *clef = Some(found);
                }
            }
        }
        for details in children(node, "staff-details") {
            self.strings(details);
        }
        for style in children(node, "measure-style") {
            let starts = |node: Node| node.attribute("type") != Some("stop");
            for kind in elements(style) {
                match kind.tag_name().name() {
                    "measure-repeat" => {
                        let staff = attribute::<usize>(style, "number");
                        let staff = staff.map(|staff| staff.clamp(1, MAX_STAVES) - 1);
                        let count = self.clefs.len().max(staff.map_or(0, |staff| staff + 1));
                        self.similes.read(kind, staff, count, self.index);
                    }
                    "beat-repeat" if starts(kind) => self.report.add(ImportIssue::SimileMarks),
                    "slash" => {
                        let of = attribute::<usize>(style, "number");
                        for staff in 0..self.clefs.len() {
                            if of.is_some_and(|of| of != staff + 1) {
                                continue;
                            }
                            if starts(kind) {
                                self.slashes.insert(staff);
                            } else {
                                self.slashes.remove(&staff);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if let Some(time) = child(node, "time") {
            self.song.time(self.index, time);
        }
        Ok(())
    }

    fn strings(&mut self, details: Node) {
        let staff = attribute::<usize>(details, "number").unwrap_or(1);
        let staff = staff.clamp(1, MAX_STAVES);
        self.add_staves(staff);
        let Some(strings) = self.data.strings.get_mut(staff - 1) else {
            return;
        };
        if let Some(lines) = number::<usize>(details, "staff-lines") {
            strings.lines = Some(lines.clamp(1, 12));
        }
        for tuning in children(details, "staff-tuning") {
            let line = attribute::<usize>(tuning, "line").filter(|l| (1..=12).contains(l));
            let alter = number(tuning, "tuning-alter").unwrap_or(0.0);
            let octave = number(tuning, "tuning-octave").unwrap_or(4);
            let open = midi(text(tuning, "tuning-step"), alter, octave);
            if let (Some(line), Some(open)) = (line, open) {
                strings.tuning.insert(line, open.clamp(0, 127) as u8);
            }
        }
        if let Some(capo) = number::<u8>(details, "capo") {
            strings.capo = capo.min(24);
        }
    }

    // ---- Notes ------------------------------------------------------------------------------

    fn note(&mut self, node: Node) -> Result<()> {
        let staff = self.staff(node);
        // A cue is for reading along.
        if child(node, "cue").is_some() {
            let length = self.duration(node)?;
            return self.advance(length);
        }
        let grace = child(node, "grace").map(|grace| {
            if grace.attribute("slash") == Some("no") || grace.has_attribute("steal-time-following")
            {
                Grace::OnBeat
            } else {
                Grace::BeforeBeat
            }
        });
        let length = match grace {
            Some(_) => Rational::ZERO,
            None => self.duration(node)?,
        };
        let chord = child(node, "chord").is_some();
        let at = match self.last {
            Some((at, _)) if chord => at,
            _ => self.cursor,
        };
        if !chord {
            self.last = Some((at, grace.is_some()));
            self.advance(length)?;
        }
        if grace.is_none() {
            let signs = children(node, "notations").flat_map(|n| children(n, "fermata"));
            for sign in signs {
                self.song
                    .fermata(self.index, (at, at + length), content(sign));
            }
        }
        let key = (staff, text(node, "voice").to_string());
        let heard = self.heard(node, length.is_zero() && grace.is_none())?;
        let legato = self.slurs.read(node, &key, grace.is_some(), self.report);
        let golpe = marks::golpe(node);
        let lyrics = self.lyrics(node);
        // The other notes of a chord have what the first one has.
        let tuplet = if grace.is_some() || chord {
            merged(node)
        } else {
            self.brackets.entry(key.clone()).or_default().note(node)
        };
        let written = written(node, tuplet);
        let unit = self.unit();
        let events = self.measure.voices.entry(key).or_default();
        if chord
            && let Some(event) = events.last_mut()
            && event.at == at
            && event.grace.is_some() == grace.is_some()
        {
            event.notes.extend(heard);
            event.lyrics.extend(lyrics);
            event.legato = legato;
            event.golpe = event.golpe.or(golpe);
            return Ok(());
        }
        events.push(Event {
            at,
            order: node.id().get_usize(),
            length,
            written,
            unit,
            grace,
            notes: heard.into_iter().collect(),
            lyrics,
            legato,
            golpe,
        });
        Ok(())
    }

    /// The note, or nothing for a rest.
    fn heard(&mut self, node: Node, silent: bool) -> Result<Option<Heard>> {
        if child(node, "rest").is_some() || silent {
            return Ok(None);
        }
        let sound = if let Some(pitch) = child(node, "pitch") {
            let alter = number(pitch, "alter").unwrap_or(0.0);
            let octave = number(pitch, "octave").unwrap_or(4);
            let midi = midi(text(pitch, "step"), alter, octave)
                .ok_or_else(|| damaged("a note has no pitch"))?;
            if alter.fract() != 0.0 {
                self.report.add(ImportIssue::Pitches);
            }
            Sound::Pitch(midi + self.transpose)
        } else if let Some(unpitched) = child(node, "unpitched") {
            let step = semitones(text(unpitched, "display-step")).map(|s| (s * 7 + 6) / 12);
            let octave = number::<i32>(unpitched, "display-octave");
            Sound::Drum {
                id: child(node, "instrument")
                    .and_then(|i| i.attribute("id"))
                    .map(str::to_string),
                step: step.zip(octave).map(|(s, o)| s + 7 * o.clamp(0, 9)),
                cross: matches!(
                    text(node, "notehead"),
                    "x" | "cross" | "circle-x" | "diamond"
                ),
            }
        } else {
            return Ok(None);
        };
        let midi = match sound {
            Sound::Pitch(midi) => Some(midi),
            Sound::Drum { .. } => None,
        };
        let marks = marks::read(node, midi, self.key, &mut self.lines, self.report);
        Ok(Some(Heard {
            sound,
            tied: children(node, "tie").any(|t| t.attribute("type") == Some("stop")),
            marks,
            percent: attribute(node, "dynamics"),
        }))
    }

    fn lyrics(&mut self, node: Node) -> Vec<(String, String)> {
        let mut found = Vec::new();
        for lyric in children(node, "lyric") {
            let line = lyric.attribute("number").or(lyric.attribute("name"));
            let line = line.unwrap_or("1").to_string();
            let words: Vec<&str> = children(lyric, "text").map(content).collect();
            let mut text = words.join(" ").trim().to_string();
            let syllabic = children(lyric, "syllabic").last().map_or("single", content);
            if text.is_empty() {
                if child(lyric, "extend").is_none() {
                    continue;
                }
                text = "_".to_string();
            } else if matches!(syllabic, "begin" | "middle") {
                text.push('-');
            }
            found.push((line, text));
        }
        found
    }

    // ---- Directions -------------------------------------------------------------------------

    fn mark(&mut self, node: Node, at: Rational, kind: MarkKind) {
        let staff = self.staff(node);
        let voice = child(node, "voice").map(|v| content(v).to_string());
        self.measure.marks.push(Mark {
            at,
            order: node.id().get_usize(),
            staff,
            voice,
            kind,
        });
    }

    fn offset(&self, node: Node) -> Rational {
        let units = number::<f64>(node, "offset").unwrap_or(0.0).round();
        let most = (MAX_MEASURE * self.divisions * 4) as f64;
        let offset = Rational::new(units.clamp(-most, most) as i64, self.divisions * 4);
        (self.cursor + offset).max(Rational::ZERO)
    }

    fn direction(&mut self, node: Node) {
        let at = self.offset(node);
        if let Some(sound) = child(node, "sound") {
            self.sound_changes(sound);
            // Beside a written mark it says the same.
            let types = children(node, "direction-type");
            if !types.flat_map(elements).any(|e| e.has_tag_name("pedal")) {
                self.damper(at, sound);
            }
        }
        // What the song takes: tempo, sections, navigation marks.
        let rest = self.song.direction(self.index, at, node);
        for text in rest.texts {
            if text != crate::PALM_MUTE {
                self.mark(node, at, MarkKind::Text(text));
            }
        }
        for element in children(node, "direction-type").flat_map(elements) {
            match element.tag_name().name() {
                "dynamics" => {
                    for dynamic in elements(element) {
                        self.dynamic(node, at, dynamic.tag_name().name());
                    }
                }
                "wedge" => {
                    let kind = match element.attribute("type") {
                        Some("crescendo") => Some(Hairpin::Crescendo),
                        Some("diminuendo") => Some(Hairpin::Decrescendo),
                        Some("stop") => None,
                        _ => continue,
                    };
                    let number = element.attribute("number").unwrap_or("1").to_string();
                    self.mark(node, at, MarkKind::Wedge(kind, number));
                }
                "octave-shift" => match octaves::read(element) {
                    Some(sign) => {
                        let number = element.attribute("number").unwrap_or("1").to_string();
                        self.mark(node, at, MarkKind::Octave(sign, number));
                    }
                    None if element.attribute("type") == Some("continue") => {}
                    None => self.report.add(ImportIssue::OctaveMarks),
                },
                "pedal" => self.pedal(at, element.attribute("type").unwrap_or_default()),
                _ => {}
            }
        }
    }

    fn dynamic(&mut self, node: Node, at: Rational, name: &str) {
        let known = directions::DYNAMICS.iter().find(|(_, n)| *n == name);
        let kind = match (known, name) {
            (Some((dynamic, _)), _) => MarkKind::Dynamic(*dynamic),
            (_, "pppp" | "ppppp" | "pppppp") => MarkKind::Dynamic(Dynamic::PPP),
            (_, "ffff" | "fffff" | "ffffff") => MarkKind::Dynamic(Dynamic::FFF),
            (_, "fp" | "sf" | "sfz" | "sffz" | "fz" | "rf" | "rfz" | "sfp" | "sfpp" | "sfzp") => {
                MarkKind::Accent
            }
            _ => return,
        };
        self.mark(node, at, kind);
    }

    fn harmony(&mut self, node: Node) {
        let at = self.offset(node);
        if let Some((name, diagram, shown)) = harmony::read(node) {
            let kind = MarkKind::Chord {
                name,
                diagram,
                shown,
            };
            self.mark(node, at, kind);
        }
    }
}

/// The note value of a note in a tuplet, if it names one.
fn written(node: Node, tuplet: Option<Tuplet>) -> Option<Duration> {
    let name = text(node, "type");
    let value = match name {
        "maxima" => NoteValue::Long,
        "512th" | "1024th" => NoteValue::TwoHundredFiftySixth,
        _ => TYPES.iter().find(|(_, n)| *n == name)?.0,
    };
    Some(Duration {
        value,
        dots: children(node, "dot").count().min(3) as u8,
        tuplet,
    })
}

/// Marks a note as accented.
pub(crate) fn accent(event: &mut model::Beat) {
    for note in &mut event.notes {
        note.effects.accent_flags |= articulation::ACCENT;
    }
}

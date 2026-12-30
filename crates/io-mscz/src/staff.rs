// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The content of a staff: its measures with their voices, and what is written around the notes.

use io_musicxml::xml::{Node, attribute, child, children, content, elements, number, text};
use model::{ImportIssue, ImportReport, OctaveSign, Ratio};
use timing::Rational;

use crate::chord::{self, Curve, Event, Play, Tuplet, Value};
use crate::octaves::{self, Raised};
use crate::part::Player;
use crate::place::{Place, add, fraction};
use crate::text::{self, TempoText};
use crate::{Result, damaged};

pub(crate) const VOICES: usize = 4;
/// The most lines over the notes at a time.
const MAX_LINES: usize = 64;
/// Octave signs over a staff: every note looks at all of them.
const MAX_SIGNS: usize = 1000;
/// Notes that repeat signs may add to a song.
const MAX_REPEATED: usize = 200_000;

/// What stands at a time of a measure besides the notes.
#[derive(Clone, Debug)]
pub(crate) enum Mark {
    Words(String),
    Rehearsal(String),
    Dynamic(String),
    /// Louder, softer, or the end of one of them; with a number that both ends have.
    Wedge(Option<bool>, usize),
    /// The sustain pedal goes down, or comes up.
    Pedal(bool),
    /// An octave sign or, with 0 octaves, its end.
    Octave(i32, usize),
    Tempo {
        text: Shown,
        quarters: f64,
    },
    Chord(ChordName),
    /// The two parts of a pair, and the value of one of them.
    Swing(Option<(u32, u32, &'static str)>),
    Segno(usize),
    Coda(usize),
    /// The words, and the attribute of `<sound>` that says so.
    Jump(&'static str, &'static str),
}

/// The words of a tempo mark and its unit; `None`: it isn't shown.
pub(crate) type Shown = Option<TempoText>;

#[derive(Clone, Debug, Default)]
pub(crate) struct ChordName {
    /// The step and its alteration.
    pub root: Option<(char, i32)>,
    pub kind: String,
    pub bass: Option<(char, i32)>,
    pub frame: Option<Frame>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Frame {
    pub strings: u8,
    /// Frets before the first one shown.
    pub offset: u8,
    pub frets: u8,
    /// String (1 is the highest), fret as the neck counts it.
    pub dots: Vec<(u8, u8)>,
    pub open: Vec<u8>,
    /// First and last string and the fret.
    pub barres: Vec<(u8, u8, u8)>,
}

#[derive(Clone, Debug)]
pub(crate) struct Placed {
    pub at: Rational,
    pub voice: usize,
    pub mark: Mark,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Measure {
    pub voices: [Vec<Event>; VOICES],
    pub marks: Vec<Placed>,
    /// Where it changes, and to what.
    pub clefs: Vec<(Rational, String)>,
    /// It has a simile sign, for one measure or two.
    pub simile: Option<usize>,
}

/// What the song has of a measure; the first staff says it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bar {
    pub length: Rational,
    /// Shorter or longer than its time signature.
    pub irregular: bool,
    pub time: Option<(u32, u32)>,
    pub repeat_start: bool,
    pub repeat_end: Option<u32>,
    pub endings: Option<String>,
    pub double: bool,
}

/// The `<Measure>`s of a staff that are bars of the song. MuseScore also writes the measure
/// that stands for several rests.
pub(crate) fn measures<'a>(staff: Node<'a>) -> impl Iterator<Item = Node<'a>> {
    children(staff, "Measure").filter(|m| child(*m, "multiMeasureRest").is_none())
}

fn voices<'a>(measure: Node<'a>) -> impl Iterator<Item = Node<'a>> {
    children(measure, "voice")
}

/// The bars, as the first staff has them.
pub(crate) fn bars(staff: Node) -> Result<Vec<Bar>> {
    let mut time = Rational::ONE;
    let mut bars = Vec::new();
    for measure in measures(staff) {
        let sign = voices(measure).find_map(|v| child(v, "TimeSig"));
        let sign = sign.and_then(|sign| {
            let (n, d) = (number::<u32>(sign, "sigN")?, number::<u32>(sign, "sigD")?);
            ((1..=64).contains(&n) && d.is_power_of_two() && d <= 128).then_some((n, d))
        });
        if let Some((n, d)) = sign {
            time = Rational::new(n.into(), d.into());
        }
        let own = measure.attribute("len").and_then(fraction);
        let own = own.filter(|length| *length > Rational::ZERO);
        let mut bar = Bar {
            length: own.unwrap_or(time),
            irregular: own.is_some_and(|own| own != time),
            time: sign,
            repeat_start: child(measure, "startRepeat").is_some(),
            repeat_end: child(measure, "endRepeat")
                .map(|count| content(count).parse().unwrap_or(2)),
            endings: None,
            double: false,
        };
        {
            let inside = || voices(measure).flat_map(elements);
            bar.double = inside().any(|e| {
                e.has_tag_name("BarLine") && matches!(text(e, "subtype"), "double" | "light-light")
            });
            bar.endings = inside().find_map(|e| {
                let volta = child(e, "Volta").filter(|_| child(e, "next").is_some())?;
                Some(text(volta, "endings").to_string())
            });
        }
        bars.push(bar);
    }
    if bars.is_empty() {
        return Err(damaged("it has no measures"));
    }
    Ok(bars)
}

/// MuseScore's line doesn't say how the fingers follow each other: the simplest pattern, as from
/// Guitar Pro 4 and 5.
const RASGUEADO: &str = "rasgueado ii_1";

/// A line above the staff that changes how the notes under it are played.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Line {
    PalmMute,
    LetRing,
    Vibrato(Option<&'static str>),
    Rasgueado,
    PickScrape,
    Harmonic(&'static str),
    Trill,
    Slur,
}

struct Open {
    line: Line,
    voice: usize,
    until: Place,
}

struct Reader<'a> {
    player: &'a Player,
    report: &'a mut ImportReport,
    lengths: &'a [Rational],
    old: bool,
    lines: Vec<Open>,
    /// Ends of hairpins that lie ahead.
    ends: Vec<(Place, Placed)>,
    wedges: usize,
    /// The octave signs of the staff, and those of the staff it shows as tab.
    raised: Vec<Raised>,
    linked: &'a [Raised],
    measures: Vec<Measure>,
    /// The notes of this measure are slashes.
    slashes: bool,
    /// Which measures repeat others, and which.
    repeats: Vec<(usize, usize)>,
}

/// Reads the staff; `lengths` are those of the song's bars.
pub(crate) fn read(
    staff: Node,
    player: &Player,
    lengths: &[Rational],
    (old, linked): (bool, &[Raised]),
    report: &mut ImportReport,
) -> Result<(Vec<Measure>, Vec<Raised>)> {
    let mut reader = Reader {
        player,
        report,
        lengths,
        old,
        lines: Vec::new(),
        ends: Vec::new(),
        wedges: 0,
        slashes: false,
        raised: Vec::new(),
        linked,
        measures: Vec::new(),
        repeats: Vec::new(),
    };
    for (index, node) in measures(staff).take(lengths.len()).enumerate() {
        reader.measure(index, node)?;
    }
    reader.place_ends();
    reader.repeat()?;
    let (mut measures, raised) = (reader.measures, reader.raised);
    crate::bends::apply(&mut measures);
    hammers(&mut measures, report);
    Ok((measures, raised))
}

/// Tuplets inside one another as one, if it changes anything and its numbers aren't too large.
fn product(tuplets: &[Tuplet]) -> Option<model::Tuplet> {
    // Two in one another are the most that is music.
    let of = |number: fn(&Tuplet) -> u8| {
        let all = tuplets.iter().map(|t| u32::from(number(t)));
        all.fold(1u32, |all, n| (all * n).min(1 << 16))
    };
    let (actual, normal) = (of(|t| t.0), of(|t| t.1));
    let small = |n: i64| u8::try_from(n).ok().filter(|n| *n <= 64);
    let ratio = Rational::new(actual.into(), normal.into());
    let whole = small(actual.into()).zip(small(normal.into()));
    let (actual, normal) = whole.or_else(|| small(ratio.num()).zip(small(ratio.den())))?;
    (actual != normal).then_some(model::Tuplet::new(actual, normal))
}

impl Reader<'_> {
    fn measure(&mut self, index: usize, node: Node) -> Result<()> {
        self.measures.push(Measure::default());
        self.slashes = child(node, "slashStyle").is_some_and(|s| content(s) == "1");
        for element in elements(node) {
            match element.tag_name().name() {
                "Marker" => self.marker(index, element),
                "Jump" => self.jump(index, element),
                _ => {}
            }
        }
        for (voice, content) in voices(node).take(VOICES).enumerate() {
            self.voice(index, voice, content)?;
        }
        let here = Place {
            measure: index + 1,
            at: Rational::ZERO,
        };
        self.lines.retain(|open| open.until > here);
        Ok(())
    }

    fn mark(&mut self, place: Place, voice: usize, mark: Mark) {
        if let Some(measure) = self.measures.get_mut(place.measure) {
            let at = place.at;
            measure.marks.push(Placed { at, voice, mark });
        }
    }

    fn open(&mut self, line: Line, voice: usize, until: Place) {
        if self.lines.len() < MAX_LINES {
            self.lines.push(Open { line, voice, until });
        }
    }

    fn end_of(&self, index: usize) -> Place {
        Place {
            measure: index,
            at: self.lengths.get(index).copied().unwrap_or(Rational::ONE),
        }
    }

    fn marker(&mut self, index: usize, node: Node) {
        let start = Place {
            measure: index,
            at: Rational::ZERO,
        };
        let double = text::of(node).to_lowercase().contains("dopp")
            || text::of(node).to_lowercase().contains("double");
        match text(node, "label") {
            "segno" => self.mark(start, 0, Mark::Segno(1)),
            "varsegno" => self.mark(start, 0, Mark::Segno(2)),
            "codab" => self.mark(start, 0, Mark::Coda(1)),
            "varcoda" => self.mark(start, 0, Mark::Coda(2)),
            "fine" => self.mark(self.end_of(index), 0, Mark::Jump("Fine", "fine")),
            "coda" if double => {
                let mark = Mark::Jump("To Double Coda", "tocoda");
                self.mark(self.end_of(index), 0, mark);
            }
            "coda" => self.mark(self.end_of(index), 0, Mark::Jump("To Coda", "tocoda")),
            _ => self.report.add(ImportIssue::NavigationMarks),
        }
    }

    fn jump(&mut self, index: usize, node: Node) {
        let from = match text(node, "jumpTo") {
            "start" => 0,
            "segno" => 1,
            "varsegno" => 2,
            _ => return self.report.add(ImportIssue::NavigationMarks),
        };
        let until = match (text(node, "playUntil"), text(node, "continueAt")) {
            ("end" | "", _) => 0,
            ("fine", _) => 1,
            ("coda", "varcoda") | ("varcoda", _) => 3,
            ("coda", _) => 2,
            _ => return self.report.add(ImportIssue::NavigationMarks),
        };
        let names = [
            [
                "D.C.",
                "D.C. al Fine",
                "D.C. al Coda",
                "D.C. al Double Coda",
            ],
            [
                "D.S.",
                "D.S. al Fine",
                "D.S. al Coda",
                "D.S. al Double Coda",
            ],
            [
                "D.S.S.",
                "D.S.S. al Fine",
                "D.S.S. al Coda",
                "D.S.S. al Double Coda",
            ],
        ];
        let name = names
            .get(from)
            .and_then(|n: &[&'static str; 4]| n.get(until));
        let sound = if from == 0 { "dacapo" } else { "dalsegno" };
        if let Some(name) = name {
            self.mark(self.end_of(index), 0, Mark::Jump(name, sound));
        }
    }

    /// The elements of a voice, one after the other; `<location>` jumps.
    fn voice(&mut self, index: usize, voice: usize, node: Node) -> Result<()> {
        let mut at = Rational::ZERO;
        let mut tuplets: Vec<Tuplet> = Vec::new();
        let mut whammy: Curve = Vec::new();
        // Grace notes after their main note are written before it.
        let mut after: Vec<Event> = Vec::new();
        // It stands before what it is over.
        let mut fermata = None;
        for element in elements(node) {
            let place = Place { measure: index, at };
            match element.tag_name().name() {
                "location" => {
                    let by = fraction(text(element, "fractions")).unwrap_or(Rational::ZERO);
                    at = add(at, by)?.max(Rational::ZERO);
                }
                "Tuplet" => tuplets.push(self.tuplet(element)),
                "endTuplet" => {
                    tuplets.pop();
                }
                "Chord" => {
                    let grace = chord::grace(element);
                    let mut event = self.chord(place, voice, element, &tuplets)?;
                    if let Some((_, true)) = grace {
                        after.push(event);
                        continue;
                    }
                    if grace.is_none() {
                        event.play.whammy = std::mem::take(&mut whammy);
                        event.play.fermata = fermata.take().or(event.play.fermata);
                        at = add(at, event.length)?;
                    }
                    self.push(index, voice, event);
                    if grace.is_none() {
                        for mut event in after.drain(..) {
                            event.at = at;
                            self.push(index, voice, event);
                        }
                    }
                }
                "Rest" => {
                    let mut event = self.rest(place, element, &tuplets)?;
                    event.play.fermata = fermata.take();
                    at = add(at, event.length)?;
                    self.push(index, voice, event);
                }
                "MeasureRepeat" | "RepeatMeasure" => {
                    let count = number::<usize>(element, "subtype").unwrap_or(1);
                    self.repeats.push((index, count.clamp(1, 4)));
                }
                "Fermata" => fermata = Some(chord::fermata(text(element, "subtype"))),
                "TremoloBar" => whammy = chord::curve(element),
                "Clef" => {
                    let kind = text(element, "concertClefType").to_string();
                    if let Some(measure) = self.measures.get_mut(index) {
                        measure.clefs.push((at, kind));
                    }
                }
                "Spanner" => self.spanner(place, voice, element),
                _ => self.around(place, voice, element),
            }
        }
        // One over the bar line.
        if fermata.is_some() {
            self.report.add(ImportIssue::Fermatas);
        }
        Ok(())
    }

    fn push(&mut self, index: usize, voice: usize, event: Event) {
        let measure = self.measures.get_mut(index);
        if let Some(events) = measure.and_then(|m| m.voices.get_mut(voice)) {
            events.push(event);
        }
    }

    fn tuplet(&mut self, node: Node) -> Tuplet {
        let of = |name| number::<u8>(node, name).filter(|n| (1..=64).contains(n));
        if let Some(numbers) = of("actualNotes").zip(of("normalNotes")) {
            return numbers;
        }
        self.report.add(ImportIssue::Rhythm);
        (1, 1)
    }

    /// The length of a note value in its tuplets, and the tuplets: the outermost one and
    /// what is inside it as one.
    fn length(
        &mut self,
        length: Rational,
        tuplets: &[Tuplet],
    ) -> Result<(Rational, Option<model::Tuplet>)> {
        let mut out = length;
        for &(a, n) in tuplets {
            out = add(out * Rational::new(n.into(), a.into()), Rational::ZERO)?;
        }
        let real: Vec<Tuplet> = tuplets.iter().copied().filter(|(a, n)| a != n).collect();
        let nested = match real.split_first() {
            Some((&(a, n), inside)) if !inside.is_empty() => {
                product(inside).map(|own| own.inside(Ratio::new(a, n)))
            }
            _ => None,
        };
        let tuplet = nested.or_else(|| product(&real));
        if tuplet.is_none() && out != length {
            self.report.add(ImportIssue::Rhythm);
        }
        Ok((out, tuplet))
    }

    fn rest(&mut self, place: Place, node: Node, tuplets: &[Tuplet]) -> Result<Event> {
        let value = Value::read(node);
        let (length, tuplet) = match value {
            Some(value) => self.length(value.length, tuplets)?,
            None => {
                let bar = self.lengths.get(place.measure).copied();
                let whole = fraction(text(node, "duration")).or(bar);
                (whole.unwrap_or(Rational::ONE).max(Rational::ZERO), None)
            }
        };
        Ok(Event {
            at: place.at,
            length,
            value,
            tuplet,
            grace: None,
            notes: Vec::new(),
            lyrics: chord::lyrics(node),
            play: Play::default(),
        })
    }

    fn chord(
        &mut self,
        place: Place,
        voice: usize,
        node: Node,
        tuplets: &[Tuplet],
    ) -> Result<Event> {
        let mut event = self.rest(place, node, tuplets)?;
        event.grace = chord::grace(node).map(|(grace, _)| grace);
        if event.grace.is_some() {
            event.length = Rational::ZERO;
            event.tuplet = None;
        }
        let raised = octaves::raised(&self.raised, self.linked, place);
        event.notes = chord::notes(node, self.player, (self.old, raised), self.report);
        for note in &mut event.notes {
            note.slash |= self.slashes;
        }
        event.play = chord::play(node, self.report);
        for spanner in children(node, "Spanner") {
            if let Some(("Slur", to)) = chord::starting(spanner) {
                let until = to.from(place, self.lengths);
                if event.grace.is_some() || until > place {
                    self.open(Line::Slur, voice, until);
                }
                event.play.slurred = true;
            }
        }
        let play = &mut event.play;
        let mut harmonic = None;
        for open in self
            .lines
            .iter()
            .filter(|o| o.voice == voice && place < o.until)
        {
            match open.line {
                Line::PalmMute => play.palm_mute = true,
                Line::LetRing => play.let_ring = true,
                Line::Vibrato(kind) => {
                    play.vibrato = event.grace.is_none().then_some(kind);
                }
                Line::Rasgueado => play.other.push(RASGUEADO),
                Line::PickScrape => play.scrape = true,
                Line::Harmonic(kind) => harmonic = Some(kind),
                Line::Trill => play.trill = true,
                Line::Slur => play.slurred = true,
            }
        }
        if let Some(kind) = harmonic {
            chord::name_harmonics(&mut event.notes, kind, self.player);
        }
        // A trill is one: only its first note has it.
        self.lines
            .retain(|o| o.voice != voice || o.line != Line::Trill);
        Ok(event)
    }

    /// Lines that start here. Their ends are found by how long they are.
    fn spanner(&mut self, place: Place, voice: usize, node: Node) {
        let Some((kind, to)) = chord::starting(node) else {
            return;
        };
        let until = to.from(place, self.lengths);
        let drums = self.player.drums;
        let mut open = |line| self.open(line, voice, until);
        match kind {
            "PalmMute" => open(Line::PalmMute),
            "LetRing" => open(Line::LetRing),
            "Vibrato" => {
                let kind = child(node, "Vibrato").map_or("", |v| text(v, "subtype"));
                open(Line::Vibrato(chord::vibrato(kind)));
            }
            "HarmonicMark" => {
                let line = child(node, "HarmonicMark");
                let words = line.and_then(|l| child(l, "beginText"));
                let words = words.map(text::plain).unwrap_or_default();
                open(Line::Harmonic(chord::harmonic_kind(&words)));
            }
            "WhammyBar" => self.report.add(ImportIssue::TremoloBar),
            "Trill" => {
                let kind = child(node, "Trill").map_or("", |t| text(t, "subtype"));
                if matches!(kind, "" | "trill") {
                    open(Line::Trill);
                } else {
                    self.report.add(ImportIssue::Ornaments);
                }
            }
            "HairPin" => {
                let line = child(node, "HairPin");
                let kind: u8 = line.and_then(|l| number(l, "subtype")).unwrap_or(0);
                self.line_mark((place, until), voice, |number, starts| {
                    Mark::Wedge(starts.then_some(kind.is_multiple_of(2)), number)
                });
            }
            "GradualTempoChange" => self.report.add(ImportIssue::Tempo),
            "Ottava" if drums => {}
            "Ottava" => {
                let octaves = octaves::octaves(node);
                if OctaveSign::from_octaves(octaves).is_none() {
                    self.report.add(ImportIssue::OctaveMarks);
                }
                if octaves != 0 && self.raised.len() < MAX_SIGNS {
                    self.raised.push(Raised {
                        from: place,
                        until,
                        octaves,
                    });
                    self.line_mark((place, until), voice, |number, starts| {
                        Mark::Octave(if starts { octaves } else { 0 }, number)
                    });
                }
            }
            "Pedal" => self.line_mark((place, until), voice, |_, starts| Mark::Pedal(starts)),
            "Rasgueado" => open(Line::Rasgueado),
            "PickScrape" => open(Line::PickScrape),
            "TextLine" => {
                let line = child(node, "TextLine").and_then(|l| child(l, "beginText"));
                let words = line.map(text::plain).unwrap_or_default();
                if !words.is_empty() {
                    self.mark(place, voice, Mark::Words(words));
                }
            }
            _ => {}
        }
    }

    /// The two ends of a line under or over the staff, with a number of their own.
    fn line_mark(
        &mut self,
        (from, until): (Place, Place),
        voice: usize,
        mark: impl Fn(usize, bool) -> Mark,
    ) {
        self.wedges += 1;
        let number = self.wedges;
        self.mark(from, voice, mark(number, true));
        let mut end = until;
        if end.at.is_zero() && end.measure > from.measure {
            // At the end of the measure before.
            end = self.end_of(end.measure - 1);
        }
        let (at, mark) = (end.at, mark(number, false));
        self.ends.push((end, Placed { at, voice, mark }));
    }

    fn place_ends(&mut self) {
        for (place, end) in std::mem::take(&mut self.ends) {
            if let Some(measure) = self.measures.get_mut(place.measure) {
                // A pedal comes up before it goes down at the same time.
                let first = matches!(end.mark, Mark::Pedal(_));
                let index = if first { 0 } else { measure.marks.len() };
                measure.marks.insert(index, end);
            }
        }
    }

    /// Texts, dynamics, tempo and chord names.
    fn around(&mut self, place: Place, voice: usize, node: Node) {
        let mark = match node.tag_name().name() {
            "Dynamic" => Mark::Dynamic(text(node, "subtype").to_string()),
            "RehearsalMark" => Mark::Rehearsal(text::of(node)),
            "Harmony" => match harmony(node) {
                Some(chord) => Mark::Chord(chord),
                None => return,
            },
            "FretDiagram" => {
                let mut chord = child(node, "Harmony").and_then(harmony).unwrap_or_default();
                chord.frame = Some(frame(node));
                Mark::Chord(chord)
            }
            "Tempo" => {
                let Some(beats) = number::<f64>(node, "tempo").filter(|t| t.is_finite()) else {
                    return;
                };
                let hidden = text(node, "visible") == "0";
                Mark::Tempo {
                    text: (!hidden).then(|| text::tempo(node)),
                    quarters: (beats * 60_000.0).round() / 1000.0,
                }
            }
            "StaffText" | "SystemText" | "Expression" | "PlayTechAnnotation" | "Capo"
            | "StringTunings" => {
                if let Some(swing) = child(node, "swing") {
                    self.swing(place, swing);
                }
                let words = text::of(node);
                // MuseScore writes these over the slurs of a Guitar Pro file.
                if self.player.plucked && matches!(words.as_str(), "H" | "P") {
                    return;
                }
                Mark::Words(words)
            }
            "InstrumentChange" => {
                self.report.add(ImportIssue::SoundChanges);
                Mark::Words(text::of(node))
            }
            _ => return,
        };
        self.mark(place, voice, mark);
    }

    fn swing(&mut self, place: Place, node: Node) {
        let unit = match node.attribute("unit") {
            Some("eighth") => "eighth",
            Some("16th") => "16th",
            _ => return self.mark(place, 0, Mark::Swing(None)),
        };
        let ratio = attribute::<u32>(node, "ratio").unwrap_or(60).clamp(50, 90);
        let pair = match ratio {
            50 => return self.mark(place, 0, Mark::Swing(None)),
            66 | 67 => (2, 1, unit),
            other => (other, 100 - other, unit),
        };
        self.mark(place, 0, Mark::Swing(Some(pair)));
    }

    /// Measures that only say "the same again": a sign for one or two stays a sign, the others
    /// are filled.
    fn repeat(&mut self) -> Result<()> {
        let mut added = 0;
        let mut done = 0;
        for (index, count) in std::mem::take(&mut self.repeats) {
            // A sign for several measures stands in one of them; the others are empty.
            let group = index - index % count.max(1);
            let start = match count {
                1 => index,
                _ => self.group_start(index, count).unwrap_or(group),
            };
            let sign = (count <= 2 && start >= done).then_some(count);
            if sign.is_none() {
                self.report.add(ImportIssue::SimileMarks);
            }
            for index in start.max(done)..start.saturating_add(count) {
                if let Some(measure) = self.measures.get_mut(index) {
                    measure.simile = sign;
                }
                let Some(from) = index.checked_sub(count) else {
                    continue;
                };
                let Some(voices) = self.measures.get(from).map(|m| m.voices.clone()) else {
                    continue;
                };
                added += voices
                    .iter()
                    .flatten()
                    .map(|e| e.notes.len() + 1)
                    .sum::<usize>();
                if added > MAX_REPEATED {
                    return Err(damaged("it repeats too many measures"));
                }
                if let Some(measure) = self.measures.get_mut(index) {
                    measure.voices = voices;
                }
                done = index + 1;
            }
        }
        // Until here they had the notes for the ones that repeat them.
        for measure in self.measures.iter_mut().filter(|m| m.simile.is_some()) {
            measure.voices = Default::default();
        }
        Ok(())
    }

    /// The first of the measures without notes around this one.
    fn group_start(&self, index: usize, count: usize) -> Option<usize> {
        let silent = |index: usize| {
            let measure = self.measures.get(index);
            measure.is_some_and(|m| m.voices.iter().flatten().all(|e| e.notes.is_empty()))
        };
        let first = index.saturating_sub(count - 1);
        (first..=index).find(|&start| (start..start + count).all(silent))
    }
}

/// Under a slur, a note on the string of the one before is not played again: a hammer-on or a
/// pull-off. A slur between other notes means that they are played legato.
fn hammers(measures: &mut [Measure], report: &mut ImportReport) {
    for voice in 0..VOICES {
        let mut last: Option<(usize, usize)> = None;
        for index in 0..measures.len() {
            let count = |measures: &[Measure]| {
                let measure = measures.get(index);
                measure
                    .and_then(|m| m.voices.get(voice))
                    .map_or(0, Vec::len)
            };
            for event in 0..count(measures) {
                let now = strings(measures, (index, event), voice);
                let before = last.replace((index, event));
                let Some((m, e)) = before else { continue };
                let slurred = measures.get_mut(m).and_then(|m| m.voices.get_mut(voice));
                let Some(slurred) = slurred.and_then(|v| v.get_mut(e)) else {
                    continue;
                };
                if !slurred.play.slurred {
                    continue;
                }
                let mut joined = false;
                for note in &mut slurred.notes {
                    joined |= note.slide.is_some();
                    let Some((string, fret)) = note.place else {
                        continue;
                    };
                    let next = now.iter().find(|(place, _)| place.0 == string);
                    if let Some(((_, to), tied)) = next {
                        joined = true;
                        note.hammer = note.slide.is_none() && *to != fret && !tied;
                    }
                }
                if joined {
                    continue;
                }
                if slurred.grace.is_some() {
                    report.add(ImportIssue::Slurs);
                    continue;
                }
                slurred.play.legato = true;
                let next = measures
                    .get_mut(index)
                    .and_then(|m| m.voices.get_mut(voice));
                if let Some(next) = next.and_then(|v| v.get_mut(event)) {
                    next.play.slur_stops = true;
                }
            }
        }
    }
}

/// The places of the notes of an event, and which of them are tied.
fn strings(
    measures: &[Measure],
    (index, event): (usize, usize),
    voice: usize,
) -> Vec<((u8, u8), bool)> {
    let events = measures.get(index).and_then(|m| m.voices.get(voice));
    let notes = events.and_then(|v| v.get(event)).map(|e| &e.notes);
    let places = notes
        .into_iter()
        .flatten()
        .map(|n| Some((n.place?, n.tied)));
    places.flatten().collect()
}

/// A note name by its place in the circle of fifths: 14 is C.
fn tonal(tpc: i32) -> Option<(char, i32)> {
    let steps = ['F', 'C', 'G', 'D', 'A', 'E', 'B'];
    let index = tpc.checked_add(1).filter(|i| (0..35).contains(i))?;
    let step = steps.get(usize::try_from(index % 7).ok()?)?;
    Some((*step, index / 7 - 2))
}

fn harmony(node: Node) -> Option<ChordName> {
    // 4.6 has the chord one element deeper.
    let inside = child(node, "harmonyInfo").unwrap_or(node);
    let name = |of| number::<i32>(inside, of).and_then(tonal);
    let chord = ChordName {
        root: name("root"),
        kind: text(inside, "name").to_string(),
        bass: name("base").or_else(|| name("bass")),
        frame: None,
    };
    (chord.root.is_some() || !chord.kind.is_empty()).then_some(chord)
}

fn frame(node: Node) -> Frame {
    let strings = number::<u8>(node, "strings").unwrap_or(6).clamp(1, 12);
    let offset = number::<u8>(node, "fretOffset").unwrap_or(0).min(24);
    let mut out = Frame {
        strings,
        offset,
        frets: number::<u8>(node, "frets").unwrap_or(4).clamp(1, 12),
        ..Frame::default()
    };
    let diagram = child(node, "fretDiagram").unwrap_or(node);
    // 0 is the lowest string.
    let from_top = |number: u8| strings.checked_sub(number).filter(|s| *s > 0);
    let at = |fret: u8| fret.checked_add(offset).filter(|f| (1..=36).contains(f));
    for string in children(diagram, "string").take(12) {
        let Some(place) = attribute::<u8>(string, "no").and_then(from_top) else {
            continue;
        };
        if text(string, "marker") == "circle" {
            out.open.push(place);
        }
        for dot in children(string, "dot").take(1) {
            if let Some(fret) = attribute::<u8>(dot, "fret").and_then(at) {
                out.dots.push((place, fret));
            }
        }
    }
    for barre in children(diagram, "barre").take(12) {
        let start = attribute::<u8>(barre, "start").and_then(from_top);
        // -1: up to the highest string.
        let end = attribute::<u8>(barre, "end")
            .and_then(from_top)
            .unwrap_or(1);
        let fret = content(barre).parse::<u8>().ok().and_then(at);
        if let (Some(start), Some(fret)) = (start, fret) {
            out.barres.push((start, end.min(start), fret));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_names() {
        assert_eq!(tonal(14), Some(('C', 0)));
        assert_eq!(tonal(13), Some(('F', 0)));
        assert_eq!(tonal(12), Some(('B', -1)));
        assert_eq!(tonal(20), Some(('F', 1)));
        assert_eq!(tonal(-1), Some(('F', -2)));
        assert_eq!(tonal(-2), None);
        assert_eq!(tonal(34), None);
    }
}

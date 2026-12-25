// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What all parts of a file share: the measures with their time and key, repeats, jumps,
//! sections, tempo and swing. Programs write it into one part or into all of them.

use std::collections::BTreeMap;

use model::{
    DirectionJump, DirectionTarget, Fermata, FermataKind, Groove, IdGen, ImportIssue, ImportReport,
    KeySignature, MasterBar, NoteValue, Section, SwingGrid, TempoChange, TripletFeel, one_line,
};
use timing::{Rational, TimeSignature};

use crate::directions::{FEELS, JUMPS};
use crate::notes::TYPES;
use crate::xml::{Node, attribute, child, children, content, elements, number, text};

#[derive(Clone, Debug, PartialEq)]
struct Tempo {
    at: Rational,
    quarters: f64,
    beats: f64,
    unit: Rational,
    text: String,
    /// It is written, not only heard.
    written: bool,
}

#[derive(Clone, Debug)]
struct Measure {
    time: Option<TimeSignature>,
    free: Option<bool>,
    key: Option<KeySignature>,
    repeat_start: bool,
    repeat_end: Option<u32>,
    endings: u32,
    targets: Vec<DirectionTarget>,
    jumps: Vec<DirectionJump>,
    double_bar: bool,
    tempos: Vec<Tempo>,
    section: Option<(String, String)>,
    swing: Option<Swing>,
    /// By where they are: what kind, and where the first note under one of them ends.
    fermatas: BTreeMap<Rational, (FermataKind, Rational)>,
    /// How long the longest part of it is.
    length: Rational,
    /// It isn't counted: a pickup, or a part of a measure.
    implicit: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Swing {
    grid: SwingGrid,
    /// `None`: straight.
    pair: Option<(i64, i64)>,
}

#[derive(Default)]
pub(crate) struct Song {
    measures: Vec<Measure>,
    /// Taktloft wrote the file: a jump always says so, and other texts only look like one.
    ours: bool,
}

/// What the song didn't take of a direction.
#[derive(Default)]
pub(crate) struct Rest {
    pub texts: Vec<String>,
}

/// The song's bars.
pub(crate) struct Bars {
    pub master: Vec<MasterBar>,
    pub tempo: Vec<TempoChange>,
    pub sections: Vec<Section>,
    pub lengths: Vec<Rational>,
}

impl Default for Measure {
    fn default() -> Measure {
        Measure {
            time: None,
            free: None,
            key: None,
            repeat_start: false,
            repeat_end: None,
            endings: 0,
            targets: Vec::new(),
            jumps: Vec::new(),
            double_bar: false,
            tempos: Vec::new(),
            section: None,
            swing: None,
            fermatas: BTreeMap::new(),
            length: Rational::ZERO,
            implicit: false,
        }
    }
}

/// The jump a text names, however it is abbreviated.
fn jump(text: &str) -> Option<DirectionJump> {
    let plain = |text: &str| -> String {
        let text = text.to_lowercase();
        let letters: String = text.chars().filter(|c| c.is_alphanumeric()).collect();
        letters.replace("dacapo", "dc").replace("dalsegno", "ds")
    };
    let wanted = plain(text);
    let found = JUMPS.iter().find(|(_, name, ..)| plain(name) == wanted);
    found.map(|(jump, ..)| *jump)
}

fn quarters(unit: Rational) -> f64 {
    unit.to_f64() * 4.0
}

/// The first number in a text like "c. 120".
fn first_number(text: &str) -> Option<f64> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let rest = text.get(start..)?;
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.');
    let digits = rest.get(..end.unwrap_or(rest.len()))?;
    digits.trim_end_matches('.').parse().ok()
}

fn usable(tempo: f64) -> bool {
    (1.0..=2000.0).contains(&tempo)
}

impl Song {
    pub fn new(measures: usize, ours: bool) -> Song {
        Song {
            ours,
            measures: vec![Measure::default(); measures],
        }
    }

    pub fn length(&mut self, index: usize, length: Rational, implicit: bool) {
        if let Some(measure) = self.measures.get_mut(index) {
            measure.length = measure.length.max(length);
            measure.implicit |= implicit;
        }
    }

    /// The first part with a key gives the song's.
    pub fn key(&mut self, index: usize, key: KeySignature, report: &mut ImportReport) {
        let Some(measure) = self.measures.get_mut(index) else {
            return;
        };
        match measure.key {
            Some(first) if (first.accidentals - key.accidentals) % 12 != 0 => {
                report.add(ImportIssue::TrackKeys);
            }
            Some(_) => {}
            None => measure.key = Some(key),
        }
    }

    pub fn time(&mut self, index: usize, node: Node) {
        let Some(measure) = self.measures.get_mut(index) else {
            return;
        };
        if child(node, "senza-misura").is_some() {
            measure.free = Some(true);
            return;
        }
        // 3+2/8, or 2/4 + 3/8.
        let beats = children(node, "beats").map(|b| -> i64 {
            let parts = content(b).split('+').take(16);
            parts
                .filter_map(|p| p.trim().parse::<u8>().ok())
                .map(i64::from)
                .sum()
        });
        let types = children(node, "beat-type").map(|t| content(t).parse::<u8>().unwrap_or(4));
        let types = types.map(|t| if t.is_power_of_two() && t <= 32 { t } else { 4 });
        let pairs: Vec<(i64, u8)> = beats.zip(types).take(8).collect();
        let Some(denominator) = pairs.iter().map(|p| p.1).max() else {
            return;
        };
        let numerator: i64 = pairs
            .iter()
            .map(|(b, t)| b * i64::from(denominator / t))
            .sum();
        if let Ok(numerator @ 1..=64) = u8::try_from(numerator) {
            measure.free = Some(false);
            measure.time = Some(TimeSignature {
                numerator,
                denominator,
            });
        }
    }

    /// A fermata over a note that is `from` here `to` there.
    pub fn fermata(&mut self, index: usize, (from, to): (Rational, Rational), shape: &str) {
        let kind = match shape {
            "angled" | "double-angled" | "half-curve" => FermataKind::Short,
            "square" | "double-square" => FermataKind::Long,
            _ => FermataKind::Medium,
        };
        if let Some(measure) = self.measures.get_mut(index) {
            let (_, end) = measure.fermatas.entry(from).or_insert((kind, to));
            *end = to.min(*end);
        }
    }

    pub fn barline(&mut self, index: usize, node: Node, report: &mut ImportReport) {
        if child(node, "fermata").is_some() {
            report.add(ImportIssue::Fermatas);
        }
        let Some(measure) = self.measures.get_mut(index) else {
            return;
        };
        let left = node.attribute("location") == Some("left");
        measure.double_bar |= !left && text(node, "bar-style") == "light-light";
        if let Some(repeat) = child(node, "repeat") {
            if repeat.attribute("direction") == Some("forward") {
                measure.repeat_start = true;
            } else {
                let times = attribute::<u32>(repeat, "times").unwrap_or(2);
                measure.repeat_end = Some(times.clamp(2, 99));
            }
        }
        if let Some(ending) = child(node, "ending")
            && ending.attribute("type") == Some("start")
        {
            let numbers = ending.attribute("number").unwrap_or_default();
            for number in numbers.split(|c: char| !c.is_ascii_digit()) {
                if let Ok(number @ 1..=32) = number.parse::<u32>() {
                    measure.endings |= 1 << (number - 1);
                }
            }
        }
    }

    /// Takes what is for the song from a `<direction>`.
    pub fn direction(&mut self, index: usize, at: Rational, node: Node) -> Rest {
        let mut rest = Rest::default();
        let sound = child(node, "sound");
        let mut words: Vec<String> = Vec::new();
        let mut rehearsals: Vec<String> = Vec::new();
        let (mut segnos, mut codas) = (0, 0);
        let mut metronome = None;
        for element in children(node, "direction-type").flat_map(elements) {
            match element.tag_name().name() {
                "words" => words.push(one_line(content(element))),
                "rehearsal" => rehearsals.push(one_line(content(element))),
                "segno" => segnos += 1,
                "coda" => codas += 1,
                "metronome" => metronome = metronome.or(beats_per_minute(element)),
                _ => {}
            }
        }
        words.retain(|w| !w.is_empty());
        rehearsals.retain(|r| !r.is_empty());
        let has = |name: &str| sound.is_some_and(|s| s.has_attribute(name));
        let second = |name: &str| {
            let value = sound.and_then(|s| s.attribute(name));
            value.is_some_and(|v| v.contains('2'))
        };
        let ours = self.ours;
        let Some(measure) = self.measures.get_mut(index) else {
            return rest;
        };
        let mut jumps: Vec<DirectionJump> = Vec::new();
        words.retain(|text| {
            let marked = !ours
                || ["dacapo", "dalsegno", "tocoda"]
                    .iter()
                    .any(|name| has(name));
            let found = jump(text).filter(|_| marked);
            jumps.extend(found);
            let fine = text.eq_ignore_ascii_case("fine") && (!ours || has("fine"));
            if fine && !measure.targets.contains(&DirectionTarget::Fine) {
                measure.targets.push(DirectionTarget::Fine);
            }
            found.is_none() && !fine
        });
        if jumps.is_empty() {
            let named = [
                ("dacapo", DirectionJump::DaCapo),
                ("dalsegno", DirectionJump::DalSegno),
                ("tocoda", DirectionJump::DaCoda),
            ];
            let named = named.into_iter().filter(|(name, _)| has(name));
            jumps.extend(named.map(|(_, jump)| jump));
        }
        let to_coda = jumps
            .iter()
            .any(|j| matches!(j, DirectionJump::DaCoda | DirectionJump::DaDoubleCoda));
        for jump in jumps {
            if !measure.jumps.contains(&jump) {
                measure.jumps.push(jump);
            }
        }
        let segno = (segnos > 0).then_some(if segnos > 1 || second("segno") {
            DirectionTarget::SegnoSegno
        } else {
            DirectionTarget::Segno
        });
        // The sign next to "To Coda" isn't where the coda is.
        let coda = (codas > 0 && !to_coda).then_some(if codas > 1 || second("coda") {
            DirectionTarget::DoubleCoda
        } else {
            DirectionTarget::Coda
        });
        for target in [segno, coda].into_iter().flatten() {
            if !measure.targets.contains(&target) {
                measure.targets.push(target);
            }
        }
        if !rehearsals.is_empty() {
            let mut texts = rehearsals;
            texts.append(&mut words);
            let first = texts.first().is_some_and(|t| t.chars().count() <= 2);
            let letter = if first {
                texts.remove(0)
            } else {
                String::new()
            };
            measure.section.get_or_insert((letter, texts.join(" ")));
        }
        let heard = sound
            .and_then(|s| attribute::<f64>(s, "tempo"))
            .filter(|t| usable(*t));
        if metronome.is_some() || heard.is_some() {
            let (unit, beats) = metronome.unwrap_or_else(|| {
                let quarter = NoteValue::Quarter.length();
                (quarter, heard.unwrap_or(120.0))
            });
            let quarters = heard.unwrap_or(beats * quarters(unit));
            if usable(quarters) {
                measure.tempo(Tempo {
                    at,
                    quarters,
                    beats,
                    unit,
                    text: std::mem::take(&mut words).join(" "),
                    written: metronome.is_some(),
                });
            }
        }
        if let Some(sound) = sound {
            measure.swing(sound);
        }
        rest.texts = words;
        rest
    }

    /// A `<sound>` on its own.
    pub fn sound(&mut self, index: usize, at: Rational, node: Node) {
        let Some(measure) = self.measures.get_mut(index) else {
            return;
        };
        let tempo = attribute::<f64>(node, "tempo").filter(|t| usable(*t));
        if let Some(quarters) = tempo {
            measure.tempo(Tempo {
                at,
                quarters,
                beats: quarters,
                unit: NoteValue::Quarter.length(),
                text: String::new(),
                written: false,
            });
        }
        measure.swing(node);
    }

    /// The song's bars. Apart from a pickup, a part of a measure is a bar with a time signature
    /// of its own.
    pub fn bars(self, ids: &mut IdGen) -> Bars {
        let mut bars = Bars {
            master: Vec::with_capacity(self.measures.len()),
            tempo: Vec::new(),
            sections: Vec::new(),
            lengths: Vec::with_capacity(self.measures.len()),
        };
        let mut time = TimeSignature {
            numerator: 4,
            denominator: 4,
        };
        let mut key = KeySignature::default();
        let mut free = false;
        let mut swing: Option<Swing> = None;
        let mut swings = Vec::with_capacity(self.measures.len());
        for (index, measure) in self.measures.into_iter().enumerate() {
            time = measure.time.unwrap_or(time);
            key = measure.key.unwrap_or(key);
            free = measure.free.unwrap_or(free);
            swing = measure.swing.or(swing);
            let full = time.bar_length();
            let length = match free {
                true => near(measure.length),
                false => measure.length,
            };
            let mut own = time;
            let short = !length.is_zero() && length < full && (measure.implicit || free);
            // A first measure that isn't counted. It is as long as its notes and rests, which
            // fill the measure.
            let fits = length <= full || free;
            let pickup = index == 0 && measure.implicit && !length.is_zero() && fits;
            if pickup && free {
                // Free time says no meter: one that holds it.
                let quarters = (length * Rational::integer(4)).to_f64().ceil() as i64;
                let holds = || signature(Rational::new(quarters, 4), time);
                own = signature(length, time).or_else(holds).unwrap_or(time);
            } else if !pickup && (short || length > full) {
                own = signature(length, time).unwrap_or(time);
            }
            let first = index == 0 && measure.tempos.first().is_none_or(|t| !t.at.is_zero());
            let usual = first.then(|| Tempo {
                at: Rational::ZERO,
                quarters: 120.0,
                beats: 120.0,
                unit: NoteValue::Quarter.length(),
                text: String::new(),
                written: false,
            });
            let last = if pickup { length } else { own.bar_length() };
            for tempo in usual.into_iter().chain(measure.tempos) {
                if tempo.at > last {
                    continue;
                }
                bars.tempo.push(TempoChange {
                    id: ids.next_id(),
                    bar: index,
                    offset: tempo.at,
                    quarters_per_minute: tempo.quarters,
                    beats_per_minute: tempo.beats,
                    beat_unit: tempo.unit,
                    ramp_to_next: false,
                    text: tempo.text,
                });
            }
            bars.lengths.push(last);
            let fermatas = held(measure.fermatas, self.ours);
            swings.push(swing);
            if let Some((letter, name)) = measure.section {
                bars.sections.push(Section {
                    id: ids.next_id(),
                    first_bar: index,
                    letter,
                    name,
                    groove: None,
                });
            }
            bars.master.push(MasterBar {
                id: ids.next_id(),
                time_signature: own,
                key_signature: key,
                repeat_start: measure.repeat_start,
                repeat_end: measure.repeat_end,
                alternate_endings: measure.endings,
                targets: measure.targets,
                jumps: measure.jumps,
                triplet_feel: swing
                    .map(|s| s.feel().unwrap_or(s.nearest()))
                    .unwrap_or_default(),
                double_bar: measure.double_bar,
                free_time: free,
                pickup,
                fermatas,
            });
        }
        // A swing that no feel is needs a section that has it from its start to its end.
        let firsts: Vec<usize> = bars.sections.iter().map(|s| s.first_bar).collect();
        for (index, section) in bars.sections.iter_mut().enumerate() {
            let end = firsts.get(index + 1).copied().unwrap_or(swings.len());
            let own = swings.get(section.first_bar..end).unwrap_or_default();
            if let Some(&Some(swing)) = own.first()
                && swing.pair.is_some()
                && swing.feel().is_none()
                && own.iter().all(|s| *s == Some(swing))
            {
                section.groove = Some(swing.groove());
            }
        }
        bars
    }
}

/// The fermatas of a bar. A long note is held where the others' last note is: only that one
/// counts then, except in our own files, which say where each one is.
fn held(signs: BTreeMap<Rational, (FermataKind, Rational)>, ours: bool) -> Vec<Fermata> {
    let places: Vec<Rational> = signs.keys().copied().collect();
    let mut fermatas = Vec::with_capacity(signs.len());
    for (offset, (kind, end)) in signs {
        let later = places.iter().any(|&p| p > offset && p < end);
        if ours || !later {
            fermatas.push(Fermata::new(offset, kind));
        }
    }
    fermatas
}

/// The length of a measure without a meter, whose notes may have been rounded to divisions: the
/// one in 32nds if it is that close to it.
fn near(length: Rational) -> Rational {
    let whole = Rational::new((length.to_f64() * 32.0).round() as i64, 32);
    let off = (whole - length).to_f64().abs();
    if off < 1.0 / 4096.0 { whole } else { length }
}

/// A time signature for a bar of this length, with the beats of `like` if possible.
pub(crate) fn signature(length: Rational, like: TimeSignature) -> Option<TimeSignature> {
    let denominators = [like.denominator, 4, 8, 16, 32];
    denominators.into_iter().find_map(|denominator| {
        let beats = length * Rational::integer(denominator.into());
        let numerator = u8::try_from(beats.num()).ok()?;
        (beats.den() == 1 && numerator > 0).then_some(TimeSignature {
            numerator,
            denominator,
        })
    })
}

/// The beat unit and the number of a metronome mark.
fn beats_per_minute(node: Node) -> Option<(Rational, f64)> {
    let name = text(node, "beat-unit");
    let (value, _) = TYPES.iter().find(|(_, n)| *n == name)?;
    let dots = children(node, "beat-unit-dot").count();
    let unit = match dots {
        0 => value.length(),
        _ => value.length() * Rational::new(3, 2),
    };
    let beats = first_number(text(node, "per-minute"))?;
    (beats.is_finite() && beats > 0.0 && beats <= 10_000.0).then_some((unit, beats))
}

impl Measure {
    fn tempo(&mut self, tempo: Tempo) {
        match self.tempos.iter_mut().find(|t| t.at == tempo.at) {
            Some(same) if tempo.written && !same.written => *same = tempo,
            Some(_) => {}
            None => {
                self.tempos.push(tempo);
                self.tempos.sort_by_key(|t| t.at);
            }
        }
    }

    fn swing(&mut self, sound: Node) {
        let Some(swing) = child(sound, "swing") else {
            return;
        };
        let grid = match text(swing, "swing-type") {
            "16th" => SwingGrid::Sixteenth,
            _ => SwingGrid::Eighth,
        };
        let part = |name| number::<i64>(swing, name).filter(|n| (1..=1000).contains(n));
        let pair = part("first").zip(part("second")).filter(|(a, b)| a != b);
        self.swing = Some(Swing { grid, pair });
    }
}

impl Swing {
    /// The feel of a bar that is exactly this swing.
    fn feel(self) -> Option<TripletFeel> {
        let (first, second) = self.pair?;
        let unit = match self.grid {
            SwingGrid::Eighth => "eighth",
            SwingGrid::Sixteenth => "16th",
        };
        let same = |pair: (u8, u8)| first * i64::from(pair.1) == second * i64::from(pair.0);
        let found = FEELS.iter().find(|(_, pair, u)| same(*pair) && *u == unit);
        found.map(|(feel, ..)| *feel)
    }

    /// The feel that comes closest to it.
    fn nearest(self) -> TripletFeel {
        let (first, second) = self.pair.unwrap_or((1, 1));
        let share = first as f64 / (first + second) as f64;
        let eighth = self.grid == SwingGrid::Eighth;
        match share {
            s if s < 0.4 && eighth => TripletFeel::Scottish8th,
            s if s < 0.4 => TripletFeel::Scottish16th,
            s if s < 0.55 => TripletFeel::None,
            s if s < 0.71 && eighth => TripletFeel::Triplet8th,
            s if s < 0.71 => TripletFeel::Triplet16th,
            _ if eighth => TripletFeel::Dotted8th,
            _ => TripletFeel::Dotted16th,
        }
    }

    fn groove(self) -> Groove {
        let (first, second) = self.pair.unwrap_or((1, 1));
        let groove = Groove {
            grid: self.grid,
            swing: Rational::new(first, first + second),
            ..Groove::default()
        };
        if groove.is_valid() {
            groove
        } else {
            Groove::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jumps_by_their_text() {
        assert_eq!(jump("D.S. al Coda"), Some(DirectionJump::DalSegnoAlCoda));
        assert_eq!(jump("Da Capo al Fine"), Some(DirectionJump::DaCapoAlFine));
        assert_eq!(jump("To Coda"), Some(DirectionJump::DaCoda));
        assert_eq!(jump("Coda"), None);
    }

    #[test]
    fn numbers_in_metronome_marks() {
        assert_eq!(first_number("c. 120-130"), Some(120.0));
        assert_eq!(first_number("92.5"), Some(92.5));
        assert_eq!(first_number("fast"), None);
    }

    #[test]
    fn short_measures_get_a_time_signature() {
        let like = |numerator, denominator| TimeSignature {
            numerator,
            denominator,
        };
        assert_eq!(signature(Rational::new(3, 4), like(4, 4)), Some(like(3, 4)));
        assert_eq!(signature(Rational::new(3, 8), like(4, 4)), Some(like(3, 8)));
        assert_eq!(signature(Rational::new(1, 3), like(4, 4)), None);
    }

    #[test]
    fn rounded_lengths_without_a_meter_are_put_right() {
        let whole = Rational::new(7, 2);
        for off in [
            Rational::ZERO,
            Rational::new(1, 100_000),
            Rational::new(-1, 100_000),
        ] {
            assert_eq!(near(whole + off), whole);
        }
        let other = Rational::new(1, 3);
        assert_eq!(near(other), other);
        let other = Rational::new(3585, 1024);
        assert_eq!(near(other), other);
    }
}

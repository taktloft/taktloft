// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the elements inside a `<note>` say about how it is played.

use model::{
    Bend, Fade, Golpe, Harmonic, ImportIssue, ImportReport, KeySignature, NoteEffects, Rasgueado,
    Slap, Stroke, StrokeDirection, StrokeKind, Vibrato, articulation, slide,
};
use timing::Rational;

use crate::notes::other;
use crate::xml::{Node, attribute, child, children, content, elements, number, text};

/// The marks of a note, and those of its beat that stand at it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Marks {
    pub effects: NoteEffects,
    /// String (1 is the highest) and fret.
    pub place: Option<(u8, u8)>,
    pub stroke: Option<Stroke>,
    pub tremolo: u8,
    pub fade: Option<Fade>,
    pub slap: Option<Slap>,
    pub whammy: Option<Bend>,
    /// The notehead is a slash.
    pub slashed: bool,
    pub bar_vibrato: Option<Vibrato>,
    pub rasgueado: Option<Rasgueado>,
    /// How many semitones above the note a trill goes.
    pub trill: Option<u8>,
}

/// Lines that go on over several notes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Lines {
    /// The open wavy lines, by their number.
    waves: Vec<(String, Wave)>,
}

/// A vibrato, by hand or with the whammy bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wave {
    Hand(Vibrato),
    Bar(Vibrato),
}

impl Wave {
    /// What a `<wavy-line>` stands for: its glyph says so, if it names one.
    fn of(line: Node) -> Wave {
        match line.attribute("smufl") {
            Some(BAR_VIBRATO_WIDE) => Wave::Bar(Vibrato::Wide),
            Some(glyph) if glyph.starts_with(BAR_VIBRATO) => Wave::Bar(Vibrato::Slight),
            Some(WIDE_VIBRATO) => Wave::Hand(Vibrato::Wide),
            _ => Wave::Hand(Vibrato::Slight),
        }
    }
}

/// The glyphs of the wavy lines that are more than a slight vibrato by hand.
pub(crate) const WIDE_VIBRATO: &str = "guitarWideVibratoStroke";
pub(crate) const BAR_VIBRATO: &str = "wiggleSawtooth";
pub(crate) const BAR_VIBRATO_WIDE: &str = "wiggleSawtoothWide";

/// Semitones from a pitch to the next step of the key.
fn step_above(midi: i32, key: KeySignature) -> u8 {
    // The major scale of the key signature, whatever its mode.
    let tonic = i32::from(key.accidentals) * 7;
    let degree = (midi - tonic).rem_euclid(12);
    let whole = [0, 2, 5, 7, 9];
    if whole.contains(&degree) { 2 } else { 1 }
}

pub(crate) fn read(
    note: Node,
    midi: Option<i32>,
    key: KeySignature,
    lines: &mut Lines,
    report: &mut ImportReport,
) -> Marks {
    let mut marks = Marks::default();
    let drum = midi.is_none();
    if let Some(head) = child(note, "notehead") {
        marks.effects.ghost = head.attribute("parentheses") == Some("yes");
        marks.effects.dead = !drum && content(head) == "x";
        marks.slashed = content(head) == "slash";
    }
    let play = child(note, "play").map_or("", |play| text(play, "mute"));
    marks.effects.palm_mute = play == "palm";
    // The lines this note is under, those that end at it included.
    let mut waves: Vec<Wave> = lines.waves.iter().map(|w| w.1).collect();
    let slurs = |kind: &str| -> Vec<Option<&str>> {
        let all = children(note, "notations").flat_map(|n| children(n, "slur"));
        let of = all.filter(|n| n.attribute("type") == Some(kind));
        of.map(|n| n.attribute("number")).collect()
    };
    let slur_starts = slurs("start");
    for group in children(note, "notations").flat_map(elements) {
        match group.tag_name().name() {
            "tied" if group.attribute("type") == Some("let-ring") => marks.effects.let_ring = true,
            "slide" | "glissando" if group.attribute("type") == Some("start") => {
                let legato = slur_starts.contains(&group.attribute("number"));
                marks.effects.slide_flags |= if legato { slide::LEGATO } else { slide::SHIFT };
            }
            "ornaments" => ornaments(group, midi, key, &mut marks, lines, &mut waves, report),
            "technical" => technical(group, &mut marks, report),
            "articulations" => articulations(group, &mut marks, report),
            "arpeggiate" => {
                let direction = match group.attribute("direction") {
                    Some("down") => StrokeDirection::Up,
                    _ => StrokeDirection::Down,
                };
                marks.stroke = Some(Stroke {
                    direction,
                    kind: StrokeKind::Arpeggio,
                });
            }
            _ => {}
        }
    }
    let brush = children(note, "notations")
        .flat_map(|n| children(n, "technical"))
        .flat_map(|n| children(n, "other-technical"))
        .any(|n| content(n) == other::BRUSH);
    if let Some(stroke) = marks.stroke.as_mut().filter(|_| brush) {
        stroke.kind = StrokeKind::Brush {
            length: Rational::ZERO,
            early: 0,
        };
    }
    for wave in waves {
        match wave {
            Wave::Hand(vibrato) => {
                marks.effects.vibrato = marks.effects.vibrato.max(Some(vibrato));
            }
            Wave::Bar(vibrato) => marks.bar_vibrato = marks.bar_vibrato.max(Some(vibrato)),
        }
    }
    marks
}

fn ornaments(
    group: Node,
    midi: Option<i32>,
    key: KeySignature,
    marks: &mut Marks,
    lines: &mut Lines,
    waves: &mut Vec<Wave>,
    report: &mut ImportReport,
) {
    let trill = child(group, "trill-mark");
    if let (Some(trill), Some(midi)) = (trill, midi) {
        marks.trill = Some(match trill.attribute("trill-step") {
            Some("half") => 1,
            Some("whole") => 2,
            Some("unison") => 0,
            _ => step_above(midi, key),
        });
    }
    for ornament in elements(group) {
        match ornament.tag_name().name() {
            "wavy-line" => {
                let number = ornament.attribute("number").unwrap_or("1");
                let wave = Wave::of(ornament);
                match ornament.attribute("type") {
                    Some("stop") => lines.waves.retain(|(n, _)| n != number),
                    // The line after a trill belongs to it.
                    Some("start") if trill.is_none() || matches!(wave, Wave::Bar(_)) => {
                        lines.waves.retain(|(n, _)| n != number);
                        lines.waves.push((number.to_string(), wave));
                        waves.push(wave);
                    }
                    _ => {}
                }
            }
            "tremolo" => marks.tremolo = content(ornament).parse().unwrap_or(3).min(8),
            "trill-mark" | "accidental-mark" => {}
            _ => report.add(ImportIssue::Ornaments),
        }
    }
}

fn technical(group: Node, marks: &mut Marks, report: &mut ImportReport) {
    if let (Some(string), Some(fret)) = (number::<u8>(group, "string"), number(group, "fret")) {
        marks.place = Some((string, fret));
    }
    let (with_bar, bends): (Vec<Node>, Vec<Node>) =
        children(group, "bend").partition(|b| child(*b, "with-bar").is_some());
    marks.effects.bend = bend(&bends);
    marks.whammy = bend(&with_bar);
    for mark in elements(group) {
        let starts = mark.attribute("type") == Some("start");
        let mut stroke = |direction| {
            marks.stroke = Some(Stroke {
                direction,
                kind: StrokeKind::Pick,
            });
        };
        match mark.tag_name().name() {
            "down-bow" => stroke(StrokeDirection::Down),
            "up-bow" => stroke(StrokeDirection::Up),
            "hammer-on" | "pull-off" => marks.effects.hammer_pull |= starts,
            "tap" => marks.effects.tapped = true,
            "harmonic" => {
                let natural = child(mark, "artificial").is_none();
                marks.effects.harmonic = Some(Harmonic {
                    kind: if natural { "Natural" } else { "Artificial" }.to_string(),
                    fret: 12.0,
                });
            }
            "snap-pizzicato" => marks.slap = Some(Slap::Pop),
            "other-technical" => match content(mark) {
                other::SLAP => marks.slap = Some(Slap::Slap),
                other::POP => marks.slap = Some(Slap::Pop),
                other::FADE_IN => marks.fade = Some(Fade::In),
                other::FADE_OUT => marks.fade = Some(Fade::Out),
                other::VOLUME_SWELL => marks.fade = Some(Fade::VolumeSwell),
                other::BRUSH => {}
                other::DEAD => marks.effects.dead = true,
                other::SCRAPE_DOWN => marks.effects.slide_flags |= slide::SCRAPE_DOWN,
                other::SCRAPE_UP => marks.effects.slide_flags |= slide::SCRAPE_UP,
                text if text.starts_with(other::RASGUEADO) => {
                    let pattern = text.strip_prefix(other::RASGUEADO);
                    marks.rasgueado = pattern.and_then(Rasgueado::from_name);
                    if marks.rasgueado.is_none() {
                        report.add(ImportIssue::Ornaments);
                    }
                }
                text => match (
                    text.strip_prefix(other::HARMONIC),
                    &mut marks.effects.harmonic,
                ) {
                    (Some(text), Some(harmonic)) => exact_harmonic(text, harmonic),
                    _ => report.add(ImportIssue::Ornaments),
                },
            },
            // A golpe is the beat's ([`golpe`]).
            "string" | "fret" | "bend" | "open-string" | "golpe" => {}
            "fingering" => match content(mark).parse() {
                Ok(finger @ 1..=5) => marks.effects.finger = Some(finger),
                _ => report.add(ImportIssue::Fingering),
            },
            "pluck" | "thumb-position" => report.add(ImportIssue::Fingering),
            _ => report.add(ImportIssue::Ornaments),
        }
    }
    if let (Some(harmonic), Some((_, fret))) = (&mut marks.effects.harmonic, marks.place)
        && harmonic.kind == "Natural"
    {
        harmonic.fret = f32::from(fret);
    }
}

/// What [`other::HARMONIC`] says of a harmonic.
fn exact_harmonic(text: &str, harmonic: &mut Harmonic) {
    let Some((kind, fret)) = text.split_once(' ') else {
        return;
    };
    let known = ["Artificial", "Feedback", "Natural", "Pinch", "Semi", "Tap"];
    if let (true, Ok(fret)) = (known.contains(&kind), fret.parse::<f32>()) {
        harmonic.kind = kind.to_string();
        harmonic.fret = if fret.is_finite() {
            fret.clamp(0.0, 36.0)
        } else {
            12.0
        };
    }
}

/// The knock on the guitar's top at a note or rest: below the staff it is the thumb's.
pub(crate) fn golpe(note: Node) -> Option<Golpe> {
    let technical = children(note, "notations").flat_map(|n| children(n, "technical"));
    let sign = technical.flat_map(|n| children(n, "golpe")).next()?;
    Some(match sign.attribute("placement") {
        Some("below") => Golpe::Thumb,
        _ => Golpe::Finger,
    })
}

fn articulations(group: Node, marks: &mut Marks, report: &mut ImportReport) {
    let effects = &mut marks.effects;
    for mark in elements(group) {
        match mark.tag_name().name() {
            "accent" => effects.accent_flags |= articulation::ACCENT,
            "strong-accent" => effects.accent_flags |= articulation::HEAVY_ACCENT,
            "staccato" | "staccatissimo" | "spiccato" => {
                effects.accent_flags |= articulation::STACCATO;
            }
            "tenuto" => effects.accent_flags |= articulation::TENUTO,
            "detached-legato" => {
                effects.accent_flags |= articulation::TENUTO | articulation::STACCATO;
            }
            "scoop" => effects.slide_flags |= slide::IN_FROM_BELOW,
            "plop" => effects.slide_flags |= slide::IN_FROM_ABOVE,
            "doit" => effects.slide_flags |= slide::OUT_UP,
            "falloff" => effects.slide_flags |= slide::OUT_DOWN,
            _ => report.add(ImportIssue::Ornaments),
        }
    }
}

/// The curve of the bends of a note, one after the other. Those that don't say when they
/// happen share the note.
fn bend(bends: &[Node]) -> Option<Bend> {
    if bends.is_empty() {
        return None;
    }
    let moves = bends.iter().filter(|b| child(**b, "pre-bend").is_none());
    // A single bend leaves half of the note for its pitch.
    let share = 100.0 / moves.count().max(2) as f32;
    let mut points: Vec<(f32, f32)> = vec![(0.0, 0.0)];
    let mut slot = 0.0;
    for bend in bends {
        let alter: f32 = number(*bend, "bend-alter").unwrap_or(0.0);
        if !alter.is_finite() {
            continue;
        }
        let alter = alter.clamp(-24.0, 24.0) * Bend::VALUE_PER_SEMITONE;
        let bar = child(*bend, "with-bar").is_some();
        let &(at, value) = points.last()?;
        if child(*bend, "pre-bend").is_some() {
            points = vec![(0.0, if bar { alter } else { alter.abs() })];
            continue;
        }
        let time = |name| attribute::<f32>(*bend, name).filter(|t| t.is_finite());
        let from = time("first-beat").unwrap_or(slot).clamp(at.min(99.9), 99.9);
        let to = time("last-beat")
            .unwrap_or(slot + share)
            .clamp(from + 0.1, 100.0);
        if from > at {
            // The curve is flat before its first point.
            if let [first] = &mut points[..] {
                first.0 = from;
            } else {
                points.push((from, value));
            }
        }
        let release = child(*bend, "release").is_some() && !bar;
        let alter = if release { -alter.abs() } else { alter };
        points.push((to, value + alter));
        slot = to;
    }
    match points[..] {
        [(_, value)] => points.push((100.0, value)),
        // `Bend` holds the first of two points for half of the note.
        [(a, u), (b, v)] => points.insert(1, ((a + b) / 2.0, (u + v) / 2.0)),
        _ => {}
    }
    Bend::from_points(&points)
}

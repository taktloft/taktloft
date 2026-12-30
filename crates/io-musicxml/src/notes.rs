// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `<note>` elements of a beat, with their marks.

use model::{
    Bend, Dynamic, Fade, FermataKind, Golpe, Grace, KeySignature, NoteEffects, NotePitch,
    NoteValue, Ratio, Slap, Stroke, StrokeDirection, StrokeKind, Vibrato, articulation, slide,
};
use timing::Rational;

use crate::links::{End, Link, Links};
use crate::measures::Piece;
use crate::write::Xml;
use crate::{marks, slurs};

/// Text of `<other-technical>` for marks MusicXML has no element for; the import knows them.
pub mod other {
    pub const SLAP: &str = "slap";
    pub const POP: &str = "pop";
    pub const FADE_IN: &str = "fade in";
    pub const FADE_OUT: &str = "fade out";
    pub const VOLUME_SWELL: &str = "volume swell";
    pub const BRUSH: &str = "brush";
    /// A dead note whose head is a slash.
    pub const DEAD: &str = "dead note";
    pub const SCRAPE_DOWN: &str = "pick scrape down";
    pub const SCRAPE_UP: &str = "pick scrape up";
    /// Before Guitar Pro's name of the pattern: `rasgueado ami_1`.
    pub const RASGUEADO: &str = "rasgueado ";
    /// Before the kind of a harmonic and the frets from the fretting finger to where the
    /// string is touched: `harmonic Pinch 7`. Only read, from other importers.
    pub const HARMONIC: &str = "harmonic ";
}

/// The names of the note values, longest first.
pub(crate) const TYPES: [(NoteValue, &str); 11] = [
    (NoteValue::Long, "long"),
    (NoteValue::DoubleWhole, "breve"),
    (NoteValue::Whole, "whole"),
    (NoteValue::Half, "half"),
    (NoteValue::Quarter, "quarter"),
    (NoteValue::Eighth, "eighth"),
    (NoteValue::Sixteenth, "16th"),
    (NoteValue::ThirtySecond, "32nd"),
    (NoteValue::SixtyFourth, "64th"),
    (NoteValue::OneHundredTwentyEighth, "128th"),
    (NoteValue::TwoHundredFiftySixth, "256th"),
];

pub(crate) fn type_name(value: NoteValue) -> &'static str {
    let found = TYPES.iter().find(|(v, _)| *v == value);
    found.map_or("quarter", |(_, name)| name)
}

/// The names of the steps from C, by the remainder of a diatonic number.
const STEPS: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];

pub(crate) fn step_name(diatonic: i32) -> (&'static str, i32) {
    let step = STEPS.get(diatonic.rem_euclid(7) as usize);
    (
        step.copied().unwrap_or("C"),
        diatonic.div_euclid(7).clamp(0, 9),
    )
}

/// A bracket that begins or ends at a beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Bracket {
    pub ratio: Ratio,
    /// 1, or 2 for the bracket of a tuplet inside another one.
    pub number: u8,
    pub start: bool,
}

/// A syllable as MusicXML has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Syllable {
    pub line: usize,
    /// `None`: the syllable before goes on.
    pub text: Option<(String, &'static str)>,
}

/// The staff the notes are written on.
pub(crate) struct StaffContext<'a> {
    pub tuning: &'a [u8],
    pub capo: u8,
    pub drums: &'a [model::DrumPiece],
    pub links: &'a Links,
    /// Whether notes name their string and fret.
    pub strings: bool,
    /// Whether its notes have the fingers of a keyboard.
    pub fingers: bool,
    /// The number of the staff in the part, if there are several.
    pub staff: Option<usize>,
    /// The part's number in the file, for the IDs of drum sounds.
    pub part: usize,
    /// Whole notes to divisions.
    pub units: &'a dyn Fn(Rational) -> i64,
}

/// What a beat has besides its own content.
pub(crate) struct BeatContext<'a> {
    pub voice: usize,
    pub key: KeySignature,
    pub brackets: &'a [Bracket],
    pub fermata: Option<FermataKind>,
    pub syllables: &'a [Syllable],
    /// Whether a legato slur comes from the beat before and whether one goes on, and the voice
    /// they are in.
    pub slur: (bool, bool, usize),
}

pub(crate) fn drum_id(part: usize, piece: usize) -> String {
    format!("P{part}-I{}", piece + 1)
}

/// The velocity of a dynamic in percent of MusicXML's forte, 90.
pub(crate) fn percent(dynamic: Dynamic) -> f32 {
    playback::velocity(dynamic) * 127.0 / 0.9
}

/// Writes a beat: a rest, or a note after the other with `<chord/>`.
pub(crate) fn write_beat(
    xml: &mut Xml,
    piece: &Piece,
    staff: &StaffContext,
    context: &BeatContext,
) {
    let beat = piece.beat;
    if beat.notes.is_empty() {
        if beat.grace.is_some() {
            return;
        }
        xml.start("note", &[]);
        xml.empty("rest", &[]);
        xml.text("duration", (staff.units)(piece.length));
        write_value(xml, piece, staff, context, None);
        let mut notations = Xml::new("");
        let (before, now, slot) = context.slur;
        slurs::write(&mut notations, slot, before, now);
        write_brackets(&mut notations, context.brackets);
        write_fermata(&mut notations, context.fermata);
        if let Some(golpe) = beat.marks.golpe.filter(|_| piece.first) {
            notations.inside("technical", &[], |xml| write_golpe(xml, golpe));
        }
        xml.raw("notations", &notations.finish());
        write_syllables(xml, context.syllables);
        xml.end();
        return;
    }
    for (index, note) in beat.notes.iter().enumerate() {
        write_note(xml, piece, staff, context, (index, note));
    }
}

pub(crate) fn write_fermata(xml: &mut Xml, kind: Option<FermataKind>) {
    let shape = match kind {
        None => return,
        Some(FermataKind::Short) => "angled",
        Some(FermataKind::Medium) => "normal",
        Some(FermataKind::Long) => "square",
    };
    xml.text("fermata", shape);
}

fn write_note(
    xml: &mut Xml,
    piece: &Piece,
    staff: &StaffContext,
    context: &BeatContext,
    (index, note): (usize, &model::Note),
) {
    let beat = piece.beat;
    let effects = &note.effects;
    let dynamics = effects.dynamic.map(|d| format!("{:.2}", percent(d)));
    let attributes: Vec<(&str, &str)> = dynamics.iter().map(|d| ("dynamics", d.as_str())).collect();
    let links = staff.links;
    let tie_stop = !piece.first || note.tied;
    let tie_start = piece.goes_on || links.tied_on.contains(&note.id);
    xml.start("note", &attributes);
    match beat.grace {
        Some(Grace::BeforeBeat) => xml.empty("grace", &[("slash", "yes")]),
        Some(Grace::OnBeat) => xml.empty("grace", &[("slash", "no")]),
        None => {}
    }
    if index > 0 {
        xml.empty("chord", &[]);
    }
    write_pitch(xml, note.pitch, staff, context.key);
    if beat.grace.is_none() {
        xml.text("duration", (staff.units)(piece.length));
    }
    for (is, kind) in [(tie_stop, "stop"), (tie_start, "start")] {
        if is {
            xml.empty("tie", &[("type", kind)]);
        }
    }
    if let NotePitch::Drum { piece } = note.pitch {
        let id = drum_id(staff.part, piece.into());
        xml.empty("instrument", &[("id", &id)]);
    }
    let head = (index == 0).then_some(());
    write_value(xml, piece, staff, context, Some(note));
    let ends = |of: &std::collections::HashMap<model::Id, Vec<End>>, here: bool| {
        let found = of.get(&note.id).filter(|_| here);
        found.cloned().unwrap_or_default()
    };
    let starts = ends(&links.starts, !piece.goes_on);
    let stops = ends(&links.stops, piece.first);
    let mut notations = Xml::new("");
    {
        let xml = &mut notations;
        for (is, kind) in [(tie_stop, "stop"), (tie_start, "start")] {
            if is {
                xml.empty("tied", &[("type", kind)]);
            }
        }
        if effects.let_ring {
            xml.empty("tied", &[("type", "let-ring")]);
        }
        write_slides(xml, &stops, "stop");
        write_slides(xml, &starts, "start");
        if head.is_some() {
            let (before, now, slot) = context.slur;
            slurs::write(xml, slot, before, now);
            write_brackets(xml, context.brackets);
            write_fermata(xml, context.fermata);
        }
        write_ornaments(xml, piece, note);
        write_technical(xml, piece, staff, note, head.is_some(), &starts, &stops);
        if piece.first {
            write_articulations(xml, effects);
            write_arpeggio(xml, beat.stroke);
        }
    }
    xml.raw("notations", &notations.finish());
    if head.is_some() {
        write_syllables(xml, context.syllables);
    }
    if effects.palm_mute {
        xml.inside("play", &[], |xml| xml.text("mute", "palm"));
    }
    xml.end();
}

fn write_pitch(xml: &mut Xml, pitch: NotePitch, staff: &StaffContext, key: KeySignature) {
    if let NotePitch::Drum { piece } = pitch {
        let line = staff
            .drums
            .get(usize::from(piece))
            .map_or(3, |p| p.staff_line);
        // The top line of the staff is F5, 38 steps above C0.
        let (step, octave) = step_name(38 - i32::from(line));
        xml.inside("unpitched", &[], |xml| {
            xml.text("display-step", step);
            xml.text("display-octave", octave);
        });
        return;
    }
    let midi = fingering::midi_of(staff.tuning, staff.capo, pitch).unwrap_or(0);
    // The lowest C of MusicXML is C0, MIDI 12.
    let midi = if midi < 12 { midi + 12 } else { midi };
    let spelled = model::spell(midi.clamp(0, 127) as u8, key);
    let (step, octave) = step_name(spelled.diatonic);
    xml.inside("pitch", &[], |xml| {
        xml.text("step", step);
        if spelled.alter != 0 {
            xml.text("alter", spelled.alter);
        }
        xml.text("octave", octave);
    });
}

/// Voice, note value, note head and staff: what comes between the length and the marks.
fn write_value(
    xml: &mut Xml,
    piece: &Piece,
    staff: &StaffContext,
    context: &BeatContext,
    note: Option<&model::Note>,
) {
    xml.text("voice", context.voice);
    if let Some(value) = piece.value {
        xml.text("type", type_name(value.value));
        for _ in 0..value.dots {
            xml.empty("dot", &[]);
        }
        if let Some(tuplet) = value.tuplet {
            xml.inside("time-modification", &[], |xml| {
                // All its ratios together; the brackets say which they are.
                let outer = tuplet.outer.unwrap_or(Ratio::new(1, 1));
                let both = |a: u8, b: u8| u32::from(a) * u32::from(b);
                xml.text("actual-notes", both(tuplet.actual, outer.actual));
                xml.text("normal-notes", both(tuplet.normal, outer.normal));
            });
        }
    }
    if let Some(note) = note {
        let cymbal = match note.pitch {
            NotePitch::Drum { piece } => staff
                .drums
                .get(usize::from(piece))
                .is_some_and(|p| matches!(p.midi_note, 42 | 44 | 46 | 49 | 51..=53 | 55 | 57 | 59)),
            _ => false,
        };
        let head = if piece.beat.marks.slashed {
            "slash"
        } else if note.effects.dead || cymbal {
            "x"
        } else {
            "normal"
        };
        if note.effects.ghost {
            xml.text_with("notehead", &[("parentheses", "yes")], head);
        } else if head != "normal" {
            xml.text("notehead", head);
        }
    }
    if let Some(number) = staff.staff {
        xml.text("staff", number);
    }
}

fn write_brackets(xml: &mut Xml, brackets: &[Bracket]) {
    for Bracket {
        ratio,
        number,
        start,
    } in brackets
    {
        let number = number.to_string();
        if !start {
            xml.empty("tuplet", &[("type", "stop"), ("number", &number)]);
            continue;
        }
        let mut attributes = vec![("type", "start"), ("number", &number), ("bracket", "yes")];
        if !ratio.is_usual() {
            attributes.push(("show-number", "both"));
        }
        xml.inside("tuplet", &attributes, |xml| {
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
}

fn write_syllables(xml: &mut Xml, syllables: &[Syllable]) {
    for Syllable { line, text } in syllables {
        let number = (line + 1).to_string();
        xml.inside("lyric", &[("number", &number)], |xml| match text {
            Some((text, syllabic)) => {
                xml.text("syllabic", syllabic);
                xml.text("text", text);
            }
            None => xml.empty("extend", &[("type", "continue")]),
        });
    }
}

/// Slides; a legato slide also has a slur, which tells the two apart.
fn write_slides(xml: &mut Xml, ends: &[End], kind: &str) {
    for end in ends {
        let Link::Slide { legato } = end.link else {
            continue;
        };
        let number = end.number.to_string();
        let ends = [("type", kind), ("number", number.as_str())];
        if legato {
            xml.empty("slur", &ends);
        }
        xml.empty("slide", &[ends[0], ends[1], ("line-type", "solid")]);
    }
}

fn write_ornaments(xml: &mut Xml, piece: &Piece, note: &model::Note) {
    let effects = &note.effects;
    let tremolo = piece.beat.marks.tremolo_picking;
    let trill = effects.trill.filter(|_| piece.first);
    let bar = piece.beat.marks.bar_vibrato;
    if trill.is_none() && effects.vibrato.is_none() && bar.is_none() && tremolo == 0 {
        return;
    }
    xml.inside("ornaments", &[], |xml| {
        if let Some(to) = trill {
            let from = match note.pitch {
                NotePitch::Fretted { fret, .. } => fret,
                NotePitch::Pitched { midi } => midi,
                NotePitch::Drum { .. } => to,
            };
            let step = if to.abs_diff(from) == 1 {
                "half"
            } else {
                "whole"
            };
            xml.empty("trill-mark", &[("trill-step", step)]);
        }
        let hand = effects.vibrato.map(|v| match v {
            Vibrato::Slight => None,
            Vibrato::Wide => Some(marks::WIDE_VIBRATO),
        });
        let bar = bar.map(|v| match v {
            Vibrato::Slight => Some(marks::BAR_VIBRATO),
            Vibrato::Wide => Some(marks::BAR_VIBRATO_WIDE),
        });
        for (glyph, number) in [(hand, "1"), (bar, "2")] {
            let Some(glyph) = glyph else { continue };
            for kind in ["start", "stop"] {
                let mut attributes = vec![("type", kind), ("number", number)];
                attributes.extend(glyph.map(|glyph| ("smufl", glyph)));
                xml.empty("wavy-line", &attributes);
            }
        }
        if tremolo > 0 {
            xml.text_with("tremolo", &[("type", "single")], tremolo.min(8));
        }
    });
}

fn write_technical(
    xml: &mut Xml,
    piece: &Piece,
    staff: &StaffContext,
    note: &model::Note,
    head: bool,
    starts: &[End],
    stops: &[End],
) {
    let effects = &note.effects;
    let marks = &piece.beat.marks;
    let mut out = Xml::new("");
    // Written apart: without any mark there is no element.
    let xml_out = &mut out;
    if piece.first {
        if let Some(Stroke {
            direction,
            kind: StrokeKind::Pick,
        }) = piece.beat.stroke
            && head
        {
            xml_out.empty(
                match direction {
                    StrokeDirection::Down => "down-bow",
                    StrokeDirection::Up => "up-bow",
                },
                &[],
            );
        }
        if let Some(finger) = effects.finger.filter(|_| staff.fingers) {
            xml_out.text("fingering", finger);
        }
        if let Some(harmonic) = &effects.harmonic {
            let kind = if harmonic.kind == "Natural" {
                "natural"
            } else {
                "artificial"
            };
            xml_out.inside("harmonic", &[], |xml| xml.empty(kind, &[]));
        }
    }
    if let NotePitch::Fretted { string, fret } = note.pitch
        && staff.strings
    {
        let strings = staff.tuning.len();
        xml_out.text("string", strings.saturating_sub(string.into()).max(1));
        xml_out.text("fret", fret);
    }
    for (ends, kind) in [(stops, "stop"), (starts, "start")] {
        for end in ends {
            let (name, letter) = match end.link {
                Link::HammerOn => ("hammer-on", "H"),
                Link::PullOff => ("pull-off", "P"),
                Link::Slide { .. } => continue,
            };
            let number = end.number.to_string();
            let text = if kind == "start" { letter } else { "" };
            xml_out.text_with(name, &[("type", kind), ("number", &number)], text);
        }
    }
    if piece.first {
        if let Some(bend) = &effects.bend {
            write_bend(xml_out, bend, false);
        }
        if let Some(whammy) = marks.whammy.as_ref().filter(|_| head) {
            write_bend(xml_out, whammy, true);
        }
        if effects.tapped || (head && marks.slap == Some(Slap::Tap)) {
            xml_out.empty("tap", &[]);
        }
        if head {
            let slap = marks.slap.and_then(|s| match s {
                Slap::Tap => None,
                Slap::Slap => Some(other::SLAP),
                Slap::Pop => Some(other::POP),
            });
            let fade = marks.fade.map(|f| match f {
                Fade::In => other::FADE_IN,
                Fade::Out => other::FADE_OUT,
                Fade::VolumeSwell => other::VOLUME_SWELL,
            });
            let brush = matches!(
                piece.beat.stroke,
                Some(Stroke {
                    kind: StrokeKind::Brush { .. },
                    ..
                })
            );
            for text in [slap, fade, brush.then_some(other::BRUSH)]
                .into_iter()
                .flatten()
            {
                xml_out.text("other-technical", text);
            }
            if let Some(pattern) = marks.rasgueado {
                let text = format!("{}{}", other::RASGUEADO, pattern.name());
                xml_out.text("other-technical", text);
            }
            if let Some(golpe) = marks.golpe {
                write_golpe(xml_out, golpe);
            }
        }
        let scrapes = [
            (slide::SCRAPE_DOWN, other::SCRAPE_DOWN),
            (slide::SCRAPE_UP, other::SCRAPE_UP),
        ];
        for (_, text) in scrapes.iter().filter(|s| effects.slide_flags & s.0 != 0) {
            xml_out.text("other-technical", text);
        }
    }
    if effects.dead && marks.slashed {
        xml_out.text("other-technical", other::DEAD);
    }
    xml.raw("technical", &out.finish());
}

fn write_golpe(xml: &mut Xml, golpe: Golpe) {
    let place = match golpe {
        Golpe::Finger => "above",
        Golpe::Thumb => "below",
    };
    xml.empty("golpe", &[("placement", place)]);
}

/// A bend as the moves between its points, with the times as percents of the note.
fn write_bend(xml: &mut Xml, bend: &Bend, bar: bool) {
    let points = bend.points();
    let semitones = |value: f32| (value / Bend::VALUE_PER_SEMITONE * 100.0).round() / 100.0;
    let mut write = |from: f32, to: f32, alter: f32, kind: Option<&str>| {
        let percent = |at: f32| format!("{}", (at.clamp(0.0, 100.0) * 10.0).round() / 10.0);
        let times = [("first-beat", percent(from)), ("last-beat", percent(to))];
        let times: Vec<(&str, &str)> = times.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let times = if kind == Some("pre-bend") {
            &[][..]
        } else {
            &times[..]
        };
        xml.inside("bend", times, |xml| {
            xml.text("bend-alter", alter);
            if let Some(kind) = kind {
                xml.empty(kind, &[]);
            }
            if bar {
                xml.text("with-bar", if alter < 0.0 { "dip" } else { "" });
            }
        });
    };
    let Some(&(mut at, mut value)) = points.first() else {
        return;
    };
    if semitones(value) != 0.0 {
        write(0.0, at, semitones(value), Some("pre-bend"));
    }
    for &(to, next) in points.iter().skip(1) {
        let alter = semitones(next - value);
        if alter != 0.0 {
            // Back towards the pitch of the fret.
            let release = next.abs() < value.abs() && (bar || alter < 0.0);
            write(at, to, alter, release.then_some("release"));
        }
        (at, value) = (to, next);
    }
}

fn write_articulations(xml: &mut Xml, effects: &NoteEffects) {
    let (accents, slides) = (effects.accent_flags, effects.slide_flags);
    let marks = [
        (accents & articulation::ACCENT, "accent"),
        (accents & articulation::HEAVY_ACCENT, "strong-accent"),
        (accents & articulation::STACCATO, "staccato"),
        (accents & articulation::TENUTO, "tenuto"),
        (slides & slide::IN_FROM_BELOW, "scoop"),
        (slides & slide::IN_FROM_ABOVE, "plop"),
        (slides & slide::OUT_UP, "doit"),
        (slides & slide::OUT_DOWN, "falloff"),
    ];
    if marks.iter().any(|(flag, _)| *flag != 0) {
        xml.inside("articulations", &[], |xml| {
            for (_, name) in marks.iter().filter(|(flag, _)| *flag != 0) {
                xml.empty(name, &[]);
            }
        });
    }
}

fn write_arpeggio(xml: &mut Xml, stroke: Option<Stroke>) {
    let Some(stroke) = stroke.filter(|s| s.kind != StrokeKind::Pick) else {
        return;
    };
    // The arrow points where the strum goes: a downstroke from the lowest string upwards.
    let direction = match stroke.direction {
        StrokeDirection::Down => "up",
        StrokeDirection::Up => "down",
    };
    xml.empty("arpeggiate", &[("direction", direction)]);
}

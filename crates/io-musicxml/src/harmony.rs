// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chord names and diagrams as `<harmony>`, both ways. Taktloft's chord names are text; the
//! kind of a chord is worked out for programs that need it, and its own text is kept.

use model::{Chord, ChordDiagram, Finger};

use crate::write::Xml;
use crate::xml::{Node, child, children, content, number, text};

/// Chord kinds by what is written after the root, the plain spelling of each kind first.
const KINDS: [(&str, &str); 38] = [
    ("", "major"),
    ("m", "minor"),
    ("7", "dominant"),
    ("maj7", "major-seventh"),
    ("m7", "minor-seventh"),
    ("dim", "diminished"),
    ("aug", "augmented"),
    ("dim7", "diminished-seventh"),
    ("m7b5", "half-diminished"),
    ("m(maj7)", "major-minor"),
    ("6", "major-sixth"),
    ("m6", "minor-sixth"),
    ("9", "dominant-ninth"),
    ("maj9", "major-ninth"),
    ("m9", "minor-ninth"),
    ("11", "dominant-11th"),
    ("maj11", "major-11th"),
    ("m11", "minor-11th"),
    ("13", "dominant-13th"),
    ("maj13", "major-13th"),
    ("m13", "minor-13th"),
    ("sus2", "suspended-second"),
    ("sus4", "suspended-fourth"),
    ("5", "power"),
    ("7#5", "augmented-seventh"),
    // Other spellings.
    ("maj", "major"),
    ("M", "major"),
    ("min", "minor"),
    ("-", "minor"),
    ("M7", "major-seventh"),
    ("min7", "minor-seventh"),
    ("-7", "minor-seventh"),
    ("+", "augmented"),
    ("°", "diminished"),
    ("°7", "diminished-seventh"),
    ("ø", "half-diminished"),
    ("sus", "suspended-fourth"),
    ("M9", "major-ninth"),
];

/// A note name at the start of `text`: the step, its alteration and the rest.
fn root(text: &str) -> Option<(char, i8, &str)> {
    let mut letters = text.chars();
    let step = letters.next().filter(|c| ('A'..='G').contains(c))?;
    let rest = letters.as_str();
    let signs = [('#', 1), ('♯', 1), ('b', -1), ('♭', -1)];
    for (sign, alter) in signs {
        if let Some(rest) = rest.strip_prefix(sign) {
            return Some((step, alter, rest));
        }
    }
    Some((step, 0, rest))
}

pub(crate) fn write(xml: &mut Xml, chord: &Chord, staff: Option<usize>) {
    let name = chord.name.trim();
    let shape = chord.diagram.has_shape();
    if name.is_empty() && !shape {
        return;
    }
    let shown = if chord.show_diagram { "yes" } else { "no" };
    xml.start("harmony", &[("print-frame", shown), ("placement", "above")]);
    match root(name) {
        Some((step, alter, suffix)) => {
            let bass = suffix.rsplit_once('/').and_then(|(_, bass)| root(bass));
            let bass = bass.filter(|(_, _, rest)| rest.is_empty());
            let suffix = match bass {
                Some(_) => suffix.rsplit_once('/').map_or(suffix, |(kind, _)| kind),
                None => suffix,
            };
            xml.inside("root", &[], |xml| {
                xml.text("root-step", step);
                if alter != 0 {
                    xml.text("root-alter", alter);
                }
            });
            let kind = KINDS.iter().find(|(text, _)| *text == suffix);
            let kind = kind.map_or("other", |(_, kind)| kind);
            xml.text_with("kind", &[("text", suffix)], kind);
            if let Some((step, alter, _)) = bass {
                xml.inside("bass", &[], |xml| {
                    xml.text("bass-step", step);
                    if alter != 0 {
                        xml.text("bass-alter", alter);
                    }
                });
            }
        }
        // Not a name we can take apart: the text stands for all of it.
        None => {
            xml.inside("root", &[], |xml| {
                xml.text_with("root-step", &[("text", "")], "C");
            });
            xml.text_with("kind", &[("text", name)], "other");
        }
    }
    if shape {
        write_frame(xml, &chord.diagram);
    }
    if let Some(staff) = staff {
        xml.text("staff", staff);
    }
    xml.end();
}

fn write_frame(xml: &mut Xml, diagram: &ChordDiagram) {
    let strings = diagram.frets.len();
    let first = diagram.first_fret.max(1);
    let frets = (diagram.highest_fret() + 1).saturating_sub(first).max(4);
    xml.start("frame", &[]);
    xml.text("frame-strings", strings);
    xml.text("frame-frets", frets);
    if first > 1 {
        xml.text("first-fret", first);
    }
    for (index, fret) in diagram.frets.iter().enumerate() {
        let Some(fret) = *fret else { continue };
        xml.inside("frame-note", &[], |xml| {
            xml.text("string", strings - index);
            xml.text("fret", fret);
            if let Some(finger) = diagram.fingers.get(index).copied().flatten() {
                let finger = match finger {
                    Finger::Thumb => "t".to_string(),
                    finger => finger.digit().to_string(),
                };
                xml.text("fingering", finger);
            }
            let barre = Some(fret).filter(|f| diagram.barres.contains(f));
            if let Some((low, high)) = barre.and_then(|fret| diagram.barre_span(fret))
                && low != high
            {
                if index == low {
                    xml.empty("barre", &[("type", "start")]);
                } else if index == high {
                    xml.empty("barre", &[("type", "stop")]);
                }
            }
        });
    }
    xml.end();
}

/// The text of a kind that has none of its own.
pub(crate) fn kind_text(kind: &str) -> &'static str {
    let found = KINDS.iter().find(|(_, name)| *name == kind);
    found.map_or("", |(text, _)| text)
}

/// The name, the diagram and whether it is shown, of a `<harmony>`.
pub(crate) fn read(node: Node) -> Option<(String, ChordDiagram, bool)> {
    let alter = |of: Node, name| match number::<f32>(of, name).unwrap_or(0.0) {
        a if a >= 1.5 => "##",
        a if a > 0.0 => "#",
        a if a <= -1.5 => "bb",
        a if a < 0.0 => "b",
        _ => "",
    };
    let mut name = String::new();
    if let Some(root) = child(node, "root") {
        let step = child(root, "root-step");
        let shown = step.and_then(|s| s.attribute("text"));
        name.push_str(shown.unwrap_or(text(root, "root-step")));
        name.push_str(alter(root, "root-alter"));
    }
    if let Some(kind) = child(node, "kind") {
        if content(kind) == "none" && kind.attribute("text").is_none() {
            name = "N.C.".to_string();
        } else {
            name.push_str(kind.attribute("text").unwrap_or(kind_text(content(kind))));
        }
        // Unless the text says them already.
        if kind.attribute("text").is_none() {
            for degree in children(node, "degree") {
                let value = text(degree, "degree-value");
                let sign = match number::<f32>(degree, "degree-alter").unwrap_or(0.0) {
                    a if a > 0.0 => "#",
                    a if a < 0.0 => "b",
                    _ => "",
                };
                match text(degree, "degree-type") {
                    "subtract" => name.push_str(&format!("(no{value})")),
                    "add" if sign.is_empty() => name.push_str(&format!("add{value}")),
                    _ => name.push_str(&format!("({sign}{value})")),
                }
            }
        }
    }
    if let Some(bass) = child(node, "bass") {
        name.push('/');
        name.push_str(text(bass, "bass-step"));
        name.push_str(alter(bass, "bass-alter"));
    }
    let frame = child(node, "frame");
    let diagram = frame.map(read_frame).unwrap_or_default();
    let shape = diagram.has_shape();
    let shown = shape && node.attribute("print-frame") != Some("no");
    let name = name.trim().to_string();
    (shape || !name.is_empty()).then_some((name, diagram, shown))
}

fn read_frame(frame: Node) -> ChordDiagram {
    let strings = number::<usize>(frame, "frame-strings").unwrap_or(6);
    let strings = strings.clamp(1, 12);
    let mut diagram = ChordDiagram {
        first_fret: number(frame, "first-fret").unwrap_or(1).clamp(1, 36),
        frets: vec![None; strings],
        ..ChordDiagram::default()
    };
    let mut fingers = vec![None; strings];
    for note in children(frame, "frame-note") {
        let string = number::<usize>(note, "string").and_then(|s| strings.checked_sub(s));
        let fret = number::<u8>(note, "fret").filter(|f| *f <= 36);
        let (Some(index), Some(fret)) = (string, fret) else {
            continue;
        };
        if let Some(slot) = diagram.frets.get_mut(index) {
            *slot = Some(fret);
        }
        let finger = match text(note, "fingering") {
            "t" | "T" | "0" => Some(Finger::Thumb),
            "1" => Some(Finger::Index),
            "2" => Some(Finger::Middle),
            "3" => Some(Finger::Ring),
            "4" => Some(Finger::Pinky),
            _ => None,
        };
        if let Some(slot) = fingers.get_mut(index) {
            *slot = finger;
        }
        let barre = child(note, "barre").is_some();
        if barre && !diagram.barres.contains(&fret) {
            diagram.barres.push(fret);
        }
    }
    if fingers.iter().any(Option::is_some) {
        diagram.fingers = fingers;
    }
    diagram
}

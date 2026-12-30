// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `<direction>` elements: tempo, sections, navigation marks, dynamics, hairpins and text.

use model::{
    DirectionJump, DirectionTarget, Dynamic, Groove, Hairpin, MasterBar, Pedal, Section, SwingGrid,
    TempoChange, TripletFeel,
};
use timing::Rational;

use crate::notes::{TYPES, percent, type_name};
use crate::write::Xml;

/// The names of the dynamics, which are also their elements.
pub(crate) const DYNAMICS: [(Dynamic, &str); 8] = [
    (Dynamic::PPP, "ppp"),
    (Dynamic::PP, "pp"),
    (Dynamic::P, "p"),
    (Dynamic::MP, "mp"),
    (Dynamic::MF, "mf"),
    (Dynamic::F, "f"),
    (Dynamic::FF, "ff"),
    (Dynamic::FFF, "fff"),
];

/// The jumps as they are written, and what `<sound>` calls them.
pub(crate) const JUMPS: [(DirectionJump, &str, &str, &str); 14] = [
    (DirectionJump::DaCapo, "D.C.", "dacapo", "yes"),
    (DirectionJump::DaCapoAlCoda, "D.C. al Coda", "dacapo", "yes"),
    (
        DirectionJump::DaCapoAlDoubleCoda,
        "D.C. al Double Coda",
        "dacapo",
        "yes",
    ),
    (DirectionJump::DaCapoAlFine, "D.C. al Fine", "dacapo", "yes"),
    (DirectionJump::DalSegno, "D.S.", "dalsegno", "segno"),
    (
        DirectionJump::DalSegnoAlCoda,
        "D.S. al Coda",
        "dalsegno",
        "segno",
    ),
    (
        DirectionJump::DalSegnoAlDoubleCoda,
        "D.S. al Double Coda",
        "dalsegno",
        "segno",
    ),
    (
        DirectionJump::DalSegnoAlFine,
        "D.S. al Fine",
        "dalsegno",
        "segno",
    ),
    (DirectionJump::DalSegnoSegno, "D.S.S.", "dalsegno", "segno2"),
    (
        DirectionJump::DalSegnoSegnoAlCoda,
        "D.S.S. al Coda",
        "dalsegno",
        "segno2",
    ),
    (
        DirectionJump::DalSegnoSegnoAlDoubleCoda,
        "D.S.S. al Double Coda",
        "dalsegno",
        "segno2",
    ),
    (
        DirectionJump::DalSegnoSegnoAlFine,
        "D.S.S. al Fine",
        "dalsegno",
        "segno2",
    ),
    (DirectionJump::DaCoda, "To Coda", "tocoda", "coda"),
    (
        DirectionJump::DaDoubleCoda,
        "To Double Coda",
        "tocoda",
        "coda2",
    ),
];

/// Where a direction belongs: the voice if it isn't for the whole staff, and the staff if the
/// part has several.
#[derive(Clone, Copy, Default)]
pub(crate) struct Place {
    pub voice: Option<usize>,
    pub staff: Option<usize>,
}

pub(crate) fn direction(
    xml: &mut Xml,
    placement: &str,
    place: Place,
    content: impl FnOnce(&mut Xml),
    sound: &[(&str, &str)],
) {
    xml.start("direction", &[("placement", placement)]);
    content(xml);
    if let Some(voice) = place.voice {
        xml.text("voice", voice);
    }
    if let Some(staff) = place.staff {
        xml.text("staff", staff);
    }
    if !sound.is_empty() {
        xml.empty("sound", sound);
    }
    xml.end();
}

pub(crate) fn words(xml: &mut Xml, text: &str, place: Place) {
    direction(
        xml,
        "above",
        place,
        |xml| xml.inside("direction-type", &[], |xml| xml.text("words", text)),
        &[],
    );
}

pub(crate) fn dynamics(xml: &mut Xml, dynamic: Dynamic, place: Place) {
    let found = DYNAMICS.iter().find(|(d, _)| *d == dynamic);
    let name = found.map_or("mf", |(_, name)| name);
    direction(
        xml,
        "below",
        place,
        |xml| {
            xml.inside("direction-type", &[], |xml| {
                xml.inside("dynamics", &[], |xml| xml.empty(name, &[]));
            });
        },
        &[("dynamics", &format!("{:.2}", percent(dynamic)))],
    );
}

/// The start of a hairpin, or its end (`None`). Those of different voices have different numbers.
pub(crate) fn wedge(xml: &mut Xml, hairpin: Option<Hairpin>, number: usize, place: Place) {
    let kind = match hairpin {
        Some(Hairpin::Crescendo) => "crescendo",
        Some(Hairpin::Decrescendo) => "diminuendo",
        None => "stop",
    };
    let number = number.to_string();
    direction(
        xml,
        "below",
        place,
        |xml| {
            xml.inside("direction-type", &[], |xml| {
                xml.empty("wedge", &[("type", kind), ("number", &number)]);
            });
        },
        &[],
    );
}

/// What the sustain pedal does from here on (#238). Its look is the reader's choice.
pub(crate) fn pedal(xml: &mut Xml, mark: Pedal, place: Place) {
    let (kind, sound) = match mark {
        Pedal::Down => ("start", "yes"),
        Pedal::Change => ("change", "yes"),
        Pedal::Up => ("stop", "no"),
    };
    direction(
        xml,
        "below",
        place,
        |xml| {
            xml.inside("direction-type", &[], |xml| {
                xml.empty("pedal", &[("type", kind), ("line", "yes"), ("sign", "no")]);
            });
        },
        &[("damper-pedal", sound)],
    );
}

pub(crate) fn section(xml: &mut Xml, section: &Section) {
    let texts = [section.letter.trim(), section.name.trim()];
    if texts.iter().all(|t| t.is_empty()) {
        return;
    }
    let content = |xml: &mut Xml| {
        // The letter in its frame, the name beside it; a name without a letter gets the frame.
        let names = texts.iter().filter(|t| !t.is_empty());
        for (text, kind) in names.zip(["rehearsal", "words"]) {
            xml.inside("direction-type", &[], |xml| xml.text(kind, text));
        }
    };
    direction(xml, "above", Place::default(), content, &[]);
}

/// A tempo change; `offset` in divisions from here.
pub(crate) fn tempo(xml: &mut Xml, change: &TempoChange, offset: i64) {
    xml.start("direction", &[("placement", "above")]);
    if !change.text.trim().is_empty() {
        xml.inside("direction-type", &[], |xml| {
            xml.text("words", change.text.trim());
        });
    }
    let dotted = Rational::new(3, 2);
    let unit = TYPES.iter().find_map(|(value, name)| {
        let plain = value.length();
        let dot = change.beat_unit == plain * dotted;
        (dot || change.beat_unit == plain).then_some((*name, dot))
    });
    let (unit, beats) = match unit {
        Some(unit) => (unit, change.beats_per_minute),
        None => (
            (type_name(model::NoteValue::Quarter), false),
            change.quarters_per_minute,
        ),
    };
    let round = |tempo: f64| (tempo * 1000.0).round() / 1000.0;
    xml.inside("direction-type", &[], |xml| {
        xml.inside("metronome", &[], |xml| {
            xml.text("beat-unit", unit.0);
            if unit.1 {
                xml.empty("beat-unit-dot", &[]);
            }
            xml.text("per-minute", round(beats));
        });
    });
    if offset > 0 {
        xml.text_with("offset", &[("sound", "yes")], offset);
    }
    let tempo = round(change.quarters_per_minute).to_string();
    xml.empty("sound", &[("tempo", &tempo)]);
    xml.end();
}

/// Segno, Coda and Fine of a bar.
pub(crate) fn targets(xml: &mut Xml, bar: &MasterBar) {
    for target in &bar.targets {
        let (name, count, sound) = match target {
            DirectionTarget::Segno => ("segno", 1, ("segno", "segno")),
            DirectionTarget::SegnoSegno => ("segno", 2, ("segno", "segno2")),
            DirectionTarget::Coda => ("coda", 1, ("coda", "coda")),
            DirectionTarget::DoubleCoda => ("coda", 2, ("coda", "coda2")),
            DirectionTarget::Fine => continue,
        };
        let content = |xml: &mut Xml| {
            xml.inside("direction-type", &[], |xml| {
                for _ in 0..count {
                    xml.empty(name, &[]);
                }
            });
        };
        direction(xml, "above", Place::default(), content, &[sound]);
    }
}

/// Fine and the jumps, at the end of a bar.
pub(crate) fn jumps(xml: &mut Xml, bar: &MasterBar) {
    let write = |xml: &mut Xml, text: &str, sound: (&str, &str)| {
        let content =
            |xml: &mut Xml| xml.inside("direction-type", &[], |xml| xml.text("words", text));
        direction(xml, "above", Place::default(), content, &[sound]);
    };
    if bar.targets.contains(&DirectionTarget::Fine) {
        write(xml, "Fine", ("fine", "yes"));
    }
    for jump in &bar.jumps {
        if let Some((_, text, name, value)) = JUMPS.iter().find(|(j, ..)| j == jump) {
            write(xml, text, (name, value));
        }
    }
}

/// The feels as the two parts of a pair and the note value of a pair's half.
pub(crate) const FEELS: [(TripletFeel, (u8, u8), &str); 6] = [
    (TripletFeel::Triplet8th, (2, 1), "eighth"),
    (TripletFeel::Triplet16th, (2, 1), "16th"),
    (TripletFeel::Dotted8th, (3, 1), "eighth"),
    (TripletFeel::Dotted16th, (3, 1), "16th"),
    (TripletFeel::Scottish8th, (1, 3), "eighth"),
    (TripletFeel::Scottish16th, (1, 3), "16th"),
];

/// The swing of a bar: its section's, else its own; `None` is straight.
pub(crate) type Swing = Option<((i64, i64), &'static str)>;

pub(crate) fn swing_of(bar: &MasterBar, groove: Option<&Groove>) -> Swing {
    if let Some(groove) = groove {
        let swing = groove.swing;
        let unit = match groove.grid {
            SwingGrid::Eighth => "eighth",
            SwingGrid::Sixteenth => "16th",
        };
        return (swing != Groove::straight())
            .then(|| ((swing.num(), swing.den() - swing.num()), unit));
    }
    let feel = FEELS.iter().find(|(feel, ..)| *feel == bar.triplet_feel)?;
    let (first, second) = feel.1;
    Some(((first.into(), second.into()), feel.2))
}

pub(crate) fn swing(xml: &mut Xml, swing: Swing) {
    xml.inside("sound", &[], |xml| {
        xml.inside("swing", &[], |xml| match swing {
            None => xml.empty("straight", &[]),
            Some(((first, second), unit)) => {
                xml.text("first", first);
                xml.text("second", second);
                xml.text("swing-type", unit);
            }
        });
    });
}

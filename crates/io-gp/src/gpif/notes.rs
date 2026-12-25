// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a note and its properties, and the bend and harmonic of a note under construction.

use super::parse::pitch_to_midi;
use super::xml::{child_named, child_text, elements, parse, text};
use super::{Importer, NoteTemplate, Result};
use model::{Bend, Harmonic, Vibrato};
use roxmltree::Node;

fn harmonic(note: &mut NoteTemplate) -> &mut Harmonic {
    note.effects.harmonic.get_or_insert_with(|| Harmonic {
        kind: String::new(),
        fret: 0.0,
    })
}

fn bend(note: &mut NoteTemplate) -> &mut Bend {
    note.effects.bend.get_or_insert_with(Bend::default)
}

/// Guitar Pro 6's whammy bar: one beat property per point value and offset, in the units of
/// Guitar Pro 7's `<Whammy>` attributes. Missing points follow alphaTab's reading: the origin
/// at 0, the destination at the end, and the middle only when it has a value.
#[derive(Default)]
pub(super) struct Gp6Whammy {
    enabled: bool,
    origin: (Option<f32>, Option<f32>),
    middle_value: Option<f32>,
    middle_offsets: (Option<f32>, Option<f32>),
    destination: (Option<f32>, Option<f32>),
}

impl Gp6Whammy {
    /// Reads one `WhammyBar…` property; `false` if the name is not one of them.
    pub(super) fn read(&mut self, name: &str, property: Node) -> Result<bool> {
        let float = || parse::<f32>(child_text(property, "Float").unwrap_or("0"));
        match name {
            "WhammyBar" => self.enabled = true,
            // Guitar Pro 6 doesn't say what it means; alphaTab ignores it too.
            "WhammyBarExtend" => {}
            "WhammyBarOriginOffset" => self.origin.0 = Some(float()?),
            "WhammyBarOriginValue" => self.origin.1 = Some(float()?),
            "WhammyBarMiddleValue" => self.middle_value = Some(float()?),
            "WhammyBarMiddleOffset1" => self.middle_offsets.0 = Some(float()?),
            "WhammyBarMiddleOffset2" => self.middle_offsets.1 = Some(float()?),
            "WhammyBarDestinationOffset" => self.destination.0 = Some(float()?),
            "WhammyBarDestinationValue" => self.destination.1 = Some(float()?),
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub(super) fn bend(&self) -> Option<Bend> {
        if !self.enabled {
            return None;
        }
        let point = |(offset, value): (Option<f32>, Option<f32>), at: f32| {
            (offset.unwrap_or(at), value.unwrap_or(0.0))
        };
        let (middle1, middle2) = match self.middle_value.filter(|&v| v != 0.0) {
            None => ((0.0, 0.0), (0.0, 0.0)),
            Some(value) => {
                let (first, second) = self.middle_offsets;
                let first = first.or(second).unwrap_or(50.0);
                ((first, value), (second.unwrap_or(first), value))
            }
        };
        Some(Bend {
            origin: point(self.origin, 0.0),
            middle1,
            middle2,
            destination: point(self.destination, 100.0),
        })
    }
}

impl Importer {
    pub(super) fn read_note(&mut self, node: Node) -> Result<NoteTemplate> {
        let mut note = NoteTemplate::default();
        for child in elements(node) {
            match child.tag_name().name() {
                "InstrumentArticulation" => {
                    // -1: none, as Guitar Pro 7 writes for a drum it doesn't know.
                    note.articulation = u16::try_from(parse::<i64>(text(child))?).ok()
                }
                "Properties" => {
                    for property in elements(child) {
                        self.read_note_property(property, &mut note)?;
                    }
                }
                // Only the destination matters: it marks the note as continuing the previous
                // one. The origin flag on the previous note says the same thing.
                "Tie" => note.tied = child.attribute("destination") == Some("true"),
                "LetRing" => note.effects.let_ring = true,
                "Vibrato" => {
                    note.effects.vibrato = Vibrato::from_name(text(child));
                    if note.effects.vibrato.is_none() {
                        self.skip(format!("Note/Vibrato {}", text(child)));
                    }
                }
                "Trill" => note.effects.trill = parse(text(child)).ok(),
                "Accent" => note.effects.accent_flags = parse(text(child))?,
                "AntiAccent" => note.effects.ghost = true,
                "XProperties" => {
                    for property in elements(child) {
                        let id = property.attribute("id").unwrap_or("?");
                        self.skip(format!("Note/XProperty {id}"));
                    }
                }
                other => self.skip(format!("Note/{other}")),
            }
        }
        Ok(note)
    }

    fn read_note_property(&mut self, property: Node, note: &mut NoteTemplate) -> Result<()> {
        let name = property.attribute("name").unwrap_or_default();
        let value = |tag: &str| child_text(property, tag).unwrap_or_default();
        let float = |tag: &str| parse::<f32>(value(tag));
        match name {
            "String" => note.string = Some(parse(value("String"))?),
            "Fret" => note.fret = Some(parse(value("Fret"))?),
            // Guitar Pro 6's drums.
            "Element" => note.element = Some(parse(value("Element"))?),
            "Variation" => note.variation = parse(value("Variation"))?,
            "Midi" => note.midi = Some(parse(value("Number"))?),
            "ConcertPitch" => {
                note.concert_midi = child_named(property, "Pitch").and_then(pitch_to_midi)
            }
            // Written pitch for transposing instruments: derived, not needed.
            "TransposedPitch" => {}
            "PalmMuted" => note.effects.palm_mute = true,
            "Muted" => note.effects.dead = true,
            "Tapped" => note.effects.tapped = true,
            "HopoOrigin" => note.effects.hammer_pull = true,
            // Implied by HopoOrigin on the previous note.
            "HopoDestination" => {}
            "Slide" => note.effects.slide_flags = parse(value("Flags"))?,
            "Harmonic" => {}
            "HarmonicType" => harmonic(note).kind = value("HType").to_string(),
            "HarmonicFret" => harmonic(note).fret = float("HFret")?,
            "Bended" => {}
            "BendOriginOffset" => bend(note).origin.0 = float("Float")?,
            "BendOriginValue" => bend(note).origin.1 = float("Float")?,
            "BendMiddleOffset1" => bend(note).middle1.0 = float("Float")?,
            "BendMiddleOffset2" => bend(note).middle2.0 = float("Float")?,
            "BendMiddleValue" => {
                let middle = float("Float")?;
                bend(note).middle1.1 = middle;
                bend(note).middle2.1 = middle;
            }
            "BendDestinationOffset" => bend(note).destination.0 = float("Float")?,
            "BendDestinationValue" => bend(note).destination.1 = float("Float")?,
            other => self.skip(format!("Note/Property {other}")),
        }
        Ok(())
    }
}

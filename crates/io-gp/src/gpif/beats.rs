// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading rhythms, beats, voices and bars.

use super::notes::Gp6Whammy;
use super::parse::{direction, parse_dynamic, parse_note_value};
use super::xml::{
    child_named, child_text, elements, format_error, gpif_id, id_list, missing, parse_attr, text,
};
use super::{BarTemplate, BeatTemplate, Importer, Result, SIMILE};
use model::{
    BeatMarks, Bend, Clef, Duration, Dynamic, Fade, Golpe, Grace, Hairpin, OctaveSign, Rasgueado,
    Ratio, Simile, Slap, Stroke, StrokeKind, Tuplet, Vibrato,
};
use roxmltree::Node;
use std::collections::HashMap;
use timing::Rational;

impl Importer {
    pub(super) fn read_rhythm(&mut self, node: Node) -> Result<Duration> {
        let mut value = None;
        let mut dots = 0;
        let (mut primary, mut secondary) = (None, None);
        for child in elements(node) {
            match child.tag_name().name() {
                "NoteValue" => value = Some(parse_note_value(text(child))?),
                "AugmentationDot" => dots = parse_attr(child, "count")?.unwrap_or(0),
                name @ ("PrimaryTuplet" | "SecondaryTuplet") => {
                    let actual: u8 = parse_attr(child, "num")?.unwrap_or(1);
                    let normal: u8 = parse_attr(child, "den")?.unwrap_or(1);
                    if actual == 0 || normal == 0 {
                        return Err(format_error(format!(
                            "rhythm {} has the tuplet {actual}:{normal}",
                            node.attribute("id").unwrap_or("?")
                        )));
                    }
                    let ratio = (actual != normal).then_some(Ratio::new(actual, normal));
                    match name {
                        "PrimaryTuplet" => primary = ratio,
                        _ => secondary = ratio,
                    }
                }
                other => self.skip(format!("Rhythm/{other}")),
            }
        }
        if dots > 4 {
            return Err(format_error(format!("a rhythm has {dots} dots")));
        }
        let value = value.ok_or_else(|| format_error("a rhythm has no <NoteValue>".into()))?;
        // The second one is inside the first.
        let tuplet = secondary.or(primary).map(|inner| Tuplet {
            outer: secondary.and(primary),
            ..Tuplet::new(inner.actual, inner.normal)
        });
        Ok(Duration {
            value,
            dots,
            tuplet,
        })
    }

    pub(super) fn read_beat(
        &mut self,
        node: Node,
        rhythms: &HashMap<i64, Duration>,
    ) -> Result<BeatTemplate> {
        let id = gpif_id(node)?;
        let mut duration = None;
        let mut grace = None;
        let mut dynamic = Dynamic::default();
        let mut notes = Vec::new();
        // Pick stroke, brush and arpeggio marks, and a brush's length in MIDI ticks.
        let mut pick = None;
        let mut brush = None;
        let mut arpeggio = None;
        let mut brush_ticks = 0;
        let mut brush_early = 0;
        let mut marks = BeatMarks::default();
        let mut chord = None;
        let mut lyrics = Vec::new();
        let mut free_text = String::new();
        let mut bank = None;
        // Guitar Pro 6 keeps the whammy bar as beat properties.
        let mut gp6_whammy = Gp6Whammy::default();
        for child in elements(node) {
            match child.tag_name().name() {
                "Chord" => chord = text(child).trim().parse().ok(),
                "Bank" => {
                    let name = text(child).trim();
                    if !name.is_empty() {
                        bank = Some(name.to_string());
                    }
                }
                "Lyrics" => {
                    for line in elements(child).filter(|l| l.has_tag_name("Line")) {
                        lyrics.push(text(line).trim().to_string());
                    }
                    lyrics.truncate(model::MAX_LYRIC_LINES);
                    while lyrics.last().is_some_and(String::is_empty) {
                        lyrics.pop();
                    }
                    self.beat_lyrics |= !lyrics.is_empty();
                }
                "Rhythm" => {
                    let rhythm_id: i64 = parse_attr(child, "ref")?
                        .ok_or_else(|| format_error(format!("beat {id} has no rhythm")))?;
                    let rhythm = rhythms
                        .get(&rhythm_id)
                        .ok_or_else(|| missing("beat", id, "rhythm", rhythm_id))?;
                    duration = Some(*rhythm);
                }
                "Notes" => {
                    notes = id_list(text(child))?
                        .into_iter()
                        .filter(|&n| n >= 0)
                        .collect()
                }
                "GraceNotes" => {
                    grace = match text(child) {
                        "BeforeBeat" => Some(Grace::BeforeBeat),
                        "OnBeat" => Some(Grace::OnBeat),
                        other => {
                            self.skip(format!("Beat/GraceNotes {other}"));
                            None
                        }
                    }
                }
                "FreeText" => free_text = model::one_line(text(child)),
                "Dynamic" => match parse_dynamic(text(child)) {
                    Some(d) => dynamic = d,
                    None => self.skip(format!("Beat/Dynamic {}", text(child))),
                },
                "Properties" => {
                    for property in elements(child) {
                        let marked =
                            || child_named(property, "Direction").and_then(|d| direction(text(d)));
                        match property.attribute("name").unwrap_or_default() {
                            // Guitar Pro's pickup selector for its own sound engine.
                            "PrimaryPickupVolume" | "PrimaryPickupTone" => {}
                            "PickStroke" => pick = marked(),
                            "Brush" => brush = marked(),
                            "Slapped" => marks.slap = Some(Slap::Slap),
                            "Popped" => marks.slap = Some(Slap::Pop),
                            "Rasgueado" => {
                                let name = child_text(property, "Rasgueado").unwrap_or_default();
                                marks.rasgueado = Rasgueado::from_name(name);
                                if marks.rasgueado.is_none() {
                                    self.skip(format!("Beat/Property Rasgueado {name}"));
                                }
                            }
                            // Vibrato with the whammy bar.
                            "VibratoWTremBar" => {
                                let name = child_text(property, "Strength").unwrap_or_default();
                                marks.bar_vibrato = Vibrato::from_name(name);
                                if marks.bar_vibrato.is_none() {
                                    self.skip(format!("Beat/Property VibratoWTremBar {name}"));
                                }
                            }
                            name if name.starts_with("WhammyBar") => {
                                if !gp6_whammy.read(name, property)? {
                                    self.skip(format!("Beat/Property {name}"));
                                }
                            }
                            other => self.skip(format!("Beat/Property {other}")),
                        }
                    }
                }
                "Arpeggio" => arpeggio = direction(text(child)),
                // The repeated value as a fraction of a quarter note (#743).
                "Tremolo" => match text(child) {
                    "1/2" => marks.tremolo_picking = 1,
                    "1/4" => marks.tremolo_picking = 2,
                    "1/8" => marks.tremolo_picking = 3,
                    other => self.skip(format!("Beat/Tremolo {other}")),
                },
                "Fadding" => match text(child) {
                    "FadeIn" => marks.fade = Some(Fade::In),
                    "FadeOut" => marks.fade = Some(Fade::Out),
                    "VolumeSwell" => marks.fade = Some(Fade::VolumeSwell),
                    other => self.skip(format!("Beat/Fadding {other}")),
                },
                "Ottavia" => {
                    marks.octave = OctaveSign::from_name(text(child));
                    if marks.octave.is_none() {
                        self.skip(format!("Beat/Ottavia {}", text(child)));
                    }
                }
                "Slashed" => marks.slashed = true,
                "Golpe" => {
                    marks.golpe = Golpe::from_name(text(child));
                    if marks.golpe.is_none() {
                        self.skip(format!("Beat/Golpe {}", text(child)));
                    }
                }
                // The next beat's "destination" says the same.
                "Legato" => marks.legato = child.attribute("origin") == Some("true"),
                "Hairpin" => match text(child) {
                    "Crescendo" => marks.hairpin = Some(Hairpin::Crescendo),
                    "Decrescendo" => marks.hairpin = Some(Hairpin::Decrescendo),
                    other => self.skip(format!("Beat/Hairpin {other}")),
                },
                "Whammy" => {
                    let point = |offset: &str, value: &str| -> Result<(f32, f32)> {
                        Ok((
                            parse_attr(child, offset)?.unwrap_or(0.0),
                            parse_attr(child, value)?.unwrap_or(0.0),
                        ))
                    };
                    marks.whammy = Some(Bend {
                        origin: point("originOffset", "originValue")?,
                        middle1: point("middleOffset1", "middleValue")?,
                        middle2: point("middleOffset2", "middleValue")?,
                        destination: point("destinationOffset", "destinationValue")?,
                    });
                }
                "XProperties" => {
                    for property in elements(child) {
                        // The length of a brush (strum), from the first string to the last,
                        // in MIDI ticks of 960 per quarter (knowledge/gp-file-format.md).
                        if property.attribute("id") == Some("687935489") {
                            brush_ticks = child_named(property, "Int")
                                .and_then(|i| text(i).trim().parse::<i64>().ok())
                                .unwrap_or(0)
                                .max(0);
                        }
                        // Its position in Guitar Pro's window, 0 to 1. Which end means that
                        // the last string is on the beat isn't documented anywhere: taken as 1.
                        if property.attribute("id") == Some("687935490") {
                            let position = child_named(property, "Float")
                                .and_then(|f| text(f).trim().parse::<f64>().ok())
                                .unwrap_or(0.0);
                            let most = f64::from(model::MAX_STRUM_EARLY);
                            brush_early = (position * most).round().clamp(0.0, most) as u16;
                        }
                    }
                }
                // Stem directions and beaming: layout decisions, made by our own layout.
                "TransposedPitchStemOrientation"
                | "ConcertPitchStemOrientation"
                | "UserTransposedPitchStemOrientation" => {}
                other => self.skip(format!("Beat/{other}")),
            }
        }
        let duration = duration.ok_or_else(|| format_error(format!("beat {id} has no rhythm")))?;
        if marks.whammy.is_none() {
            marks.whammy = gp6_whammy.bend();
        }
        // A brush says more than an arpeggio, which says more than a pick direction.
        let stroke = if let Some(direction) = brush {
            Some(Stroke {
                direction,
                kind: StrokeKind::Brush {
                    length: Rational::new(brush_ticks, 3840),
                    early: brush_early,
                },
            })
        } else if let Some(direction) = arpeggio {
            Some(Stroke {
                direction,
                kind: StrokeKind::Arpeggio,
            })
        } else {
            pick.map(|direction| Stroke {
                direction,
                kind: StrokeKind::Pick,
            })
        };
        Ok(BeatTemplate {
            duration,
            grace,
            dynamic,
            stroke,
            marks,
            chord,
            lyrics,
            text: free_text,
            notes,
            bank,
        })
    }

    pub(super) fn read_voice(&mut self, node: Node) -> Result<Vec<i64>> {
        let mut beats = Vec::new();
        for child in elements(node) {
            match child.tag_name().name() {
                "Beats" => {
                    beats = id_list(text(child))?
                        .into_iter()
                        .filter(|&b| b >= 0)
                        .collect();
                }
                other => self.skip(format!("Voice/{other}")),
            }
        }
        Ok(beats)
    }

    pub(super) fn read_bar(&mut self, node: Node) -> Result<BarTemplate> {
        let mut bar = BarTemplate {
            clef: Clef::default(),
            simile: None,
            clef_octave: None,
            voices: Vec::new(),
        };
        for child in elements(node) {
            match child.tag_name().name() {
                "Clef" => {
                    bar.clef = match text(child) {
                        "G2" => Clef::Treble,
                        "F4" => Clef::Bass,
                        "C3" => Clef::Alto,
                        "C4" => Clef::Tenor,
                        "Neutral" => Clef::Neutral,
                        other => {
                            self.skip(format!("Bar/Clef {other}"));
                            Clef::Treble
                        }
                    }
                }
                "Ottavia" => {
                    bar.clef_octave = OctaveSign::from_name(text(child));
                    if bar.clef_octave.is_none() {
                        self.skip(format!("Bar/Ottavia {}", text(child)));
                    }
                }
                "SimileMark" => {
                    bar.simile = match text(child) {
                        "Simple" => Some(Simile::Single),
                        "FirstOfDouble" => Some(Simile::DoubleFirst),
                        "SecondOfDouble" => Some(Simile::DoubleSecond),
                        "None" | "" => None,
                        _ => {
                            self.skip(SIMILE.to_string());
                            None
                        }
                    }
                }
                "Voices" => bar.voices = id_list(text(child))?,
                "XProperties" => {}
                other => self.skip(format!("Bar/{other}")),
            }
        }
        Ok(bar)
    }
}

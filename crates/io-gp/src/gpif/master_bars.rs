// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading master bars and the master track (tempo, order of the tracks).

use super::parse::{
    parse_fermata, parse_fraction, parse_jump, parse_target, parse_time_signature,
    parse_triplet_feel,
};
use super::xml::{child_text, elements, id_list, parse, parse_attr, text};
use super::{Importer, RawTempo, Result};
use model::{Fermata, KeySignature, MasterBar, TempoChange, TripletFeel, set_fermata};
use roxmltree::Node;
use timing::{Rational, TimeSignature};

/// Where in a bar something is, from its position as a fraction of the bar: on a grid of 1/1920
/// of a whole note if it is there as exactly as the file can say it, else on one of 1/1920 of
/// the bar. Both are finer than any note Guitar Pro can write. The answer is a fixed point: its
/// own position gives it again, also in a pickup bar of any length (#765).
pub(crate) fn offset_of(position: f64, bar_length: Rational) -> Rational {
    const GRID: i64 = 1920;
    const NEAR: f64 = 0.0078125;
    let position = position.clamp(0.0, 1.0);
    let on_grid = |offset: f64, near: f64| {
        let steps = offset * GRID as f64;
        let is_near = (steps - steps.round()).abs() < near;
        is_near.then(|| Rational::new(steps.round() as i64, GRID))
    };
    on_grid(position * bar_length.to_f64(), NEAR).unwrap_or_else(|| {
        let share = bar_length * Rational::new((position * GRID as f64).round() as i64, GRID);
        // Twice as wide, so that one at the edge doesn't fall in when it is read again.
        on_grid(share.to_f64(), 2.0 * NEAR).unwrap_or(share)
    })
}

/// A fermata; its place is given in quarter notes, its length as a share. `None` if its kind or
/// place can't be read.
fn read_fermata(node: Node) -> Option<Fermata> {
    let quarters = parse_fraction(child_text(node, "Offset")?)?;
    let length = child_text(node, "Length").and_then(|l| l.parse::<f64>().ok());
    Some(Fermata {
        offset: quarters * Rational::new(1, 4),
        kind: parse_fermata(child_text(node, "Type")?)?,
        gp_length: length.map(|l| (l * 100.0).round().clamp(0.0, 100.0) as u8),
    })
}

pub(super) fn build_tempo_changes(
    im: &mut Importer,
    raw: &[RawTempo],
    lengths: &[Rational],
) -> Result<Vec<TempoChange>> {
    let mut changes = Vec::with_capacity(raw.len());
    for tempo in raw {
        let Some(&length) = lengths.get(tempo.bar) else {
            im.warn("tempo change after the last bar (ignored)");
            continue;
        };
        // Tempo unit codes, from alphaTab's reading of the format (knowledge/gp-file-format.md):
        // 1 = eighth, 2 = quarter, 3 = dotted quarter, 4 = half, 5 = dotted half.
        let beat_unit = match tempo.unit {
            Some(1) => Rational::new(1, 8),
            Some(2) => Rational::new(1, 4),
            Some(3) => Rational::new(3, 8),
            Some(4) => Rational::new(1, 2),
            Some(5) => Rational::new(3, 4),
            Some(_) => {
                im.warn("tempo with an unknown beat unit (read as quarter notes)");
                Rational::new(1, 4)
            }
            None => {
                im.warn("tempo without a beat unit (read as quarter notes)");
                Rational::new(1, 4)
            }
        };
        let offset = offset_of(tempo.position, length);
        changes.push(TempoChange {
            id: im.ids.next_id(),
            bar: tempo.bar,
            offset,
            quarters_per_minute: tempo.beats_per_minute * beat_unit.to_f64() * 4.0,
            beats_per_minute: tempo.beats_per_minute,
            beat_unit,
            ramp_to_next: tempo.linear,
            text: tempo.text.clone(),
        });
    }
    changes.sort_by_key(|c| (c.bar, c.offset));
    Ok(changes)
}

impl Importer {
    /// Reads a master bar; returns it with its section (letter, name) and its bar IDs.
    #[allow(clippy::type_complexity)]
    pub(super) fn read_master_bar(
        &mut self,
        node: Node,
    ) -> Result<(MasterBar, Option<(String, String)>, Vec<i64>)> {
        let mut bar = MasterBar {
            id: self.ids.next_id(),
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            key_signature: KeySignature::default(),
            repeat_start: false,
            repeat_end: None,
            alternate_endings: 0,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel: TripletFeel::None,
            double_bar: false,
            free_time: false,
            fermatas: Vec::new(),
            pickup: false,
        };
        let mut section = None;
        let mut bar_ids = Vec::new();
        let mut fermatas = Vec::new();
        for child in elements(node) {
            match child.tag_name().name() {
                "Time" => bar.time_signature = parse_time_signature(text(child))?,
                "Key" => {
                    let accidentals = child_text(child, "AccidentalCount").unwrap_or("0");
                    bar.key_signature = KeySignature {
                        accidentals: parse(accidentals)?,
                        minor: child_text(child, "Mode")
                            .is_some_and(|m| m.eq_ignore_ascii_case("minor")),
                    };
                }
                "Bars" => bar_ids = id_list(text(child))?,
                "Section" => {
                    section = Some((
                        child_text(child, "Letter").unwrap_or_default().to_string(),
                        child_text(child, "Text").unwrap_or_default().to_string(),
                    ));
                }
                "Repeat" => {
                    bar.repeat_start = child.attribute("start") == Some("true");
                    if child.attribute("end") == Some("true") {
                        bar.repeat_end = Some(parse_attr(child, "count")?.unwrap_or(2));
                    }
                }
                "AlternateEndings" => {
                    for ending in id_list(text(child))? {
                        if (1..=32).contains(&ending) {
                            bar.alternate_endings |= 1 << (ending - 1);
                        }
                    }
                }
                "Directions" => {
                    for direction in elements(child) {
                        let value = text(direction);
                        match direction.tag_name().name() {
                            "Target" => match parse_target(value) {
                                Some(t) => bar.targets.push(t),
                                None => self.skip(format!("MasterBar/Directions/Target {value}")),
                            },
                            "Jump" => match parse_jump(value) {
                                Some(j) => bar.jumps.push(j),
                                None => self.skip(format!("MasterBar/Directions/Jump {value}")),
                            },
                            other => self.skip(format!("MasterBar/Directions/{other}")),
                        }
                    }
                }
                "TripletFeel" => match parse_triplet_feel(text(child)) {
                    Some(feel) => bar.triplet_feel = feel,
                    None => self.skip(format!("MasterBar/TripletFeel {}", text(child))),
                },
                "DoubleBar" => bar.double_bar = true,
                "FreeTime" => bar.free_time = true,
                "Fermatas" => fermatas.extend(elements(child).map(read_fermata)),
                // Beaming rules and display scale: layout, made by our own layout.
                "XProperties" => {}
                other => self.skip(format!("MasterBar/{other}")),
            }
        }
        let length = bar.time_signature.bar_length();
        for fermata in fermatas {
            match fermata.filter(|f| f.offset >= Rational::ZERO && f.offset < length) {
                Some(fermata) => set_fermata(&mut bar.fermatas, fermata),
                None => self.skip("MasterBar/Fermatas/Fermata".to_string()),
            }
        }
        Ok((bar, section, bar_ids))
    }

    /// Reads the track order and the tempo automations.
    pub(super) fn read_master_track(
        &mut self,
        node: Node,
    ) -> Result<(Option<Vec<i64>>, Vec<RawTempo>)> {
        let mut order = None;
        let mut tempo = Vec::new();
        for child in elements(node) {
            match child.tag_name().name() {
                "Tracks" => order = Some(id_list(text(child))?),
                "Anacrusis" => self.pickup = true,
                "Automations" => {
                    for automation in elements(child) {
                        let kind = child_text(automation, "Type").unwrap_or_default();
                        if kind != "Tempo" {
                            self.skip(format!("MasterTrack/Automation {kind}"));
                            continue;
                        }
                        let mut values = child_text(automation, "Value")
                            .unwrap_or_default()
                            .split_whitespace();
                        let bar: i64 = parse(child_text(automation, "Bar").unwrap_or("0"))?;
                        if bar < 0 {
                            continue;
                        }
                        tempo.push(RawTempo {
                            bar: bar as usize,
                            position: parse(child_text(automation, "Position").unwrap_or("0"))?,
                            beats_per_minute: parse(values.next().unwrap_or_default())?,
                            unit: values.next().map(parse).transpose()?,
                            linear: child_text(automation, "Linear") == Some("true"),
                            text: child_text(automation, "Text")
                                .unwrap_or_default()
                                .to_string(),
                        });
                    }
                }
                // Guitar Pro's master effects.
                "RSE" => {}
                other => self.skip(format!("MasterTrack/{other}")),
            }
        }
        Ok((order, tempo))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_in_a_bar() {
        // In a bar of 3/4 a step of the grid is 1/1440 of the bar.
        let offset = |steps: f64| offset_of(steps / 1440.0, Rational::new(3, 4));
        assert_eq!(offset(1.0), Rational::new(1, 1920));
        assert_eq!(offset(480.0), Rational::new(1, 4));
        assert_eq!(offset(1.005), Rational::new(1, 1920));
        assert_eq!(offset(0.995), Rational::new(1, 1920));
        // Not on it: a share of the bar.
        assert_eq!(offset(1.0078125), Rational::new(1, 2560));
        assert_eq!(offset(1.5), Rational::new(2, 2560));
        assert_eq!(offset(2000.0), Rational::new(3, 4));
        assert_eq!(offset(-1.0), Rational::ZERO);
    }

    #[test]
    fn a_place_stays_where_it_is_when_read_again() {
        // 346283/327680 is a share of this bar, and almost 2029/1920 (#765).
        let length = Rational::new(346283, 1024);
        let share = 6.0 / 1920.0;
        assert_eq!(
            length * Rational::new(6, 1920),
            Rational::new(346283, 327680)
        );
        // Just beside the share: too far from the grid itself, but the share isn't.
        let beside = share + 0.01 / 1920.0 / length.to_f64();
        assert_eq!(offset_of(beside, length), Rational::new(2029, 1920));
        assert_eq!(offset_of(share, length), Rational::new(2029, 1920));
        // A share at the edge of what counts as near: 6515.0078125 steps.
        let place = offset_of(0.5386826642620988, Rational::new(1613, 256));
        assert_eq!(place, Rational::new(6515, 1920));
    }

    proptest::proptest! {
        #[test]
        fn any_place_is_a_fixed_point(position in 0.0..=1.0, num in 1i64..4096, den in 0u32..12) {
            let length = Rational::new(num, 1 << den);
            let once = offset_of(position, length);
            proptest::prop_assert_eq!(offset_of(once.to_f64() / length.to_f64(), length), once);
        }
    }
}

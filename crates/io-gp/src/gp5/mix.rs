// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Mix table changes and the volume and pan lanes made from them, and the placing of a position into the bars.

use super::{Gp5, MixChange, MixPoint, Result};
use model::IdGen;
use timing::Rational;

/// The volume and balance lanes of a track from its mix table changes (ADR 0008): the
/// volume in dB relative to the track's start volume, the pan itself. A change that takes
/// beats is a straight ramp from the value held until then, over that many quarter notes.
pub(super) fn mix_lanes(
    ids: &mut IdGen,
    track: model::Id,
    start: (Option<f32>, Option<f32>),
    volume: &[MixPoint],
    balance: &[MixPoint],
    master_bars: &[model::MasterBar],
) -> Vec<model::AutomationLane> {
    use model::{AutomationTarget, CurveShape};
    let start_db = start.0.map_or(0.0, model::db_from_gp_fader);
    let to_volume = |v: u8| {
        (model::db_from_gp_fader(f32::from(v.min(16)) / 16.0) - start_db)
            .clamp(model::VOLUME_MIN_DB, model::VOLUME_MAX_DB)
    };
    let to_pan = |v: u8| ((f32::from(v.min(16)) - 8.0) / 8.0).clamp(-1.0, 1.0);
    let mut lanes = Vec::new();
    for (target, start_value, points, convert) in [
        (
            AutomationTarget::TrackVolume(track),
            0.0,
            volume,
            &to_volume as &dyn Fn(u8) -> f32,
        ),
        (
            AutomationTarget::TrackPan(track),
            start.1.unwrap_or(0.0),
            balance,
            &to_pan,
        ),
    ] {
        let mut changes = Vec::new();
        let mut held = start_value;
        for point in points {
            let (bar, offset) = locate(master_bars, point.bar, point.position);
            let value = convert(point.value);
            if point.beats > 0 {
                changes.push(crate::automation::Change {
                    bar,
                    offset,
                    value: held,
                    shape: CurveShape::Linear,
                });
                let (bar, offset) = locate(
                    master_bars,
                    point.bar,
                    point.position + Rational::new(i64::from(point.beats), 4),
                );
                changes.push(crate::automation::Change {
                    bar,
                    offset,
                    value,
                    shape: CurveShape::Step,
                });
            } else {
                changes.push(crate::automation::Change {
                    bar,
                    offset,
                    value,
                    shape: CurveShape::Step,
                });
            }
            held = value;
        }
        lanes.extend(crate::automation::lane(
            ids,
            target,
            (start_value, CurveShape::Step),
            changes,
            master_bars.len(),
        ));
    }
    lanes
}

/// The bar and offset `position` whole notes after the start of master bar `bar`, carrying
/// over into the following bars; behind the last bar the bar index is `master_bars.len()`.
fn locate(
    master_bars: &[model::MasterBar],
    mut bar: usize,
    mut position: Rational,
) -> (usize, Rational) {
    while let Some(master) = master_bars.get(bar) {
        let length = master.time_signature.bar_length();
        if position < length {
            break;
        }
        position = position - length;
        bar += 1;
    }
    (bar, position)
}

impl Gp5<'_> {
    /// Reads a mix table change: the tempo, volume and balance it sets (with the beats the
    /// change takes). The other settings are not imported.
    pub(super) fn read_mix_table(&mut self) -> Result<MixChange> {
        let d = &mut self.data;
        let instrument = d.i8()?;
        if self.version >= 500 {
            d.skip(16)?; // RSE sound bank
        }
        let mut changes = [0i8; 6]; // volume, balance, chorus, reverb, phaser, tremolo
        for change in &mut changes {
            *change = d.i8()?;
        }
        let tempo_name = if self.version >= 500 {
            d.string_int_byte()?
        } else {
            String::new()
        };
        let tempo = d.i32()?;
        let mut beats = [0u8; 6];
        for (k, &change) in changes.iter().enumerate() {
            if change >= 0 {
                beats[k] = d.u8()?; // how many beats the change takes
            }
        }
        if tempo >= 0 {
            d.skip(1)?;
            if self.version >= 510 {
                d.skip(1)?; // hide tempo
            }
        }
        if self.version >= 400 {
            d.skip(1)?; // which changes apply to all tracks
        }
        if self.version >= 500 {
            d.skip(1)?; // wah pedal
        }
        if self.version >= 510 {
            d.string_int_byte()?; // RSE effect name
            d.string_int_byte()?; // RSE effect category
        }
        // A new instrument is a sound change (S8, #230); chorus, reverb, phaser and tremolo
        // are effect sends Taktloft's mixer doesn't have.
        if instrument >= 0 {
            self.skip("Beat/MixTableChange instrument (sound changes)");
        }
        if changes[2..].iter().any(|&c| c >= 0) {
            self.skip("Beat/MixTableChange effects (chorus, reverb, phaser, tremolo)");
        }
        let setting = |k: usize| (changes[k] >= 0).then(|| (changes[k] as u8, beats[k]));
        Ok(MixChange {
            tempo: (tempo > 0).then_some((tempo, tempo_name)),
            volume: setting(0),
            balance: setting(1),
        })
    }
}

#[cfg(test)]
mod locate_tests {
    use super::*;
    use model::TripletFeel;
    use timing::TimeSignature;

    fn bars(n: usize) -> Vec<model::MasterBar> {
        (0..n)
            .map(|i| model::MasterBar {
                id: model::Id {
                    origin: 0,
                    counter: i as u32,
                },
                time_signature: TimeSignature {
                    numerator: 4,
                    denominator: 4,
                },
                key_signature: model::KeySignature::default(),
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
            })
            .collect()
    }

    #[test]
    fn mix_table_changes_become_relative_volume_and_pan_lanes() {
        let mut ids = IdGen::default();
        let bars = bars(3);
        let track = model::Id {
            origin: 0,
            counter: 77,
        };
        let point = |bar, value, beats| MixPoint {
            bar,
            position: Rational::new(1, 2),
            value,
            beats,
        };
        // The channel starts at volume 13 of 16 and centred. The volume drops to 6 of 16
        // at once in bar 0; in bar 1 it rises back over 4 beats (one bar). The pan swings
        // right in bar 2.
        let lanes = mix_lanes(
            &mut ids,
            track,
            (Some(13.0 / 16.0), Some(0.0)),
            &[point(0, 6, 0), point(1, 13, 4)],
            &[point(2, 16, 0)],
            &bars,
        );
        assert_eq!(lanes.len(), 2);
        let volume: Vec<_> = lanes[0]
            .points
            .iter()
            .map(|p| (p.bar, p.offset, p.value.round() as i32, p.shape))
            .collect();
        use model::CurveShape::{Linear, Step};
        let half = Rational::new(1, 2);
        assert_eq!(
            volume,
            [
                (0, Rational::ZERO, 0, Step),
                (0, half, -13, Step),
                // From the held value, linear over a whole bar, to the start value again.
                (1, half, -13, Linear),
                (2, half, 0, Step),
            ]
        );
        assert_eq!(lanes[1].target, model::AutomationTarget::TrackPan(track));
        let pan: Vec<_> = lanes[1].points.iter().map(|p| (p.bar, p.value)).collect();
        assert_eq!(pan, [(0, 0.0), (2, 1.0)]);
    }

    #[test]
    fn positions_carry_over_into_the_next_bars() {
        let bars = bars(3);
        assert_eq!(
            locate(&bars, 0, Rational::new(1, 2)),
            (0, Rational::new(1, 2))
        );
        assert_eq!(
            locate(&bars, 0, Rational::new(5, 4)),
            (1, Rational::new(1, 4))
        );
        assert_eq!(locate(&bars, 1, Rational::new(2, 1)), (3, Rational::ZERO));
    }
}

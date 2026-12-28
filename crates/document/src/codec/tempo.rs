// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tempo changes and automation lanes.

use super::tables::CURVE_SHAPES;
use super::{OLD_SILENCE_DB, Reader, Result, Writer};
use model::{AutomationTarget, Id, TempoChange};
use model::{CurveShape, VOLUME_MIN_DB};
use timing::Rational;

/// Format version of tempo changes: version 2 added the tempo text. Only a change with text is
/// written as version 2, so an older build refuses exactly those as too new instead of
/// dropping the text.
const TEMPO_VERSION: u8 = 2;

/// A tempo change as stored: anchored to a master bar by ID. The read model's
/// [`TempoChange`] holds the bar's index instead.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredTempo {
    pub bar: Id,
    /// `change.bar` is not stored and is 0 after decoding.
    pub change: TempoChange,
}

pub fn encode_tempo(change: &TempoChange, bar: Id) -> Vec<u8> {
    let version = if change.text.is_empty() {
        1
    } else {
        TEMPO_VERSION
    };
    let mut w = Writer::with_version(80 + change.text.len(), version);
    w.id(change.id);
    w.id(bar);
    w.rational(change.offset);
    w.f64(change.quarters_per_minute);
    w.f64(change.beats_per_minute);
    w.rational(change.beat_unit);
    w.u8(u8::from(change.ramp_to_next));
    if version >= TEMPO_VERSION {
        w.text(&change.text);
    }
    w.bytes
}

pub fn decode_tempo(bytes: &[u8]) -> Result<StoredTempo> {
    let (mut r, version) = Reader::with_versions(bytes, "tempo change", TEMPO_VERSION)?;
    let id = r.id()?;
    let bar = r.id()?;
    let offset = r.rational()?;
    let quarters_per_minute = r.f64()?;
    let beats_per_minute = r.f64()?;
    let beat_unit = r.rational()?;
    let ramp_to_next = r.u8()? != 0;
    let text = if version >= TEMPO_VERSION {
        r.text()?
    } else {
        String::new()
    };
    r.finish()?;
    Ok(StoredTempo {
        bar,
        change: TempoChange {
            id,
            bar: 0,
            offset,
            quarters_per_minute,
            beats_per_minute,
            beat_unit,
            ramp_to_next,
            text,
        },
    })
}

// ---- Automation lanes -----------------------------------------------------------------------

/// One breakpoint as stored: its master bar by ID, so inserting or deleting bars moves it with
/// the bar (a point whose bar is gone is hidden, and back with the bar on undo).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StoredPoint {
    pub id: Id,
    pub bar: Id,
    pub offset: Rational,
    pub value: f32,
    pub shape: CurveShape,
}

/// An automation lane as stored: one value per lane (ADR 0008).
#[derive(Clone, Debug, PartialEq)]
pub struct StoredLane {
    pub id: Id,
    pub target: AutomationTarget,
    pub points: Vec<StoredPoint>,
}

/// Format version of automation lanes: version 2 added the volume of a drum and volumes down to
/// -100 dB; in version 1 -60 dB was silence (see [`silence_held`]).
const LANE_VERSION: u8 = 2;

/// The target is a tag byte (0 master volume, 1 track volume, 2 track pan, 3 a drum's volume;
/// new targets are added at the end) followed by the track's ID for the track targets, and for
/// a drum its MIDI key.
pub fn encode_automation(lane: &StoredLane) -> Vec<u8> {
    let mut w = Writer::with_version(32 + lane.points.len() * 45, LANE_VERSION);
    w.id(lane.id);
    match lane.target {
        AutomationTarget::MasterVolume => w.u8(0),
        AutomationTarget::TrackVolume(track) => {
            w.u8(1);
            w.id(track);
        }
        AutomationTarget::DrumVolume(track, key) => {
            w.u8(3);
            w.id(track);
            w.u8(key);
        }
        AutomationTarget::TrackPan(track) => {
            w.u8(2);
            w.id(track);
        }
    }
    w.u32(lane.points.len() as u32);
    for point in &lane.points {
        w.id(point.id);
        w.id(point.bar);
        w.rational(point.offset);
        w.f32(point.value);
        w.u8(point.shape as u8);
    }
    w.bytes
}

pub fn decode_automation(bytes: &[u8]) -> Result<StoredLane> {
    let (mut r, version) = Reader::with_versions(bytes, "automation lane", LANE_VERSION)?;
    let id = r.id()?;
    let target = match r.u8()? {
        0 => AutomationTarget::MasterVolume,
        1 => AutomationTarget::TrackVolume(r.id()?),
        2 => AutomationTarget::TrackPan(r.id()?),
        3 => {
            let track = r.id()?;
            let key = r.u8()?;
            if key >= 128 {
                return Err(r.damaged());
            }
            AutomationTarget::DrumVolume(track, key)
        }
        _ => return Err(r.damaged()),
    };
    let count = r.u32()? as usize;
    // Every point takes at least 45 bytes: a count that can't be true is damage, not a reason
    // to reserve gigabytes.
    if count > bytes.len() / 45 {
        return Err(r.damaged());
    }
    let mut points = Vec::with_capacity(count);
    for _ in 0..count {
        let point_id = r.id()?;
        let bar = r.id()?;
        let offset = r.rational()?;
        let value = r.f32()?;
        let shape = r.lookup(&CURVE_SHAPES)?;
        if !value.is_finite() {
            return Err(r.damaged());
        }
        points.push(StoredPoint {
            id: point_id,
            bar,
            offset,
            value,
            shape,
        });
    }
    r.finish()?;
    if version == 1 && !matches!(target, AutomationTarget::TrackPan(_)) {
        silence_held(&mut points);
    }
    Ok(StoredLane { id, target, points })
}

/// Where a version 1 lane holds its bottom, it was silent, and is again. Where a curve leads
/// down to it or up from it the point stays at -60 dB, a thousandth of the full level: moving
/// it would change how fast the whole fade goes.
fn silence_held(points: &mut [StoredPoint]) {
    let silent: Vec<bool> = (points.iter()).map(|p| p.value <= OLD_SILENCE_DB).collect();
    // Whether the value holds from point `i` to the next.
    let holds = |i: usize, points: &[StoredPoint]| {
        points[i].shape == CurveShape::Step || silent.get(i + 1).is_none_or(|next| *next)
    };
    for i in 0..points.len() {
        let before = i == 0 || silent[i - 1] || points[i - 1].shape == CurveShape::Step;
        if silent[i] && before && holds(i, points) {
            points[i].value = VOLUME_MIN_DB;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{DecodeError, id};
    use timing::Rational;

    #[test]
    fn automation_lanes_round_trip() {
        let lane = StoredLane {
            id: id(1),
            target: AutomationTarget::TrackPan(id(9)),
            points: vec![
                StoredPoint {
                    id: id(2),
                    bar: id(3),
                    offset: Rational::new(1, 8),
                    value: -0.25,
                    shape: CurveShape::SCurve,
                },
                StoredPoint {
                    id: id(4),
                    bar: id(5),
                    offset: Rational::ZERO,
                    value: 1.0,
                    shape: CurveShape::Step,
                },
            ],
        };
        assert_eq!(decode_automation(&encode_automation(&lane)), Ok(lane));
        for target in [
            AutomationTarget::MasterVolume,
            AutomationTarget::TrackVolume(id(7)),
            AutomationTarget::DrumVolume(id(7), 42),
        ] {
            let lane = StoredLane {
                id: id(8),
                target,
                points: Vec::new(),
            };
            assert_eq!(decode_automation(&encode_automation(&lane)), Ok(lane));
        }
    }

    #[test]
    fn an_old_lane_is_silent_where_it_held_the_bottom() {
        use CurveShape::{Linear, Step};
        let read = |target, version, points: &[(f32, CurveShape)]| -> Vec<f32> {
            let lane = StoredLane {
                id: id(1),
                target,
                points: (points.iter().zip(2..))
                    .map(|(&(value, shape), n)| StoredPoint {
                        id: id(n),
                        bar: id(n + 100),
                        offset: Rational::ZERO,
                        value,
                        shape,
                    })
                    .collect(),
            };
            let mut bytes = encode_automation(&lane);
            bytes[0] = version;
            let lane = decode_automation(&bytes).unwrap();
            lane.points.iter().map(|p| p.value).collect()
        };
        let volume = AutomationTarget::TrackVolume(id(7));
        let gap = [(0.0, Step), (-60.0, Step), (-3.0, Step)];
        assert_eq!(read(volume, 1, &gap), [0.0, -100.0, -3.0]);
        assert_eq!(read(volume, 2, &gap), [0.0, -60.0, -3.0]);
        assert_eq!(read(AutomationTarget::MasterVolume, 1, &gap)[1], -100.0);
        // Silent throughout, whatever the shape between.
        let flat = [(-60.0, Linear), (-60.0, Linear)];
        assert_eq!(read(volume, 1, &flat), [-100.0, -100.0]);
        // A fade keeps its shape at both ends.
        let out = [(0.0, Linear), (-60.0, Step)];
        assert_eq!(read(volume, 1, &out), [0.0, -60.0]);
        let into = [(-60.0, Linear), (0.0, Step)];
        assert_eq!(read(volume, 1, &into), [-60.0, 0.0]);
        // A pan has no silence.
        let pan = AutomationTarget::TrackPan(id(7));
        assert_eq!(read(pan, 1, &gap), [0.0, -60.0, -3.0]);
    }

    #[test]
    fn damaged_automation_is_refused() {
        let lane = StoredLane {
            id: id(1),
            target: AutomationTarget::MasterVolume,
            points: vec![StoredPoint {
                id: id(2),
                bar: id(3),
                offset: Rational::ZERO,
                value: 0.0,
                shape: CurveShape::Linear,
            }],
        };
        let bytes = encode_automation(&lane);
        assert!(decode_automation(&bytes[..bytes.len() - 1]).is_err());
        let mut more = bytes.clone();
        more.push(0);
        assert!(decode_automation(&more).is_err());
        let mut newer = bytes.clone();
        newer[0] = LANE_VERSION + 1;
        assert!(matches!(
            decode_automation(&newer),
            Err(DecodeError::NewerVersion { .. })
        ));
        // A point count larger than the value could hold.
        let mut huge = bytes;
        huge[1 + 12 + 1..1 + 12 + 1 + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode_automation(&huge).is_err());
    }

    #[test]
    fn tempo_changes_round_trip() {
        let change = TempoChange {
            id: id(7),
            bar: 0,
            offset: Rational::new(3, 8),
            quarters_per_minute: 187.5,
            beats_per_minute: 125.0,
            beat_unit: Rational::new(3, 8),
            ramp_to_next: true,
            text: String::new(),
        };
        let bytes = encode_tempo(&change, id(8));
        // Without text, the value stays version 1, which older builds read.
        assert_eq!(bytes[0], 1);
        assert_eq!(
            decode_tempo(&bytes),
            Ok(StoredTempo {
                bar: id(8),
                change: change.clone()
            })
        );

        let with_text = TempoChange {
            text: "Half time feel".into(),
            ..change
        };
        let bytes = encode_tempo(&with_text, id(8));
        assert_eq!(bytes[0], TEMPO_VERSION);
        assert_eq!(
            decode_tempo(&bytes),
            Ok(StoredTempo {
                bar: id(8),
                change: with_text
            })
        );
        let mut newer = bytes.clone();
        newer[0] = TEMPO_VERSION + 1;
        assert_eq!(
            decode_tempo(&newer),
            Err(DecodeError::NewerVersion {
                what: "tempo change",
                version: TEMPO_VERSION + 1
            })
        );
    }
}

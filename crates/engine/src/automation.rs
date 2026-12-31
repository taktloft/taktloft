// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The automation lanes' API (ADR 0008): all lanes as JSON (read), and one change to a lane
//! (write: add, replace the points, upsert by target, remove), each one undo step. Like every
//! write of the panels' API it answers with the binary update.

use std::time::Instant;

use document::{Op, PointAt};
use model::{AutomationLane, AutomationTarget, CurveShape, Id};
use serde::{Deserialize, Serialize};
use timing::Rational;
use ts_rs::TS;

use crate::api::{IdText, parse};
use crate::protocol::Extras;
use crate::{Engine, Error, micros};

/// The names of the targets in JSON.
const MASTER: &str = "masterVolume";
const TRACK_VOLUME: &str = "trackVolume";
const TRACK_PAN: &str = "trackPan";

/// The names of the targets, for the TypeScript union (`crate::typescript`).
pub const TARGET_NAMES: [&str; 3] = [MASTER, TRACK_VOLUME, TRACK_PAN];

/// A point in a request. `bar` is the index of the master bar.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PointJson {
    /// Keeps the identity of a point that exists; without it the point is new.
    #[serde(default)]
    pub id: Option<IdText>,
    pub bar: usize,
    /// Whole notes into the bar: `[numerator, denominator]`.
    pub offset: [i64; 2],
    pub value: f32,
    /// `"step"`, `"linear"`, `"exponential"` or `"sCurve"`.
    #[serde(default = "linear")]
    pub shape: String,
}

fn linear() -> String {
    "linear".to_string()
}

/// A write to the lanes.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum AutomationSet {
    /// Adds the lane of a target (it must not have one).
    Add {
        target: String,
        /// The track's ID for the track targets.
        #[serde(default)]
        track: Option<IdText>,
        #[serde(default)]
        points: Vec<PointJson>,
    },
    /// Replaces the points of a lane.
    Set {
        lane: IdText,
        points: Vec<PointJson>,
    },
    /// Replaces the points of the target's lane, adding the lane first if there is none.
    Put {
        target: String,
        #[serde(default)]
        track: Option<IdText>,
        points: Vec<PointJson>,
    },
    /// Removes a lane with its points.
    Remove { lane: IdText },
}

/// A write with the song's revision it was worked out from ([`AutomationData::revision`]): if the
/// song has changed since, it is refused (issue #904).
#[derive(Clone, Debug, Deserialize)]
struct AutomationWrite {
    #[serde(default)]
    revision: Option<u64>,
    #[serde(flatten)]
    set: AutomationSet,
}

fn target(name: &str, track: &Option<IdText>) -> Result<AutomationTarget, Error> {
    let track = || -> Result<Id, Error> {
        track
            .as_ref()
            .ok_or_else(|| Error::Request("this target needs a track".into()))?
            .id()
    };
    match name {
        MASTER => Ok(AutomationTarget::MasterVolume),
        TRACK_VOLUME => Ok(AutomationTarget::TrackVolume(track()?)),
        TRACK_PAN => Ok(AutomationTarget::TrackPan(track()?)),
        other => {
            let key = other
                .strip_prefix("drumVolume")
                .and_then(|v| v.parse::<u8>().ok())
                .filter(|v| *v < 128)
                .ok_or_else(|| Error::Request(format!("not an automation target: {other}")))?;
            Ok(AutomationTarget::DrumVolume(track()?, key))
        }
    }
}

fn target_name(target: AutomationTarget) -> String {
    match target {
        AutomationTarget::MasterVolume => MASTER,
        AutomationTarget::TrackVolume(_) => TRACK_VOLUME,
        AutomationTarget::TrackPan(_) => TRACK_PAN,
        AutomationTarget::DrumVolume(_, key) => return format!("drumVolume{key}"),
    }
    .into()
}

/// A point of a lane, as the lane panel reads it.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LanePointJson {
    pub id: String,
    /// The master bar's index.
    pub bar: usize,
    pub bar_id: String,
    /// Whole notes into the bar: `[numerator, denominator]`.
    pub offset: [i64; 2],
    pub value: f64,
    #[ts(type = "CurveShapeName")]
    pub shape: &'static str,
}

/// An automation lane with its points.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AutomationLaneJson {
    pub id: String,
    #[ts(type = "AutomationTargetName")]
    pub target: String,
    /// The track's ID, null for the master.
    pub track: Option<String>,
    pub track_index: Option<usize>,
    #[ts(type = r#""dB" | "pan""#)]
    pub unit: &'static str,
    pub min: f64,
    pub max: f64,
    /// Ordered by position.
    pub points: Vec<LanePointJson>,
}

/// A tempo change, as the lane panel draws the tempo track.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TempoPointJson {
    pub id: String,
    /// The master bar's index.
    pub bar: usize,
    /// Whole notes into the bar: `[numerator, denominator]`.
    pub offset: [i64; 2],
    pub beats_per_minute: f64,
    pub quarters_per_minute: f64,
    pub beat_unit: [i64; 2],
    /// The tempo moves to the next change's over the bars between.
    pub ramp: bool,
}

/// All automation lanes and what the lane panel draws them on (`Engine::automation`).
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AutomationData {
    /// Counts the song's changes: a write names the revision it was worked out from (issue #904).
    #[ts(as = "f64")]
    pub revision: u64,
    /// The length of each master bar in whole notes.
    pub bars: Vec<[i64; 2]>,
    pub bar_ids: Vec<String>,
    /// The track IDs, by index.
    pub tracks: Vec<String>,
    /// Each master bar's time signature: the denominator is the beat.
    pub signatures: Vec<[u8; 2]>,
    /// The tempo changes in order. The tempo is not a lane (it is `Score::tempo_changes`).
    pub tempo: Vec<TempoPointJson>,
    pub lanes: Vec<AutomationLaneJson>,
}

fn lane_json(lane: &AutomationLane, score: &model::Score) -> AutomationLaneJson {
    let (min, max) = lane.target.range();
    let track = lane.target.track();
    AutomationLaneJson {
        id: lane.id.to_string(),
        target: target_name(lane.target),
        track: track.map(|t| t.to_string()),
        track_index: track.and_then(|t| score.tracks.iter().position(|x| x.id == t)),
        unit: if lane.target.is_volume() { "dB" } else { "pan" },
        min: f64::from(min),
        max: f64::from(max),
        points: lane
            .points
            .iter()
            .map(|p| LanePointJson {
                id: p.id.to_string(),
                bar: p.bar,
                bar_id: score.master_bars[p.bar].id.to_string(),
                offset: [p.offset.num(), p.offset.den()],
                value: f64::from(p.value),
                shape: p.shape.name(),
            })
            .collect(),
    }
}

fn points(score: &model::Score, json: &[PointJson]) -> Result<Vec<PointAt>, Error> {
    json.iter()
        .map(|p| {
            let bar = score
                .master_bars
                .get(p.bar)
                .ok_or_else(|| Error::Request(format!("there is no bar {}", p.bar)))?;
            if p.offset[1] <= 0 {
                return Err(Error::Request(
                    "an offset needs a positive denominator".into(),
                ));
            }
            Ok(PointAt {
                id: p.id.as_ref().map(IdText::id).transpose()?,
                bar: bar.id,
                offset: Rational::new(p.offset[0], p.offset[1]),
                value: p.value,
                shape: CurveShape::from_name(&p.shape)
                    .ok_or_else(|| Error::Request(format!("not a curve shape: {}", p.shape)))?,
            })
        })
        .collect()
}

impl Engine {
    /// All automation lanes and what the lane panel draws them on, as [`AutomationData`]
    /// JSON. `target` is `"masterVolume"`, `"trackVolume"` or `"trackPan"`; volumes are in dB
    /// (-100 to 6, the lane adds to the fader), pans -1 to 1 (the lane replaces the fader's).
    /// Points are ordered by position.
    pub fn automation(&self) -> String {
        let score = self.document.score();
        let data = AutomationData {
            revision: self.revision(),
            lanes: score
                .automation
                .iter()
                .map(|l| lane_json(l, score))
                .collect(),
            bars: (0..score.master_bars.len())
                .map(|bar| {
                    let length = score.bar_length(bar);
                    [length.num(), length.den()]
                })
                .collect(),
            tracks: score.tracks.iter().map(|t| t.id.to_string()).collect(),
            bar_ids: score.master_bars.iter().map(|b| b.id.to_string()).collect(),
            signatures: score
                .master_bars
                .iter()
                .map(|b| [b.time_signature.numerator, b.time_signature.denominator])
                .collect(),
            tempo: score
                .tempo_changes
                .iter()
                .map(|c| TempoPointJson {
                    id: c.id.to_string(),
                    bar: c.bar,
                    offset: [c.offset.num(), c.offset.den()],
                    beats_per_minute: c.beats_per_minute,
                    quarters_per_minute: c.quarters_per_minute,
                    beat_unit: [c.beat_unit.num(), c.beat_unit.den()],
                    ramp: c.ramp_to_next,
                })
                .collect(),
        };
        crate::to_json(&data)
    }

    /// Changes a lane as one undo step and answers with the update. Refusals (a value out of
    /// range, a target that has a lane, a lane that doesn't exist) change nothing.
    pub fn automation_set(&mut self, request: &str) -> Result<Vec<u8>, Error> {
        let started = Instant::now();
        let AutomationWrite {
            revision,
            set: request,
        } = parse(request)?;
        self.unchanged_since(revision)?;
        let score = self.document.score();
        let ops: Vec<Op> = match &request {
            AutomationSet::Add {
                target: name,
                track,
                points: given,
            } => vec![Op::AddAutomationLane {
                target: target(name, track)?,
                points: points(score, given)?,
            }],
            AutomationSet::Set {
                lane,
                points: given,
            } => vec![Op::SetAutomationPoints {
                lane: lane.id()?,
                points: points(score, given)?,
            }],
            AutomationSet::Put {
                target: name,
                track,
                points: given,
            } => {
                let target = target(name, track)?;
                let points = points(score, given)?;
                match score.automation.iter().find(|l| l.target == target) {
                    Some(lane) => vec![Op::SetAutomationPoints {
                        lane: lane.id,
                        points,
                    }],
                    None => vec![Op::AddAutomationLane { target, points }],
                }
            }
            AutomationSet::Remove { lane } => vec![Op::RemoveAutomationLane { lane: lane.id()? }],
        };
        self.document.apply_group(ops)?;
        let operation = micros(started);
        let layout_started = Instant::now();
        let (flags, columns) = self.relayout();
        let layout_time = micros(layout_started);
        Ok(self.encode(
            flags,
            &columns,
            operation,
            layout_time,
            started,
            Extras::default(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use model::CurveShape;
    use serde_json::{Value, json};

    use crate::Engine;

    fn keys(value: &Value) -> Vec<&str> {
        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        keys
    }

    /// The names of the fields are what the lane panel reads (`AutomationData` and its parts,
    /// generated into ui/src/bridge/api.gen.ts).
    #[test]
    fn the_read_has_the_fields_and_values_the_lane_panel_reads() {
        let mut engine = Engine::demo();
        let put = json!({"op": "put", "target": "masterVolume", "points": [
            {"bar": 1, "offset": [1, 4], "value": -3.5, "shape": "sCurve"}]});
        engine.automation_set(&put.to_string()).unwrap();
        let read: Value = serde_json::from_str(&engine.automation()).unwrap();
        assert_eq!(
            keys(&read),
            [
                "barIds",
                "bars",
                "lanes",
                "revision",
                "signatures",
                "tempo",
                "tracks"
            ]
        );
        assert_eq!(read["bars"][0], json!([1, 1]));
        assert_eq!(read["signatures"][0], json!([4, 4]));
        assert_eq!(
            keys(&read["tempo"][0]),
            [
                "bar",
                "beatUnit",
                "beatsPerMinute",
                "id",
                "offset",
                "quartersPerMinute",
                "ramp"
            ]
        );
        let lane = &read["lanes"][0];
        assert_eq!(
            keys(lane),
            [
                "id",
                "max",
                "min",
                "points",
                "target",
                "track",
                "trackIndex",
                "unit"
            ]
        );
        assert_eq!(
            (
                &lane["target"],
                &lane["track"],
                &lane["trackIndex"],
                &lane["unit"]
            ),
            (
                &json!("masterVolume"),
                &Value::Null,
                &Value::Null,
                &json!("dB")
            )
        );
        assert_eq!((&lane["min"], &lane["max"]), (&json!(-100.0), &json!(10.0)));
        let point = &lane["points"][0];
        assert_eq!(
            keys(point),
            ["bar", "barId", "id", "offset", "shape", "value"]
        );
        assert_eq!(
            (
                &point["bar"],
                &point["offset"],
                &point["value"],
                &point["shape"]
            ),
            (&json!(1), &json!([1, 4]), &json!(-3.5), &json!("sCurve"))
        );
    }

    /// The panel draws curves with its own copy of `CurveShape::ease` (ui/src/widgets/
    /// curve.ts); both are checked against this table of values.
    #[test]
    fn the_ui_fixture_of_curve_values_agrees_with_the_model() {
        let text = include_str!("../../../ui/src/widgets/ease-fixture.json");
        let rows: Vec<serde_json::Value> = serde_json::from_str(text).unwrap();
        assert_eq!(rows.len(), 32);
        for row in rows {
            let shape = CurveShape::from_name(row["shape"].as_str().unwrap()).unwrap();
            let u = row["u"].as_f64().unwrap();
            let want = row["value"].as_f64().unwrap();
            assert!(
                (shape.ease(u) - want).abs() < 1e-12,
                "{shape:?} at {u}: {} against {want}",
                shape.ease(u)
            );
        }
    }
}

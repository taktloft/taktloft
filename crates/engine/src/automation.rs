// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The automation lanes' API (ADR 0008): all lanes as JSON (read), and one change to a lane
//! (write: add, replace the points, upsert by target, remove), each one undo step. Like every
//! write of the panels' API it answers with the binary update.

use std::time::Instant;

use document::{Op, PointAt};
use model::{AutomationLane, AutomationTarget, CurveShape, Id};
use serde::Deserialize;
use serde_json::{Value, json};
use timing::Rational;

use crate::api::{IdText, parse};
use crate::protocol::Extras;
use crate::{Engine, Error, micros};

/// The names of the targets in JSON.
const MASTER: &str = "masterVolume";
const TRACK_VOLUME: &str = "trackVolume";
const TRACK_PAN: &str = "trackPan";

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
        other => Err(Error::Request(format!("not an automation target: {other}"))),
    }
}

fn target_name(target: AutomationTarget) -> &'static str {
    match target {
        AutomationTarget::MasterVolume => MASTER,
        AutomationTarget::TrackVolume(_) => TRACK_VOLUME,
        AutomationTarget::TrackPan(_) => TRACK_PAN,
    }
}

fn lane_json(lane: &AutomationLane, score: &model::Score) -> Value {
    let (min, max) = lane.target.range();
    let track = lane.target.track();
    json!({
        "id": lane.id.to_string(),
        "target": target_name(lane.target),
        "track": track.map(|t| t.to_string()),
        "trackIndex": track.and_then(|t| score.tracks.iter().position(|x| x.id == t)),
        "unit": if lane.target.is_volume() { "dB" } else { "pan" },
        "min": min,
        "max": max,
        "points": lane.points.iter().map(|p| json!({
            "id": p.id.to_string(),
            "bar": p.bar,
            "barId": score.master_bars[p.bar].id.to_string(),
            "offset": [p.offset.num(), p.offset.den()],
            "value": p.value,
            "shape": p.shape.name(),
        })).collect::<Vec<_>>(),
    })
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
    /// All automation lanes and what the lane panel draws them on: `{"bars": [[n, d], ...]
    /// (each master bar's length in whole notes), "barIds", "tracks" (the track IDs), "signatures": [[n, d], ...] (its time
    /// signature), "tempo": [{"id", "bar", "offset": [n, d],
    /// "beatsPerMinute", "quartersPerMinute", "beatUnit": [n, d], "ramp"}] (the tempo
    /// changes in order), "lanes": [{"id", "target", "track", "trackIndex", "unit",
    /// "min", "max", "points": [{"id", "bar", "barId", "offset": [n, d], "value",
    /// "shape"}]}]}`. `target` is `"masterVolume"`, `"trackVolume"` or `"trackPan"`; volumes
    /// are in dB (-60 to 6, the lane adds to the fader), pans -1 to 1 (the lane replaces the
    /// fader's). Points are ordered by position. The tempo is not a lane here (it is
    /// `Score::tempo_changes`).
    pub fn automation(&self) -> String {
        let score = self.document.score();
        json!({
            "lanes": score.automation.iter().map(|l| lane_json(l, score)).collect::<Vec<_>>(),
            "bars": score.master_bars.iter().map(|b| {
                let length = b.time_signature.bar_length();
                json!([length.num(), length.den()])
            }).collect::<Vec<_>>(),
            "tracks": score.tracks.iter().map(|t| t.id.to_string()).collect::<Vec<_>>(),
            "barIds": score.master_bars.iter().map(|b| b.id.to_string()).collect::<Vec<_>>(),
            "signatures": score.master_bars.iter().map(|b| {
                json!([b.time_signature.numerator, b.time_signature.denominator])
            }).collect::<Vec<_>>(),
            "tempo": score.tempo_changes.iter().map(|c| json!({
                "id": c.id.to_string(),
                "bar": c.bar,
                "offset": [c.offset.num(), c.offset.den()],
                "beatsPerMinute": c.beats_per_minute,
                "quartersPerMinute": c.quarters_per_minute,
                "beatUnit": [c.beat_unit.num(), c.beat_unit.den()],
                "ramp": c.ramp_to_next,
            })).collect::<Vec<_>>(),
        })
        .to_string()
    }

    /// Changes a lane as one undo step and answers with the update. Refusals (a value out of
    /// range, a target that has a lane, a lane that doesn't exist) change nothing.
    pub fn automation_set(&mut self, request: &str) -> Result<Vec<u8>, Error> {
        let started = Instant::now();
        let request: AutomationSet = parse(request)?;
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

    /// The panel draws curves with its own copy of `CurveShape::ease` (ui/src/automation/
    /// curve.ts); both are checked against this table of values.
    #[test]
    fn the_ui_fixture_of_curve_values_agrees_with_the_model() {
        let text = include_str!("../../../ui/src/automation/ease-fixture.json");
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

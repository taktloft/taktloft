// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Operations on tempo changes and automation lanes.

use model::AutomationTarget;
use model::{Id, Tempo};

use super::{Action, Op, PointAt};
use crate::codec::{self};
use crate::schema;
use crate::{Document, Error};

impl Document {
    pub(super) fn perform_tempo(&mut self, op: Op) -> Result<(Option<Id>, Action), Error> {
        match op {
            Op::AddTempoChange { bar, offset, tempo } => {
                if !self.bar_index.contains_key(&bar) {
                    return Err(Error::NotFound("master bar", bar));
                }
                let id = self.new_id();
                let change = tempo_change(id, offset, tempo);
                self.store
                    .get_map(schema::TEMPO)
                    .insert(&id.to_string(), codec::encode_tempo(&change, bar))?;
                Ok((Some(id), Action::Op(Op::RemoveTempoChange { change: id })))
            }
            Op::SetTempoChange {
                change,
                bar,
                offset,
                tempo,
            } => {
                let old = schema::stored_tempo(&self.store, change)?
                    .ok_or(Error::NotFound("tempo change", change))?;
                if !self.bar_index.contains_key(&bar) {
                    return Err(Error::NotFound("master bar", bar));
                }
                let stored = codec::decode_tempo(&old)?;
                let undo = Action::Op(Op::SetTempoChange {
                    change,
                    bar: stored.bar,
                    offset: stored.change.offset,
                    tempo: stored.change.tempo(),
                });
                let new = tempo_change(change, offset, tempo);
                self.store
                    .get_map(schema::TEMPO)
                    .insert(&change.to_string(), codec::encode_tempo(&new, bar))?;
                Ok((None, undo))
            }
            Op::RemoveTempoChange { change } => {
                let stored = schema::stored_tempo(&self.store, change)?
                    .ok_or(Error::NotFound("tempo change", change))?;
                self.store
                    .get_map(schema::TEMPO)
                    .delete(&change.to_string())?;
                Ok((None, Action::PutTempo { change, stored }))
            }
            Op::AddAutomationLane { target, points } => {
                if let Some(track) = target.track()
                    && !self.score.tracks.iter().any(|t| t.id == track)
                {
                    return Err(Error::NotFound("track", track));
                }
                if let Some(lane) = self.score.automation.iter().find(|l| l.target == target) {
                    return Err(Error::AlreadyExists("automation lane", lane.id));
                }
                let id = self.new_id();
                let points = self.stored_points(target, &points)?;
                let stored = codec::StoredLane { id, target, points };
                self.store
                    .get_map(schema::AUTOMATION)
                    .insert(&id.to_string(), codec::encode_automation(&stored))?;
                Ok((
                    Some(id),
                    Action::PutAutomation {
                        lane: id,
                        stored: None,
                    },
                ))
            }
            Op::RemoveAutomationLane { lane } => {
                let stored = schema::stored_automation(&self.store, lane)?
                    .ok_or(Error::NotFound("automation lane", lane))?;
                self.store
                    .get_map(schema::AUTOMATION)
                    .delete(&lane.to_string())?;
                Ok((
                    None,
                    Action::PutAutomation {
                        lane,
                        stored: Some(stored),
                    },
                ))
            }
            Op::SetAutomationPoints { lane, points } => {
                let old = schema::stored_automation(&self.store, lane)?
                    .ok_or(Error::NotFound("automation lane", lane))?;
                let mut stored = codec::decode_automation(&old)?;
                let mut points = self.stored_points(stored.target, &points)?;
                // What sits in a deleted bar stays, hidden.
                for hidden in &stored.points {
                    if !self.bar_index.contains_key(&hidden.bar)
                        && !points.iter().any(|p| p.id == hidden.id)
                    {
                        points.push(*hidden);
                    }
                }
                stored.points = points;
                self.store
                    .get_map(schema::AUTOMATION)
                    .insert(&lane.to_string(), codec::encode_automation(&stored))?;
                Ok((
                    None,
                    Action::PutAutomation {
                        lane,
                        stored: Some(old),
                    },
                ))
            }
            _ => unreachable!("`perform_op` sends only tempo operations here"),
        }
    }

    /// Checks the points of an automation operation and turns them into stored ones: IDs for
    /// the new ones, ordered by position.
    fn stored_points(
        &mut self,
        target: AutomationTarget,
        points: &[PointAt],
    ) -> Result<Vec<codec::StoredPoint>, Error> {
        let mut out: Vec<codec::StoredPoint> = Vec::with_capacity(points.len());
        for point in points {
            if !self.bar_index.contains_key(&point.bar) {
                return Err(Error::NotFound("master bar", point.bar));
            }
            if !target.accepts(point.value) {
                return Err(Error::InvalidScore(format!(
                    "{} is not a value of this automation lane",
                    point.value
                )));
            }
            if point.offset < timing::Rational::ZERO {
                return Err(Error::InvalidScore(
                    "an automation point can't be before its bar".to_string(),
                ));
            }
            if let Some(id) = point.id
                && out.iter().any(|p| p.id == id)
            {
                return Err(Error::InvalidScore(
                    "two automation points have the same ID".to_string(),
                ));
            }
            let id = match point.id {
                Some(id) => id,
                None => self.new_id(),
            };
            out.push(codec::StoredPoint {
                id,
                bar: point.bar,
                offset: point.offset,
                value: point.value,
                shape: point.shape,
            });
        }
        out.sort_by_key(|p| (self.bar_index[&p.bar], p.offset, p.id));
        Ok(out)
    }
}

fn tempo_change(id: Id, offset: timing::Rational, tempo: Tempo) -> model::TempoChange {
    model::TempoChange {
        id,
        bar: 0,
        offset,
        quarters_per_minute: tempo.quarters_per_minute,
        beats_per_minute: tempo.beats_per_minute,
        beat_unit: tempo.beat_unit,
        ramp_to_next: tempo.ramp_to_next,
        text: tempo.text,
    }
}

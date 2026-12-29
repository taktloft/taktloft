// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Volume and pan as Guitar Pro has them: a fader and a pan where the track starts, and changes
//! of them, which stay until the next or lead to it in a straight line.

use std::collections::HashMap;

use model::{
    AutomationLane, AutomationTarget, ChannelMix, CurveShape, ExportIssue, Id, MasterBar, Score,
    db_from_gp_fader, gp_fader_from_db,
};
use timing::Rational;

use super::fit::{Issues, channels, position};
use crate::gpif::track_sound::{ChannelStrip, StripPoint, strip_lanes};

/// How many straight lines a curved change becomes.
const PIECES: i64 = 8;

/// The highest volume a fader can be at.
const TOP: f32 = 1.0;

/// A point of a lane with its place in the song.
struct Placed {
    at: Rational,
    value: f32,
    linear: bool,
}

/// Turns the score's mixer and lanes into what a file read again gives, and answers with the
/// channel strips to write.
pub(super) fn fit(score: &mut Score, issues: &mut Issues) -> HashMap<Id, ChannelStrip> {
    let mixer = channels(score, issues);
    let lanes = std::mem::take(&mut score.automation);
    let of_master = |lane: &AutomationLane| lane.target == AutomationTarget::MasterVolume;
    let master = lanes
        .iter()
        .any(|lane| of_master(lane) && !lane.points.is_empty());
    issues.add(ExportIssue::MasterVolume, master);
    let starts = score.master_bar_starts();
    let mut strips = HashMap::new();
    let mut ids = model::IdGen::default();
    for track in &mut score.tracks {
        let lane = |target| {
            let lane = lanes.iter().find(|lane| lane.target == target);
            lane.map_or(&[][..], |lane| lane.points.as_slice())
        };
        let sound = &mut track.instrument.gp_sound;
        let channel = mixer.get(&track.id);
        let base = match (channel, sound.mixer_volume) {
            (Some(channel), _) => channel.volume_db,
            (None, volume) => volume.map_or(0.0, db_from_gp_fader),
        };
        let mut straight = |points: &[model::AutomationPoint]| {
            let (points, curved) = lines(points, &starts);
            issues.add(ExportIssue::Curves, curved);
            points
        };
        let volume = straight(lane(AutomationTarget::TrackVolume(track.id)));
        let pan = straight(lane(AutomationTarget::TrackPan(track.id)));
        let mut loud = false;
        let mut fader = |change: f32| {
            let db = base + change;
            loud |= db > db_from_gp_fader(TOP) + 0.001;
            gp_fader_from_db(db)
        };
        let exact = sound.mixer_volume.filter(|_| channel.is_none());
        let start = match (volume.first(), exact) {
            (None, Some(exact)) => exact.clamp(0.0, 1.0),
            (first, _) => fader(first.map_or(0.0, |p| p.value)),
        };
        let own_pan = channel.map(|c| c.pan).or(sound.mixer_pan).unwrap_or(0.0);
        let to_file = |pan: f32| {
            let share = (f64::from(pan.clamp(-1.0, 1.0)) + 1.0) / 2.0;
            ((share * 1e6).round() / 1e6) as f32
        };
        let start_pan = to_file(pan.first().map_or(own_pan, |p| p.value));
        let linear = |points: &[Placed]| points.first().is_some_and(|p| p.linear);
        let strip = ChannelStrip {
            volume: Some(start),
            pan: Some(start_pan * 2.0 - 1.0),
            volume_linear: linear(&volume),
            pan_linear: linear(&pan),
            volume_changes: changes(&volume, &score.master_bars, &starts, &mut fader),
            pan_changes: changes(&pan, &score.master_bars, &starts, &mut |p| to_file(p)),
        };
        issues.add(ExportIssue::Volumes, loud);
        sound.mixer_volume = strip.volume;
        sound.mixer_pan = strip.pan;
        if let Some(channel) = channel.filter(|c| c.mute || c.solo) {
            let channel = ChannelMix {
                volume_db: db_from_gp_fader(start),
                pan: strip.pan.unwrap_or(0.0),
                mute: channel.mute,
                // A track of Guitar Pro is one or the other.
                solo: channel.solo && !channel.mute,
            };
            score.mixer.channels.push((Some(track.id), channel));
        }
        let lanes = strip_lanes(&mut ids, track.id, &strip, &score.master_bars);
        score.automation.extend(lanes);
        strips.insert(track.id, strip);
    }
    score.mixer.channels.sort_by_key(|&(track, _)| track);
    strips
}

/// The points of a lane from the start of the song on, joined by steps and straight lines, and
/// whether a curve had to become lines.
fn lines(points: &[model::AutomationPoint], starts: &[Rational]) -> (Vec<Placed>, bool) {
    let mut curved = false;
    let mut out: Vec<Placed> = Vec::new();
    let mut own = Vec::new();
    for point in points {
        if let (Some(&start), Some(&end)) = (starts.get(point.bar), starts.get(point.bar + 1)) {
            own.push(((start + point.offset).min(end), point));
        }
    }
    for (index, &(at, point)) in own.iter().enumerate() {
        let straight = matches!(point.shape, CurveShape::Step | CurveShape::Linear);
        let placed = |at, value| Placed {
            at,
            value,
            linear: point.shape != CurveShape::Step,
        };
        if at.is_zero() {
            // Of several at the start the last one counts.
            out.clear();
        } else if out.is_empty() {
            // Before the first point its value holds.
            out.push(Placed {
                at: Rational::ZERO,
                value: point.value,
                linear: false,
            });
        }
        out.push(placed(at, point.value));
        let next = own.get(index + 1).filter(|(to, _)| *to > at);
        let Some((to, next)) = next.filter(|(_, next)| !straight && next.value != point.value)
        else {
            continue;
        };
        curved = true;
        for piece in 1..PIECES {
            let share = Rational::new(piece, PIECES);
            let value = point
                .shape
                .interpolate(point.value, next.value, share.to_f64());
            out.push(placed(at + (*to - at) * share, value));
        }
    }
    (out, curved)
}

/// All but the first of `points` as a strip keeps them.
fn changes(
    points: &[Placed],
    bars: &[MasterBar],
    starts: &[Rational],
    value: &mut dyn FnMut(f32) -> f32,
) -> Vec<StripPoint> {
    let mut out = Vec::new();
    for point in points.iter().skip(1) {
        let after = starts.partition_point(|&start| start <= point.at);
        let bar = after.saturating_sub(1).min(bars.len().saturating_sub(1));
        let (Some(&start), Some(master)) = (starts.get(bar), bars.get(bar)) else {
            continue;
        };
        out.push(StripPoint {
            bar,
            position: position(point.at - start, master.time_signature.bar_length()),
            value: value(point.value),
            linear: point.linear,
        });
    }
    out
}

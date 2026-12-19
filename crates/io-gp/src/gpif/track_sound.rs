// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a track's sound and channel strip.

use super::Result;
use super::xml::{child_named, child_text, elements, parse_attr};
use crate::sound;
use model::{GpSound, Id, IdGen, MasterBar};
use roxmltree::Node;
use timing::Rational;

/// A `<Sound>` of Guitar Pro 7 and 8: name, library path and RSE sound bank, pickup
/// setting and effect chain.
pub(super) fn read_sound(sound: Node) -> GpSound {
    let rse = child_named(sound, "RSE");
    GpSound {
        soundbank: rse
            .and_then(|rse| child_text(rse, "SoundbankPatch"))
            .unwrap_or_default()
            .to_string(),
        name: child_text(sound, "Name").unwrap_or_default().to_string(),
        category: child_text(sound, "Path").unwrap_or_default().to_string(),
        pickup_setting: rse
            .and_then(|rse| child_named(rse, "Pickups"))
            .and_then(|pickups| child_text(pickups, "OverloudPosition"))
            .and_then(|position| position.trim().parse().ok())
            .filter(|&setting| setting <= sound::MAX_SETTING),
        effects: rse
            .and_then(|rse| child_named(rse, "EffectChain"))
            .map(effect_ids)
            .unwrap_or_default(),
        mixer_volume: None,
        mixer_pan: None,
    }
}

/// One automation of a channel strip.
pub(super) struct StripPoint {
    bar: usize,
    /// Fraction of the bar (0 = start, 1 = end).
    position: f64,
    /// As the file stores it: 0-1.
    value: f32,
    linear: bool,
}

/// A track's channel strip: where its fader and pan start, and what changes later.
#[derive(Default)]
pub(super) struct ChannelStrip {
    /// Start fader (0-1) and pan (-1 to 1).
    pub(super) volume: Option<f32>,
    pub(super) pan: Option<f32>,
    /// Whether the start automation (bar 0) is a linear one; false for a start that comes
    /// from the parameter.
    volume_linear: bool,
    pan_linear: bool,
    volume_changes: Vec<StripPoint>,
    pan_changes: Vec<StripPoint>,
}

/// The track's starting fader and pan from its `<ChannelStrip>` (Guitar Pro 7 and 8, inside
/// the track's `<RSE>`): `Parameters` holds 16 values 0–1 whose 12th is the pan (0.5 centre)
/// and 13th the volume; an automation of `DSPParam_11` (pan) or `DSPParam_12` (volume) in bar
/// 0 is the value Guitar Pro shows and wins over the parameter. The other automations of
/// these two types (later bars, or a second one in bar 0) are the changes during the song.
pub(super) fn read_channel_strip(strip: Node) -> ChannelStrip {
    let number = |text: &str| text.trim().parse::<f32>().ok().filter(|v| v.is_finite());
    let parameter = |index: usize| {
        child_text(strip, "Parameters")
            .and_then(|p| p.split_whitespace().nth(index))
            .and_then(number)
    };
    // All automations of a type, in file order, with the first one in bar 0 apart.
    let automations = |kind: &str| {
        let mut start = None;
        let mut rest = Vec::new();
        let Some(list) = child_named(strip, "Automations") else {
            return (start, rest);
        };
        for a in elements(list)
            .filter(|a| a.has_tag_name("Automation"))
            .filter(|a| child_text(*a, "Type") == Some(kind))
        {
            let Some(value) = child_text(a, "Value").and_then(number) else {
                continue;
            };
            let Some(bar) = child_text(a, "Bar").and_then(|b| b.trim().parse::<i64>().ok()) else {
                continue;
            };
            let Ok(bar) = usize::try_from(bar) else {
                continue;
            };
            let point = StripPoint {
                bar,
                position: child_text(a, "Position")
                    .and_then(|p| p.trim().parse().ok())
                    .unwrap_or(0.0),
                value,
                linear: child_text(a, "Linear") == Some("true"),
            };
            if bar == 0 && start.is_none() {
                start = Some(point);
            } else {
                rest.push(point);
            }
        }
        (start, rest)
    };
    let (volume_start, volume_changes) = automations("DSPParam_12");
    let (pan_start, pan_changes) = automations("DSPParam_11");
    let volume = volume_start
        .as_ref()
        .map(|p| p.value)
        .or_else(|| parameter(12));
    let pan = pan_start
        .as_ref()
        .map(|p| p.value)
        .or_else(|| parameter(11));
    ChannelStrip {
        volume: volume.map(|v| v.clamp(0.0, 1.0)),
        pan: pan.map(|p| (p * 2.0 - 1.0).clamp(-1.0, 1.0)),
        volume_linear: volume_start.is_some_and(|p| p.linear),
        pan_linear: pan_start.is_some_and(|p| p.linear),
        volume_changes,
        pan_changes,
    }
}

/// The volume and pan lanes of a track from its channel strip's later automations. The volume
/// lane holds dB relative to the start volume (the fader starts there), the pan lane the
/// pan itself. Positions are fractions of the bar, rounded to 1/1920 like tempo changes.
pub(super) fn strip_lanes(
    ids: &mut IdGen,
    track: Id,
    strip: &ChannelStrip,
    master_bars: &[MasterBar],
) -> Vec<model::AutomationLane> {
    use model::{AutomationTarget, CurveShape};
    let shape = |linear| {
        if linear {
            CurveShape::Linear
        } else {
            CurveShape::Step
        }
    };
    let changes =
        |points: &[StripPoint], value: &dyn Fn(f32) -> f32| -> Vec<crate::automation::Change> {
            points
                .iter()
                .filter_map(|p| {
                    let bar = master_bars.get(p.bar)?;
                    let grid = 1920;
                    let steps = (p.position.clamp(0.0, 1.0) * f64::from(grid)).round() as i64;
                    Some(crate::automation::Change {
                        bar: p.bar,
                        offset: bar.time_signature.bar_length() * Rational::new(steps, grid.into()),
                        value: value(p.value),
                        shape: shape(p.linear),
                    })
                })
                .collect()
        };
    let start_db = strip.volume.map_or(0.0, model::db_from_gp_fader);
    let volume = |v: f32| {
        (model::db_from_gp_fader(v.clamp(0.0, 1.0)) - start_db)
            .clamp(model::VOLUME_MIN_DB, model::VOLUME_MAX_DB)
    };
    let pan = |p: f32| (p * 2.0 - 1.0).clamp(-1.0, 1.0);
    let mut lanes = Vec::new();
    lanes.extend(crate::automation::lane(
        ids,
        AutomationTarget::TrackVolume(track),
        (0.0, shape(strip.volume_linear)),
        changes(&strip.volume_changes, &volume),
        master_bars.len(),
    ));
    lanes.extend(crate::automation::lane(
        ids,
        AutomationTarget::TrackPan(track),
        (strip.pan.unwrap_or(0.0), shape(strip.pan_linear)),
        changes(&strip.pan_changes, &pan),
        master_bars.len(),
    ));
    lanes
}

/// The ids of the effects under `node` (empty slots have none), in signal order.
fn effect_ids(node: Node) -> Vec<String> {
    node.descendants()
        .filter(|e| e.has_tag_name("Effect"))
        .filter_map(|e| e.attribute("id"))
        .map(str::to_string)
        .collect()
}

/// A track's `<RSE>` in Guitar Pro 6: sound bank, pickups and the first effect chain. `None`
/// for Guitar Pro 7's `<RSE>`, which only holds the mixer channel.
pub(super) fn read_gp6_sound(rse: Node) -> Result<Option<GpSound>> {
    let Some(bank) = child_text(rse, "Bank") else {
        return Ok(None);
    };
    let mut pickups = Vec::new();
    if let Some(node) = child_named(rse, "Pickups") {
        for pickup in elements(node).filter(|p| p.has_tag_name("Pickup")) {
            pickups.extend(parse_attr::<i64>(pickup, "id")?);
        }
    }
    let chain = child_named(rse, "EffectChains")
        .and_then(|chains| elements(chains).find(|c| c.has_tag_name("EffectChain")));
    Ok(Some(GpSound {
        soundbank: bank.to_string(),
        name: chain
            .and_then(|c| child_text(c, "Name"))
            .unwrap_or_default()
            .to_string(),
        category: String::new(),
        pickup_setting: sound::setting_from_gp6(&pickups),
        effects: chain.map(effect_ids).unwrap_or_default(),
        mixer_volume: None,
        mixer_pan: None,
    }))
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the inspector reads: tracks, bars, beats and notes as JSON.

use model::{
    Beat, Fade, Grace, Hairpin, Id, InstrumentKind, Note, Score, Slap, Stroke, StrokeDirection,
    StrokeKind, Track, articulation, slide,
};
use serde_json::{Value, json};
use timing::Rational;

use crate::api::{
    FEEL_NAMES, GRID_NAMES, GrooveJson, JUMP_NAMES, TARGET_NAMES, duration_json, dynamic_name, tri,
};
use crate::{Error, techniques};

use super::{color_text, lower_first};

pub(super) fn track_json(score: &Score, index: usize, track: &Track) -> Value {
    let kind = match track.instrument.kind {
        InstrumentKind::Fretted => "fretted",
        InstrumentKind::Drums => "drums",
        InstrumentKind::Pitched => "pitched",
    };
    let pickup = track.instrument.pickup.and_then(|p| {
        model::Pickup::ALL
            .iter()
            .find(|(_, candidate)| *candidate == p)
            .map(|(name, _)| *name)
    });
    let _ = score;
    json!({
        "id": track.id.to_string(),
        "index": index,
        "name": track.name,
        "shortName": track.short_name,
        "color": color_text(track.color),
        "instrument": {
            "kind": kind,
            "gpType": track.instrument.gp_type,
            "program": track.instrument.midi_program,
            "pickup": pickup,
        },
        "notation": {
            "standard": track.notation.standard,
            "tab": track.notation.tab,
        },
        "staves": track.staves.iter().map(|s| json!({
            "id": s.id.to_string(),
            "tuning": s.tuning,
            "capo": s.capo_fret,
        })).collect::<Vec<_>>(),
        "drumPieces": track.instrument.drum_pieces.iter().enumerate().map(|(k, p)| json!({
            "index": k,
            "name": p.name,
            "midi": p.midi_note,
            "line": p.staff_line,
        })).collect::<Vec<_>>(),
    })
}

fn groove_json(g: &model::Groove) -> Value {
    json!({
        "grid": GRID_NAMES[g.grid as usize],
        "swingPermille": g.swing_permille(),
        "template": g.template.map(|t| t.key()),
        "amount": g.amount,
    })
}

pub(super) fn parse_groove(g: &GrooveJson) -> Result<model::Groove, Error> {
    let grid = match GRID_NAMES.iter().position(|n| *n == g.grid) {
        Some(0) => model::SwingGrid::Eighth,
        Some(_) => model::SwingGrid::Sixteenth,
        None => return Err(Error::Request(format!("not a swing grid: {}", g.grid))),
    };
    if !(500..=750).contains(&g.swing_permille) || g.amount > 100 {
        return Err(Error::Request(
            "swing is 50 to 75 percent and the amount 0 to 100".into(),
        ));
    }
    let template = match &g.template {
        None => None,
        Some(key) => Some(
            model::GrooveTemplate::from_key(key)
                .ok_or_else(|| Error::Request(format!("not a groove template: {key}")))?,
        ),
    };
    Ok(model::Groove {
        grid,
        swing: model::Groove::swing_from_permille(g.swing_permille),
        template,
        amount: g.amount,
    })
}

pub(super) fn bar_json(score: &Score, index: usize) -> Value {
    let bar = &score.master_bars[index];
    let tempo_at = |change: &model::TempoChange| (change.bar, change.offset);
    let in_effect = score
        .tempo_changes
        .iter()
        .filter(|c| tempo_at(c) <= (index, Rational::ZERO))
        .max_by(|a, b| tempo_at(a).cmp(&tempo_at(b)));
    let here = score
        .tempo_changes
        .iter()
        .find(|c| c.bar == index && c.offset.is_zero());
    let section = score.sections.iter().find(|s| s.first_bar == index);
    // The groove is the one of the section the bar belongs to, which may start earlier.
    let in_section = score.section_at(index);
    json!({
        "index": index,
        "id": bar.id.to_string(),
        "timeSignature": [bar.time_signature.numerator, bar.time_signature.denominator],
        "keySignature": {"accidentals": bar.key_signature.accidentals, "minor": bar.key_signature.minor},
        "tempo": in_effect.map(|c| json!({
            "beatsPerMinute": c.beats_per_minute,
            "beatUnit": [c.beat_unit.num(), c.beat_unit.den()],
            "ramp": c.ramp_to_next,
            "text": c.text,
        })),
        "tempoChangeHere": here.map(|c| c.id.to_string()),
        "section": section.map(|s| json!({"id": s.id.to_string(), "letter": s.letter, "name": s.name})),
        "groove": in_section.and_then(|s| s.groove).map(|g| groove_json(&g)),
        "grooveSection": in_section.map(|s| json!({"id": s.id.to_string(), "firstBar": s.first_bar})),
        "repeatStart": bar.repeat_start,
        "repeatEnd": bar.repeat_end,
        "alternateEndings": bar.alternate_endings,
        "targets": bar.targets.iter().map(|&t| TARGET_NAMES[t as usize]).collect::<Vec<_>>(),
        "jumps": bar.jumps.iter().map(|&j| JUMP_NAMES[j as usize]).collect::<Vec<_>>(),
        "tripletFeel": FEEL_NAMES[bar.triplet_feel as usize],
        "doubleBar": bar.double_bar,
    })
}

fn stroke_name(stroke: Option<Stroke>) -> Value {
    match stroke {
        None => Value::Null,
        Some(s) => json!(match (s.direction, s.kind) {
            (StrokeDirection::Down, StrokeKind::Arpeggio) => "arpeggioDown",
            (StrokeDirection::Up, StrokeKind::Arpeggio) => "arpeggioUp",
            (StrokeDirection::Down, StrokeKind::Brush { .. }) => "brushDown",
            (StrokeDirection::Up, StrokeKind::Brush { .. }) => "brushUp",
            (StrokeDirection::Down, StrokeKind::Pick) => "down",
            (StrokeDirection::Up, StrokeKind::Pick) => "up",
        }),
    }
}

/// Each value once, in the order first seen.
fn distinct<I: IntoIterator<Item = Value>>(items: I) -> Value {
    let mut out: Vec<Value> = Vec::new();
    for v in items {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    Value::Array(out)
}

pub(super) fn beats_json(beats: &[Beat]) -> Value {
    json!({
        "count": beats.len(),
        "duration": tri(beats.iter().map(|b| duration_json(b.duration))),
        // Each duration once, so every tile (value, dot, tuplet) can tell all, none or some
        // apart on its own when the durations differ (issue #315).
        "durations": distinct(beats.iter().map(|b| duration_json(b.duration))),
        "dynamic": tri(beats.iter().map(|b| json!(dynamic_name(b.dynamic)))),
        "rest": tri(beats.iter().map(|b| json!(b.is_rest()))),
        "tremoloPicking": tri(beats.iter().map(|b| json!(b.marks.tremolo_picking))),
        "stroke": tri(beats.iter().map(|b| stroke_name(b.stroke))),
        "fade": tri(beats.iter().map(|b| match b.marks.fade {
            None => Value::Null,
            Some(Fade::In) => json!("in"),
            Some(Fade::Out) => json!("out"),
            Some(Fade::VolumeSwell) => json!("swell"),
        })),
        "hairpin": tri(beats.iter().map(|b| match b.marks.hairpin {
            None => Value::Null,
            Some(Hairpin::Crescendo) => json!("crescendo"),
            Some(Hairpin::Decrescendo) => json!("decrescendo"),
        })),
        "slap": tri(beats.iter().map(|b| match b.marks.slap {
            None => Value::Null,
            Some(Slap::Tap) => json!("tap"),
            Some(Slap::Slap) => json!("slap"),
            Some(Slap::Pop) => json!("pop"),
        })),
        "whammy": tri(beats.iter().map(|b| {
            techniques::preset_json(b.marks.whammy.as_ref(), techniques::whammy_kind)
        })),
        "whammyPoints": tri(beats.iter().map(|b| techniques::points_json(b.marks.whammy.as_ref()))),
        "chord": tri(beats.iter().map(|b| json!(b.chord.map(|c| c.to_string())))),
        // The syllable of each lyric line (always five entries), and whether the beat can
        // carry one (a struck note: no rest, grace beat or tied note).
        "lyrics": tri(beats.iter().map(|b| {
            let lines: Vec<&str> = (0..model::MAX_LYRIC_LINES)
                .map(|line| model::lyric_line(&b.lyrics, line))
                .collect();
            json!(lines)
        })),
        "sung": tri(beats.iter().map(|b| json!(b.is_sung()))),
        "grace": tri(beats.iter().map(|b| match b.grace {
            None => Value::Null,
            Some(Grace::BeforeBeat) => json!("before"),
            Some(Grace::OnBeat) => json!("on"),
        })),
    })
}

pub(super) fn notes_json(notes: &[Note]) -> Value {
    let flag = |f: fn(&Note) -> bool| tri(notes.iter().map(|n| json!(f(n))));
    json!({
        "count": notes.len(),
        "palmMute": flag(|n| n.effects.palm_mute),
        "letRing": flag(|n| n.effects.let_ring),
        "dead": flag(|n| n.effects.dead),
        "ghost": flag(|n| n.effects.ghost),
        "vibrato": flag(|n| n.effects.vibrato),
        "hammerPull": flag(|n| n.effects.hammer_pull),
        "tapped": flag(|n| n.effects.tapped),
        "tied": flag(|n| n.tied),
        "staccato": flag(|n| n.effects.accent_flags & articulation::STACCATO != 0),
        "tenuto": flag(|n| n.effects.accent_flags & articulation::TENUTO != 0),
        "accent": tri(notes.iter().map(|n| {
            let f = n.effects.accent_flags;
            json!(if f & articulation::HEAVY_ACCENT != 0 { "heavy" } else if f & articulation::ACCENT != 0 { "accent" } else { "none" })
        })),
        "slide": tri(notes.iter().map(|n| {
            let f = n.effects.slide_flags;
            json!(if f & slide::LEGATO != 0 { "legato" } else if f & slide::SHIFT != 0 { "shift" } else { "none" })
        })),
        "harmonic": tri(notes.iter().map(|n| json!(n.effects.harmonic.as_ref().map(|h| lower_first(&h.kind))))),
        "bend": flag(|n| n.effects.bend.is_some()),
        "bendPreset": tri(notes.iter().map(|n| {
            techniques::preset_json(n.effects.bend.as_ref(), techniques::bend_kind)
        })),
        "bendPoints": tri(notes.iter().map(|n| techniques::points_json(n.effects.bend.as_ref()))),
        "trill": tri(notes.iter().map(|n| json!(n.effects.trill))),
        "dynamic": tri(notes.iter().map(|n| json!(n.effects.dynamic.map(dynamic_name)))),
    })
}

pub(super) fn track_of(score: &Score, staff: Id) -> Option<(usize, &Track)> {
    score
        .tracks
        .iter()
        .enumerate()
        .find(|(_, t)| t.staves.iter().any(|s| s.id == staff))
}

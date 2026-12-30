// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the inspector reads: tracks, bars, beats and notes (the types of [`crate::api`]).

use document::BeatRef;
use model::{
    Beat, Fade, Grace, Hairpin, Id, InstrumentKind, Note, OctaveSign, Rasgueado, Score, Slap,
    Stroke, StrokeDirection, StrokeKind, Track, Vibrato, articulation, slide,
};
use timing::Rational;

use crate::api::{
    BarJson, BeatsJson, CLEF_NAMES, ClefJson, DurationJson, FEEL_NAMES, GRID_NAMES, GrooveJson,
    GrooveSectionJson, InstrumentJson, JUMP_NAMES, KeyJson, NotationJson, NotesJson, PieceJson,
    SIMILE_NAMES, SectionJson, StaffJson, StrumJson, TARGET_NAMES, TempoJson, TrackJson, Tri,
    duration_json, dynamic_name, tri,
};
use crate::edit::{self, CursorRef};
use crate::{Error, techniques};

use super::effects::STRUM_TICKS;
use super::{color_text, lower_first};

pub(super) fn track_json(index: usize, track: &Track) -> TrackJson {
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
    TrackJson {
        id: track.id.to_string(),
        index,
        name: track.name.clone(),
        short_name: track.short_name.clone(),
        color: color_text(track.color),
        instrument: InstrumentJson {
            kind,
            gp_type: track.instrument.gp_type.clone(),
            program: track.instrument.midi_program,
            bank: track.instrument.midi_bank,
            pickup,
            pedal: track.instrument.has_pedal(),
        },
        notation: NotationJson {
            standard: track.notation.standard,
            tab: track.notation.tab,
            slash: track.notation.slash,
        },
        humanize: track.humanize.percent(),
        adrian_mode: track.humanize.is_adrian(),
        staves: track
            .staves
            .iter()
            .map(|s| StaffJson {
                id: s.id.to_string(),
                tuning: s.tuning.clone(),
                capo: s.capo_fret,
            })
            .collect(),
        drum_pieces: track
            .instrument
            .drum_pieces
            .iter()
            .enumerate()
            .map(|(k, p)| PieceJson {
                index: k,
                name: p.name.clone(),
                midi: p.midi_note,
                line: p.staff_line,
            })
            .collect(),
    }
}

fn groove_json(g: &model::Groove) -> GrooveJson {
    GrooveJson {
        grid: GRID_NAMES[g.grid as usize].into(),
        swing_permille: g.swing_permille(),
        template: g.template.map(|t| t.key().into()),
        amount: g.amount,
    }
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

pub(super) fn bar_json(score: &Score, index: usize, cursor: &CursorRef) -> BarJson {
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
    BarJson {
        index,
        id: bar.id.to_string(),
        time_signature: [bar.time_signature.numerator, bar.time_signature.denominator],
        key_signature: KeyJson {
            accidentals: bar.key_signature.accidentals,
            minor: bar.key_signature.minor,
        },
        clef: edit::clef::at(score, cursor).map(|(clef, octaves)| ClefJson {
            name: CLEF_NAMES[clef as usize].into(),
            octaves,
        }),
        tempo: in_effect.map(|c| TempoJson {
            beats_per_minute: c.beats_per_minute,
            beat_unit: [c.beat_unit.num(), c.beat_unit.den()],
            ramp: c.ramp_to_next,
            text: Some(c.text.clone()),
        }),
        tempo_change_here: here.map(|c| c.id.to_string()),
        section: section.map(|s| SectionJson {
            id: s.id.to_string(),
            letter: s.letter.clone(),
            name: s.name.clone(),
        }),
        groove: in_section.and_then(|s| s.groove).map(|g| groove_json(&g)),
        groove_section: in_section.map(|s| GrooveSectionJson {
            id: s.id.to_string(),
            first_bar: s.first_bar,
        }),
        repeat_start: bar.repeat_start,
        repeat_end: bar.repeat_end,
        alternate_endings: bar.alternate_endings,
        targets: bar
            .targets
            .iter()
            .map(|&t| TARGET_NAMES[t as usize])
            .collect(),
        jumps: bar.jumps.iter().map(|&j| JUMP_NAMES[j as usize]).collect(),
        triplet_feel: FEEL_NAMES[bar.triplet_feel as usize],
        double_bar: bar.double_bar,
        free_time: bar.free_time,
        pickup: score.is_pickup(index),
        simile: edit::simile::at(score, cursor).map(|sign| SIMILE_NAMES[sign as usize]),
        text: edit::locate(score, cursor.staff, cursor.bar)
            .and_then(|here| edit::first_beat(here.bar, cursor.voice))
            .map(|(_, beat)| beat.text.clone()),
    }
}

fn stroke_name(stroke: Option<Stroke>) -> Option<&'static str> {
    stroke.map(|s| match (s.direction, s.kind) {
        (StrokeDirection::Down, StrokeKind::Arpeggio) => "arpeggioDown",
        (StrokeDirection::Up, StrokeKind::Arpeggio) => "arpeggioUp",
        (StrokeDirection::Down, StrokeKind::Brush { .. }) => "brushDown",
        (StrokeDirection::Up, StrokeKind::Brush { .. }) => "brushUp",
        (StrokeDirection::Down, StrokeKind::Pick) => "down",
        (StrokeDirection::Up, StrokeKind::Pick) => "up",
    })
}

/// Each value once, in the order first seen.
fn distinct<I: IntoIterator<Item = DurationJson>>(items: I) -> Vec<DurationJson> {
    let mut out = Vec::new();
    for v in items {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

/// How the strums among `beats` are played, if there are any.
fn strum_json(beats: &[Beat]) -> Option<StrumJson> {
    let strums: Vec<(Rational, u16)> = beats
        .iter()
        .filter_map(|b| match b.stroke?.kind {
            StrokeKind::Brush { length, early } => Some((length, early)),
            _ => None,
        })
        .collect();
    (!strums.is_empty()).then(|| StrumJson {
        length: tri(strums.iter().map(|&(length, _)| {
            (length > Rational::ZERO).then(|| {
                let ticks = (length.to_f64() * f64::from(STRUM_TICKS)).round() as u32;
                ticks.max(1)
            })
        })),
        early: tri(strums.iter().map(|&(_, early)| early)),
    })
}

fn vibrato_name(vibrato: Option<Vibrato>) -> Option<String> {
    vibrato.map(|v| lower_first(v.name()))
}

/// Whether a legato slur is over the beats: over several of a voice it ends at the last one.
pub(super) fn legato(targets: &[(BeatRef, Beat)]) -> Tri<bool> {
    let inside = targets.iter().enumerate();
    let inside = inside.filter(|&(n, _)| !super::effects::slur_ends(targets, n));
    tri(inside.map(|(_, (_, beat))| beat.marks.legato))
}

pub(super) fn beats_json(beats: &[Beat]) -> BeatsJson {
    BeatsJson {
        count: beats.len(),
        ghost: None,
        duration: tri(beats.iter().map(|b| duration_json(b.duration))),
        // Each duration once, so every tile (value, dot, tuplet) can tell all, none or some
        // apart on its own when the durations differ (issue #315).
        durations: distinct(beats.iter().map(|b| duration_json(b.duration))),
        dynamic: tri(beats.iter().map(|b| dynamic_name(b.dynamic))),
        rest: tri(beats.iter().map(Beat::is_rest)),
        tremolo_picking: tri(beats.iter().map(|b| b.marks.tremolo_picking)),
        ring_break: tri(beats.iter().map(|b| b.marks.ring_break)),
        fermata: None,
        pedal: None,
        stroke: tri(beats.iter().map(|b| stroke_name(b.stroke))),
        strum: strum_json(beats),
        text: tri(beats.iter().map(|b| b.text.clone())),
        fade: tri(beats.iter().map(|b| {
            b.marks.fade.map(|f| match f {
                Fade::In => "in",
                Fade::Out => "out",
                Fade::VolumeSwell => "swell",
            })
        })),
        hairpin: tri(beats.iter().map(|b| {
            b.marks.hairpin.map(|h| match h {
                Hairpin::Crescendo => "crescendo",
                Hairpin::Decrescendo => "decrescendo",
            })
        })),
        octave: tri(beats.iter().map(|b| b.marks.octave.map(OctaveSign::name))),
        slap: tri(beats.iter().map(|b| {
            b.marks.slap.map(|s| match s {
                Slap::Tap => "tap",
                Slap::Slap => "slap",
                Slap::Pop => "pop",
            })
        })),
        whammy: tri(beats
            .iter()
            .map(|b| techniques::preset_json(b.marks.whammy.as_ref(), techniques::whammy_kind))),
        whammy_points: tri(beats
            .iter()
            .map(|b| techniques::points_json(b.marks.whammy.as_ref()))),
        slashed: tri(beats.iter().map(|b| b.marks.slashed)),
        bar_vibrato: tri(beats.iter().map(|b| vibrato_name(b.marks.bar_vibrato))),
        rasgueado: tri(beats.iter().map(|b| b.marks.rasgueado.map(Rasgueado::name))),
        golpe: tri(beats
            .iter()
            .map(|b| b.marks.golpe.map(|g| lower_first(g.name())))),
        legato: tri(beats.iter().map(|b| b.marks.legato)),
        chord: tri(beats.iter().map(|b| b.chord.map(|c| c.to_string()))),
        // The syllable of each lyric line (always five entries), and whether the beat can
        // carry one (a struck note: no rest, grace beat or tied note).
        lyrics: tri(beats.iter().map(|b| {
            (0..model::MAX_LYRIC_LINES)
                .map(|line| model::lyric_line(&b.lyrics, line).to_string())
                .collect::<Vec<_>>()
        })),
        sung: tri(beats.iter().map(Beat::is_sung)),
        grace: tri(beats.iter().map(|b| {
            b.grace.map(|g| match g {
                Grace::BeforeBeat => "before",
                Grace::OnBeat => "on",
            })
        })),
    }
}

pub(super) fn notes_json(notes: &[Note]) -> NotesJson {
    let flag = |f: fn(&Note) -> bool| tri(notes.iter().map(f));
    NotesJson {
        count: notes.len(),
        palm_mute: flag(|n| n.effects.palm_mute),
        let_ring: flag(|n| n.effects.let_ring),
        dead: flag(|n| n.effects.dead),
        ghost: flag(|n| n.effects.ghost),
        vibrato: tri(notes.iter().map(|n| vibrato_name(n.effects.vibrato))),
        hammer_pull: flag(|n| n.effects.hammer_pull),
        tapped: flag(|n| n.effects.tapped),
        tied: flag(|n| n.tied),
        staccato: flag(|n| n.effects.accent_flags & articulation::STACCATO != 0),
        tenuto: flag(|n| n.effects.accent_flags & articulation::TENUTO != 0),
        accent: tri(notes.iter().map(|n| {
            let f = n.effects.accent_flags;
            if f & articulation::HEAVY_ACCENT != 0 {
                "heavy"
            } else if f & articulation::ACCENT != 0 {
                "accent"
            } else {
                "none"
            }
        })),
        slide: tri(notes.iter().map(|n| {
            let f = n.effects.slide_flags;
            if f & slide::LEGATO != 0 {
                "legato"
            } else if f & slide::SHIFT != 0 {
                "shift"
            } else {
                "none"
            }
        })),
        pick_scrape: tri(notes.iter().map(|n| {
            let f = n.effects.slide_flags;
            if f & slide::SCRAPE_DOWN != 0 {
                Some("down")
            } else {
                (f & slide::SCRAPE_UP != 0).then_some("up")
            }
        })),
        harmonic: tri(notes
            .iter()
            .map(|n| n.effects.harmonic.as_ref().map(|h| lower_first(&h.kind)))),
        bend: flag(|n| n.effects.bend.is_some()),
        bend_preset: tri(notes
            .iter()
            .map(|n| techniques::preset_json(n.effects.bend.as_ref(), techniques::bend_kind))),
        bend_points: tri(notes
            .iter()
            .map(|n| techniques::points_json(n.effects.bend.as_ref()))),
        trill: tri(notes.iter().map(|n| n.effects.trill)),
        dynamic: tri(notes.iter().map(|n| n.effects.dynamic.map(dynamic_name))),
        finger: tri(notes.iter().map(|n| n.effects.finger)),
    }
}

pub(super) fn track_of(score: &Score, staff: Id) -> Option<(usize, &Track)> {
    score
        .tracks
        .iter()
        .enumerate()
        .find(|(_, t)| t.staves.iter().any(|s| s.id == staff))
}

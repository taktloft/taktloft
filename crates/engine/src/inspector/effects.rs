// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The inspector's changes to the effects of beats and notes, and the fretting that follows
//! them.

use document::{Op, VoiceRef};
use model::{
    BeatProperties, Fade, Grace, Hairpin, Harmonic, Id, MAX_STRUM_EARLY, Note, NotePitch,
    OctaveSign, Score, Slap, Stroke, StrokeDirection, StrokeKind, articulation, slide,
};
use timing::Rational;

use crate::api::{PartialBeatFx, PartialNoteFx, parse_dynamic};
use crate::edit::Problem;
use crate::{Error, MAX_FRET, techniques};

use super::read::track_of;
use super::{rejected, upper_first};

/// Ticks in a whole note, the unit of a strum's length (960 a quarter, as in Guitar Pro).
pub(super) const STRUM_TICKS: u16 = 3840;
/// The longest strum that can be set: a quarter note.
const MAX_STRUM_TICKS: u16 = 960;

/// `first`: the beat is the first of those the change applies to; a ring break and a text are
/// set on that one only (a selection gets one), and cleared on all.
pub(super) fn apply_beat_fx(
    p: &mut BeatProperties,
    fx: &PartialBeatFx,
    first: bool,
) -> Result<(), Error> {
    if let Some(n) = fx.tremolo_picking {
        p.marks.tremolo_picking = n.min(3);
    }
    if let Some(on) = fx.ring_break
        && (first || !on)
    {
        p.marks.ring_break = on;
    }
    if let Some(stroke) = &fx.stroke {
        p.stroke = match stroke.as_deref() {
            None => None,
            Some(name) => {
                let (direction, kind) = match name {
                    "down" => (StrokeDirection::Down, StrokeKind::Pick),
                    "up" => (StrokeDirection::Up, StrokeKind::Pick),
                    "arpeggioDown" => (StrokeDirection::Down, StrokeKind::Arpeggio),
                    "arpeggioUp" => (StrokeDirection::Up, StrokeKind::Arpeggio),
                    // A brush keeps its length when only its direction changes; a new one
                    // has none, and is played at the natural speed of a strum.
                    "brushDown" | "brushUp" => (
                        if name == "brushDown" {
                            StrokeDirection::Down
                        } else {
                            StrokeDirection::Up
                        },
                        match p.stroke.map(|s| s.kind) {
                            Some(kind @ StrokeKind::Brush { .. }) => kind,
                            _ => StrokeKind::Brush {
                                length: Rational::ZERO,
                                early: 0,
                            },
                        },
                    ),
                    other => return Err(Error::Request(format!("not a stroke: {other}"))),
                };
                Some(Stroke { direction, kind })
            }
        };
    }
    if let Some(Stroke {
        kind: StrokeKind::Brush { length, early },
        ..
    }) = &mut p.stroke
    {
        if let Some(ticks) = fx.strum_length {
            *length = ticks.map_or(Rational::ZERO, |ticks| {
                let ticks = ticks.clamp(1, MAX_STRUM_TICKS);
                Rational::new(i64::from(ticks), i64::from(STRUM_TICKS))
            });
        }
        if let Some(permille) = fx.strum_early {
            *early = permille.min(MAX_STRUM_EARLY);
        }
    }
    if let Some(text) = &fx.text {
        let text = crate::edit::typed(text);
        if first || text.is_empty() {
            p.text = text;
        }
    }
    if let Some(fade) = &fx.fade {
        p.marks.fade = match fade.as_deref() {
            None => None,
            Some("in") => Some(Fade::In),
            Some("out") => Some(Fade::Out),
            Some("swell") => Some(Fade::VolumeSwell),
            Some(other) => return Err(Error::Request(format!("not a fade: {other}"))),
        };
    }
    if let Some(hairpin) = &fx.hairpin {
        p.marks.hairpin = match hairpin.as_deref() {
            None => None,
            Some("crescendo") => Some(Hairpin::Crescendo),
            Some("decrescendo") => Some(Hairpin::Decrescendo),
            Some(other) => return Err(Error::Request(format!("not a hairpin: {other}"))),
        };
    }
    if let Some(octave) = &fx.octave {
        let parse = |name: &str| {
            OctaveSign::from_name(name)
                .ok_or_else(|| Error::Request(format!("not an octave sign: {name}")))
        };
        p.marks.octave = octave.as_deref().map(parse).transpose()?;
    }
    if let Some(slap) = &fx.slap {
        p.marks.slap = match slap.as_deref() {
            None => None,
            Some("tap") => Some(Slap::Tap),
            Some("slap") => Some(Slap::Slap),
            Some("pop") => Some(Slap::Pop),
            Some(other) => return Err(Error::Request(format!("not a slap: {other}"))),
        };
    }
    if let Some(whammy) = &fx.whammy {
        p.marks.whammy = whammy
            .as_ref()
            .map(|w| {
                techniques::whammy_preset(&w.kind, w.amount).ok_or_else(|| {
                    Error::Request(format!("not a whammy bar preset: {} {}", w.kind, w.amount))
                })
            })
            .transpose()?;
    }
    if let Some(points) = &fx.whammy_points {
        p.marks.whammy = points
            .as_ref()
            .map(|points| {
                techniques::curve_from_points(
                    points,
                    -techniques::MAX_WHAMMY,
                    techniques::MAX_WHAMMY,
                )
                .map_err(|e| Error::Request(format!("not a whammy bar curve: {e}")))
            })
            .transpose()?;
    }
    if let Some(grace) = &fx.grace {
        p.grace = match grace.as_deref() {
            None => None,
            Some("before") => Some(Grace::BeforeBeat),
            Some("on") => Some(Grace::OnBeat),
            Some(other) => return Err(Error::Request(format!("not a grace: {other}"))),
        };
    }
    Ok(())
}

pub(super) fn apply_note_fx(note: &mut Note, fx: &PartialNoteFx) -> Result<(), Error> {
    let e = &mut note.effects;
    let set = |target: &mut bool, value: Option<bool>| {
        if let Some(v) = value {
            *target = v;
        }
    };
    set(&mut e.palm_mute, fx.palm_mute);
    set(&mut e.let_ring, fx.let_ring);
    set(&mut e.dead, fx.dead);
    set(&mut e.ghost, fx.ghost);
    set(&mut e.vibrato, fx.vibrato);
    set(&mut e.hammer_pull, fx.hammer_pull);
    set(&mut e.tapped, fx.tapped);
    set(&mut note.tied, fx.tied);
    let bit = |flags: &mut u8, mask: u8, value: Option<bool>| match value {
        Some(true) => *flags |= mask,
        Some(false) => *flags &= !mask,
        None => {}
    };
    bit(&mut e.accent_flags, articulation::STACCATO, fx.staccato);
    bit(&mut e.accent_flags, articulation::TENUTO, fx.tenuto);
    if let Some(accent) = &fx.accent {
        e.accent_flags &= !(articulation::ACCENT | articulation::HEAVY_ACCENT);
        match accent.as_str() {
            "none" => {}
            "accent" => e.accent_flags |= articulation::ACCENT,
            "heavy" => e.accent_flags |= articulation::HEAVY_ACCENT,
            other => return Err(Error::Request(format!("not an accent: {other}"))),
        }
    }
    if let Some(slide_kind) = &fx.slide {
        e.slide_flags &= !(slide::SHIFT | slide::LEGATO);
        match slide_kind.as_str() {
            "none" => {}
            "shift" => e.slide_flags |= slide::SHIFT,
            "legato" => e.slide_flags |= slide::LEGATO,
            other => return Err(Error::Request(format!("not a slide: {other}"))),
        }
    }
    if let Some(harmonic) = &fx.harmonic {
        let fret = match note.pitch {
            NotePitch::Fretted { fret, .. } => f32::from(fret),
            NotePitch::Pitched { midi } => f32::from(midi),
            NotePitch::Drum { .. } => 0.0,
        };
        e.harmonic = harmonic.as_ref().map(|kind| Harmonic {
            kind: upper_first(kind),
            // A natural harmonic's node is the fret it is played on; the others sound an
            // octave above the fretted note, as Guitar Pro stores them.
            fret: if kind.eq_ignore_ascii_case("natural") {
                fret
            } else {
                12.0
            },
        });
    }
    if let Some(bend) = fx.bend {
        // The checkbox keeps a bend that is there (a preset or imported curve).
        e.bend = bend.then(|| {
            e.bend
                .or_else(|| techniques::bend_preset("bend", 100))
                .unwrap_or_default()
        });
    }
    if let Some(preset) = &fx.bend_preset {
        e.bend = preset
            .as_ref()
            .map(|p| {
                techniques::bend_preset(&p.kind, p.amount).ok_or_else(|| {
                    Error::Request(format!("not a bend preset: {} {}", p.kind, p.amount))
                })
            })
            .transpose()?;
    }
    if let Some(points) = &fx.bend_points {
        e.bend = points
            .as_ref()
            .map(|points| {
                techniques::curve_from_points(points, 0.0, techniques::MAX_BEND)
                    .map_err(|e| Error::Request(format!("not a bend curve: {e}")))
            })
            .transpose()?;
    }
    if let Some(trill) = &fx.trill {
        e.trill = *trill;
    }
    if let Some(dynamic) = &fx.dynamic {
        e.dynamic = dynamic.as_deref().map(parse_dynamic).transpose()?;
    }
    Ok(())
}

/// The ops for a change of tuning or capo with the notes fingered again so that they keep
/// their pitch (`keep: "pitches"`). Nothing changes if a note can't be fingered.
pub(super) fn refret(
    score: &Score,
    staff_id: Id,
    new_tuning: &[u8],
    new_capo: u8,
) -> Result<Vec<Op>, Error> {
    let (_, track) = track_of(score, staff_id).ok_or(crate::not_found("staff", staff_id))?;
    let staff = track
        .staves
        .iter()
        .find(|s| s.id == staff_id)
        .ok_or(crate::not_found("staff", staff_id))?;
    let mut ops = Vec::new();
    for entry in score.staff_timeline(staff) {
        for voice in &entry.bar.voices {
            let mut changed = false;
            let mut beats = voice.beats.clone();
            for beat in &mut beats {
                let mut taken: Vec<u8> = Vec::new();
                for note in &mut beat.notes {
                    let NotePitch::Fretted { string, fret } = note.pitch else {
                        continue;
                    };
                    let Some(&open) = staff.tuning.get(usize::from(string)) else {
                        continue;
                    };
                    let sounding = i32::from(open) + i32::from(staff.capo_fret) + i32::from(fret);
                    let fits = |s: usize| {
                        let f = sounding - i32::from(new_tuning[s]) - i32::from(new_capo);
                        (0..=i32::from(MAX_FRET)).contains(&f).then_some(f as u8)
                    };
                    let same = usize::from(string);
                    let choice = if same < new_tuning.len() && !taken.contains(&string) {
                        fits(same).map(|f| (string, f))
                    } else {
                        None
                    }
                    .or_else(|| {
                        (0..new_tuning.len())
                            .filter(|s| !taken.contains(&(*s as u8)))
                            .filter_map(|s| fits(s).map(|f| (s as u8, f)))
                            .min_by_key(|(_, f)| *f)
                    });
                    let Some((new_string, new_fret)) = choice else {
                        return Err(rejected(Problem::NoString, ""));
                    };
                    taken.push(new_string);
                    if (new_string, new_fret) != (string, fret) {
                        changed = true;
                    }
                    note.pitch = NotePitch::Fretted {
                        string: new_string,
                        fret: new_fret,
                    };
                }
            }
            if changed {
                ops.push(Op::SetVoice {
                    voice: VoiceRef {
                        staff: staff_id,
                        bar: entry.id,
                        voice: voice.slot,
                    },
                    beats,
                });
            }
        }
    }
    Ok(ops)
}

/// `RemoveNote` for every note on a string the staff won't have any more.
pub(super) fn drop_strings(score: &Score, staff_id: Id, strings: usize) -> (Vec<Op>, usize) {
    let mut ops = Vec::new();
    let Some((_, track)) = track_of(score, staff_id) else {
        return (ops, 0);
    };
    let Some(staff) = track.staves.iter().find(|s| s.id == staff_id) else {
        return (ops, 0);
    };
    for entry in score.staff_timeline(staff) {
        for voice in &entry.bar.voices {
            for beat in &voice.beats {
                for note in &beat.notes {
                    if matches!(note.pitch, NotePitch::Fretted { string, .. } if usize::from(string) >= strings)
                    {
                        ops.push(Op::RemoveNote {
                            note: document::NoteRef {
                                beat: document::BeatRef {
                                    voice: VoiceRef {
                                        staff: staff_id,
                                        bar: entry.id,
                                        voice: voice.slot,
                                    },
                                    beat: beat.id,
                                },
                                note: note.id,
                            },
                        });
                    }
                }
            }
        }
    }
    let count = ops.len();
    (ops, count)
}

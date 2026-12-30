// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Toggling the effects of notes and beats (bends, harmonics, strokes, slaps …).

use document::{BeatRef, Document, Error, NoteRef, Op, VoiceRef};
use model::{
    Beat, Bend, Fade, FermataKind, Grace, Harmonic, Note, NoteEffects, NotePitch, Slap, Stroke,
    StrokeDirection, StrokeKind, Vibrato,
};

use crate::edit::cursor::{beat_ref, locate, staff_of};
use crate::edit::selection::{self};
use crate::edit::{EditCommand, Outcome};
use crate::edit::{Problem, fermata, finger, grace, pedal};

use super::{find_beat, missing, note_at, nothing_selected, targets};

/// The note effects a command can toggle (`ToggleNoteEffect`'s argument).
mod note_fx {
    pub const PALM_MUTE: u8 = 1;
    pub const LET_RING: u8 = 2;
    pub const DEAD: u8 = 3;
    pub const GHOST: u8 = 4;
    pub const VIBRATO: u8 = 5;
    pub const HAMMER_PULL: u8 = 6;
    pub const TAPPED: u8 = 7;
    pub const STACCATO: u8 = 8;
    pub const ACCENT: u8 = 9;
    pub const TENUTO: u8 = 10;
    pub const SLIDE: u8 = 11;
    pub const SLIDE_IN: u8 = 12;
    pub const SLIDE_OUT: u8 = 13;
    pub const HARMONIC_NATURAL: u8 = 14;
    pub const HARMONIC_ARTIFICIAL: u8 = 15;
    pub const HARMONIC_PINCH: u8 = 16;
    pub const BEND: u8 = 17;
    pub const TRILL: u8 = 18;
    /// The fingers of a keyboard, from the thumb (#238).
    pub const FINGER_1: u8 = 19;
    pub const FINGER_5: u8 = 23;
}

fn harmonic_kind(fx: u8) -> &'static str {
    match fx {
        note_fx::HARMONIC_NATURAL => "Natural",
        note_fx::HARMONIC_ARTIFICIAL => "Artificial",
        _ => "Pinch",
    }
}

/// Whether the note has the effect (the cycling ones count as "has" when set).
fn has_note_fx(e: &NoteEffects, fx: u8) -> bool {
    use model::articulation::{ACCENT, HEAVY_ACCENT, STACCATO, TENUTO};
    use model::slide::{IN_FROM_BELOW, LEGATO, OUT_DOWN, SHIFT};
    match fx {
        note_fx::PALM_MUTE => e.palm_mute,
        note_fx::LET_RING => e.let_ring,
        note_fx::DEAD => e.dead,
        note_fx::GHOST => e.ghost,
        note_fx::VIBRATO => e.vibrato.is_some(),
        note_fx::HAMMER_PULL => e.hammer_pull,
        note_fx::TAPPED => e.tapped,
        note_fx::STACCATO => e.accent_flags & STACCATO != 0,
        note_fx::ACCENT => e.accent_flags & (ACCENT | HEAVY_ACCENT) != 0,
        note_fx::TENUTO => e.accent_flags & TENUTO != 0,
        note_fx::SLIDE => e.slide_flags & (SHIFT | LEGATO) != 0,
        note_fx::SLIDE_IN => e.slide_flags & IN_FROM_BELOW != 0,
        note_fx::SLIDE_OUT => e.slide_flags & OUT_DOWN != 0,
        note_fx::HARMONIC_NATURAL | note_fx::HARMONIC_ARTIFICIAL | note_fx::HARMONIC_PINCH => e
            .harmonic
            .as_ref()
            .is_some_and(|h| h.kind == harmonic_kind(fx)),
        note_fx::BEND => e.bend.is_some(),
        note_fx::TRILL => e.trill.is_some(),
        _ => false,
    }
}

/// Sets (`on`) or clears an effect; the cycling ones (accent, slide) step on instead.
fn apply_note_fx(e: &mut NoteEffects, fx: u8, on: bool, fret: u8) {
    use model::articulation::{ACCENT, HEAVY_ACCENT, STACCATO, TENUTO};
    use model::slide::{IN_FROM_BELOW, LEGATO, OUT_DOWN, SHIFT};
    let bit = |flags: &mut u8, mask: u8| {
        if on {
            *flags |= mask;
        } else {
            *flags &= !mask;
        }
    };
    match fx {
        note_fx::PALM_MUTE => e.palm_mute = on,
        note_fx::LET_RING => e.let_ring = on,
        note_fx::DEAD => e.dead = on,
        note_fx::GHOST => e.ghost = on,
        note_fx::VIBRATO => e.vibrato = on.then_some(Vibrato::Slight),
        note_fx::HAMMER_PULL => e.hammer_pull = on,
        note_fx::TAPPED => e.tapped = on,
        note_fx::STACCATO => bit(&mut e.accent_flags, STACCATO),
        // none → accent → heavy accent → none
        note_fx::ACCENT => {
            let flags = e.accent_flags;
            e.accent_flags &= !(ACCENT | HEAVY_ACCENT);
            if flags & HEAVY_ACCENT != 0 {
            } else if flags & ACCENT != 0 {
                e.accent_flags |= HEAVY_ACCENT;
            } else {
                e.accent_flags |= ACCENT;
            }
        }
        note_fx::TENUTO => bit(&mut e.accent_flags, TENUTO),
        // none → shift → legato → none
        note_fx::SLIDE => {
            let flags = e.slide_flags;
            e.slide_flags &= !(SHIFT | LEGATO);
            if flags & LEGATO != 0 {
            } else if flags & SHIFT != 0 {
                e.slide_flags |= LEGATO;
            } else {
                e.slide_flags |= SHIFT;
            }
        }
        note_fx::SLIDE_IN => bit(&mut e.slide_flags, IN_FROM_BELOW),
        note_fx::SLIDE_OUT => bit(&mut e.slide_flags, OUT_DOWN),
        note_fx::HARMONIC_NATURAL | note_fx::HARMONIC_ARTIFICIAL | note_fx::HARMONIC_PINCH => {
            e.harmonic = on.then(|| Harmonic {
                kind: harmonic_kind(fx).to_string(),
                // A natural harmonic's node is the fret it is played on; the others sound
                // an octave above the fretted note, as Guitar Pro stores them.
                fret: if fx == note_fx::HARMONIC_NATURAL {
                    f32::from(fret)
                } else {
                    12.0
                },
            });
        }
        note_fx::BEND => {
            // A full bend as Guitar Pro stores it: up a tone and held.
            e.bend = on.then_some(Bend {
                origin: (0.0, 0.0),
                middle1: (30.0, 100.0),
                middle2: (30.0, 100.0),
                destination: (60.0, 100.0),
            });
        }
        note_fx::TRILL => e.trill = on.then(|| fret.saturating_add(2)),
        _ => {}
    }
}

pub(super) fn toggle_note_effect(
    doc: &mut Document,
    command: &EditCommand,
) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let fx = command.a;
    if (note_fx::FINGER_1..=note_fx::FINGER_5).contains(&fx) {
        return type_finger(doc, command, fx - note_fx::FINGER_1 + 1);
    }
    let score = doc.score();
    // The notes to change: (note, its effects, its fret).
    let mut notes: Vec<(NoteRef, NoteEffects, u8)> = Vec::new();
    let fret_of = |note: &Note| match note.pitch {
        NotePitch::Fretted { fret, .. } => fret,
        NotePitch::Pitched { midi } => midi,
        NotePitch::Drum { .. } => 0,
    };
    if let Some(selection) = &command.selection {
        let Some(resolved) = selection::resolve(score, selection) else {
            return Ok(nothing_selected(command));
        };
        for hit in selection::beats_in(score, &resolved) {
            let target = BeatRef {
                voice: VoiceRef {
                    staff: hit.staff,
                    bar: hit.bar,
                    voice: hit.voice,
                },
                beat: hit.beat.id,
            };
            for note in &hit.beat.notes {
                if !resolved.takes(note) {
                    continue;
                }
                notes.push((
                    NoteRef {
                        beat: target,
                        note: note.id,
                    },
                    note.effects.clone(),
                    fret_of(note),
                ));
            }
        }
        if notes.is_empty() {
            return Ok(nothing_selected(command));
        }
    } else if let Some(id) = cursor.beat {
        let here = locate(score, cursor.staff, cursor.bar).ok_or_else(|| missing(command))?;
        let target = beat_ref(&cursor, id);
        let beat = find_beat(score, target).ok_or(Error::NotFound("beat", id))?;
        let chosen: Vec<&Note> = match note_at(here.track, beat, cursor.string) {
            Some(note) => vec![note],
            None => beat.notes.iter().collect(),
        };
        for note in chosen {
            notes.push((
                NoteRef {
                    beat: target,
                    note: note.id,
                },
                note.effects.clone(),
                fret_of(note),
            ));
        }
    }
    let cycling = matches!(fx, note_fx::ACCENT | note_fx::SLIDE);
    let all_have = !notes.is_empty() && notes.iter().all(|(_, e, _)| has_note_fx(e, fx));
    for (note, mut effects, fret) in notes {
        apply_note_fx(&mut effects, fx, cycling || !all_have, fret);
        doc.apply(Op::SetNoteEffects { note, effects })?;
    }
    Ok(Outcome::at(cursor))
}

/// Writes a finger on the cursor's note or, on no single note, on one of its beat and of each
/// selected beat ([`finger::typed`]); or takes it off if all of them have it.
fn type_finger(doc: &mut Document, command: &EditCommand, finger: u8) -> Result<Outcome, Error> {
    let score = doc.score();
    let beats = targets(score, command);
    if beats.is_empty() {
        return Ok(nothing_selected(command));
    }
    let selected = command.selection.as_ref();
    let selected = selected.and_then(|selection| selection::resolve(score, selection));
    let mut chords = Vec::new();
    let mut keyboard = false;
    for (target, beat) in &beats {
        let staff = staff_of(score, target.voice.staff);
        let Some((track, staff)) = staff.filter(|(track, _)| track.instrument.has_pedal()) else {
            continue;
        };
        keyboard = true;
        let one = note_at(track, beat, command.cursor.string);
        let notes: Vec<&Note> = match (&selected, one) {
            (Some(selected), _) => beat.notes.iter().filter(|n| selected.takes(n)).collect(),
            (None, Some(note)) => vec![note],
            (None, None) => beat.notes.iter().collect(),
        };
        if !notes.is_empty() {
            chords.push((*target, staff, notes));
        }
    }
    if !keyboard {
        return Ok(Outcome::stopped(Problem::KeyboardOnly, "", command.cursor));
    }
    let has = |notes: &[&Note]| notes.iter().any(|n| n.effects.finger == Some(finger));
    let all_have = chords.iter().all(|(_, _, notes)| has(notes));
    let mut ops = Vec::new();
    for (beat, staff, notes) in &chords {
        if has(notes) && !all_have {
            continue;
        }
        let pitch = |n: &Note| fingering::midi_of(&staff.tuning, staff.capo_fret, n.pitch);
        for (note, finger) in finger::typed(notes, pitch, finger) {
            ops.push(Op::SetNoteEffects {
                note: NoteRef {
                    beat: *beat,
                    note: note.id,
                },
                effects: NoteEffects {
                    finger,
                    ..note.effects.clone()
                },
            });
        }
    }
    for op in ops {
        doc.apply(op)?;
    }
    Ok(Outcome::at(command.cursor))
}

/// The beat effects (`ToggleBeatEffect`'s argument).
mod beat_fx {
    pub const TREMOLO: u8 = 1;
    pub const FADE_IN: u8 = 2;
    pub const FADE_OUT: u8 = 3;
    pub const SWELL: u8 = 4;
    pub const STROKE_DOWN: u8 = 5;
    pub const STROKE_UP: u8 = 6;
    pub const ARPEGGIO_DOWN: u8 = 7;
    pub const ARPEGGIO_UP: u8 = 8;
    pub const TAP: u8 = 9;
    pub const SLAP: u8 = 10;
    pub const POP: u8 = 11;
    /// A grace beat, before the beat; taken off whenever it plays (#797).
    pub const GRACE: u8 = 12;
    pub const GRACE_ON: u8 = 13;
    /// A ring break (#697): stops everything still ringing where the beat starts.
    pub const RING_BREAK: u8 = 14;
    /// Fermatas (#175), which are on the master bar where the beat starts.
    pub const FERMATA: u8 = 15;
    pub const FERMATA_SHORT: u8 = 16;
    pub const FERMATA_LONG: u8 = 17;
    /// The sustain pedal of a keyboard (#238).
    pub const PEDAL: u8 = 18;
}

fn beat_fx_fermata(fx: u8) -> Option<FermataKind> {
    match fx {
        beat_fx::FERMATA => Some(FermataKind::Medium),
        beat_fx::FERMATA_SHORT => Some(FermataKind::Short),
        beat_fx::FERMATA_LONG => Some(FermataKind::Long),
        _ => None,
    }
}

fn beat_fx_stroke(fx: u8) -> Option<Stroke> {
    let (direction, kind) = match fx {
        beat_fx::STROKE_DOWN => (StrokeDirection::Down, StrokeKind::Pick),
        beat_fx::STROKE_UP => (StrokeDirection::Up, StrokeKind::Pick),
        beat_fx::ARPEGGIO_DOWN => (StrokeDirection::Down, StrokeKind::Arpeggio),
        beat_fx::ARPEGGIO_UP => (StrokeDirection::Up, StrokeKind::Arpeggio),
        _ => return None,
    };
    Some(Stroke { direction, kind })
}

fn has_beat_fx(beat: &Beat, fx: u8) -> bool {
    match fx {
        beat_fx::TREMOLO => beat.marks.tremolo_picking > 0,
        beat_fx::FADE_IN => beat.marks.fade == Some(Fade::In),
        beat_fx::FADE_OUT => beat.marks.fade == Some(Fade::Out),
        beat_fx::SWELL => beat.marks.fade == Some(Fade::VolumeSwell),
        beat_fx::TAP => beat.marks.slap == Some(Slap::Tap),
        beat_fx::SLAP => beat.marks.slap == Some(Slap::Slap),
        beat_fx::POP => beat.marks.slap == Some(Slap::Pop),
        beat_fx::GRACE => beat.grace.is_some(),
        beat_fx::GRACE_ON => beat.grace == Some(Grace::OnBeat),
        beat_fx::RING_BREAK => beat.marks.ring_break,
        _ => beat_fx_stroke(fx).is_some_and(|s| {
            beat.stroke
                .map(|b| (b.direction, discriminant_kind(b.kind)))
                == Some((s.direction, discriminant_kind(s.kind)))
        }),
    }
}

/// The kind of a stroke without the length of a brush.
fn discriminant_kind(kind: StrokeKind) -> u8 {
    match kind {
        StrokeKind::Pick => 0,
        StrokeKind::Brush { .. } => 1,
        StrokeKind::Arpeggio => 2,
    }
}

pub(super) fn toggle_beat_effect(
    doc: &mut Document,
    command: &EditCommand,
) -> Result<Outcome, Error> {
    let fx = command.a;
    let mut beats = targets(doc.score(), command);
    if beats.is_empty() {
        return Ok(if command.selection.is_some() {
            nothing_selected(command)
        } else {
            Outcome::at(command.cursor)
        });
    }
    if let Some(kind) = beat_fx_fermata(fx) {
        let score = doc.score();
        let place = fermata::place(score, &command.cursor, command.selection.as_ref());
        if let Some(place) = place {
            let on = fermata::kind_at(score, place) != Some(kind);
            let op = fermata::set(score, place, on.then_some(kind));
            doc.apply(op)?;
        }
        return Ok(Outcome::at(command.cursor));
    }
    if fx == beat_fx::PEDAL {
        if targets(doc.score(), command).is_empty() {
            return Ok(nothing_selected(command));
        }
        let ops = pedal::toggle(doc.score(), &command.cursor, command.selection.as_ref());
        let Some(ops) = ops else {
            return Ok(Outcome::stopped(Problem::KeyboardOnly, "", command.cursor));
        };
        for op in ops {
            doc.apply(op)?;
        }
        return Ok(Outcome::at(command.cursor));
    }
    if fx == beat_fx::RING_BREAK {
        // A selection of several beats gets one break, on its first beat.
        beats.truncate(1);
    }
    let all_have = beats.iter().all(|(_, b)| has_beat_fx(b, fx));
    for (target, beat) in beats {
        let mut p = beat.properties();
        let on = !all_have;
        match fx {
            // none → eighths → sixteenths → thirty-seconds → none
            beat_fx::TREMOLO => p.marks.tremolo_picking = (p.marks.tremolo_picking + 1) % 4,
            beat_fx::FADE_IN | beat_fx::FADE_OUT | beat_fx::SWELL => {
                p.marks.fade = on.then_some(match fx {
                    beat_fx::FADE_IN => Fade::In,
                    beat_fx::FADE_OUT => Fade::Out,
                    _ => Fade::VolumeSwell,
                });
            }
            beat_fx::TAP | beat_fx::SLAP | beat_fx::POP => {
                p.marks.slap = on.then_some(match fx {
                    beat_fx::TAP => Slap::Tap,
                    beat_fx::SLAP => Slap::Slap,
                    _ => Slap::Pop,
                });
            }
            beat_fx::RING_BREAK => p.marks.ring_break = on,
            beat_fx::GRACE => grace::set(&mut p, on.then_some(Grace::BeforeBeat)),
            beat_fx::GRACE_ON => grace::set(&mut p, on.then_some(Grace::OnBeat)),
            _ => p.stroke = if on { beat_fx_stroke(fx) } else { None },
        }
        if p != beat.properties() {
            doc.apply(Op::SetBeatProperties {
                beat: target,
                properties: p,
            })?;
        }
    }
    Ok(Outcome::at(command.cursor))
}

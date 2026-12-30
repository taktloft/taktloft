// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Beats and their notes.

use super::later_marks::{decode_later_marks, encode_later_marks, later_marks};
use super::tables::{DYNAMICS, GRACES, NOTE_VALUES};
use super::{Reader, Result, Writer};
use model::{
    Beat, BeatMarks, Bend, Duration, Fade, Hairpin, Harmonic, Id, MAX_STRUM_EARLY, Note,
    NoteEffects, NotePitch, Ratio, Slap, Stroke, StrokeDirection, StrokeKind, Tuplet, Vibrato,
};

/// Format version of beats: version 2 added the stroke mark (version 1 beats have none),
/// version 3 the beat marks (tremolo picking, fade, slap, whammy bar) and the trill, version
/// 4 the per-note dynamic (`HAS_DYNAMIC`), version 5 the chord reference, version 6 the lyrics,
/// version 7 the hairpin, version 8 the ring break, version 9 the free text and how early a
/// strum is, version 10 a tuplet inside another one (#181), version 11 the later marks
/// (module `later_marks`, #178), a note's wide vibrato and its finger (#238). Only a beat that has a chord is written as
/// version 5 (the reference follows the marks), only one with lyrics as version 6 (a flags
/// byte, the chord reference if flagged, then the lyric lines), only one with a hairpin as
/// version 7 (as version 6, with the hairpin's byte after the marks), only one with a ring
/// break as version 8 (as version 7, and bit 7 of the marks byte), only one with a text or an early strum
/// as version 9 (as version 8, with two bytes after a brush's length and the text after the
/// lyric lines), only one in a nested tuplet as version 10 (as version 9, with the outer ratio
/// after the inner one), only one with a later mark as version 11 (as version 10, with the
/// outer ratio 0 if there is none and the later marks after the text); the others stay
/// version 4.
/// Builds of version 7 read bit 7 as damage, so a break needs a version of its own.
pub(super) const BEAT_VERSION: u8 = 11;
/// The version of a beat in a nested tuplet without later marks.
const BEAT_VERSION_NESTED: u8 = 10;
/// The version of a beat with a text or an early strum, and no tuplet in a tuplet.
const BEAT_VERSION_TEXT: u8 = 9;
/// The version of a beat with a ring break, no text and no early strum.
const BEAT_VERSION_RING_BREAK: u8 = 8;
/// The version of a beat with a hairpin and no ring break.
const BEAT_VERSION_HAIRPIN: u8 = 7;
/// The version of a beat with lyrics and no hairpin.
const BEAT_VERSION_LYRICS: u8 = 6;
/// The newest version a beat without a chord or lyrics is written as.
const BEAT_VERSION_PLAIN: u8 = 4;
/// The version of a beat with a chord and no lyrics.
const BEAT_VERSION_CHORD: u8 = 5;

/// Version 6 flag: the beat has a chord reference.
const BEAT_HAS_CHORD: u8 = 1;

// Note flags.
const TIED: u16 = 1 << 0;
const PALM_MUTE: u16 = 1 << 1;
const LET_RING: u16 = 1 << 2;
const DEAD: u16 = 1 << 3;
const GHOST: u16 = 1 << 4;
const VIBRATO: u16 = 1 << 5;
const HAMMER_PULL: u16 = 1 << 6;
const TAPPED: u16 = 1 << 7;
const HAS_HARMONIC: u16 = 1 << 8;
const HAS_BEND: u16 = 1 << 9;
const HAS_TRILL: u16 = 1 << 10;
/// Beat version 4: a byte follows, the index into [`DYNAMICS`].
const HAS_DYNAMIC: u16 = 1 << 11;
/// Bits that exist in beat version 3 notes.
const V3_FLAGS: u16 = (1 << 11) - 1;
/// Beat version 11, with the later mark for it: the note's vibrato is a wide one.
const WIDE_VIBRATO: u16 = 1 << 12;
/// Beat version 11, with the later mark for it: a byte follows, the finger from 1 to 5.
const HAS_FINGER: u16 = 1 << 13;

pub fn encode_beat(beat: &Beat) -> Vec<u8> {
    let early_strum = beat
        .stroke
        .is_some_and(|s| matches!(s.kind, StrokeKind::Brush { early, .. } if early != 0));
    let outer = beat.duration.tuplet.and_then(|t| t.outer);
    let later = later_marks(beat);
    let version = if later != 0 {
        BEAT_VERSION
    } else if outer.is_some() {
        BEAT_VERSION_NESTED
    } else if early_strum || !beat.text.is_empty() {
        BEAT_VERSION_TEXT
    } else if beat.marks.ring_break {
        BEAT_VERSION_RING_BREAK
    } else if beat.marks.hairpin.is_some() {
        BEAT_VERSION_HAIRPIN
    } else if !beat.lyrics.is_empty() {
        BEAT_VERSION_LYRICS
    } else if beat.chord.is_some() {
        BEAT_VERSION_CHORD
    } else {
        BEAT_VERSION_PLAIN
    };
    let mut w = Writer::with_version(25 + beat.notes.len() * 20, version);
    w.id(beat.id);
    w.u8(beat.duration.value as u8);
    w.u8(beat.duration.dots);
    // A tuplet with 0 notes can't exist, so 0 stands for "no tuplet".
    let (actual, normal) = match beat.duration.tuplet {
        Some(tuplet) => (tuplet.actual, tuplet.normal),
        None => (0, 0),
    };
    w.u8(actual);
    w.u8(normal);
    if version >= BEAT_VERSION_NESTED {
        w.u8(outer.map_or(0, |outer| outer.actual));
        w.u8(outer.map_or(0, |outer| outer.normal));
    }
    w.u8(match beat.grace {
        None => 0,
        Some(grace) => grace as u8 + 1,
    });
    w.u8(beat.dynamic as u8);
    encode_stroke(&mut w, beat.stroke, version);
    encode_marks(&mut w, &beat.marks);
    if version >= BEAT_VERSION_HAIRPIN {
        w.u8(match beat.marks.hairpin {
            None => 0,
            Some(Hairpin::Crescendo) => 1,
            Some(Hairpin::Decrescendo) => 2,
        });
    }
    if version >= BEAT_VERSION_LYRICS {
        w.u8(if beat.chord.is_some() {
            BEAT_HAS_CHORD
        } else {
            0
        });
    }
    if let Some(chord) = beat.chord {
        w.id(chord);
    }
    if version >= BEAT_VERSION_LYRICS {
        w.u8(beat.lyrics.len() as u8);
        for syllable in &beat.lyrics {
            w.text(syllable);
        }
    }
    if version >= BEAT_VERSION_TEXT {
        w.text(&beat.text);
    }
    if version >= BEAT_VERSION {
        encode_later_marks(&mut w, beat);
    }
    w.u8(beat.notes.len() as u8);
    for note in &beat.notes {
        encode_note(&mut w, note);
    }
    w.bytes
}

/// A stroke as one byte, 0 for none, then 1 + 2·kind + direction (kinds: pick, brush,
/// arpeggio; directions: down, up); a brush is followed by its length
/// and, from version 9 on, how early it is.
fn encode_stroke(w: &mut Writer, stroke: Option<Stroke>, version: u8) {
    let Some(stroke) = stroke else {
        w.u8(0);
        return;
    };
    let kind = match stroke.kind {
        StrokeKind::Pick => 0,
        StrokeKind::Brush { .. } => 1,
        StrokeKind::Arpeggio => 2,
    };
    let direction = match stroke.direction {
        StrokeDirection::Down => 0,
        StrokeDirection::Up => 1,
    };
    w.u8(1 + 2 * kind + direction);
    if let StrokeKind::Brush { length, early } = stroke.kind {
        w.rational(length);
        if version >= BEAT_VERSION_TEXT {
            w.u16(early.min(MAX_STRUM_EARLY));
        }
    }
}

/// The marks as one byte: tremolo picking in bits 0–1, the fade in bits 2–3 (0 none, then in,
/// out, swell), slap in bits 4–5 (0 none, then tap, slap, pop), bit 6 set when a whammy bar
/// curve follows (four points), bit 7 set for a ring break.
fn encode_marks(w: &mut Writer, marks: &BeatMarks) {
    let fade = match marks.fade {
        None => 0,
        Some(Fade::In) => 1,
        Some(Fade::Out) => 2,
        Some(Fade::VolumeSwell) => 3,
    };
    let slap = match marks.slap {
        None => 0,
        Some(Slap::Tap) => 1,
        Some(Slap::Slap) => 2,
        Some(Slap::Pop) => 3,
    };
    let whammy = u8::from(marks.whammy.is_some());
    let ring_break = u8::from(marks.ring_break);
    // The fields don't overlap, so they add up (a sum has no mutants that change nothing).
    w.u8(marks.tremolo_picking.min(3)
        + (fade << 2)
        + (slap << 4)
        + (whammy << 6)
        + (ring_break << 7));
    if let Some(bend) = &marks.whammy {
        encode_bend(w, bend);
    }
}

/// `ring_break_allowed`: the beat is version 8 or newer; before, bit 7 was never written.
fn decode_marks(r: &mut Reader, ring_break_allowed: bool) -> Result<BeatMarks> {
    let code = r.u8()?;
    if code & 0x80 != 0 && !ring_break_allowed {
        return Err(r.damaged());
    }
    Ok(BeatMarks {
        tremolo_picking: code & 3,
        fade: match code >> 2 & 3 {
            1 => Some(Fade::In),
            2 => Some(Fade::Out),
            3 => Some(Fade::VolumeSwell),
            _ => None,
        },
        slap: match code >> 4 & 3 {
            1 => Some(Slap::Tap),
            2 => Some(Slap::Slap),
            3 => Some(Slap::Pop),
            _ => None,
        },
        whammy: if code & 0x40 != 0 {
            Some(decode_bend(r)?)
        } else {
            None
        },
        ring_break: code & 0x80 != 0,
        ..BeatMarks::default()
    })
}

fn encode_bend(w: &mut Writer, bend: &Bend) {
    for (offset, value) in [bend.origin, bend.middle1, bend.middle2, bend.destination] {
        w.f32(offset);
        w.f32(value);
    }
}

fn decode_bend(r: &mut Reader) -> Result<Bend> {
    let mut points = [(0.0, 0.0); 4];
    for point in &mut points {
        *point = (r.f32()?, r.f32()?);
    }
    Ok(Bend {
        origin: points[0],
        middle1: points[1],
        middle2: points[2],
        destination: points[3],
    })
}

fn decode_stroke(r: &mut Reader, version: u8) -> Result<Option<Stroke>> {
    let code = r.u8()?;
    if code == 0 {
        return Ok(None);
    }
    let direction = if (code - 1) % 2 == 0 {
        StrokeDirection::Down
    } else {
        StrokeDirection::Up
    };
    let kind = match (code - 1) / 2 {
        0 => StrokeKind::Pick,
        1 => StrokeKind::Brush {
            length: r.rational()?,
            early: if version >= BEAT_VERSION_TEXT {
                Some(r.u16()?)
                    .filter(|&early| early <= MAX_STRUM_EARLY)
                    .ok_or_else(|| r.damaged())?
            } else {
                0
            },
        },
        2 => StrokeKind::Arpeggio,
        _ => return Err(r.damaged()),
    };
    Ok(Some(Stroke { direction, kind }))
}

fn encode_note(w: &mut Writer, note: &Note) {
    w.id(note.id);
    match note.pitch {
        NotePitch::Fretted { string, fret } => {
            w.u8(0);
            w.u8(string);
            w.u8(fret);
        }
        NotePitch::Pitched { midi } => {
            w.u8(1);
            w.u8(midi);
            w.u8(0);
        }
        NotePitch::Drum { piece } => {
            w.u8(2);
            w.u16(piece);
        }
    }
    let effects = &note.effects;
    let mut flags = 0;
    for (flag, on) in [
        (TIED, note.tied),
        (PALM_MUTE, effects.palm_mute),
        (LET_RING, effects.let_ring),
        (DEAD, effects.dead),
        (GHOST, effects.ghost),
        (VIBRATO, effects.vibrato.is_some()),
        (WIDE_VIBRATO, effects.vibrato == Some(Vibrato::Wide)),
        (HAMMER_PULL, effects.hammer_pull),
        (TAPPED, effects.tapped),
        (HAS_HARMONIC, effects.harmonic.is_some()),
        (HAS_BEND, effects.bend.is_some()),
        (HAS_TRILL, effects.trill.is_some()),
        (HAS_DYNAMIC, effects.dynamic.is_some()),
        (HAS_FINGER, effects.finger.is_some()),
    ] {
        if on {
            flags |= flag;
        }
    }
    w.u16(flags);
    w.u8(effects.accent_flags);
    w.u8(effects.slide_flags);
    if let Some(harmonic) = &effects.harmonic {
        w.text(&harmonic.kind);
        w.f32(harmonic.fret);
    }
    if let Some(bend) = &effects.bend {
        encode_bend(w, bend);
    }
    if let Some(fret) = effects.trill {
        w.u8(fret);
    }
    if let Some(dynamic) = effects.dynamic {
        w.u8(dynamic as u8);
    }
    if let Some(finger) = effects.finger {
        w.u8(finger);
    }
}

/// The ID of an encoded beat, without decoding the rest.
pub fn beat_id(bytes: &[u8]) -> Result<Id> {
    Reader::with_versions(bytes, "beat", BEAT_VERSION)?.0.id()
}

pub fn decode_beat(bytes: &[u8]) -> Result<Beat> {
    let (mut r, version) = Reader::with_versions(bytes, "beat", BEAT_VERSION)?;
    let id = r.id()?;
    let value = r.lookup(&NOTE_VALUES)?;
    let dots = r.u8()?;
    // More than 6 dots would overflow the dot factor; nothing writes more than 3.
    if dots > 6 {
        return Err(r.damaged());
    }
    let actual = r.u8()?;
    let normal = r.u8()?;
    let tuplet = match (actual, normal) {
        (0, 0) => None,
        (0, _) | (_, 0) => return Err(r.damaged()),
        _ => Some(Tuplet::new(actual, normal)),
    };
    let tuplet = if version >= BEAT_VERSION_NESTED {
        let outer = Ratio::new(r.u8()?, r.u8()?);
        match tuplet {
            _ if version > BEAT_VERSION_NESTED && (outer.actual, outer.normal) == (0, 0) => tuplet,
            Some(inner) if outer.actual > 0 && outer.normal > 0 => Some(inner.inside(outer)),
            _ => return Err(r.damaged()),
        }
    } else {
        tuplet
    };
    let grace = match r.u8()? {
        0 => None,
        code => Some(
            *GRACES
                .get(usize::from(code - 1))
                .ok_or_else(|| r.damaged())?,
        ),
    };
    let dynamic = r.lookup(&DYNAMICS)?;
    let stroke = if version >= 2 {
        decode_stroke(&mut r, version)?
    } else {
        None
    };
    let mut marks = if version >= 3 {
        decode_marks(&mut r, version >= BEAT_VERSION_RING_BREAK)?
    } else {
        BeatMarks::default()
    };
    if version >= BEAT_VERSION_HAIRPIN {
        marks.hairpin = match r.u8()? {
            0 => None,
            1 => Some(Hairpin::Crescendo),
            2 => Some(Hairpin::Decrescendo),
            _ => return Err(r.damaged()),
        };
    }
    let has_chord = match version {
        ..=4 => false,
        5 => true,
        _ => r.u8()? & BEAT_HAS_CHORD != 0,
    };
    let chord = if has_chord { Some(r.id()?) } else { None };
    let mut lyrics = Vec::new();
    if version >= 6 {
        let count = r.u8()?;
        if usize::from(count) > model::MAX_LYRIC_LINES {
            return Err(r.damaged());
        }
        for _ in 0..count {
            lyrics.push(r.text()?);
        }
    }
    let text = if version >= BEAT_VERSION_TEXT {
        r.text()?
    } else {
        String::new()
    };
    if version >= BEAT_VERSION {
        decode_later_marks(&mut r, &mut marks)?;
    }
    let note_count = r.u8()?;
    let mut notes = Vec::with_capacity(usize::from(note_count));
    for _ in 0..note_count {
        notes.push(decode_note(&mut r, version)?);
    }
    r.finish()?;
    Ok(Beat {
        id,
        duration: Duration {
            value,
            dots,
            tuplet,
        },
        grace,
        dynamic,
        stroke,
        marks,
        chord,
        lyrics,
        text,
        notes,
    })
}

fn decode_note(r: &mut Reader, version: u8) -> Result<Note> {
    let id = r.id()?;
    let pitch = match r.u8()? {
        0 => {
            let string = r.u8()?;
            let fret = r.u8()?;
            NotePitch::Fretted { string, fret }
        }
        1 => {
            let midi = r.u8()?;
            r.u8()?;
            NotePitch::Pitched { midi }
        }
        2 => NotePitch::Drum { piece: r.u16()? },
        _ => return Err(r.damaged()),
    };
    let flags = r.u16()?;
    // Older beats have no bit 11; one that does is not what it says it is.
    if version < 4 && flags & !V3_FLAGS != 0 {
        return Err(r.damaged());
    }
    let accent_flags = r.u8()?;
    let slide_flags = r.u8()?;
    let harmonic = if flags & HAS_HARMONIC != 0 {
        let kind = r.text()?;
        let fret = r.f32()?;
        Some(Harmonic { kind, fret })
    } else {
        None
    };
    let bend = if flags & HAS_BEND != 0 {
        Some(decode_bend(r)?)
    } else {
        None
    };
    let trill = if flags & HAS_TRILL != 0 {
        Some(r.u8()?)
    } else {
        None
    };
    let dynamic = if flags & HAS_DYNAMIC != 0 {
        Some(r.lookup(&DYNAMICS)?)
    } else {
        None
    };
    let finger = if flags & HAS_FINGER != 0 {
        let finger = Some(r.u8()?).filter(|finger| (1..=5).contains(finger));
        Some(finger.ok_or_else(|| r.damaged())?)
    } else {
        None
    };
    Ok(Note {
        id,
        pitch,
        tied: flags & TIED != 0,
        effects: NoteEffects {
            palm_mute: flags & PALM_MUTE != 0,
            let_ring: flags & LET_RING != 0,
            dead: flags & DEAD != 0,
            ghost: flags & GHOST != 0,
            vibrato: match (flags & VIBRATO != 0, flags & WIDE_VIBRATO != 0) {
                (false, _) => None,
                (true, false) => Some(Vibrato::Slight),
                (true, true) => Some(Vibrato::Wide),
            },
            accent_flags,
            hammer_pull: flags & HAMMER_PULL != 0,
            tapped: flags & TAPPED != 0,
            slide_flags,
            harmonic,
            bend,
            trill,
            dynamic,
            finger,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{DecodeError, decode_chord, encode_chord, id};
    use model::*;
    use timing::Rational;

    fn full_beat() -> Beat {
        Beat {
            id: id(1),
            duration: Duration {
                value: NoteValue::Sixteenth,
                dots: 1,
                tuplet: Some(Tuplet::new(5, 4)),
            },
            grace: Some(Grace::OnBeat),
            dynamic: Dynamic::FFF,
            stroke: Some(Stroke {
                direction: StrokeDirection::Up,
                kind: StrokeKind::Brush {
                    length: Rational::new(9, 160),
                    early: 0,
                },
            }),
            marks: BeatMarks {
                tremolo_picking: 3,
                fade: Some(Fade::VolumeSwell),
                slap: Some(Slap::Pop),
                whammy: Some(Bend {
                    origin: (0.0, 0.0),
                    middle1: (50.0, -100.0),
                    middle2: (50.0, -100.0),
                    destination: (100.0, 0.0),
                }),
                ..BeatMarks::default()
            },
            chord: Some(id(77)),
            lyrics: vec!["Hel-".to_string(), String::new(), "lö_".to_string()],
            text: String::new(),
            notes: vec![
                Note {
                    id: id(2),
                    pitch: NotePitch::Fretted {
                        string: 6,
                        fret: 24,
                    },
                    tied: true,
                    effects: NoteEffects {
                        palm_mute: true,
                        let_ring: true,
                        dead: true,
                        ghost: true,
                        vibrato: Some(Vibrato::Slight),
                        accent_flags: 0x0c,
                        hammer_pull: true,
                        tapped: true,
                        slide_flags: 0x21,
                        harmonic: Some(Harmonic {
                            kind: "Künstlich".to_string(),
                            fret: 7.5,
                        }),
                        bend: Some(Bend {
                            origin: (0.0, 0.0),
                            middle1: (25.0, 100.0),
                            middle2: (50.0, 100.0),
                            destination: (100.0, 50.0),
                        }),
                        trill: Some(26),
                        dynamic: Some(Dynamic::PP),
                        finger: None,
                    },
                },
                Note {
                    id: id(3),
                    pitch: NotePitch::Drum { piece: 300 },
                    tied: false,
                    effects: NoteEffects::default(),
                },
                Note {
                    id: id(4),
                    pitch: NotePitch::Pitched { midi: 127 },
                    tied: false,
                    effects: NoteEffects {
                        ghost: true,
                        ..NoteEffects::default()
                    },
                },
            ],
        }
    }

    #[test]
    fn lyrics_round_trip_with_and_without_a_chord_and_version_5_still_reads() {
        let mut beat = full_beat();
        assert_eq!(decode_beat(&encode_beat(&beat)), Ok(beat.clone()));
        beat.chord = None;
        assert_eq!(decode_beat(&encode_beat(&beat)), Ok(beat.clone()));
        // The version 5 bytes of the same beat without lyrics: the flags byte and the line
        // count are the only difference.
        let mut v5 = full_beat();
        v5.lyrics.clear();
        let v5_bytes = encode_beat(&v5);
        assert_eq!(v5_bytes[0], 5);
        assert_eq!(decode_beat(&v5_bytes), Ok(v5));
        // Damaged: more lines than a beat has (a rest with three empty lines: the count byte
        // is followed by three 4-byte lengths and the note count).
        let mut rest = full_beat();
        rest.notes.clear();
        rest.lyrics = vec![String::new(); 3];
        let mut bytes = encode_beat(&rest);
        let count_at = bytes.len() - 1 - 12 - 1;
        assert_eq!(bytes[count_at], 3);
        bytes[count_at] = 6;
        assert!(decode_beat(&bytes).is_err());
    }

    #[test]
    fn chords_round_trip_and_beats_without_one_stay_version_4() {
        let chord = Chord {
            id: id(5),
            name: "Am7".to_string(),
            diagram: ChordDiagram {
                first_fret: 5,
                frets: vec![None, Some(0), Some(7), Some(5), Some(5), Some(5)],
                fingers: vec![None, None, Some(Finger::Ring), Some(Finger::Index)],
                barres: vec![5],
            },
            show_diagram: true,
        };
        assert_eq!(decode_chord(&encode_chord(&chord)), Ok(chord.clone()));
        let name_only = Chord {
            id: id(6),
            name: "C#".to_string(),
            diagram: ChordDiagram::default(),
            show_diagram: false,
        };
        assert_eq!(decode_chord(&encode_chord(&name_only)), Ok(name_only));
        let mut bytes = encode_chord(&chord);
        bytes[0] = 2;
        assert!(matches!(
            decode_chord(&bytes),
            Err(DecodeError::NewerVersion { .. })
        ));

        let mut beat = full_beat();
        assert_eq!(encode_beat(&beat)[0], 6);
        beat.lyrics.clear();
        assert_eq!(encode_beat(&beat)[0], 5);
        beat.chord = None;
        assert_eq!(encode_beat(&beat)[0], 4);
    }

    #[test]
    fn beats_round_trip() {
        let beat = full_beat();
        let bytes = encode_beat(&beat);
        assert_eq!(decode_beat(&bytes), Ok(beat.clone()));
        assert_eq!(beat_id(&bytes), Ok(beat.id));

        let rest = Beat {
            id: id(9),
            duration: Duration {
                value: NoteValue::Whole,
                dots: 0,
                tuplet: None,
            },
            grace: None,
            dynamic: Dynamic::MF,
            stroke: None,
            marks: BeatMarks::default(),
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
            notes: Vec::new(),
        };
        let bytes = encode_beat(&rest);
        // Version, ID, six bytes of duration, grace and dynamic, stroke, marks, note count.
        assert_eq!(bytes.len(), 1 + 12 + 6 + 1 + 1 + 1);
        assert_eq!(decode_beat(&bytes), Ok(rest.clone()));

        // Every stroke mark.
        for direction in [StrokeDirection::Down, StrokeDirection::Up] {
            for kind in [
                StrokeKind::Pick,
                StrokeKind::Arpeggio,
                StrokeKind::Brush {
                    length: Rational::ZERO,
                    early: 0,
                },
            ] {
                let beat = Beat {
                    stroke: Some(Stroke { direction, kind }),
                    ..rest.clone()
                };
                assert_eq!(decode_beat(&encode_beat(&beat)), Ok(beat));
            }
        }

        // A beat written before the marks existed (format 2): no marks byte.
        let mut v2 = bytes.clone();
        v2[0] = 2;
        v2.remove(1 + 12 + 6 + 1);
        assert_eq!(decode_beat(&v2), Ok(rest.clone()));

        // A beat written before strokes existed (format 1): no stroke and marks bytes.
        let mut old = bytes.clone();
        old[0] = 1;
        old.remove(1 + 12 + 6 + 1);
        old.remove(1 + 12 + 6);
        assert_eq!(decode_beat(&old), Ok(rest.clone()));
        assert_eq!(beat_id(&old), Ok(rest.id));
    }

    /// A beat as version 3 wrote it, byte by byte: one note on string 2, fret 5, with palm
    /// mute (flag 1 << 1) and a trill to fret 7.
    const V3_BEAT: [u8; 42] = [
        3, // version
        0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, // beat ID 0.1
        5, 0, 0, 0, // eighth, no dots, no tuplet
        0, 4, // no grace, dynamic mf
        0, 0, // no stroke, no marks
        1, // one note
        0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, // note ID 0.2
        0, 2, 5, // fretted, string 2, fret 5
        0x02, 0x04, // flags: palm mute | trill
        0, 0, // accent and slide flags
        7, // the trill
    ];

    #[test]
    fn a_version_3_beat_still_reads_and_a_dynamic_round_trips() {
        let beat = decode_beat(&V3_BEAT).unwrap();
        assert_eq!(
            beat.id,
            Id {
                origin: 0,
                counter: 1
            }
        );
        assert_eq!(beat.duration.value, NoteValue::Eighth);
        let note = &beat.notes[0];
        assert_eq!(note.pitch, NotePitch::Fretted { string: 2, fret: 5 });
        assert!(note.effects.palm_mute);
        assert_eq!(note.effects.trill, Some(7));
        assert_eq!(note.effects.dynamic, None);

        // Without a dynamic the v4 bytes are the v3 bytes plus the new version number.
        let bytes = encode_beat(&beat);
        assert_eq!(bytes[0], BEAT_VERSION_PLAIN);
        assert_eq!(bytes[1..], V3_BEAT[1..]);

        // With one: flag bit 11 and the index follow the trill.
        let mut loud = beat.clone();
        loud.notes[0].effects.dynamic = Some(Dynamic::FF);
        let bytes = encode_beat(&loud);
        assert_eq!(bytes.len(), V3_BEAT.len() + 1);
        assert_eq!(decode_beat(&bytes), Ok(loud));

        // A version 3 value with bit 11 set is damaged: that version never wrote it.
        let mut damaged = V3_BEAT;
        damaged[38] |= 0x08;
        assert_eq!(
            decode_beat(&damaged),
            Err(DecodeError::Damaged { what: "beat" })
        );
    }

    /// Only a beat with a hairpin is written as version 7, so older builds read every other
    /// beat; a lyrics beat stays version 6. An unknown hairpin byte is damage.
    #[test]
    fn hairpins_need_version_7() {
        let mut beat = full_beat();
        let plain = encode_beat(&beat);
        assert_eq!(plain[0], BEAT_VERSION_LYRICS);
        beat.marks.hairpin = Some(Hairpin::Decrescendo);
        let bytes = encode_beat(&beat);
        assert_eq!(bytes[0], 7);
        assert_eq!(decode_beat(&bytes), Ok(beat.clone()));
        beat.marks.hairpin = Some(Hairpin::Crescendo);
        assert_eq!(decode_beat(&encode_beat(&beat)), Ok(beat.clone()));
        // Version 7 is version 6 with the hairpin's byte inserted after the marks.
        let at = (1..plain.len()).find(|&k| plain[k] != bytes[k]).unwrap();
        assert_eq!(bytes[at], 2);
        assert_eq!(bytes[at + 1..], plain[at..]);
        let mut damaged = bytes;
        damaged[at] = 3;
        assert_eq!(
            decode_beat(&damaged),
            Err(DecodeError::Damaged { what: "beat" })
        );
    }

    /// A ring break (#697) is bit 7 of the marks byte and makes the beat version 8: version 7
    /// builds (with hairpins) read bit 7 as damage, so it needs a version of its own. Beats
    /// without a break are unchanged, and bit 7 in an older version is damage.
    #[test]
    fn ring_breaks_need_version_8_and_round_trip() {
        let mut beat = full_beat();
        let plain = encode_beat(&beat);
        assert_eq!(plain[0], BEAT_VERSION_LYRICS);
        beat.marks.ring_break = true;
        let bytes = encode_beat(&beat);
        assert_eq!(bytes[0], 8);
        assert_eq!(decode_beat(&bytes), Ok(beat.clone()));
        beat.marks.hairpin = Some(Hairpin::Crescendo);
        let with_hairpin = encode_beat(&beat);
        assert_eq!(with_hairpin[0], 8);
        assert_eq!(decode_beat(&with_hairpin), Ok(beat));
        // Bit 7 under version 7 (a hairpin beat's version) is damage, as in builds that have it.
        let mut older = bytes;
        older[0] = BEAT_VERSION_HAIRPIN;
        assert_eq!(
            decode_beat(&older),
            Err(DecodeError::Damaged { what: "beat" })
        );
    }

    /// A text or an early strum makes the beat version 9; every other beat keeps the version
    /// that older builds read.
    #[test]
    fn texts_and_early_strums_need_version_9() {
        let mut beat = full_beat();
        let plain = encode_beat(&beat);
        beat.text = "mit Verzerrung, übersteuert".to_string();
        let with_text = encode_beat(&beat);
        assert_eq!(with_text[0], 9);
        assert_eq!(decode_beat(&with_text), Ok(beat.clone()));
        beat.marks.ring_break = true;
        beat.marks.hairpin = Some(Hairpin::Crescendo);
        assert_eq!(decode_beat(&encode_beat(&beat)), Ok(beat));

        let strum = |early| Beat {
            stroke: Some(Stroke {
                direction: StrokeDirection::Down,
                kind: StrokeKind::Brush {
                    length: Rational::new(9, 160),
                    early,
                },
            }),
            ..full_beat()
        };
        assert_eq!(encode_beat(&strum(0))[0], plain[0]);
        for early in [1, 500, MAX_STRUM_EARLY] {
            let bytes = encode_beat(&strum(early));
            assert_eq!(bytes[0], 9);
            assert_eq!(decode_beat(&bytes), Ok(strum(early)));
        }
        // More than the whole strum is never written, and read as damage.
        let most = encode_beat(&strum(MAX_STRUM_EARLY));
        assert_eq!(encode_beat(&strum(MAX_STRUM_EARLY + 1)), most);
        let less = encode_beat(&strum(MAX_STRUM_EARLY - 1));
        let at = (1..most.len()).find(|&k| most[k] != less[k]).unwrap();
        let mut damaged = most;
        damaged[at] += 1;
        assert_eq!(
            decode_beat(&damaged),
            Err(DecodeError::Damaged { what: "beat" })
        );
    }

    /// Only a tuplet inside another one makes the beat version 10 (#181).
    #[test]
    fn nested_tuplets_need_version_10() {
        let mut beat = full_beat();
        let own = Tuplet::new(3, 2);
        beat.duration.tuplet = Some(own);
        assert!(encode_beat(&beat)[0] < 10);
        beat.text = "text".to_string();
        let with_text = encode_beat(&beat);
        assert_eq!(with_text[0], 9);
        beat.duration.tuplet = Some(own.inside(Ratio::new(5, 4)));
        let bytes = encode_beat(&beat);
        assert_eq!(bytes[0], 10);
        assert_eq!(decode_beat(&bytes), Ok(beat));
        // Version 9 with the outer ratio after the inner one.
        let at = with_text.windows(2).position(|w| w == [3, 2]).unwrap() + 2;
        let [before, after] = [&with_text[1..at], &with_text[at..]];
        assert_eq!(bytes[1..], [before, &[5, 4], after].concat());
        // Neither number can be 0, nor can the inner tuplet be missing.
        let damage = Err(DecodeError::Damaged { what: "beat" });
        for zero in [
            &[at][..],
            &[at + 1],
            &[at - 2],
            &[at - 1],
            &[at - 2, at - 1],
        ] {
            let mut damaged = bytes.clone();
            zero.iter().for_each(|&k| damaged[k] = 0);
            assert_eq!(decode_beat(&damaged), damage, "{zero:?}");
        }
    }

    #[test]
    fn damaged_and_newer_values_are_refused() {
        let bytes = encode_beat(&full_beat());
        // Cut short anywhere: an error, never a panic.
        for length in 0..bytes.len() {
            assert_eq!(
                decode_beat(&bytes[..length]),
                Err(DecodeError::Damaged { what: "beat" }),
                "length {length}"
            );
        }
        // Extra bytes at the end.
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(
            decode_beat(&longer),
            Err(DecodeError::Damaged { what: "beat" })
        );
        // An unknown note value.
        let mut unknown = bytes.clone();
        unknown[13] = 200;
        assert_eq!(
            decode_beat(&unknown),
            Err(DecodeError::Damaged { what: "beat" })
        );
        // A newer format version.
        let mut newer = bytes;
        newer[0] = BEAT_VERSION + 1;
        assert_eq!(
            decode_beat(&newer),
            Err(DecodeError::NewerVersion {
                what: "beat",
                version: BEAT_VERSION + 1
            })
        );
        // Format 0 never existed.
        newer[0] = 0;
        assert!(decode_beat(&newer).is_err());
    }
}

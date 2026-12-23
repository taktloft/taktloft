// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading notes, their effects and bend points.

use super::{Gp5, MAX_POINTS, Result, TrackState};
use crate::UNKNOWN_DRUM;
use model::drums::import_piece;
use model::{Bend, Dynamic, Grace, Harmonic, Note, NoteEffects, NotePitch, slide};

pub(super) struct ReadNote {
    pub(super) note: Note,
    pub(super) dynamic: Option<Dynamic>,
    pub(super) grace: Option<(Note, Grace)>,
}

fn dynamic_from(value: i8) -> Dynamic {
    match value {
        1 => Dynamic::PPP,
        2 => Dynamic::PP,
        3 => Dynamic::P,
        4 => Dynamic::MP,
        5 => Dynamic::MF,
        7 => Dynamic::FF,
        8 => Dynamic::FFF,
        _ => Dynamic::F,
    }
}

/// Guitar Pro 4's kind of slide as [`model::slide`] bits.
fn gp4_slide(kind: i8) -> u8 {
    match kind {
        1 => slide::SHIFT,
        2 => slide::LEGATO,
        3 => slide::OUT_DOWN,
        4 => slide::OUT_UP,
        -1 => slide::IN_FROM_BELOW,
        -2 => slide::IN_FROM_ABOVE,
        _ => 0,
    }
}

impl Gp5<'_> {
    pub(super) fn read_note(
        &mut self,
        state: &mut TrackState,
        slot: u8,
        stored: usize,
    ) -> Result<Option<ReadNote>> {
        let d = &mut self.data;
        let flags = d.u8()?;
        let mut effects = NoteEffects::default();
        if flags & 0x02 != 0 {
            effects.accent_flags |= 0x04; // heavy accent
        } else if flags & 0x40 != 0 {
            effects.accent_flags |= 0x08; // accent
        }
        effects.ghost = flags & 0x04 != 0;
        let mut tied = false;
        if flags & 0x20 != 0 {
            match d.u8()? {
                2 => tied = true,
                3 => effects.dead = true,
                _ => {}
            }
        }
        if flags & 0x01 != 0 && self.version < 500 {
            d.skip(2)?; // a duration and tuplet of its own, which Guitar Pro doesn't play
        }
        let mut dynamic = None;
        if flags & 0x10 != 0 {
            dynamic = Some(dynamic_from(d.i8()?));
        }
        let mut fret = None;
        if flags & 0x20 != 0 {
            fret = Some(d.i8()?);
        }
        if flags & 0x80 != 0 {
            d.skip(2)?;
            self.skip("Note/Fingering");
        }
        let d = &mut self.data;
        if self.version >= 500 {
            if flags & 0x01 != 0 {
                d.skip(8)?; // duration percent
            }
            d.skip(1)?; // accidental spelling
        }
        let mut grace = None;
        if flags & 0x08 != 0 {
            grace = self.read_note_effects(&mut effects)?;
        }
        let Some(fret) = fret else {
            // Guitar Pro doesn't show a note without a fret.
            return Ok(None);
        };
        let voice = usize::from(slot.min(1));
        let pitch = if state.drums {
            self.drum(fret)
        } else {
            let fret = if fret < 0 {
                effects.dead = true;
                0
            } else if tied {
                // Guitar Pro 5 doesn't always store the fret of a tied note.
                state.last_fret[voice].get(stored).copied().unwrap_or(0)
            } else {
                fret as u8
            };
            if let Some(last) = state.last_fret[voice].get_mut(stored) {
                *last = fret;
            }
            let string = state.strings.saturating_sub(1 + stored);
            if let Some(harmonic) = &mut effects.harmonic
                && harmonic.kind == "Natural"
            {
                harmonic.fret = f32::from(fret);
            }
            NotePitch::Fretted {
                string: string as u8,
                fret,
            }
        };
        let grace = grace.map(|(fret, kind, mut grace_effects)| {
            let pitch = match pitch {
                NotePitch::Fretted { string, .. } => NotePitch::Fretted {
                    string,
                    fret: u8::try_from(fret).unwrap_or_else(|_| {
                        grace_effects.dead = true;
                        0
                    }),
                },
                NotePitch::Drum { .. } => self.drum(fret),
                other => other,
            };
            let note = Note {
                id: self.ids.next_id(),
                pitch,
                tied: false,
                effects: grace_effects,
            };
            (note, kind)
        });
        Ok(Some(ReadNote {
            note: Note {
                id: self.ids.next_id(),
                pitch,
                tied,
                effects,
            },
            dynamic,
            grace,
        }))
    }

    /// The piece of a drum note, whose fret is a General MIDI note.
    fn drum(&mut self, fret: i8) -> NotePitch {
        let (piece, known) = import_piece(u8::try_from(fret).unwrap_or(0));
        if !known {
            self.warn(UNKNOWN_DRUM);
        }
        NotePitch::Drum { piece }
    }

    /// Reads a note's effects; returns its grace note (fret, kind, effects), if it has one.
    fn read_note_effects(
        &mut self,
        effects: &mut NoteEffects,
    ) -> Result<Option<(i8, Grace, NoteEffects)>> {
        let d = &mut self.data;
        let flags = d.u8()?;
        let flags2 = if self.version >= 400 { d.u8()? } else { 0 };
        if flags & 0x01 != 0 {
            effects.bend = Some(self.read_bend_points()?);
        }
        let mut grace = None;
        if flags & 0x10 != 0 {
            let d = &mut self.data;
            let fret = d.i8()?;
            d.skip(1)?; // dynamic
            let transition = d.i8()?;
            d.skip(1)?; // duration
            let grace_flags = if self.version >= 500 { d.u8()? } else { 0 };
            let mut grace_effects = NoteEffects {
                dead: grace_flags & 0x01 != 0,
                ..NoteEffects::default()
            };
            match transition {
                1 => grace_effects.slide_flags |= 0x02, // legato slide into the note
                3 => grace_effects.hammer_pull = true,
                _ => {}
            }
            let kind = if grace_flags & 0x02 != 0 {
                Grace::OnBeat
            } else {
                Grace::BeforeBeat
            };
            grace = Some((fret, kind, grace_effects));
        }
        if flags2 & 0x04 != 0 {
            // 1 = eighths, 2 = sixteenths, 3 = thirty-seconds: the number of slashes.
            self.tremolo_picking = self.data.u8()?.min(3);
        }
        if flags2 & 0x08 != 0 {
            // The same bits as GPIF's slide flags: shift, legato, out down, out up, in from
            // below, in from above.
            effects.slide_flags = if self.version >= 500 {
                self.data.u8()? & 0x3F
            } else {
                gp4_slide(self.data.i8()?)
            };
        } else if self.version < 400 && flags & 0x04 != 0 {
            effects.slide_flags = slide::SHIFT;
        }
        if flags2 & 0x10 != 0 {
            let d = &mut self.data;
            let kind = d.u8()?;
            let (name, fret) = match kind {
                1 => ("Natural", 0.0),
                // Guitar Pro 4: artificial harmonics so many frets above the note.
                15 | 17 | 22 if self.version < 500 => ("Artificial", f32::from(kind - 10)),
                // Guitar Pro 4 has only the harmonic 12 frets higher.
                3 if self.version < 500 => ("Tap", 12.0),
                2 if self.version >= 500 => {
                    d.skip(3)?; // the harmonic's pitch class, key and octave
                    ("Artificial", 12.0)
                }
                3 => ("Tap", f32::from(d.u8()?)),
                4 => ("Pinch", 12.0),
                5 => ("Semi", 12.0),
                _ => ("", 0.0),
            };
            if !name.is_empty() {
                effects.harmonic = Some(Harmonic {
                    kind: name.to_string(),
                    fret,
                });
            }
        }
        if flags2 & 0x20 != 0 {
            let d = &mut self.data;
            let fret = d.u8()?;
            d.skip(1)?; // period
            effects.trill = Some(fret);
        }
        effects.let_ring = flags & 0x08 != 0;
        effects.hammer_pull = flags & 0x02 != 0;
        effects.vibrato = flags2 & 0x40 != 0;
        effects.palm_mute = flags2 & 0x02 != 0;
        if flags2 & 0x01 != 0 {
            effects.accent_flags |= 0x01; // staccato
        }
        Ok(grace)
    }

    /// Reads a bend or whammy curve and keeps four points of it, in GPIF's units: offsets
    /// 0–100 (Guitar Pro 5: 0–60) and values in 1/100 semitones ×2 (both 25 per quarter tone).
    pub(super) fn read_bend_points(&mut self) -> Result<Bend> {
        let d = &mut self.data;
        d.skip(1 + 4)?; // type, height
        let count = d.count(MAX_POINTS, "bend point count")?;
        let mut points = Vec::with_capacity(count);
        for _ in 0..count {
            let offset = d.i32()? as f32 * 100.0 / 60.0;
            let value = d.i32()? as f32;
            d.skip(1)?; // vibrato
            points.push((offset, value));
        }
        let point = |i: usize| points.get(i).copied().unwrap_or_default();
        let last = points.len().saturating_sub(1);
        Ok(match points.len() {
            0 => Bend::default(),
            1 | 2 => Bend {
                origin: point(0),
                middle1: point(0),
                middle2: point(last),
                destination: point(last),
            },
            3 => Bend {
                origin: point(0),
                middle1: point(1),
                middle2: point(1),
                destination: point(2),
            },
            _ => Bend {
                origin: point(0),
                middle1: point(1),
                middle2: point(last - 1),
                destination: point(last),
            },
        })
    }
}

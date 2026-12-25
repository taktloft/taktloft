// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading bars, beats, chords and beat effects.

use super::chords::StoredChord;
use super::{Gp5, MAX_BEATS_PER_VOICE, MixPoint, Result, TrackState};
use model::{
    Bar, Beat, BeatMarks, Bend, Chord, ChordDiagram, Duration, Dynamic, Fade, Finger, Grace,
    Harmonic, NotePitch, NoteValue, OctaveSign, Rasgueado, Slap, Stroke, StrokeDirection,
    StrokeKind, TempoChange, Tuplet, Vibrato, Voice,
};
use timing::Rational;

/// Guitar Pro 3's harmonic of a beat, for one of its notes.
fn beat_harmonic(kind: &str, pitch: &NotePitch) -> Harmonic {
    let fret = match pitch {
        NotePitch::Fretted { fret, .. } if kind == "Natural" => f32::from(*fret),
        _ => 12.0,
    };
    Harmonic {
        kind: kind.to_string(),
        fret,
    }
}

/// A dive by `depth` and back, over the whole beat.
fn dive(depth: i32) -> Bend {
    let low = (50.0, -(depth as f32));
    Bend {
        origin: (0.0, 0.0),
        middle1: low,
        middle2: low,
        destination: (100.0, 0.0),
    }
}

impl Gp5<'_> {
    pub(super) fn read_bar(
        &mut self,
        state: &mut TrackState,
        bar_index: usize,
        length: Rational,
        tempo_changes: &mut Vec<TempoChange>,
    ) -> Result<Bar> {
        let mut voices = Vec::new();
        // Guitar Pro 3 and 4 have one voice.
        for slot in 0..if self.version >= 500 { 2u8 } else { 1 } {
            let count = self.data.count(MAX_BEATS_PER_VOICE, "beat count")?;
            self.stored.voices += 1;
            let mut beats = Vec::with_capacity(count);
            let mut empty = true;
            let mut position = Rational::ZERO;
            for _ in 0..count {
                let (grace, beat, is_empty) =
                    self.read_beat(state, slot, tempo_changes, bar_index, position)?;
                empty &= is_empty;
                position += beat.duration.length();
                beats.extend(grace);
                beats.push(beat);
            }
            // An empty voice is stored as a single empty beat. One with a text becomes rests.
            if empty && let Some(k) = beats.iter().position(|b| !b.text.is_empty()) {
                let written = beats.swap_remove(k);
                let lengths = Duration::decompose(length, None).unwrap_or(vec![written.duration]);
                beats = lengths
                    .into_iter()
                    .map(|duration| Beat {
                        id: self.ids.next_id(),
                        duration,
                        text: String::new(),
                        ..written.clone()
                    })
                    .collect();
                if let Some(first) = beats.first_mut() {
                    first.text = written.text;
                    empty = false;
                }
            }
            if !empty {
                voices.push(Voice { slot, beats });
            }
        }
        Ok(Bar {
            simile: None,
            clef_octave: None,
            clef: state.clef,
            voices,
        })
    }

    /// Reads a beat: the grace beat before it (if its notes have grace notes), the beat, and
    /// whether it is an empty placeholder.
    fn read_beat(
        &mut self,
        state: &mut TrackState,
        slot: u8,
        tempo_changes: &mut Vec<TempoChange>,
        bar_index: usize,
        position: Rational,
    ) -> Result<(Option<Beat>, Beat, bool)> {
        self.stored.beats += 1;
        let d = &mut self.data;
        let flags = d.u8()?;
        let dots = u8::from(flags & 0x01 != 0);
        let mut empty = false;
        if flags & 0x40 != 0 {
            // 0: empty (no rhythm shown), 2: rest.
            empty = d.u8()? & 0x02 == 0;
        }
        let value = match d.i8()? {
            -2 => NoteValue::Whole,
            -1 => NoteValue::Half,
            0 => NoteValue::Quarter,
            1 => NoteValue::Eighth,
            2 => NoteValue::Sixteenth,
            3 => NoteValue::ThirtySecond,
            4 => NoteValue::SixtyFourth,
            _ => {
                self.warn("unknown note value (read as a quarter)");
                NoteValue::Quarter
            }
        };
        let d = &mut self.data;
        let tuplet = if flags & 0x20 != 0 {
            let actual = d.i32()?;
            let normal = match actual {
                3 => 2,
                5..=7 => 4,
                9..=13 => 8,
                _ => 0,
            };
            (normal != 0).then_some(Tuplet::new(actual as u8, normal))
        } else {
            None
        };
        let duration = Duration {
            value,
            dots,
            tuplet,
        };
        let chord = if flags & 0x02 != 0 {
            self.read_chord(state)?
        } else {
            None
        };
        let mut text = String::new();
        if flags & 0x04 != 0 {
            text = model::one_line(&self.data.string_sized()?);
        }
        let mut stroke = None;
        let mut marks = BeatMarks::default();
        if flags & 0x08 != 0 {
            (stroke, marks) = self.read_beat_effects()?;
        }
        self.tremolo_picking = 0;
        let harmonic = self.beat_harmonic.take();
        if flags & 0x10 != 0 {
            let change = self.read_mix_table()?;
            if let Some((tempo, name)) = change.tempo {
                tempo_changes.push(self.tempo_change(bar_index, position, tempo, name));
            }
            let point = |(value, beats): (u8, u8)| MixPoint {
                bar: bar_index,
                position,
                value,
                beats,
            };
            state.volume_changes.extend(change.volume.map(point));
            state.balance_changes.extend(change.balance.map(point));
        }

        let string_flags = self.data.u8()?;
        let mut notes = Vec::new();
        let mut grace_notes = Vec::new();
        let mut grace_kind = Grace::BeforeBeat;
        let mut dynamic = Dynamic::F;
        for bit in (0..7u8).rev() {
            if string_flags & (1 << bit) == 0 {
                continue;
            }
            // Bit 6 is the first (highest) string.
            let stored = usize::from(6 - bit);
            let read = self.read_note(state, slot, stored)?;
            if stored >= state.strings && !state.drums {
                self.warn("note on a string the track doesn't have (dropped)");
                continue;
            }
            if let Some(mut read) = read {
                if let Some(kind) = harmonic {
                    read.note.effects.harmonic = Some(beat_harmonic(kind, &read.note.pitch));
                }
                if let Some(level) = read.dynamic {
                    dynamic = level;
                }
                if let Some((grace, kind)) = read.grace {
                    grace_notes.push(grace);
                    grace_kind = kind;
                }
                notes.push(read.note);
            }
        }
        let mut octave = None;
        if self.version >= 500 {
            let flags2 = self.data.i16()?;
            octave = [
                (0x10, OctaveSign::Up8),
                (0x20, OctaveSign::Down8),
                (0x40, OctaveSign::Up15),
                (0x100, OctaveSign::Down15),
            ]
            .into_iter()
            .find_map(|(bit, sign)| (flags2 & bit != 0).then_some(sign));
            if flags2 & 0x800 != 0 {
                self.data.skip(1)?; // break secondary beams
            }
        }

        let grace = (!grace_notes.is_empty()).then(|| Beat {
            id: self.ids.next_id(),
            duration: Duration {
                value: NoteValue::ThirtySecond,
                dots: 0,
                tuplet: None,
            },
            grace: Some(grace_kind),
            dynamic,
            stroke: None,
            marks: BeatMarks {
                octave,
                ..BeatMarks::default()
            },
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
            notes: grace_notes,
        });
        self.stored.notes += notes.len();
        let beat = Beat {
            id: self.ids.next_id(),
            duration,
            grace: None,
            dynamic,
            stroke,
            marks: BeatMarks {
                tremolo_picking: self.tremolo_picking,
                octave,
                ..marks
            },
            chord,
            lyrics: Vec::new(),
            text,
            notes,
        };
        Ok((grace, beat, empty))
    }

    /// Reads the chord diagram of a beat and returns the ID of the track's chord that equals
    /// it (adding one the first time). Frets and fingers are stored for the highest string
    /// first and for 7 strings whatever the track has; barres as a count and 5 fret numbers
    /// (their start and end strings are not needed: a bar spans the strings played at its
    /// fret).
    fn read_chord(&mut self, state: &mut TrackState) -> Result<Option<model::Id>> {
        let StoredChord {
            name,
            first_fret,
            frets: stored,
            barre_count,
            barre_frets,
            fingers,
        } = self.data.chord(self.version)?;
        let strings = state.strings.min(7);
        let mut frets = vec![None; strings];
        let mut model_fingers = vec![None; strings];
        for stored_string in 0..strings {
            let string = strings - 1 - stored_string;
            frets[string] = u8::try_from(stored[stored_string]).ok();
            model_fingers[string] = match fingers[stored_string] {
                0 => Some(Finger::Thumb),
                1 => Some(Finger::Index),
                2 => Some(Finger::Middle),
                3 => Some(Finger::Ring),
                4 => Some(Finger::Pinky),
                _ => None,
            };
        }
        if model_fingers.iter().all(Option::is_none) {
            model_fingers.clear();
        }
        let diagram = ChordDiagram {
            first_fret: u8::try_from(first_fret).unwrap_or(1).max(1),
            frets,
            fingers: model_fingers,
            barres: barre_frets[..barre_count.min(5)]
                .iter()
                .copied()
                .filter(|&fret| fret > 0)
                .collect(),
        };
        // A chord that stores no fret is a name only.
        let show_diagram = diagram.has_shape();
        let name = name.trim().to_string();
        if name.is_empty() && !show_diagram {
            return Ok(None);
        }
        if let Some(known) = state.chords.iter().find(|known| {
            known.name == name && known.diagram == diagram && known.show_diagram == show_diagram
        }) {
            return Ok(Some(known.id));
        }
        let id = self.ids.next_id();
        state.chords.push(Chord {
            id,
            name,
            diagram,
            show_diagram,
        });
        Ok(Some(id))
    }

    fn read_beat_effects(&mut self) -> Result<(Option<Stroke>, BeatMarks)> {
        let d = &mut self.data;
        let flags = d.u8()?;
        let flags2 = if self.version >= 400 { d.u8()? } else { 0 };
        let mut marks = BeatMarks::default();
        if flags & 0x10 != 0 {
            // The fade is stored as its own flag; its direction comes with the slap byte.
            marks.fade = Some(Fade::In);
        }
        let vibratos = if self.version < 400 { 0x03 } else { 0x02 };
        if flags & vibratos != 0 {
            marks.bar_vibrato = Some(Vibrato::Slight);
        }
        // These files don't say which pattern: the first and simplest one.
        if flags2 & 0x01 != 0 {
            marks.rasgueado = Some(Rasgueado::Ii);
        }
        if flags & 0x20 != 0 {
            let kind = self.data.u8()?;
            marks.slap = match kind {
                1 => Some(Slap::Tap),
                2 => Some(Slap::Slap),
                3 => Some(Slap::Pop),
                _ => None,
            };
            if self.version < 400 {
                // Guitar Pro 3 keeps a dive of the whammy bar here: how far, in the units of
                // the bend points, down and back within the beat.
                let depth = self.data.i32()?;
                if kind == 0 && depth != 0 {
                    marks.whammy = Some(dive(depth));
                }
            }
        }
        if flags2 & 0x04 != 0 {
            marks.whammy = Some(self.read_bend_points()?);
        }
        let mut stroke = None;
        let d = &mut self.data;
        if flags & 0x40 != 0 {
            let (first, second) = (d.u8()?, d.u8()?);
            let (up, down) = if self.version >= 500 {
                (first, second)
            } else {
                (second, first)
            };
            // Strum speed 1–6 as a duration in MIDI ticks (960 per quarter).
            let ticks = |speed: u8| match speed {
                1 | 2 => 30,
                3 => 60,
                4 => 120,
                5 => 240,
                6 => 480,
                _ => 0,
            };
            let (direction, speed) = if up > 0 {
                (StrokeDirection::Up, up)
            } else {
                (StrokeDirection::Down, down)
            };
            if speed > 0 {
                stroke = Some(Stroke {
                    direction,
                    kind: StrokeKind::Brush {
                        length: Rational::new(ticks(speed), 3840),
                        early: 0,
                    },
                });
            }
        }
        if flags2 & 0x02 != 0 {
            let direction = match self.data.i8()? {
                1 => Some(StrokeDirection::Up),
                2 => Some(StrokeDirection::Down),
                _ => None,
            };
            if let (None, Some(direction)) = (stroke, direction) {
                stroke = Some(Stroke {
                    direction,
                    kind: StrokeKind::Pick,
                });
            }
        }
        if self.version < 400 {
            // Guitar Pro 3 sets the harmonics of a whole beat.
            self.beat_harmonic = match flags & 0x0C {
                0 => None,
                bits if bits & 0x04 != 0 => Some("Natural"),
                _ => Some("Artificial"),
            };
        }
        Ok((stroke, marks))
    }
}

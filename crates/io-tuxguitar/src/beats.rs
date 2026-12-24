// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bars, beats and notes. TuxGuitar's beats hold both voices, and what belongs to the beat
//! (strum, chord, slap) or is kept at one of its notes; ours belong to a voice.

use model::drums::import_piece;
use model::{
    BeatMarks, Bend, Chord, ChordDiagram, Duration, Dynamic, Fade, Grace, Harmonic, Id,
    ImportIssue, Note, NoteEffects, NotePitch, NoteValue, Slap, Stroke, StrokeDirection,
    StrokeKind, Tuplet, articulation, slide,
};
use timing::Rational;

use crate::convert::Converter;
use crate::song::{self, GraceNote, HarmonicKind, Measure, Track, Transition};

/// Frets above the note where a harmonic is touched, by TuxGuitar's number of it
/// (`TGEffectHarmonic.NATURAL_FREQUENCIES`).
const HARMONIC_FRETS: [i32; 6] = [12, 9, 5, 7, 4, 3];

/// The tuplets TuxGuitar knows.
const TUPLETS: [(i32, i32); 9] = [
    (3, 2),
    (5, 4),
    (6, 4),
    (7, 4),
    (9, 8),
    (10, 8),
    (11, 8),
    (12, 8),
    (13, 8),
];

pub(crate) struct BeatConverter<'a> {
    converter: &'a mut Converter,
    track: &'a Track,
    drums: bool,
    /// The chords the track's beats showed so far; identical ones are kept once.
    pub(crate) chords: Vec<Chord>,
}

fn note_value(value: i32) -> Option<NoteValue> {
    Some(match value {
        1 => NoteValue::Whole,
        2 => NoteValue::Half,
        4 => NoteValue::Quarter,
        8 => NoteValue::Eighth,
        16 => NoteValue::Sixteenth,
        32 => NoteValue::ThirtySecond,
        64 => NoteValue::SixtyFourth,
        _ => return None,
    })
}

fn dynamic(velocity: i32) -> Dynamic {
    // 15 is ppp, and 16 more each step.
    match (velocity.clamp(0, 127) - 7).div_euclid(16) {
        ..=0 => Dynamic::PPP,
        1 => Dynamic::PP,
        2 => Dynamic::P,
        3 => Dynamic::MP,
        4 => Dynamic::MF,
        5 => Dynamic::F,
        6 => Dynamic::FF,
        _ => Dynamic::FFF,
    }
}

/// Four points of a curve, in our units. TuxGuitar's positions go from 0 to 12.
fn curve(points: &[(i32, i32)], per_unit: f32) -> Option<Bend> {
    let points: Vec<(f32, f32)> = points
        .iter()
        .map(|&(at, value)| (at as f32 * 100.0 / 12.0, value as f32 * per_unit))
        .collect();
    Bend::from_points(&points)
}

fn rest(id: Id, duration: Duration) -> model::Beat {
    model::Beat {
        id,
        duration,
        grace: None,
        dynamic: Dynamic::F,
        stroke: None,
        marks: BeatMarks::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes: Vec::new(),
    }
}

/// Where a beat starts in a file that doesn't say it: where its voices end so far, or, for a
/// voice that comes in only now, the first end of the other one after the last beat's start.
fn next_start(beat: &song::Beat, ends: [Rational; 2], last_start: Rational) -> Rational {
    let own = beat.voices.iter().zip(ends).filter(|(v, _)| v.is_some());
    let own = own.map(|(_, end)| end).max().unwrap_or(Rational::ZERO);
    if own > Rational::ZERO {
        return own;
    }
    let others = ends.into_iter().filter(|&end| end > last_start);
    others.min().unwrap_or(Rational::ZERO)
}

impl<'a> BeatConverter<'a> {
    pub(crate) fn new(converter: &'a mut Converter, track: &'a Track, drums: bool) -> Self {
        BeatConverter {
            converter,
            track,
            drums,
            chords: Vec::new(),
        }
    }

    fn report(&mut self, issue: ImportIssue) {
        self.converter.report.add(issue);
    }

    /// The voices of a bar that starts at `bar_start` (in whole notes).
    pub(crate) fn voices(&mut self, measure: &Measure, bar_start: Rational) -> Vec<model::Voice> {
        // The beats of each voice so far, and where they end.
        let mut voices = [(Vec::new(), Rational::ZERO), (Vec::new(), Rational::ZERO)];
        let mut last_start = Rational::ZERO;
        for beat in &measure.beats {
            let start = match beat.start {
                Some(start) => start - bar_start,
                None => next_start(beat, voices.each_ref().map(|v| v.1), last_start),
            };
            last_start = start;
            let mut first = true;
            for (stored, (beats, position)) in beat.voices.iter().zip(&mut voices) {
                let Some(voice) = stored else { continue };
                let duration = self.duration(voice.duration);
                *position = self.rests(beats, *position, start) + duration.length();
                self.beat(beats, beat, voice, duration, first);
                // The marks of the beat go to its first voice.
                first = false;
            }
        }
        let voices = (0..)
            .zip(voices)
            .filter(|(_, (beats, _))| !beats.is_empty());
        voices
            .map(|(slot, (beats, _))| model::Voice { slot, beats })
            .collect()
    }

    /// Fills a voice with rests up to `start`; returns where it is then.
    fn rests(
        &mut self,
        beats: &mut Vec<model::Beat>,
        position: Rational,
        start: Rational,
    ) -> Rational {
        if start == position {
            return position;
        }
        let gap = start - position;
        let tuplets = TUPLETS.iter().map(|&(actual, normal)| {
            Some(Tuplet {
                actual: actual as u8,
                normal: normal as u8,
            })
        });
        let rests = std::iter::once(None)
            .chain(tuplets)
            .find_map(|tuplet| Duration::decompose(gap, tuplet));
        let Some(rests) = rests else {
            // Beats that overlap, or a gap no notes fill.
            self.report(ImportIssue::Rhythm);
            return position;
        };
        for duration in rests {
            beats.push(rest(self.converter.ids.next_id(), duration));
        }
        start
    }

    fn duration(&mut self, stored: song::Duration) -> Duration {
        let value = note_value(stored.value);
        let tuplet = TUPLETS.contains(&stored.division).then_some(Tuplet {
            actual: stored.division.0 as u8,
            normal: stored.division.1 as u8,
        });
        if value.is_none() || (tuplet.is_none() && stored.division != (1, 1)) {
            self.report(ImportIssue::Rhythm);
        }
        Duration {
            value: value.unwrap_or(NoteValue::Quarter),
            dots: stored.dots,
            tuplet,
        }
    }

    fn beat(
        &mut self,
        beats: &mut Vec<model::Beat>,
        beat: &song::Beat,
        voice: &song::Voice,
        duration: Duration,
        first: bool,
    ) {
        let level = voice
            .notes
            .first()
            .map_or(Dynamic::F, |n| dynamic(n.velocity));
        let mut notes = Vec::with_capacity(voice.notes.len());
        let mut grace_notes = Vec::new();
        let mut grace = None;
        for note in &voice.notes {
            let Some(pitch) = self.pitch(note.string, note.fret) else {
                self.report(ImportIssue::Notes);
                continue;
            };
            if let Some(stored) = note.effects.grace
                && let Some(grace_note) = self.grace_note(note.string, stored)
            {
                grace_notes.push(grace_note);
                grace = Some(stored);
            }
            let own = dynamic(note.velocity);
            let effects = NoteEffects {
                dynamic: (own != level).then_some(own),
                ..effects(&note.effects, note.fret)
            };
            notes.push(Note {
                id: self.converter.ids.next_id(),
                pitch,
                tied: note.tied,
                effects,
            });
        }
        if let Some(grace) = grace {
            let duration = Duration {
                value: note_value(grace.duration).unwrap_or(NoteValue::ThirtySecond),
                dots: 0,
                tuplet: None,
            };
            beats.push(model::Beat {
                grace: Some(if grace.on_beat {
                    Grace::OnBeat
                } else {
                    Grace::BeforeBeat
                }),
                notes: grace_notes,
                dynamic: level,
                ..rest(self.converter.ids.next_id(), duration)
            });
        }
        let chord = beat.chord.as_ref().filter(|_| first);
        let chord = chord.and_then(|chord| self.chord(chord));
        beats.push(model::Beat {
            dynamic: level,
            stroke: stroke(beat).filter(|_| first),
            marks: marks(&voice.notes),
            chord,
            text: if first {
                model::one_line(&beat.text)
            } else {
                String::new()
            },
            notes,
            ..rest(self.converter.ids.next_id(), duration)
        });
    }

    /// The pitch of `fret` on `string` (from 1, the highest); none on a string the track
    /// doesn't have.
    fn pitch(&mut self, string: i32, fret: i32) -> Option<NotePitch> {
        let from_top = usize::try_from(string.checked_sub(1)?).ok()?;
        let open = *self.track.strings.get(from_top)?;
        if self.drums {
            let (piece, known) = import_piece(u8::try_from(open.checked_add(fret)?).ok()?);
            if !known {
                self.report(ImportIssue::DrumSounds);
            }
            return Some(NotePitch::Drum { piece });
        }
        Some(NotePitch::Fretted {
            string: u8::try_from(self.track.strings.len() - 1 - from_top).ok()?,
            fret: u8::try_from(fret).ok()?,
        })
    }

    fn grace_note(&mut self, string: i32, grace: GraceNote) -> Option<Note> {
        let pitch = self.pitch(string, grace.fret)?;
        let mut effects = NoteEffects {
            dead: grace.dead,
            ..NoteEffects::default()
        };
        match grace.transition {
            Transition::None => {}
            Transition::Slide => effects.slide_flags = slide::LEGATO,
            Transition::Hammer => effects.hammer_pull = true,
            Transition::Bend => self.report(ImportIssue::GraceBends),
        }
        Some(Note {
            id: self.converter.ids.next_id(),
            pitch,
            tied: false,
            effects,
        })
    }

    fn chord(&mut self, stored: &song::Chord) -> Option<Id> {
        let frets = stored.frets.iter().rev();
        let diagram = ChordDiagram {
            first_fret: stored.first_fret.clamp(1, 99) as u8,
            frets: frets.map(|&fret| u8::try_from(fret).ok()).collect(),
            fingers: Vec::new(),
            barres: Vec::new(),
        };
        let name = stored.name.trim().to_string();
        let show_diagram = diagram.has_shape();
        if name.is_empty() && !show_diagram {
            return None;
        }
        let same = |chord: &&Chord| chord.name == name && chord.diagram == diagram;
        if let Some(chord) = self.chords.iter().find(same) {
            return Some(chord.id);
        }
        let id = self.converter.ids.next_id();
        self.chords.push(Chord {
            id,
            name,
            diagram,
            show_diagram,
        });
        Some(id)
    }
}

fn stroke(beat: &song::Beat) -> Option<Stroke> {
    let direction = |up| {
        if up {
            StrokeDirection::Up
        } else {
            StrokeDirection::Down
        }
    };
    if let Some((up, value @ 1..=64)) = beat.stroke {
        return Some(Stroke {
            direction: direction(up),
            // TuxGuitar waits an eighth of this note value from string to string; Guitar Pro's
            // speeds, which it reads as these values, last half of it from first to last.
            kind: StrokeKind::Brush {
                length: Rational::new(1, i64::from(value) * 2),
                early: 0,
            },
        });
    }
    beat.pick_up.map(|up| Stroke {
        direction: direction(up),
        kind: StrokeKind::Pick,
    })
}

/// What TuxGuitar keeps at a note and we at the beat.
fn marks(notes: &[song::Note]) -> BeatMarks {
    let has = |effect: fn(&song::Effects) -> bool| notes.iter().any(|n| effect(&n.effects));
    let picking = notes.iter().find_map(|n| n.effects.tremolo_picking);
    BeatMarks {
        tremolo_picking: match picking {
            Some(8) => 1,
            Some(16) => 2,
            Some(32 | 64) => 3,
            _ => 0,
        },
        fade: has(|e| e.fade_in).then_some(Fade::In),
        slap: if has(|e| e.tapping) {
            Some(Slap::Tap)
        } else if has(|e| e.slapping) {
            Some(Slap::Slap)
        } else if has(|e| e.popping) {
            Some(Slap::Pop)
        } else {
            None
        },
        whammy: notes
            .iter()
            .find_map(|n| curve(n.effects.tremolo_bar.as_ref()?, Bend::VALUE_PER_SEMITONE)),
        ..BeatMarks::default()
    }
}

fn effects(stored: &song::Effects, fret: i32) -> NoteEffects {
    let mut accent_flags = 0;
    if stored.staccato {
        accent_flags |= articulation::STACCATO;
    }
    if stored.heavy_accent {
        accent_flags |= articulation::HEAVY_ACCENT;
    } else if stored.accent {
        accent_flags |= articulation::ACCENT;
    }
    NoteEffects {
        palm_mute: stored.palm_mute,
        let_ring: stored.let_ring,
        dead: stored.dead,
        ghost: stored.ghost,
        vibrato: stored.vibrato,
        accent_flags,
        hammer_pull: stored.hammer,
        tapped: false,
        slide_flags: if stored.slide { slide::SHIFT } else { 0 },
        harmonic: stored.harmonic.map(|(kind, data)| {
            let above = usize::try_from(data)
                .ok()
                .and_then(|i| HARMONIC_FRETS.get(i));
            Harmonic {
                kind: match kind {
                    HarmonicKind::Natural => "Natural",
                    HarmonicKind::Artificial => "Artificial",
                    HarmonicKind::Tapped => "Tap",
                    HarmonicKind::Pinch => "Pinch",
                    HarmonicKind::Semi => "Semi",
                }
                .to_string(),
                // A natural harmonic is written where it is touched.
                fret: match kind {
                    HarmonicKind::Natural => fret,
                    _ => *above.unwrap_or(&12),
                } as f32,
            }
        }),
        // Values are quarter tones.
        bend: stored
            .bend
            .as_ref()
            .and_then(|points| curve(points, Bend::VALUE_PER_SEMITONE / 2.0)),
        trill: stored.trill.and_then(|fret| u8::try_from(fret).ok()),
        dynamic: None,
    }
}

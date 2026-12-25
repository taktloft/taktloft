// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bars, voices, beats, notes and rhythms: each kind has a list of its own in the file, whose
//! entries name each other by number.

use std::fmt::Display;

use model::{
    Beat, Bend, Clef, Duration, Dynamic, Fade, Grace, Hairpin, Id, InstrumentKind, KeySignature,
    Note, NotePitch, NoteValue, Ratio, Score, Simile, Slap, Staff, StrokeDirection, StrokeKind,
    Track, spell,
};

use super::beats::TICKS;
use super::drums;
use super::links::links;
use super::song::list;
use super::strings::Stringed;
use super::xml::Xml;

/// The lists while they grow.
pub(super) struct Music<'a> {
    score: &'a Score,
    bars: Xml,
    voices: Xml,
    beats: Xml,
    notes: Xml,
    rhythms: Vec<Duration>,
    /// How many of each there are.
    counts: Counts,
}

#[derive(Default)]
struct Counts {
    bars: usize,
    voices: usize,
    beats: usize,
    notes: usize,
}

/// The next number.
fn next(count: &mut usize) -> usize {
    *count += 1;
    *count - 1
}

/// What the notes of a staff are played on.
struct Player<'a> {
    track: &'a Track,
    tuning: &'a [u8],
    capo: u8,
    chords: Vec<Id>,
}

impl<'a> Music<'a> {
    pub fn new(score: &'a Score) -> Music<'a> {
        Music {
            score,
            bars: Xml::part(),
            voices: Xml::part(),
            beats: Xml::part(),
            notes: Xml::part(),
            rhythms: Vec::new(),
            counts: Counts::default(),
        }
    }

    /// Adds the bars of a staff, whose notes are on the strings of `stringed` if it has none.
    pub fn add(&mut self, track: &Track, staff: &Staff, stringed: Option<&Stringed>) {
        let bars = stringed.map_or(&staff.bars, |s| &s.bars);
        let player = Player {
            track,
            tuning: stringed.map_or(&staff.tuning, |s| &s.tuning),
            capo: staff.capo_fret,
            chords: staff.chords.iter().map(|c| c.id).collect(),
        };
        let links = links(bars);
        // Per voice, whether its last beat has a legato slur.
        let mut legato = [false; 4];
        for (b, (bar, master)) in bars.iter().zip(&self.score.master_bars).enumerate() {
            let mut slots = [-1; 4];
            for (v, voice) in bar.voices.iter().enumerate() {
                let mut beats = Vec::new();
                for (t, beat) in voice.beats.iter().enumerate() {
                    let mut notes = Vec::new();
                    for (n, note) in beat.notes.iter().enumerate() {
                        let id = next(&mut self.counts.notes);
                        let place = (b, v, t, n);
                        let joined = Joined {
                            tied_on: links.tied_on.contains(&place),
                            hammered: links.hammered.contains(&place),
                        };
                        let key = master.key_signature;
                        write_note(&mut self.notes, id, note, &player, joined, key);
                        notes.push(id);
                    }
                    let id = next(&mut self.counts.beats);
                    let slurred = legato.get_mut(usize::from(voice.slot));
                    let rhythm = self.rhythm(beat.duration);
                    let slurred_to =
                        slurred.is_some_and(|s| std::mem::replace(s, beat.marks.legato));
                    write_beat(
                        &mut self.beats,
                        id,
                        beat,
                        rhythm,
                        &notes,
                        &player,
                        slurred_to,
                    );
                    beats.push(id);
                }
                let id = next(&mut self.counts.voices);
                self.voices.node("Voice", &[("id", &id)], |xml| {
                    xml.leaf("Beats", list(beats));
                });
                if let Some(slot) = slots.get_mut(usize::from(voice.slot)) {
                    *slot = id as i64;
                }
            }
            let id = next(&mut self.counts.bars);
            self.bars.node("Bar", &[("id", &id)], |xml| {
                xml.leaf("Clef", clef_name(bar.clef));
                if let Some(octave) = bar.clef_octave {
                    xml.leaf("Ottavia", octave.name());
                }
                if let Some(simile) = bar.simile {
                    xml.leaf("SimileMark", simile_name(simile));
                }
                xml.leaf("Voices", list(slots));
            });
        }
    }

    fn rhythm(&mut self, duration: Duration) -> usize {
        let known = self.rhythms.iter().position(|&d| d == duration);
        known.unwrap_or_else(|| {
            self.rhythms.push(duration);
            self.rhythms.len() - 1
        })
    }

    pub fn write(self, xml: &mut Xml) {
        for (name, part) in [
            ("Bars", self.bars),
            ("Voices", self.voices),
            ("Beats", self.beats),
            ("Notes", self.notes),
        ] {
            xml.node(name, &[], |xml| xml.append(part));
        }
        xml.node("Rhythms", &[], |xml| {
            for (id, rhythm) in self.rhythms.iter().enumerate() {
                write_rhythm(xml, id, rhythm);
            }
        });
    }
}

fn simile_name(simile: Simile) -> &'static str {
    match simile {
        Simile::Single => "Simple",
        Simile::DoubleFirst => "FirstOfDouble",
        Simile::DoubleSecond => "SecondOfDouble",
    }
}

fn clef_name(clef: Clef) -> &'static str {
    match clef {
        Clef::Treble => "G2",
        Clef::Bass => "F4",
        Clef::Alto => "C3",
        Clef::Tenor => "C4",
        Clef::Neutral => "Neutral",
    }
}

fn write_rhythm(xml: &mut Xml, id: usize, rhythm: &Duration) {
    let value = match rhythm.value {
        NoteValue::Long => "Long",
        NoteValue::DoubleWhole => "DoubleWhole",
        NoteValue::Whole => "Whole",
        NoteValue::Half => "Half",
        NoteValue::Quarter => "Quarter",
        NoteValue::Eighth => "Eighth",
        NoteValue::Sixteenth => "16th",
        NoteValue::ThirtySecond => "32nd",
        NoteValue::SixtyFourth => "64th",
        NoteValue::OneHundredTwentyEighth => "128th",
        NoteValue::TwoHundredFiftySixth => "256th",
    };
    xml.node("Rhythm", &[("id", &id)], |xml| {
        xml.leaf("NoteValue", value);
        if rhythm.dots > 0 {
            xml.empty("AugmentationDot", &[("count", &rhythm.dots)]);
        }
        if let Some(tuplet) = rhythm.tuplet {
            let mut ratio =
                |name, r: Ratio| xml.empty(name, &[("num", &r.actual), ("den", &r.normal)]);
            ratio("PrimaryTuplet", tuplet.outermost());
            if tuplet.outer.is_some() {
                ratio("SecondaryTuplet", tuplet.inner());
            }
        }
    });
}

fn dynamic_name(dynamic: Dynamic) -> &'static str {
    match dynamic {
        Dynamic::PPP => "PPP",
        Dynamic::PP => "PP",
        Dynamic::P => "P",
        Dynamic::MP => "MP",
        Dynamic::MF => "MF",
        Dynamic::F => "F",
        Dynamic::FF => "FF",
        Dynamic::FFF => "FFF",
    }
}

fn direction_name(direction: StrokeDirection) -> &'static str {
    match direction {
        StrokeDirection::Down => "Down",
        StrokeDirection::Up => "Up",
    }
}

/// `slurred_to`: the beat before it in its voice has a legato slur.
fn write_beat(
    xml: &mut Xml,
    id: usize,
    beat: &Beat,
    rhythm: usize,
    notes: &[usize],
    player: &Player,
    slurred_to: bool,
) {
    let marks = &beat.marks;
    xml.start("Beat", &[("id", &id)]);
    match beat.grace {
        Some(Grace::BeforeBeat) => xml.leaf("GraceNotes", "BeforeBeat"),
        Some(Grace::OnBeat) => xml.leaf("GraceNotes", "OnBeat"),
        None => {}
    }
    xml.leaf("Dynamic", dynamic_name(beat.dynamic));
    xml.empty("Rhythm", &[("ref", &rhythm)]);
    xml.leaf("ConcertPitchStemOrientation", "Undefined");
    let chord = beat
        .chord
        .and_then(|id| player.chords.iter().position(|&c| c == id));
    if let Some(chord) = chord {
        xml.text("Chord", &chord.to_string());
    }
    if let Some(whammy) = &marks.whammy {
        write_whammy(xml, whammy);
    }
    if !beat.text.is_empty() {
        xml.text("FreeText", &beat.text);
    }
    // The repeated value as a share of a quarter note.
    match marks.tremolo_picking {
        0 => {}
        1 => xml.leaf("Tremolo", "1/2"),
        2 => xml.leaf("Tremolo", "1/4"),
        _ => xml.leaf("Tremolo", "1/8"),
    }
    match marks.fade {
        Some(Fade::In) => xml.leaf("Fadding", "FadeIn"),
        Some(Fade::Out) => xml.leaf("Fadding", "FadeOut"),
        Some(Fade::VolumeSwell) => xml.leaf("Fadding", "VolumeSwell"),
        None => {}
    }
    match marks.hairpin {
        Some(Hairpin::Crescendo) => xml.leaf("Hairpin", "Crescendo"),
        Some(Hairpin::Decrescendo) => xml.leaf("Hairpin", "Decrescendo"),
        None => {}
    }
    if let Some(octave) = marks.octave {
        xml.leaf("Ottavia", octave.name());
    }
    let stroke = beat.stroke.map(|s| (direction_name(s.direction), s.kind));
    if let Some((direction, StrokeKind::Arpeggio)) = stroke {
        xml.leaf("Arpeggio", direction);
    }
    if marks.slashed {
        xml.empty("Slashed", &[]);
    }
    if let Some(golpe) = marks.golpe {
        xml.leaf("Golpe", golpe.name());
    }
    if marks.legato || slurred_to {
        xml.empty(
            "Legato",
            &[("origin", &marks.legato), ("destination", &slurred_to)],
        );
    }
    if !notes.is_empty() {
        xml.leaf("Notes", list(notes));
    }
    xml.node("Properties", &[], |xml| {
        match stroke {
            Some((direction, StrokeKind::Pick)) => {
                xml.property("PickStroke", "Direction", direction);
            }
            Some((direction, StrokeKind::Brush { .. })) => {
                xml.property("Brush", "Direction", direction);
            }
            _ => {}
        }
        match marks.slap {
            Some(Slap::Slap) => xml.flag("Slapped"),
            Some(Slap::Pop) => xml.flag("Popped"),
            Some(Slap::Tap) | None => {}
        }
        if let Some(rasgueado) = marks.rasgueado {
            xml.property("Rasgueado", "Rasgueado", rasgueado.name());
        }
        if let Some(vibrato) = marks.bar_vibrato {
            xml.property("VibratoWTremBar", "Strength", vibrato.name());
        }
    });
    if let Some((_, StrokeKind::Brush { length, early })) = stroke
        && (!length.is_zero() || early > 0)
    {
        xml.node("XProperties", &[], |xml| {
            let ticks = (length.to_f64() * TICKS as f64).round() as i64;
            xml.node("XProperty", &[("id", &687935489)], |xml| {
                xml.leaf("Int", ticks)
            });
            // 1 is on the beat (#820).
            let most = model::MAX_STRUM_EARLY;
            let position = f64::from(most.saturating_sub(early)) / f64::from(most);
            xml.node("XProperty", &[("id", &687935490)], |xml| {
                xml.leaf("Float", position)
            });
        });
    }
    if !beat.lyrics.is_empty() {
        xml.node("Lyrics", &[], |xml| {
            for line in 0..model::MAX_LYRIC_LINES {
                xml.text("Line", model::lyric_line(&beat.lyrics, line));
            }
        });
    }
    xml.end();
}

fn write_whammy(xml: &mut Xml, whammy: &Bend) {
    let points: [(&str, &dyn Display); 7] = [
        ("originValue", &whammy.origin.1),
        ("middleValue", &whammy.middle1.1),
        ("destinationValue", &whammy.destination.1),
        ("originOffset", &whammy.origin.0),
        ("middleOffset1", &whammy.middle1.0),
        ("middleOffset2", &whammy.middle2.0),
        ("destinationOffset", &whammy.destination.0),
    ];
    xml.empty("Whammy", &points);
}

/// The notes before and after that a note belongs to.
#[derive(Clone, Copy)]
struct Joined {
    tied_on: bool,
    hammered: bool,
}

/// A pitch as Guitar Pro names it: its octaves begin at MIDI note 0.
fn write_pitch(xml: &mut Xml, name: &str, pitch: Option<(u8, KeySignature)>) {
    let (step, accidental, octave) = match pitch {
        None => ("C", "", -1),
        Some((midi, key)) => {
            let spelled = spell(midi, key);
            let step = match spelled.diatonic.rem_euclid(7) {
                0 => "C",
                1 => "D",
                2 => "E",
                3 => "F",
                4 => "G",
                5 => "A",
                _ => "B",
            };
            let accidental = match spelled.alter {
                0 => "",
                1.. => "#",
                _ => "b",
            };
            (step, accidental, spelled.diatonic.div_euclid(7) + 1)
        }
    };
    xml.node("Property", &[("name", &name)], |xml| {
        xml.node("Pitch", &[], |xml| {
            xml.leaf("Step", step);
            xml.leaf("Accidental", accidental);
            xml.leaf("Octave", octave);
        });
    });
}

fn write_note(
    xml: &mut Xml,
    id: usize,
    note: &Note,
    player: &Player,
    joined: Joined,
    key: KeySignature,
) {
    let effects = &note.effects;
    let instrument = &player.track.instrument;
    // On which string and fret, and what it sounds.
    let (string, fret, midi, piece) = match note.pitch {
        NotePitch::Fretted { string, fret } => {
            let open = player.tuning.get(usize::from(string)).copied().unwrap_or(0);
            let midi = u16::from(open) + u16::from(player.capo) + u16::from(fret);
            (string, fret, midi.min(127) as u8, 0)
        }
        NotePitch::Drum { piece } => {
            let own = instrument.drum_pieces.get(usize::from(piece));
            let input = own.map_or(0, |piece| drums::find(piece).1.input());
            (0, input, input, piece)
        }
        NotePitch::Pitched { midi } => (0, 0, midi, 0),
    };
    let drum = matches!(note.pitch, NotePitch::Drum { .. });
    xml.start("Note", &[("id", &id)]);
    if effects.ghost {
        xml.leaf("AntiAccent", "Normal");
    }
    if effects.accent_flags != 0 {
        xml.leaf("Accent", effects.accent_flags);
    }
    if effects.let_ring {
        xml.empty("LetRing", &[]);
    }
    if note.tied || joined.tied_on {
        xml.empty(
            "Tie",
            &[("origin", &joined.tied_on), ("destination", &note.tied)],
        );
    }
    if let Some(vibrato) = effects.vibrato {
        xml.leaf("Vibrato", vibrato.name());
    }
    if let Some(trill) = effects.trill {
        // In the file a trill goes to a pitch.
        let trill = if instrument.kind == InstrumentKind::Fretted {
            i32::from(trill) + i32::from(midi) - i32::from(fret)
        } else {
            i32::from(trill)
        };
        xml.leaf("Trill", trill);
    }
    xml.leaf("InstrumentArticulation", piece);
    xml.start("Properties", &[]);
    if let Some(bend) = &effects.bend {
        write_bend(xml, bend);
    }
    let pitch = (!drum).then_some((midi, key));
    write_pitch(xml, "ConcertPitch", pitch);
    xml.property("Fret", "Fret", fret);
    if let Some(harmonic) = &effects.harmonic {
        xml.flag("Harmonic");
        xml.property("HarmonicFret", "HFret", harmonic.fret);
        xml.property("HarmonicType", "HType", &harmonic.kind);
    }
    if joined.hammered {
        xml.flag("HopoDestination");
    }
    if effects.hammer_pull {
        xml.flag("HopoOrigin");
    }
    xml.property("Midi", "Number", midi);
    if effects.dead {
        xml.flag("Muted");
    }
    if effects.palm_mute {
        xml.flag("PalmMuted");
    }
    if effects.slide_flags != 0 {
        xml.property("Slide", "Flags", effects.slide_flags);
    }
    xml.property("String", "String", string);
    if effects.tapped {
        xml.flag("Tapped");
    }
    let octave = if instrument.written_octave_up() {
        12
    } else {
        0
    };
    let written = pitch.map(|(midi, key)| (midi.saturating_add(octave), key));
    write_pitch(xml, "TransposedPitch", written);
    xml.end();
    xml.end();
}

fn write_bend(xml: &mut Xml, bend: &Bend) {
    xml.flag("Bended");
    for (name, value) in [
        ("BendDestinationOffset", bend.destination.0),
        ("BendDestinationValue", bend.destination.1),
        ("BendMiddleOffset1", bend.middle1.0),
        ("BendMiddleOffset2", bend.middle2.0),
        ("BendMiddleValue", bend.middle1.1),
        ("BendOriginOffset", bend.origin.0),
        ("BendOriginValue", bend.origin.1),
    ] {
        xml.property(name, "Float", value);
    }
}

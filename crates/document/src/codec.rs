// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! How score objects are packed into the values of the CRDT store.
//!
//! A beat (with its notes), a master bar, a tempo change, an instrument and a meter region
//! are each stored as **one binary value**, not as one CRDT entry per property. That is the
//! granularity decision of spike S1 (ADR 0003): with one entry per property, building the
//! store for the benchmark song takes ten times as long.
//!
//! Every value starts with a format version byte, followed by its fields in a fixed order,
//! integers in little-endian byte order. A reader that meets a version it doesn't know
//! refuses the value instead of guessing.
//!
//! **Evolving the format.** A document says which format level its writers have reached
//! ([`crate::FORMAT_LEVEL`], stored under `format`). A change that older readers cannot
//! read (a value version that adds fields, a new key an older reader would misread) bumps
//! `FORMAT_LEVEL` in the same commit; [`crate::Document::open`] refuses a document whose
//! level is above its own. Changes that older readers can ignore (a new root container or
//! a new staff key, which readers skip) don't need a bump. Values written at an older
//! version stay readable: a reader always understands every version up to its own.
//!
//! Enums are stored as their position in the tables below. **The tables are part of the file
//! format:** never reorder or remove entries; add new variants at the end, in the same order
//! as in `model` (the tests check that the two agree).

use model::CurveShape;
use model::{
    AutomationTarget, Bar, Beat, BeatMarks, Bend, Chord, ChordDiagram, Clef, DirectionJump,
    DirectionTarget, DrumGroup, DrumLane, DrumPiece, Duration, Dynamic, Fade, Finger, GpSound,
    Grace, Groove, GrooveTemplate, Hairpin, Harmonic, Id, Instrument, InstrumentKind, KeySignature,
    LocalBar, MasterBar, MeterRegion, Note, NoteEffects, NotePitch, NoteValue, Pickup, Slap,
    Stroke, StrokeDirection, StrokeKind, SwingGrid, TempoChange, TripletFeel, Tuplet,
};
use timing::{Rational, TimeSignature};

/// Format version of every value written by this code, except beats.
const VERSION: u8 = 1;
/// Format version of beats: version 2 added the stroke mark (version 1 beats have none),
/// version 3 the beat marks (tremolo picking, fade, slap, whammy bar) and the trill, version
/// 4 the per-note dynamic (`HAS_DYNAMIC`), version 5 the chord reference, version 6 the lyrics,
/// version 7 the hairpin. Only a beat that has a chord is written as version 5 (the reference
/// follows the marks), only one with lyrics as version 6 (a flags byte, the chord reference if
/// flagged, then the lyric lines), only one with a hairpin as version 7 (as version 6, with the
/// hairpin's byte after the marks); the others stay version 4.
const BEAT_VERSION: u8 = 7;
/// The version of a beat with lyrics and no hairpin.
const BEAT_VERSION_LYRICS: u8 = 6;
/// The newest version a beat without a chord or lyrics is written as.
const BEAT_VERSION_PLAIN: u8 = 4;
/// The version of a beat with a chord and no lyrics.
const BEAT_VERSION_CHORD: u8 = 5;
/// Version 6 flag: the beat has a chord reference.
const BEAT_HAS_CHORD: u8 = 1;
/// Format version of chords.
const CHORD_VERSION: u8 = 1;
/// Format version of instruments: version 2 added the pickup and Guitar Pro's sound (version 1
/// instruments have neither), version 3 the mixer volume and pan.
const INSTRUMENT_VERSION: u8 = 3;
/// Format version of master bars: version 2 added the groove of the section that starts there.
/// Only a bar whose section has a groove is written as version 2, so an older build refuses
/// exactly those bars as too new instead of dropping the groove.
const MASTER_BAR_VERSION: u8 = 2;
/// Format version of tempo changes: version 2 added the tempo text. Only a change with text is
/// written as version 2, so an older build refuses exactly those as too new instead of
/// dropping the text.
const TEMPO_VERSION: u8 = 2;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DecodeError {
    #[error(
        "a {what} in the document was written by a newer version of the app (format {version})"
    )]
    NewerVersion { what: &'static str, version: u8 },
    #[error("a {what} in the document is damaged")]
    Damaged { what: &'static str },
}

type Result<T> = std::result::Result<T, DecodeError>;

const NOTE_VALUES: [NoteValue; 11] = [
    NoteValue::Long,
    NoteValue::DoubleWhole,
    NoteValue::Whole,
    NoteValue::Half,
    NoteValue::Quarter,
    NoteValue::Eighth,
    NoteValue::Sixteenth,
    NoteValue::ThirtySecond,
    NoteValue::SixtyFourth,
    NoteValue::OneHundredTwentyEighth,
    NoteValue::TwoHundredFiftySixth,
];

const CURVE_SHAPES: [CurveShape; 4] = [
    CurveShape::Step,
    CurveShape::Linear,
    CurveShape::Exponential,
    CurveShape::SCurve,
];

const GRACES: [Grace; 2] = [Grace::BeforeBeat, Grace::OnBeat];

const DYNAMICS: [Dynamic; 8] = [
    Dynamic::PPP,
    Dynamic::PP,
    Dynamic::P,
    Dynamic::MP,
    Dynamic::MF,
    Dynamic::F,
    Dynamic::FF,
    Dynamic::FFF,
];

const CLEFS: [Clef; 5] = [
    Clef::Treble,
    Clef::Bass,
    Clef::Alto,
    Clef::Tenor,
    Clef::Neutral,
];

const TRIPLET_FEELS: [TripletFeel; 7] = [
    TripletFeel::None,
    TripletFeel::Triplet8th,
    TripletFeel::Triplet16th,
    TripletFeel::Dotted8th,
    TripletFeel::Dotted16th,
    TripletFeel::Scottish8th,
    TripletFeel::Scottish16th,
];

const DIRECTION_TARGETS: [DirectionTarget; 5] = [
    DirectionTarget::Coda,
    DirectionTarget::DoubleCoda,
    DirectionTarget::Segno,
    DirectionTarget::SegnoSegno,
    DirectionTarget::Fine,
];

const DIRECTION_JUMPS: [DirectionJump; 14] = [
    DirectionJump::DaCapo,
    DirectionJump::DaCapoAlCoda,
    DirectionJump::DaCapoAlDoubleCoda,
    DirectionJump::DaCapoAlFine,
    DirectionJump::DalSegno,
    DirectionJump::DalSegnoAlCoda,
    DirectionJump::DalSegnoAlDoubleCoda,
    DirectionJump::DalSegnoAlFine,
    DirectionJump::DalSegnoSegno,
    DirectionJump::DalSegnoSegnoAlCoda,
    DirectionJump::DalSegnoSegnoAlDoubleCoda,
    DirectionJump::DalSegnoSegnoAlFine,
    DirectionJump::DaCoda,
    DirectionJump::DaDoubleCoda,
];

const INSTRUMENT_KINDS: [InstrumentKind; 3] = [
    InstrumentKind::Fretted,
    InstrumentKind::Drums,
    InstrumentKind::Pitched,
];

const PICKUPS: [Pickup; 7] = [
    Pickup::BridgeHumbucker,
    Pickup::NeckHumbucker,
    Pickup::BridgeSingleCoil,
    Pickup::BridgeMiddle,
    Pickup::MiddleSingleCoil,
    Pickup::NeckMiddle,
    Pickup::NeckSingleCoil,
];

/// Stored for "no pickup chosen" and "the file doesn't say".
const NONE: u8 = 0xff;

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

// Master bar flags.
const REPEAT_START: u8 = 1 << 0;
const REPEAT_END: u8 = 1 << 1;
const DOUBLE_BAR: u8 = 1 << 2;
const FREE_TIME: u8 = 1 << 3;
const HAS_SECTION: u8 = 1 << 4;
const MINOR_KEY: u8 = 1 << 5;
/// Master bar version 2: the section has a groove (written after the section's name).
const HAS_GROOVE: u8 = 1 << 6;

/// Appends fields to a value.
struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    fn new(capacity: usize) -> Writer {
        Writer::with_version(capacity, VERSION)
    }

    fn with_version(capacity: usize, version: u8) -> Writer {
        let mut bytes = Vec::with_capacity(capacity);
        bytes.push(version);
        Writer { bytes }
    }

    fn u8(&mut self, value: u8) {
        self.bytes.push(value);
    }

    fn u16(&mut self, value: u16) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn u32(&mut self, value: u32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn i64(&mut self, value: i64) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn f32(&mut self, value: f32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn f64(&mut self, value: f64) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn id(&mut self, id: Id) {
        self.bytes.extend_from_slice(&id.origin.to_le_bytes());
        self.u32(id.counter);
    }

    fn rational(&mut self, value: Rational) {
        self.i64(value.num());
        self.i64(value.den());
    }

    fn time_signature(&mut self, value: TimeSignature) {
        self.u8(value.numerator);
        self.u8(value.denominator);
    }

    /// Text as its length in bytes followed by UTF-8.
    fn text(&mut self, text: &str) {
        self.u32(text.len() as u32);
        self.bytes.extend_from_slice(text.as_bytes());
    }
}

/// Reads the fields of a value in the order they were written.
struct Reader<'a> {
    rest: &'a [u8],
    what: &'static str,
}

impl<'a> Reader<'a> {
    /// `what` names the kind of value in error messages, e.g. "beat".
    fn new(bytes: &'a [u8], what: &'static str) -> Result<Reader<'a>> {
        Ok(Reader::with_versions(bytes, what, VERSION)?.0)
    }

    /// A reader for values written with any version from 1 to `newest`, and that version.
    fn with_versions(bytes: &'a [u8], what: &'static str, newest: u8) -> Result<(Reader<'a>, u8)> {
        let mut reader = Reader { rest: bytes, what };
        let version = reader.u8()?;
        if version == 0 || version > newest {
            return Err(DecodeError::NewerVersion { what, version });
        }
        Ok((reader, version))
    }

    fn damaged(&self) -> DecodeError {
        DecodeError::Damaged { what: self.what }
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        if self.rest.len() < count {
            return Err(self.damaged());
        }
        let (taken, rest) = self.rest.split_at(count);
        self.rest = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let bytes = self.take(N)?;
        // `take` returned exactly N bytes, so the conversion can't fail.
        bytes.try_into().map_err(|_| self.damaged())
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn i64(&mut self) -> Result<i64> {
        Ok(i64::from_le_bytes(self.array()?))
    }

    fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_le_bytes(self.array()?))
    }

    fn f64(&mut self) -> Result<f64> {
        Ok(f64::from_le_bytes(self.array()?))
    }

    fn id(&mut self) -> Result<Id> {
        let origin = u64::from_le_bytes(self.array()?);
        let counter = self.u32()?;
        Ok(Id { origin, counter })
    }

    fn rational(&mut self) -> Result<Rational> {
        let num = self.i64()?;
        let den = self.i64()?;
        if den == 0 {
            return Err(self.damaged());
        }
        Ok(Rational::new(num, den))
    }

    fn time_signature(&mut self) -> Result<TimeSignature> {
        let numerator = self.u8()?;
        let denominator = self.u8()?;
        if denominator == 0 {
            return Err(self.damaged());
        }
        Ok(TimeSignature {
            numerator,
            denominator,
        })
    }

    fn text(&mut self) -> Result<String> {
        let length = self.u32()? as usize;
        let bytes = self.take(length)?;
        match std::str::from_utf8(bytes) {
            Ok(text) => Ok(text.to_string()),
            Err(_) => Err(self.damaged()),
        }
    }

    /// Looks up an enum by its stored position in one of the tables above.
    fn lookup<T: Copy>(&mut self, table: &[T]) -> Result<T> {
        let code = self.u8()?;
        table
            .get(usize::from(code))
            .copied()
            .ok_or_else(|| self.damaged())
    }

    /// Every value must be read to its end: leftover bytes mean it isn't what we think it is.
    fn finish(self) -> Result<()> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(self.damaged())
        }
    }
}

// ---- Beats and notes ------------------------------------------------------------------------

pub fn encode_beat(beat: &Beat) -> Vec<u8> {
    let version = if beat.marks.hairpin.is_some() {
        BEAT_VERSION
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
    w.u8(match beat.grace {
        None => 0,
        Some(grace) => grace as u8 + 1,
    });
    w.u8(beat.dynamic as u8);
    encode_stroke(&mut w, beat.stroke);
    encode_marks(&mut w, &beat.marks);
    if version >= BEAT_VERSION {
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
    w.u8(beat.notes.len() as u8);
    for note in &beat.notes {
        encode_note(&mut w, note);
    }
    w.bytes
}

/// A stroke as one byte, 0 for none, then 1 + 2·kind + direction (kinds: pick, brush,
/// arpeggio; directions: down, up); a brush is followed by its length.
fn encode_stroke(w: &mut Writer, stroke: Option<Stroke>) {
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
    if let StrokeKind::Brush { length } = stroke.kind {
        w.rational(length);
    }
}

/// The marks as one byte: tremolo picking in bits 0–1, the fade in bits 2–3 (0 none, then in,
/// out, swell), slap in bits 4–5 (0 none, then tap, slap, pop), bit 6 set when a whammy bar
/// curve follows (four points).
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
    w.u8(marks.tremolo_picking.min(3) | fade << 2 | slap << 4 | whammy << 6);
    if let Some(bend) = &marks.whammy {
        encode_bend(w, bend);
    }
}

fn decode_marks(r: &mut Reader) -> Result<BeatMarks> {
    let code = r.u8()?;
    if code & 0x80 != 0 {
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
        hairpin: None,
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

fn decode_stroke(r: &mut Reader) -> Result<Option<Stroke>> {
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
        (VIBRATO, effects.vibrato),
        (HAMMER_PULL, effects.hammer_pull),
        (TAPPED, effects.tapped),
        (HAS_HARMONIC, effects.harmonic.is_some()),
        (HAS_BEND, effects.bend.is_some()),
        (HAS_TRILL, effects.trill.is_some()),
        (HAS_DYNAMIC, effects.dynamic.is_some()),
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
        _ => Some(Tuplet { actual, normal }),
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
        decode_stroke(&mut r)?
    } else {
        None
    };
    let mut marks = if version >= 3 {
        decode_marks(&mut r)?
    } else {
        BeatMarks::default()
    };
    if version >= 7 {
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
    Ok(Note {
        id,
        pitch,
        tied: flags & TIED != 0,
        effects: NoteEffects {
            palm_mute: flags & PALM_MUTE != 0,
            let_ring: flags & LET_RING != 0,
            dead: flags & DEAD != 0,
            ghost: flags & GHOST != 0,
            vibrato: flags & VIBRATO != 0,
            accent_flags,
            hammer_pull: flags & HAMMER_PULL != 0,
            tapped: flags & TAPPED != 0,
            slide_flags,
            harmonic,
            bend,
            trill,
            dynamic,
        },
    })
}

// ---- Master bars ----------------------------------------------------------------------------

/// The section that starts at a master bar. It is stored with the bar, so it moves with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionMark {
    pub id: Id,
    pub letter: String,
    pub name: String,
    pub groove: Option<Groove>,
}

const SWING_GRIDS: [SwingGrid; 2] = [SwingGrid::Eighth, SwingGrid::Sixteenth];

pub fn encode_master_bar(bar: &MasterBar, section: Option<&SectionMark>) -> Vec<u8> {
    let groove = section.and_then(|s| s.groove);
    let version = if groove.is_some() {
        MASTER_BAR_VERSION
    } else {
        1
    };
    let mut w = Writer::with_version(40, version);
    w.id(bar.id);
    w.time_signature(bar.time_signature);
    w.u8(bar.key_signature.accidentals as u8);
    let mut flags = 0;
    for (flag, on) in [
        (REPEAT_START, bar.repeat_start),
        (REPEAT_END, bar.repeat_end.is_some()),
        (DOUBLE_BAR, bar.double_bar),
        (FREE_TIME, bar.free_time),
        (HAS_SECTION, section.is_some()),
        (HAS_GROOVE, groove.is_some()),
        (MINOR_KEY, bar.key_signature.minor),
    ] {
        if on {
            flags |= flag;
        }
    }
    w.u8(flags);
    w.u32(bar.repeat_end.unwrap_or(0));
    w.u32(bar.alternate_endings);
    w.u8(bar.triplet_feel as u8);
    w.u8(bar.targets.len() as u8);
    for &target in &bar.targets {
        w.u8(target as u8);
    }
    w.u8(bar.jumps.len() as u8);
    for &jump in &bar.jumps {
        w.u8(jump as u8);
    }
    if let Some(section) = section {
        w.id(section.id);
        w.text(&section.letter);
        w.text(&section.name);
        if let Some(groove) = &section.groove {
            w.u8(SWING_GRIDS
                .iter()
                .position(|&g| g == groove.grid)
                .unwrap_or(0) as u8);
            // A valid swing is between 1/2 and 3/4: both parts fit in 16 bits.
            w.u16(groove.swing.num() as u16);
            w.u16(groove.swing.den() as u16);
            w.u8(groove.template.map_or(0, |t| {
                GrooveTemplate::ALL
                    .iter()
                    .position(|&a| a == t)
                    .unwrap_or(0) as u8
                    + 1
            }));
            w.u8(groove.amount);
        }
    }
    w.bytes
}

/// The ID of an encoded master bar, without decoding the rest.
pub fn master_bar_id(bytes: &[u8]) -> Result<Id> {
    Reader::with_versions(bytes, "master bar", MASTER_BAR_VERSION)?
        .0
        .id()
}

pub fn decode_master_bar(bytes: &[u8]) -> Result<(MasterBar, Option<SectionMark>)> {
    let mut r = Reader::with_versions(bytes, "master bar", MASTER_BAR_VERSION)?.0;
    let id = r.id()?;
    let time_signature = r.time_signature()?;
    let accidentals = r.u8()? as i8;
    let flags = r.u8()?;
    let repeat_count = r.u32()?;
    let alternate_endings = r.u32()?;
    let triplet_feel = r.lookup(&TRIPLET_FEELS)?;
    let target_count = r.u8()?;
    let mut targets = Vec::with_capacity(usize::from(target_count));
    for _ in 0..target_count {
        targets.push(r.lookup(&DIRECTION_TARGETS)?);
    }
    let jump_count = r.u8()?;
    let mut jumps = Vec::with_capacity(usize::from(jump_count));
    for _ in 0..jump_count {
        jumps.push(r.lookup(&DIRECTION_JUMPS)?);
    }
    let section = if flags & HAS_SECTION != 0 {
        let id = r.id()?;
        let letter = r.text()?;
        let name = r.text()?;
        let groove = if flags & HAS_GROOVE != 0 {
            let grid = r.lookup(&SWING_GRIDS)?;
            let (num, den) = (r.u16()?, r.u16()?);
            let template = match r.u8()? {
                0 => None,
                n => Some(
                    *GrooveTemplate::ALL
                        .get(usize::from(n) - 1)
                        .ok_or(DecodeError::Damaged { what: "master bar" })?,
                ),
            };
            let amount = r.u8()?;
            if den == 0 {
                return Err(DecodeError::Damaged { what: "master bar" });
            }
            let groove = Groove {
                grid,
                swing: Rational::new(i64::from(num), i64::from(den)),
                template,
                amount,
            };
            if !groove.is_valid() {
                return Err(DecodeError::Damaged { what: "master bar" });
            }
            Some(groove)
        } else {
            None
        };
        Some(SectionMark {
            id,
            letter,
            name,
            groove,
        })
    } else {
        None
    };
    r.finish()?;
    let bar = MasterBar {
        id,
        time_signature,
        key_signature: KeySignature {
            accidentals,
            minor: flags & MINOR_KEY != 0,
        },
        repeat_start: flags & REPEAT_START != 0,
        repeat_end: (flags & REPEAT_END != 0).then_some(repeat_count),
        alternate_endings,
        targets,
        jumps,
        triplet_feel,
        double_bar: flags & DOUBLE_BAR != 0,
        free_time: flags & FREE_TIME != 0,
    };
    Ok((bar, section))
}

// ---- Tempo ----------------------------------------------------------------------------------

/// A tempo change as stored: anchored to a master bar by ID. The read model's
/// [`TempoChange`] holds the bar's index instead.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredTempo {
    pub bar: Id,
    /// `change.bar` is not stored and is 0 after decoding.
    pub change: TempoChange,
}

pub fn encode_tempo(change: &TempoChange, bar: Id) -> Vec<u8> {
    let version = if change.text.is_empty() {
        1
    } else {
        TEMPO_VERSION
    };
    let mut w = Writer::with_version(80 + change.text.len(), version);
    w.id(change.id);
    w.id(bar);
    w.rational(change.offset);
    w.f64(change.quarters_per_minute);
    w.f64(change.beats_per_minute);
    w.rational(change.beat_unit);
    w.u8(u8::from(change.ramp_to_next));
    if version >= TEMPO_VERSION {
        w.text(&change.text);
    }
    w.bytes
}

pub fn decode_tempo(bytes: &[u8]) -> Result<StoredTempo> {
    let (mut r, version) = Reader::with_versions(bytes, "tempo change", TEMPO_VERSION)?;
    let id = r.id()?;
    let bar = r.id()?;
    let offset = r.rational()?;
    let quarters_per_minute = r.f64()?;
    let beats_per_minute = r.f64()?;
    let beat_unit = r.rational()?;
    let ramp_to_next = r.u8()? != 0;
    let text = if version >= TEMPO_VERSION {
        r.text()?
    } else {
        String::new()
    };
    r.finish()?;
    Ok(StoredTempo {
        bar,
        change: TempoChange {
            id,
            bar: 0,
            offset,
            quarters_per_minute,
            beats_per_minute,
            beat_unit,
            ramp_to_next,
            text,
        },
    })
}

// ---- Automation lanes -----------------------------------------------------------------------

/// One breakpoint as stored: its master bar by ID, so inserting or deleting bars moves it with
/// the bar (a point whose bar is gone is hidden, and back with the bar on undo).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StoredPoint {
    pub id: Id,
    pub bar: Id,
    pub offset: Rational,
    pub value: f32,
    pub shape: CurveShape,
}

/// An automation lane as stored: one value per lane (ADR 0008).
#[derive(Clone, Debug, PartialEq)]
pub struct StoredLane {
    pub id: Id,
    pub target: AutomationTarget,
    pub points: Vec<StoredPoint>,
}

/// The target is a tag byte (0 master volume, 1 track volume, 2 track pan; new targets are
/// added at the end) followed by the track's ID for the track targets.
pub fn encode_automation(lane: &StoredLane) -> Vec<u8> {
    let mut w = Writer::new(32 + lane.points.len() * 45);
    w.id(lane.id);
    match lane.target {
        AutomationTarget::MasterVolume => w.u8(0),
        AutomationTarget::TrackVolume(track) => {
            w.u8(1);
            w.id(track);
        }
        AutomationTarget::TrackPan(track) => {
            w.u8(2);
            w.id(track);
        }
    }
    w.u32(lane.points.len() as u32);
    for point in &lane.points {
        w.id(point.id);
        w.id(point.bar);
        w.rational(point.offset);
        w.f32(point.value);
        w.u8(point.shape as u8);
    }
    w.bytes
}

pub fn decode_automation(bytes: &[u8]) -> Result<StoredLane> {
    let mut r = Reader::new(bytes, "automation lane")?;
    let id = r.id()?;
    let target = match r.u8()? {
        0 => AutomationTarget::MasterVolume,
        1 => AutomationTarget::TrackVolume(r.id()?),
        2 => AutomationTarget::TrackPan(r.id()?),
        _ => return Err(r.damaged()),
    };
    let count = r.u32()? as usize;
    // Every point takes at least 45 bytes: a count that can't be true is damage, not a reason
    // to reserve gigabytes.
    if count > bytes.len() / 45 {
        return Err(r.damaged());
    }
    let mut points = Vec::with_capacity(count);
    for _ in 0..count {
        let point_id = r.id()?;
        let bar = r.id()?;
        let offset = r.rational()?;
        let value = r.f32()?;
        let shape = r.lookup(&CURVE_SHAPES)?;
        if !value.is_finite() {
            return Err(r.damaged());
        }
        points.push(StoredPoint {
            id: point_id,
            bar,
            offset,
            value,
            shape,
        });
    }
    r.finish()?;
    Ok(StoredLane { id, target, points })
}

// ---- Tracks and staves ----------------------------------------------------------------------

pub fn encode_instrument(instrument: &Instrument) -> Vec<u8> {
    let mut w = Writer::with_version(64, INSTRUMENT_VERSION);
    w.u8(instrument.kind as u8);
    w.text(&instrument.gp_type);
    w.u8(instrument.midi_program);
    w.u16(instrument.drum_pieces.len() as u16);
    for piece in &instrument.drum_pieces {
        w.text(&piece.name);
        w.u8(piece.staff_line as u8);
        w.u8(piece.midi_note);
    }
    w.u8(instrument.pickup.map_or(NONE, |p| p as u8));
    let sound = &instrument.gp_sound;
    w.text(&sound.soundbank);
    w.text(&sound.name);
    w.text(&sound.category);
    w.u8(sound.pickup_setting.unwrap_or(NONE));
    w.u16(sound.effects.len() as u16);
    for effect in &sound.effects {
        w.text(effect);
    }
    for value in [sound.mixer_volume, sound.mixer_pan] {
        w.u8(u8::from(value.is_some()));
        w.f32(value.unwrap_or(0.0));
    }
    w.bytes
}

pub fn decode_instrument(bytes: &[u8]) -> Result<Instrument> {
    let (mut r, version) = Reader::with_versions(bytes, "instrument", INSTRUMENT_VERSION)?;
    let kind = r.lookup(&INSTRUMENT_KINDS)?;
    let gp_type = r.text()?;
    let midi_program = r.u8()?;
    let piece_count = r.u16()?;
    let mut drum_pieces = Vec::with_capacity(usize::from(piece_count));
    for _ in 0..piece_count {
        let name = r.text()?;
        let staff_line = r.u8()? as i8;
        let midi_note = r.u8()?;
        drum_pieces.push(DrumPiece {
            name,
            staff_line,
            midi_note,
        });
    }
    let (mut pickup, mut gp_sound) = (None, GpSound::default());
    if version >= 2 {
        pickup = match r.u8()? {
            NONE => None,
            code => Some(*PICKUPS.get(usize::from(code)).ok_or_else(|| r.damaged())?),
        };
        gp_sound.soundbank = r.text()?;
        gp_sound.name = r.text()?;
        gp_sound.category = r.text()?;
        gp_sound.pickup_setting = Some(r.u8()?).filter(|&s| s != NONE);
        let effects = r.u16()?;
        for _ in 0..effects {
            gp_sound.effects.push(r.text()?);
        }
    }
    if version >= 3 {
        let mut values = [None; 2];
        for value in &mut values {
            let present = r.u8()? != 0;
            let number = r.f32()?;
            *value = present.then_some(number).filter(|v| v.is_finite());
        }
        [gp_sound.mixer_volume, gp_sound.mixer_pan] = values;
    }
    r.finish()?;
    Ok(Instrument {
        kind,
        gp_type,
        midi_program,
        drum_pieces,
        pickup,
        gp_sound,
    })
}

/// A list of IDs: the staves of a track.
pub fn encode_ids(ids: &[Id]) -> Vec<u8> {
    let mut w = Writer::new(8 + ids.len() * 12);
    w.u32(ids.len() as u32);
    for &id in ids {
        w.id(id);
    }
    w.bytes
}

pub fn decode_ids(bytes: &[u8]) -> Result<Vec<Id>> {
    let mut r = Reader::new(bytes, "list of IDs")?;
    let count = r.u32()?;
    let mut ids = Vec::new();
    for _ in 0..count {
        ids.push(r.id()?);
    }
    r.finish()?;
    Ok(ids)
}

/// A single ID: an entry of the track list.
pub fn encode_id(id: Id) -> Vec<u8> {
    let mut w = Writer::new(13);
    w.id(id);
    w.bytes
}

pub fn decode_id(bytes: &[u8]) -> Result<Id> {
    let mut r = Reader::new(bytes, "ID")?;
    let id = r.id()?;
    r.finish()?;
    Ok(id)
}

pub fn encode_color(color: [u8; 3]) -> Vec<u8> {
    let mut w = Writer::new(4);
    for channel in color {
        w.u8(channel);
    }
    w.bytes
}

pub fn decode_color(bytes: &[u8]) -> Result<[u8; 3]> {
    let mut r = Reader::new(bytes, "colour")?;
    let color = r.array()?;
    r.finish()?;
    Ok(color)
}

/// The drum grid's lanes of a track, in order: a kind byte (0: a piece of the kit, 1: a General
/// MIDI sound the kit lacks), then the piece index (u16) or the MIDI note (u8).
pub fn encode_drum_lanes(lanes: &[DrumLane]) -> Vec<u8> {
    let mut w = Writer::new(3 + lanes.len() * 3);
    w.u16(lanes.len() as u16);
    for lane in lanes {
        match *lane {
            DrumLane::Piece(index) => {
                w.u8(0);
                w.u16(index);
            }
            DrumLane::Sound(midi) => {
                w.u8(1);
                w.u8(midi);
            }
        }
    }
    w.bytes
}

/// The drum grid's groups (issue #338), in the order of [`DrumGroup`]: part of the format.
const DRUM_GROUPS: [DrumGroup; 9] = [
    DrumGroup::Crash,
    DrumGroup::China,
    DrumGroup::Splash,
    DrumGroup::Ride,
    DrumGroup::HiHat,
    DrumGroup::Toms,
    DrumGroup::Snare,
    DrumGroup::Kick,
    DrumGroup::Percussion,
];

/// The drum grid's collapsed groups of a track (issue #338): a count, then each group's code.
/// Stored under a key of its own next to the lanes, so readers from before it skip it.
pub fn encode_drum_groups(groups: &[DrumGroup]) -> Vec<u8> {
    let mut w = Writer::new(2 + groups.len());
    w.u8(groups.len() as u8);
    for &group in groups {
        w.u8(group as u8);
    }
    w.bytes
}

pub fn decode_drum_groups(bytes: &[u8]) -> Result<Vec<DrumGroup>> {
    let mut r = Reader::new(bytes, "drum groups")?;
    let count = r.u8()?;
    let mut groups = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        groups.push(r.lookup(&DRUM_GROUPS)?);
    }
    r.finish()?;
    Ok(groups)
}

pub fn decode_drum_lanes(bytes: &[u8]) -> Result<Vec<DrumLane>> {
    let mut r = Reader::new(bytes, "drum lanes")?;
    let count = r.u16()?;
    let mut lanes = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        lanes.push(match r.u8()? {
            0 => DrumLane::Piece(r.u16()?),
            1 => DrumLane::Sound(r.u8()?),
            _ => return Err(r.damaged()),
        });
    }
    r.finish()?;
    Ok(lanes)
}

/// The open strings of a staff as MIDI pitches, lowest string first.
pub fn encode_tuning(tuning: &[u8]) -> Vec<u8> {
    let mut w = Writer::new(1 + tuning.len());
    w.bytes.extend_from_slice(tuning);
    w.bytes
}

pub fn decode_tuning(bytes: &[u8]) -> Result<Vec<u8>> {
    let r = Reader::new(bytes, "tuning")?;
    Ok(r.rest.to_vec())
}

/// What a staff stores about one of its bars besides the notes.
pub fn encode_bar_properties(clef: Clef) -> Vec<u8> {
    let mut w = Writer::new(2);
    w.u8(clef as u8);
    w.bytes
}

pub fn decode_bar_properties(bytes: &[u8]) -> Result<Clef> {
    let mut r = Reader::new(bytes, "bar")?;
    let clef = r.lookup(&CLEFS)?;
    r.finish()?;
    Ok(clef)
}

// ---- Meter regions --------------------------------------------------------------------------

/// A region with its local bars' IDs, time signatures and clefs. The notes of the local bars
/// are not part of the value: they live in voice lists, like those of every other bar.
pub fn encode_region(region: &MeterRegion) -> Vec<u8> {
    let mut w = Writer::new(48 + region.bars.len() * 15);
    w.id(region.id);
    w.id(region.first_bar);
    w.id(region.last_bar);
    w.u16(region.bars.len() as u16);
    for local in &region.bars {
        w.id(local.id);
        w.time_signature(local.time_signature);
        w.u8(local.bar.clef as u8);
    }
    w.bytes
}

/// The decoded local bars have no voices yet.
pub fn decode_region(bytes: &[u8]) -> Result<MeterRegion> {
    let mut r = Reader::new(bytes, "meter region")?;
    let id = r.id()?;
    let first_bar = r.id()?;
    let last_bar = r.id()?;
    let count = r.u16()?;
    let mut bars = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        let id = r.id()?;
        let time_signature = r.time_signature()?;
        let clef = r.lookup(&CLEFS)?;
        bars.push(LocalBar {
            id,
            time_signature,
            bar: Bar {
                clef,
                voices: Vec::new(),
            },
        });
    }
    r.finish()?;
    Ok(MeterRegion {
        id,
        first_bar,
        last_bar,
        bars,
    })
}

// ---- Chords ---------------------------------------------------------------------------------

const FINGERS: [Finger; 5] = [
    Finger::Thumb,
    Finger::Index,
    Finger::Middle,
    Finger::Ring,
    Finger::Pinky,
];

/// A chord: ID, name, whether the diagram is shown, the window's first fret, the strings
/// (a count, then per string 0 for not played or 1 + fret, and 0 for no finger or 1 + the
/// finger's position in [`FINGERS`]; the fingers may be fewer than the strings), and the
/// barre frets.
pub fn encode_chord(chord: &Chord) -> Vec<u8> {
    let d = &chord.diagram;
    let mut w = Writer::with_version(32 + chord.name.len() + d.frets.len() * 2, CHORD_VERSION);
    w.id(chord.id);
    w.text(&chord.name);
    w.u8(u8::from(chord.show_diagram));
    w.u8(d.first_fret);
    w.u8(d.frets.len() as u8);
    for fret in &d.frets {
        w.u8(fret.map_or(0, |fret| fret.saturating_add(1)));
    }
    w.u8(d.fingers.len() as u8);
    for finger in &d.fingers {
        w.u8(finger.map_or(0, |finger| finger as u8 + 1));
    }
    w.u8(d.barres.len() as u8);
    for fret in &d.barres {
        w.u8(*fret);
    }
    w.bytes
}

pub fn decode_chord(bytes: &[u8]) -> Result<Chord> {
    let mut r = Reader::with_versions(bytes, "chord", CHORD_VERSION)?.0;
    let id = r.id()?;
    let name = r.text()?;
    let show_diagram = r.u8()? != 0;
    let first_fret = r.u8()?;
    let count = r.u8()?;
    let mut frets = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        frets.push(r.u8()?.checked_sub(1));
    }
    let count = r.u8()?;
    let mut fingers = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        fingers.push(match r.u8()? {
            0 => None,
            code => Some(
                *FINGERS
                    .get(usize::from(code - 1))
                    .ok_or_else(|| r.damaged())?,
            ),
        });
    }
    let count = r.u8()?;
    let mut barres = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        barres.push(r.u8()?);
    }
    r.finish()?;
    Ok(Chord {
        id,
        name,
        diagram: ChordDiagram {
            first_fret,
            frets,
            fingers,
            barres,
        },
        show_diagram,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(counter: u32) -> Id {
        Id {
            origin: 0xfedc_ba98_7654_3210,
            counter,
        }
    }

    /// The tables are the file format: each entry must sit at the position `as u8` writes.
    #[test]
    fn drum_lanes_keep_their_format_and_groups_have_their_own_value() {
        // The lanes' bytes are as before issue #338: a song saved then still opens.
        let lanes = [DrumLane::Piece(3), DrumLane::Sound(47)];
        let bytes = encode_drum_lanes(&lanes);
        assert_eq!(bytes, [VERSION, 2, 0, 0, 3, 0, 1, 47]);
        assert_eq!(decode_drum_lanes(&bytes).unwrap(), lanes);
        let groups = [DrumGroup::Toms, DrumGroup::Crash, DrumGroup::Percussion];
        let bytes = encode_drum_groups(&groups);
        assert_eq!(decode_drum_groups(&bytes).unwrap(), groups);
        assert!(decode_drum_groups(&bytes[..bytes.len() - 1]).is_err());
        assert!(decode_drum_groups(&[VERSION, 1, 99]).is_err());
    }

    #[test]
    fn tables_match_the_enums() {
        for (code, value) in NOTE_VALUES.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in GRACES.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in DRUM_GROUPS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in DYNAMICS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in CLEFS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in TRIPLET_FEELS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in DIRECTION_TARGETS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in DIRECTION_JUMPS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in INSTRUMENT_KINDS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in PICKUPS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in FINGERS.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for (code, value) in CURVE_SHAPES.iter().enumerate() {
            assert_eq!(*value as usize, code);
        }
        for ((_, shape), stored) in CurveShape::ALL.iter().zip(&CURVE_SHAPES) {
            assert_eq!(shape, stored);
        }
    }

    #[test]
    fn automation_lanes_round_trip() {
        let lane = StoredLane {
            id: id(1),
            target: AutomationTarget::TrackPan(id(9)),
            points: vec![
                StoredPoint {
                    id: id(2),
                    bar: id(3),
                    offset: Rational::new(1, 8),
                    value: -0.25,
                    shape: CurveShape::SCurve,
                },
                StoredPoint {
                    id: id(4),
                    bar: id(5),
                    offset: Rational::ZERO,
                    value: 1.0,
                    shape: CurveShape::Step,
                },
            ],
        };
        assert_eq!(decode_automation(&encode_automation(&lane)), Ok(lane));
        for target in [
            AutomationTarget::MasterVolume,
            AutomationTarget::TrackVolume(id(7)),
        ] {
            let lane = StoredLane {
                id: id(8),
                target,
                points: Vec::new(),
            };
            assert_eq!(decode_automation(&encode_automation(&lane)), Ok(lane));
        }
    }

    #[test]
    fn damaged_automation_is_refused() {
        let lane = StoredLane {
            id: id(1),
            target: AutomationTarget::MasterVolume,
            points: vec![StoredPoint {
                id: id(2),
                bar: id(3),
                offset: Rational::ZERO,
                value: 0.0,
                shape: CurveShape::Linear,
            }],
        };
        let bytes = encode_automation(&lane);
        assert!(decode_automation(&bytes[..bytes.len() - 1]).is_err());
        let mut more = bytes.clone();
        more.push(0);
        assert!(decode_automation(&more).is_err());
        let mut newer = bytes.clone();
        newer[0] = 2;
        assert!(matches!(
            decode_automation(&newer),
            Err(DecodeError::NewerVersion { .. })
        ));
        // A point count larger than the value could hold.
        let mut huge = bytes;
        huge[1 + 12 + 1..1 + 12 + 1 + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode_automation(&huge).is_err());
    }

    fn full_beat() -> Beat {
        Beat {
            id: id(1),
            duration: Duration {
                value: NoteValue::Sixteenth,
                dots: 1,
                tuplet: Some(Tuplet {
                    actual: 5,
                    normal: 4,
                }),
            },
            grace: Some(Grace::OnBeat),
            dynamic: Dynamic::FFF,
            stroke: Some(Stroke {
                direction: StrokeDirection::Up,
                kind: StrokeKind::Brush {
                    length: Rational::new(9, 160),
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
                hairpin: None,
            },
            chord: Some(id(77)),
            lyrics: vec!["Hel-".to_string(), String::new(), "lö_".to_string()],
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
                        vibrato: true,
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

    #[test]
    fn master_bars_round_trip() {
        let bar = MasterBar {
            id: id(5),
            time_signature: TimeSignature {
                numerator: 23,
                denominator: 16,
            },
            key_signature: KeySignature {
                accidentals: -3,
                minor: true,
            },
            repeat_start: true,
            repeat_end: Some(4),
            alternate_endings: 0b101,
            targets: vec![DirectionTarget::Segno, DirectionTarget::Fine],
            jumps: vec![DirectionJump::DaDoubleCoda],
            triplet_feel: TripletFeel::Scottish16th,
            double_bar: true,
            free_time: true,
        };
        let section = SectionMark {
            id: id(6),
            letter: "B".to_string(),
            name: "Chorus ♯2".to_string(),
            groove: None,
        };
        let bytes = encode_master_bar(&bar, Some(&section));
        assert_eq!(bytes[0], 1, "a bar without a groove stays version 1");
        assert_eq!(
            decode_master_bar(&bytes),
            Ok((bar.clone(), Some(section.clone())))
        );
        assert_eq!(master_bar_id(&bytes), Ok(bar.id));

        let grooved = SectionMark {
            groove: Some(Groove {
                grid: SwingGrid::Sixteenth,
                swing: Rational::new(7, 12),
                template: Some(GrooveTemplate::Backbeat),
                amount: 65,
            }),
            ..section
        };
        let bytes = encode_master_bar(&bar, Some(&grooved));
        assert_eq!(bytes[0], 2);
        assert_eq!(
            decode_master_bar(&bytes),
            Ok((bar.clone(), Some(grooved.clone())))
        );
        assert_eq!(master_bar_id(&bytes), Ok(bar.id));
        // A damaged groove (swing beyond 3/4) is refused, not played.
        let mut damaged = bytes.clone();
        let at = damaged.len() - 6;
        damaged[at..at + 4].copy_from_slice(&[9, 0, 10, 0]);
        assert_eq!(
            decode_master_bar(&damaged),
            Err(DecodeError::Damaged { what: "master bar" })
        );

        let plain = MasterBar {
            repeat_start: false,
            repeat_end: None,
            targets: Vec::new(),
            jumps: Vec::new(),
            ..bar
        };
        let bytes = encode_master_bar(&plain, None);
        assert_eq!(decode_master_bar(&bytes), Ok((plain, None)));
    }

    #[test]
    fn tempo_changes_round_trip() {
        let change = TempoChange {
            id: id(7),
            bar: 0,
            offset: Rational::new(3, 8),
            quarters_per_minute: 187.5,
            beats_per_minute: 125.0,
            beat_unit: Rational::new(3, 8),
            ramp_to_next: true,
            text: String::new(),
        };
        let bytes = encode_tempo(&change, id(8));
        // Without text, the value stays version 1, which older builds read.
        assert_eq!(bytes[0], 1);
        assert_eq!(
            decode_tempo(&bytes),
            Ok(StoredTempo {
                bar: id(8),
                change: change.clone()
            })
        );

        let with_text = TempoChange {
            text: "Half time feel".into(),
            ..change
        };
        let bytes = encode_tempo(&with_text, id(8));
        assert_eq!(bytes[0], TEMPO_VERSION);
        assert_eq!(
            decode_tempo(&bytes),
            Ok(StoredTempo {
                bar: id(8),
                change: with_text
            })
        );
        let mut newer = bytes.clone();
        newer[0] = TEMPO_VERSION + 1;
        assert_eq!(
            decode_tempo(&newer),
            Err(DecodeError::NewerVersion {
                what: "tempo change",
                version: TEMPO_VERSION + 1
            })
        );
    }

    #[test]
    fn track_and_staff_values_round_trip() {
        let drums = Instrument {
            kind: InstrumentKind::Drums,
            gp_type: "drumKit".to_string(),
            midi_program: 0,
            drum_pieces: vec![
                DrumPiece {
                    name: "Snare (side stick)".to_string(),
                    staff_line: -2,
                    midi_note: 37,
                },
                DrumPiece {
                    name: "Kick".to_string(),
                    staff_line: 7,
                    midi_note: 36,
                },
            ],
            pickup: None,
            gp_sound: GpSound::default(),
        };
        assert_eq!(decode_instrument(&encode_instrument(&drums)), Ok(drums));
        let guitar = Instrument {
            kind: InstrumentKind::Fretted,
            gp_type: "electricGuitar".to_string(),
            midi_program: 30,
            drum_pieces: Vec::new(),
            pickup: Some(Pickup::BridgeMiddle),
            gp_sound: GpSound {
                soundbank: "Strat-Guitar".to_string(),
                name: "Clean Strat".to_string(),
                category: "Stringed/Electric Guitars/Clean Guitar".to_string(),
                pickup_setting: Some(3),
                effects: vec![
                    "A02_ComboAmericanClean".to_string(),
                    "E30_EqGEq".to_string(),
                ],
                mixer_volume: Some(0.72),
                mixer_pan: Some(-0.5),
            },
        };
        assert_eq!(
            decode_instrument(&encode_instrument(&guitar)),
            Ok(guitar.clone())
        );
        // Version 1 instruments (before the pickup) still load, without one.
        let mut old = vec![1, 0];
        old.extend_from_slice(&0u32.to_le_bytes());
        old.push(29);
        old.extend_from_slice(&0u16.to_le_bytes());
        let old = decode_instrument(&old).unwrap();
        assert_eq!((old.midi_program, old.pickup), (29, None));
        assert_eq!(old.gp_sound, GpSound::default());
        // Version 2 instruments (before the mixer values) still load, without them.
        let mut v2 = encode_instrument(&guitar);
        v2[0] = 2;
        v2.truncate(v2.len() - 10);
        let v2 = decode_instrument(&v2).unwrap();
        assert_eq!(v2.pickup, Some(Pickup::BridgeMiddle));
        assert_eq!(
            (v2.gp_sound.mixer_volume, v2.gp_sound.mixer_pan),
            (None, None)
        );

        let ids = vec![id(1), id(2), id(3)];
        assert_eq!(decode_ids(&encode_ids(&ids)), Ok(ids));
        assert_eq!(decode_ids(&encode_ids(&[])), Ok(Vec::new()));
        assert_eq!(decode_id(&encode_id(id(4))), Ok(id(4)));
        assert_eq!(decode_color(&encode_color([1, 2, 3])), Ok([1, 2, 3]));

        let tuning = vec![33, 40, 45, 50, 55, 59, 64];
        assert_eq!(decode_tuning(&encode_tuning(&tuning)), Ok(tuning));
        assert_eq!(decode_tuning(&encode_tuning(&[])), Ok(Vec::new()));
        assert_eq!(
            decode_bar_properties(&encode_bar_properties(Clef::Neutral)),
            Ok(Clef::Neutral)
        );
    }

    #[test]
    fn regions_round_trip_without_their_notes() {
        let region = MeterRegion {
            id: id(10),
            first_bar: id(11),
            last_bar: id(12),
            bars: vec![
                LocalBar {
                    id: id(13),
                    time_signature: TimeSignature {
                        numerator: 23,
                        denominator: 16,
                    },
                    bar: Bar {
                        clef: Clef::Bass,
                        voices: Vec::new(),
                    },
                },
                LocalBar {
                    id: id(14),
                    time_signature: TimeSignature {
                        numerator: 13,
                        denominator: 16,
                    },
                    bar: Bar {
                        clef: Clef::Bass,
                        voices: Vec::new(),
                    },
                },
            ],
        };
        assert_eq!(decode_region(&encode_region(&region)), Ok(region));
    }
}

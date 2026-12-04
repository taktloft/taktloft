// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Guitar Pro 5 files (`.gp5`, versions 5.00 and 5.10): a binary format, read field by field
//! straight into the [`model`] types.
//!
//! The layout follows alphaTab's reader (`Gp3To5Importer.ts`); what we know about it, with
//! sources, is in `knowledge/gp-file-format.md`. In short: a version string, the song's
//! texts, page setup, tempo, 64 MIDI channels, the bars of navigation marks, then every
//! master bar, every track, and finally the beats of each bar of each track, two voices per
//! bar. Values are little-endian. Raw values are converted to what the GPIF importer stores
//! (bend units, slide and accent bits), so the rest of Taktloft doesn't care which format a
//! song came from.

use std::collections::BTreeMap;

use model::{
    Bar, Beat, BeatMarks, Bend, Chord, ChordDiagram, Clef, DirectionJump, DirectionTarget,
    DrumPiece, Duration, Dynamic, Fade, Finger, GpSound, Grace, Harmonic, IdGen, Instrument,
    InstrumentKind, KeySignature, MasterBar, Meta, Notation, Note, NoteEffects, NotePitch,
    NoteValue, Score, Section, Slap, Staff, Stroke, StrokeDirection, StrokeKind, TempoChange,
    Track, TripletFeel, Tuplet, Voice,
};
use timing::{Rational, TimeSignature};

use crate::{Error, FileInfo, Import, StoredCounts};

type Result<T> = std::result::Result<T, Error>;

const SIGNATURE: &[u8] = b"FICHIER GUITAR PRO v";

/// Limits that only protect against broken files; real songs stay far below them.
const MAX_BARS: usize = 20_000;
const MAX_TRACKS: usize = 128;
const MAX_BEATS_PER_VOICE: usize = 1_000;
const MAX_POINTS: usize = 64;

/// Is this the start of a Guitar Pro 3–5 file? Returns the version as e.g. 510 for "5.10".
pub fn version(file: &[u8]) -> Option<u32> {
    let length = usize::from(*file.first()?).min(30);
    let text = file.get(1..1 + length)?;
    let rest = text.strip_prefix(SIGNATURE)?;
    let rest = std::str::from_utf8(rest).ok()?;
    let (major, minor) = rest.split_once('.')?;
    Some(major.parse::<u32>().ok()? * 100 + minor.get(..2)?.parse::<u32>().ok()?)
}

/// A MIDI channel of the file's table: its program and mixer settings.
#[derive(Clone, Copy, Default)]
struct Channel {
    program: u8,
    volume: u8,
    balance: u8,
}

/// Imports a Guitar Pro 5 file from its bytes.
pub fn import(file: &[u8]) -> Result<Import> {
    let version = version(file).ok_or_else(|| gp5_error("no Guitar Pro 3–5 header"))?;
    if !(500..600).contains(&version) {
        return Err(Error::NotGp7(format!(
            "this is a Guitar Pro {}.{:02} file (.gp3/.gp4), which isn't supported yet",
            version / 100,
            version % 100
        )));
    }
    let mut reader = Gp5 {
        data: Reader {
            bytes: file,
            at: 31,
        },
        version,
        ids: IdGen::default(),
        tremolo_picking: 0,
        not_imported: BTreeMap::new(),
        warnings: BTreeMap::new(),
        stored: StoredCounts::default(),
    };
    let score = reader.read_score()?;
    Ok(Import {
        score,
        info: FileInfo {
            gp_version: format!("{}.{:02}", version / 100, version % 100),
            gpif_revision: String::new(),
            stored: reader.stored,
            not_imported: reader.not_imported,
            warnings: reader.warnings,
        },
    })
}

fn gp5_error(message: &str) -> Error {
    Error::Gp5(message.to_string())
}

// ---------------------------------------------------------------------------------------------
// Bytes
// ---------------------------------------------------------------------------------------------

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, count: usize) -> Result<&[u8]> {
        let end = self
            .at
            .checked_add(count)
            .filter(|&end| end <= self.bytes.len());
        let end = end.ok_or_else(|| gp5_error("the file ends too early"))?;
        let slice = &self.bytes[self.at..end];
        self.at = end;
        Ok(slice)
    }

    fn skip(&mut self, count: usize) -> Result<()> {
        self.take(count).map(|_| ())
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn i8(&mut self) -> Result<i8> {
        Ok(self.u8()? as i8)
    }

    fn i16(&mut self) -> Result<i16> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    /// A count that must be between 0 and `max`.
    fn count(&mut self, max: usize, what: &str) -> Result<usize> {
        let value = self.i32()?;
        usize::try_from(value)
            .ok()
            .filter(|&n| n <= max)
            .ok_or_else(|| Error::Gp5(format!("{what} {value} is out of range")))
    }

    fn text(bytes: &[u8]) -> String {
        bytes.iter().map(|&b| windows_1252(b)).collect()
    }

    /// A string with a one-byte length in a field of fixed size.
    fn string_in_field(&mut self, field: usize) -> Result<String> {
        let length = usize::from(self.u8()?).min(field);
        let bytes = self.take(field)?;
        Ok(Self::text(&bytes[..length]))
    }

    /// A 32-bit field size, then a one-byte length and the text.
    fn string_sized(&mut self) -> Result<String> {
        self.skip(4)?;
        let length = usize::from(self.u8()?);
        Ok(Self::text(self.take(length)?))
    }

    /// A 32-bit length (counting the length byte that follows), a length byte, the text.
    fn string_int_byte(&mut self) -> Result<String> {
        let length = self.count(1 << 20, "text length")?.saturating_sub(1);
        self.skip(1)?;
        Ok(Self::text(self.take(length)?))
    }

    /// A 32-bit length, then the text.
    fn string_int(&mut self) -> Result<String> {
        let length = self.count(1 << 20, "text length")?;
        Ok(Self::text(self.take(length)?))
    }
}

/// Guitar Pro 3–5 store text in the Windows code page; this is Windows-1252, which differs
/// from Latin-1 only in 0x80–0x9F.
fn windows_1252(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9F => HIGH[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

// ---------------------------------------------------------------------------------------------
// The score
// ---------------------------------------------------------------------------------------------

struct Gp5<'a> {
    data: Reader<'a>,
    version: u32,
    ids: IdGen,
    /// Slashes of the current beat's tremolo picking, read with its notes' effects.
    tremolo_picking: u8,
    not_imported: BTreeMap<String, usize>,
    warnings: BTreeMap<String, usize>,
    stored: StoredCounts,
}

/// What a track keeps while its bars are read.
struct TrackState {
    drums: bool,
    /// Tuning as stored: highest string first.
    strings: usize,
    clef: Clef,
    /// The last fret per voice and string (stored order), for tied notes.
    last_fret: [[u8; 7]; 2],
    /// The chords the track's beats showed so far; identical ones are kept once.
    chords: Vec<Chord>,
    /// Volume and balance set by mix table changes, in file order.
    volume_changes: Vec<MixPoint>,
    balance_changes: Vec<MixPoint>,
}

/// A mix table change of one parameter: where, the new value (0-16) and how many beats the
/// change takes (0: at once).
struct MixPoint {
    bar: usize,
    position: Rational,
    value: u8,
    beats: u8,
}

/// What a mix table change sets: a tempo, a volume, a balance.
struct MixChange {
    /// The tempo and its name (the text written before the tempo mark).
    tempo: Option<(i32, String)>,
    volume: Option<(u8, u8)>,
    balance: Option<(u8, u8)>,
}

/// The 19 navigation marks in the order the file lists their bars.
enum Direction {
    Target(DirectionTarget),
    Jump(DirectionJump),
}

const DIRECTIONS: [Direction; 19] = {
    use DirectionJump as J;
    use DirectionTarget as T;
    [
        Direction::Target(T::Coda),
        Direction::Target(T::DoubleCoda),
        Direction::Target(T::Segno),
        Direction::Target(T::SegnoSegno),
        Direction::Target(T::Fine),
        Direction::Jump(J::DaCapo),
        Direction::Jump(J::DaCapoAlCoda),
        Direction::Jump(J::DaCapoAlDoubleCoda),
        Direction::Jump(J::DaCapoAlFine),
        Direction::Jump(J::DalSegno),
        Direction::Jump(J::DalSegnoAlCoda),
        Direction::Jump(J::DalSegnoAlDoubleCoda),
        Direction::Jump(J::DalSegnoAlFine),
        Direction::Jump(J::DalSegnoSegno),
        Direction::Jump(J::DalSegnoSegnoAlCoda),
        Direction::Jump(J::DalSegnoSegnoAlDoubleCoda),
        Direction::Jump(J::DalSegnoSegnoAlFine),
        Direction::Jump(J::DaCoda),
        Direction::Jump(J::DaDoubleCoda),
    ]
};

impl Gp5<'_> {
    fn skip(&mut self, what: &str) {
        *self.not_imported.entry(what.to_string()).or_default() += 1;
    }

    fn warn(&mut self, what: &str) {
        *self.warnings.entry(what.to_string()).or_default() += 1;
    }

    fn read_score(&mut self) -> Result<Score> {
        let d = &mut self.data;
        let meta = Meta {
            title: d.string_sized()?,
            subtitle: d.string_sized()?,
            artist: d.string_sized()?,
            album: d.string_sized()?,
            words: d.string_sized()?,
            music: d.string_sized()?,
            copyright: d.string_sized()?,
            tabber: d.string_sized()?,
            instructions: d.string_sized()?,
            notices: {
                let lines = d.count(1_000, "notice line count")?;
                let mut notices = Vec::with_capacity(lines);
                for _ in 0..lines {
                    notices.push(d.string_sized()?);
                }
                notices.join("\n")
            },
        };

        // Lyrics: the track they belong to (1-based), then five lines with their first bar
        // (1-based) and text.
        let lyrics_track = d.i32()?;
        let mut lyric_lines = Vec::new();
        for line in 0..model::MAX_LYRIC_LINES {
            let start_bar = d.i32()?;
            let text = d.string_int()?;
            if !text.trim().is_empty() {
                lyric_lines.push((line, start_bar, text));
            }
        }
        let d = &mut self.data;
        if self.version >= 510 {
            d.skip(19)?; // RSE master effect
        }
        // Page setup: sizes and margins, which header fields show, and their templates.
        d.skip(28)?;
        d.skip(2)?;
        for _ in 0..10 {
            d.string_int_byte()?;
        }

        let tempo_name = d.string_int_byte()?;
        let tempo = d.i32()?;
        if self.version >= 510 {
            d.skip(1)?; // hide tempo
        }
        d.skip(4)?; // key signature of the song (each bar has its own)
        d.skip(1)?; // octave

        // 4 ports × 16 channels: program, volume, balance, chorus, reverb, phaser, tremolo.
        let mut programs = [[Channel::default(); 16]; 4];
        for port in &mut programs {
            for channel in port.iter_mut() {
                channel.program = u8::try_from(d.i32()?).unwrap_or(0);
                // 0–16 in both, 13 and 8 for a new channel.
                channel.volume = d.u8()?;
                channel.balance = d.u8()?;
                d.skip(4 + 2)?;
            }
        }

        // The bar of each navigation mark (1-based, -1 for none).
        let mut direction_bars = Vec::new();
        for direction in &DIRECTIONS {
            let bar = d.i16()?;
            if bar > 0 {
                direction_bars.push((usize::try_from(bar - 1).unwrap(), direction));
            }
        }
        d.skip(4)?;

        let bar_count = d.count(MAX_BARS, "bar count")?;
        let track_count = d.count(MAX_TRACKS, "track count")?;

        let mut score = Score {
            stylesheet: Default::default(),
            mixer: Default::default(),
            automation: Vec::new(),
            meta,
            master_bars: Vec::with_capacity(bar_count),
            sections: Vec::new(),
            tempo_changes: Vec::new(),
            tracks: Vec::with_capacity(track_count),
        };
        for index in 0..bar_count {
            self.read_master_bar(&mut score, index)?;
        }
        self.stored.master_bars = bar_count;
        for (bar, direction) in direction_bars {
            match score.master_bars.get_mut(bar) {
                Some(master_bar) => match direction {
                    Direction::Target(target) => master_bar.targets.push(*target),
                    Direction::Jump(jump) => master_bar.jumps.push(*jump),
                },
                None => self.warn("navigation mark after the last bar (dropped)"),
            }
        }
        if tempo > 0 && bar_count > 0 {
            score
                .tempo_changes
                .push(self.tempo_change(0, Rational::ZERO, tempo, tempo_name));
        }

        let mut states = Vec::with_capacity(track_count);
        for _ in 0..track_count {
            let (track, state) = self.read_track(&programs)?;
            score.tracks.push(track);
            states.push(state);
        }

        for bar_index in 0..bar_count {
            for (track, state) in score.tracks.iter_mut().zip(&mut states) {
                self.data.skip(1)?; // separator
                let bar = self.read_bar(state, bar_index, &mut score.tempo_changes)?;
                track.staves[0].bars.push(bar);
            }
        }
        for (track, state) in score.tracks.iter_mut().zip(states) {
            track.staves[0].chords = state.chords;
            let sound = &track.instrument.gp_sound;
            let lanes = mix_lanes(
                &mut self.ids,
                track.id,
                (sound.mixer_volume, sound.mixer_pan),
                &state.volume_changes,
                &state.balance_changes,
                &score.master_bars,
            );
            score.automation.extend(lanes);
        }
        if !lyric_lines.is_empty() {
            let track = usize::try_from(lyrics_track - 1)
                .ok()
                .and_then(|track| score.tracks.get_mut(track));
            match track {
                Some(track) => {
                    for (line, start_bar, text) in lyric_lines {
                        let start = usize::try_from(start_bar - 1).unwrap_or(0);
                        model::apply_lyrics_text(&mut track.staves[0], line, start, &text);
                    }
                }
                None => self.warn("lyrics of a track that doesn't exist (dropped)"),
            }
        }
        self.stored.bars = bar_count * track_count;
        score.tempo_changes.sort_by_key(|c| (c.bar, c.offset));
        // The song's tempo and a mix table change at its first beat often say the same; the
        // one kept takes the other's name if it has none.
        score.tempo_changes.dedup_by(|a, b| {
            let same = a.bar == b.bar
                && a.offset == b.offset
                && a.quarters_per_minute == b.quarters_per_minute;
            if same && b.text.is_empty() {
                b.text = std::mem::take(&mut a.text);
            }
            same
        });
        Ok(score)
    }

    fn tempo_change(
        &mut self,
        bar: usize,
        offset: Rational,
        tempo: i32,
        name: String,
    ) -> TempoChange {
        let tempo = f64::from(tempo);
        TempoChange {
            id: self.ids.next_id(),
            bar,
            offset,
            quarters_per_minute: tempo,
            beats_per_minute: tempo,
            beat_unit: Rational::new(1, 4),
            ramp_to_next: false,
            text: name.trim().to_string(),
        }
    }

    fn read_master_bar(&mut self, score: &mut Score, index: usize) -> Result<()> {
        let previous = score.master_bars.last();
        let mut time_signature = previous.map_or(
            TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            |p| p.time_signature,
        );
        let mut key_signature = previous.map_or(
            KeySignature {
                accidentals: 0,
                minor: false,
            },
            |p| p.key_signature,
        );
        let d = &mut self.data;
        let flags = d.u8()?;
        if flags & 0x01 != 0 {
            time_signature.numerator = d.u8()?;
        }
        if flags & 0x02 != 0 {
            time_signature.denominator = d.u8()?;
        }
        if time_signature.numerator == 0 || time_signature.denominator == 0 {
            return Err(gp5_error("a bar has an invalid time signature"));
        }
        let repeat_start = flags & 0x04 != 0;
        let repeat_end = if flags & 0x08 != 0 {
            Some(u32::from(d.u8()?))
        } else {
            None
        };
        if flags & 0x20 != 0 {
            let name = d.string_int_byte()?;
            d.skip(4)?; // colour
            score.sections.push(Section {
                id: self.ids.next_id(),
                first_bar: index,
                letter: String::new(),
                name,
                groove: None,
            });
        }
        let d = &mut self.data;
        if flags & 0x40 != 0 {
            key_signature = KeySignature {
                accidentals: d.i8()?,
                minor: d.u8()? == 1,
            };
        }
        if flags & 0x03 != 0 {
            d.skip(4)?; // beam grouping
        }
        let alternate_endings = u32::from(d.u8()?);
        let triplet_feel = match d.u8()? {
            1 => TripletFeel::Triplet8th,
            2 => TripletFeel::Triplet16th,
            _ => TripletFeel::None,
        };
        d.skip(1)?;
        score.master_bars.push(MasterBar {
            id: self.ids.next_id(),
            time_signature,
            key_signature,
            repeat_start,
            repeat_end,
            alternate_endings,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel,
            double_bar: flags & 0x80 != 0,
            free_time: false,
        });
        Ok(())
    }

    fn read_track(&mut self, programs: &[[Channel; 16]; 4]) -> Result<(Track, TrackState)> {
        let d = &mut self.data;
        let flags = d.u8()?;
        let name = d.string_in_field(40)?;
        let strings = d.count(7, "string count")?;
        let mut stored_tuning = Vec::with_capacity(strings);
        for i in 0..7 {
            let pitch = d.i32()?;
            if i < strings {
                stored_tuning.push(u8::try_from(pitch).unwrap_or(0).min(127));
            }
        }
        let port = d.i32()? - 1;
        let channel = d.i32()? - 1;
        d.skip(4)?; // effects channel
        d.skip(4)?; // fret count
        let capo = d.i32()?;
        let color = d.take(4)?;
        let color = [color[0], color[1], color[2]];
        // Which notation the track shows (issue #141): 0x01 tab, 0x02 standard notation.
        let staff_flags = d.u8()?;
        d.skip(1 + 1)?;
        d.skip(1)?; // MIDI bank
        d.skip(1)?;
        let clef_mode = d.i32()?;
        d.skip(4 + 4 + 10 + 1 + 1)?;
        d.skip(16)?; // RSE instrument, sound bank and effect numbers
        // The effect preset, e.g. "British Vintage - Screamer Overdrive" in "Amp Tones".
        // Guitar Pro 5 has no pickup selector.
        let mut gp_sound = GpSound::default();
        if self.version >= 510 {
            d.skip(4)?; // RSE equalizer
            gp_sound.name = d.string_int_byte()?;
            gp_sound.category = d.string_int_byte()?;
        }

        let drums = flags & 0x01 != 0;
        let channel = usize::try_from(port)
            .ok()
            .zip(usize::try_from(channel).ok())
            .and_then(|(port, channel)| programs.get(port)?.get(channel).copied());
        let program = channel.map_or(0, |c| c.program);
        gp_sound.mixer_volume = channel.map(|c| f32::from(c.volume.min(16)) / 16.0);
        gp_sound.mixer_pan = channel.map(|c| ((f32::from(c.balance) - 8.0) / 8.0).clamp(-1.0, 1.0));
        let lowest = stored_tuning.last().copied().unwrap_or(64);
        let clef = if drums {
            Clef::Neutral
        } else if clef_mode == 12 || lowest < 35 {
            // Guitar Pro 3–5 show a bass clef when a string is below B1.
            Clef::Bass
        } else {
            Clef::Treble
        };
        let kind = if drums {
            InstrumentKind::Drums
        } else if strings > 0 {
            InstrumentKind::Fretted
        } else {
            InstrumentKind::Pitched
        };
        let track = Track {
            drum_lanes: None,
            notation: Notation {
                // Neither: standard notation, which every track can show.
                standard: staff_flags & 0x02 != 0 || staff_flags & 0x01 == 0,
                tab: staff_flags & 0x01 != 0,
            },
            id: self.ids.next_id(),
            name: name.clone(),
            short_name: String::new(),
            color,
            instrument: Instrument {
                kind,
                gp_type: if drums {
                    "drumKit".into()
                } else {
                    String::new()
                },
                midi_program: program,
                drum_pieces: if drums {
                    default_drum_kit()
                } else {
                    Vec::new()
                },
                pickup: None,
                gp_sound,
            },
            staves: vec![Staff {
                id: self.ids.next_id(),
                // The model wants the lowest string first.
                tuning: if drums {
                    Vec::new()
                } else {
                    stored_tuning.iter().rev().copied().collect()
                },
                capo_fret: u8::try_from(capo).unwrap_or(0),
                bars: Vec::new(),
                regions: Vec::new(),
                chords: Vec::new(),
            }],
        };
        let state = TrackState {
            drums,
            strings,
            clef,
            last_fret: [[0; 7]; 2],
            chords: Vec::new(),
            volume_changes: Vec::new(),
            balance_changes: Vec::new(),
        };
        Ok((track, state))
    }

    fn read_bar(
        &mut self,
        state: &mut TrackState,
        bar_index: usize,
        tempo_changes: &mut Vec<TempoChange>,
    ) -> Result<Bar> {
        let mut voices = Vec::new();
        for slot in 0..2u8 {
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
            // An empty voice is stored as a single empty beat.
            if !empty {
                voices.push(Voice { slot, beats });
            }
        }
        Ok(Bar {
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
            (normal != 0).then_some(Tuplet {
                actual: actual as u8,
                normal,
            })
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
        if flags & 0x04 != 0 {
            self.data.string_sized()?;
            self.skip("Beat/Text");
        }
        let mut stroke = None;
        let mut marks = BeatMarks::default();
        if flags & 0x08 != 0 {
            (stroke, marks) = self.read_beat_effects()?;
        }
        self.tremolo_picking = 0;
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
            if let Some(read) = read {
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
        let flags2 = self.data.i16()?;
        if flags2 & 0x800 != 0 {
            self.data.skip(1)?; // break secondary beams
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
            marks: BeatMarks::default(),
            chord: None,
            lyrics: Vec::new(),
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
                ..marks
            },
            chord,
            lyrics: Vec::new(),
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
        let d = &mut self.data;
        d.skip(17)?;
        let name = d.string_in_field(21)?;
        d.skip(4)?;
        let first_fret = d.i32()?;
        let mut stored = [0i32; 7];
        for fret in &mut stored {
            *fret = d.i32()?;
        }
        let barre_count = usize::from(d.u8()?);
        let mut barre_frets = [0u8; 5];
        for fret in &mut barre_frets {
            *fret = d.u8()?;
        }
        d.skip(5 + 5)?; // where the bars start and end
        d.skip(7 + 1)?; // omitted notes
        let mut fingers = [0i8; 7];
        for finger in &mut fingers {
            *finger = d.i8()?;
        }
        d.skip(1)?; // show fingering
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
        let flags2 = d.u8()?;
        let mut marks = BeatMarks::default();
        if flags & 0x10 != 0 {
            // The fade is stored as its own flag; its direction comes with the slap byte.
            marks.fade = Some(Fade::In);
        }
        if flags & 0x02 != 0 {
            self.skip("Beat/Vibrato");
        }
        if flags2 & 0x01 != 0 {
            self.skip("Beat/Rasgueado");
        }
        if flags & 0x20 != 0 {
            marks.slap = match self.data.u8()? {
                1 => Some(Slap::Tap),
                2 => Some(Slap::Slap),
                3 => Some(Slap::Pop),
                _ => None,
            };
        }
        if flags2 & 0x04 != 0 {
            marks.whammy = Some(self.read_bend_points()?);
        }
        let mut stroke = None;
        let d = &mut self.data;
        if flags & 0x40 != 0 {
            let up = d.u8()?;
            let down = d.u8()?;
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
        Ok((stroke, marks))
    }

    /// Reads a mix table change: the tempo, volume and balance it sets (with the beats the
    /// change takes). The other settings are not imported.
    fn read_mix_table(&mut self) -> Result<MixChange> {
        let d = &mut self.data;
        let instrument = d.i8()?;
        d.skip(16)?; // RSE sound bank
        let mut changes = [0i8; 6]; // volume, balance, chorus, reverb, phaser, tremolo
        for change in &mut changes {
            *change = d.i8()?;
        }
        let tempo_name = d.string_int_byte()?;
        let tempo = d.i32()?;
        let mut beats = [0u8; 6];
        for (k, &change) in changes.iter().enumerate() {
            if change >= 0 {
                beats[k] = d.u8()?; // how many beats the change takes
            }
        }
        if tempo >= 0 {
            d.skip(1)?;
            if self.version >= 510 {
                d.skip(1)?; // hide tempo
            }
        }
        d.skip(1)?; // which changes apply to all tracks
        d.skip(1)?; // wah pedal
        if self.version >= 510 {
            d.string_int_byte()?; // RSE effect name
            d.string_int_byte()?; // RSE effect category
        }
        // A new instrument is a sound change (S8, #230); chorus, reverb, phaser and tremolo
        // are effect sends Taktloft's mixer doesn't have.
        if instrument >= 0 {
            self.skip("Beat/MixTableChange instrument (sound changes)");
        }
        if changes[2..].iter().any(|&c| c >= 0) {
            self.skip("Beat/MixTableChange effects (chorus, reverb, phaser, tremolo)");
        }
        let setting = |k: usize| (changes[k] >= 0).then(|| (changes[k] as u8, beats[k]));
        Ok(MixChange {
            tempo: (tempo > 0).then_some((tempo, tempo_name)),
            volume: setting(0),
            balance: setting(1),
        })
    }

    fn read_note(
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
        if flags & 0x01 != 0 {
            d.skip(8)?; // duration percent
        }
        d.skip(1)?; // accidental spelling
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
            let midi = gs_drum(u8::try_from(fret).unwrap_or(0));
            NotePitch::Drum {
                piece: drum_piece(midi),
            }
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
                NotePitch::Drum { .. } => NotePitch::Drum {
                    piece: drum_piece(gs_drum(u8::try_from(fret).unwrap_or(0))),
                },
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

    /// Reads a note's effects; returns its grace note (fret, kind, effects), if it has one.
    fn read_note_effects(
        &mut self,
        effects: &mut NoteEffects,
    ) -> Result<Option<(i8, Grace, NoteEffects)>> {
        let d = &mut self.data;
        let flags = d.u8()?;
        let flags2 = d.u8()?;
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
            let grace_flags = d.u8()?;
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
            effects.slide_flags = self.data.u8()? & 0x3F;
        }
        if flags2 & 0x10 != 0 {
            let d = &mut self.data;
            let kind = d.u8()?;
            let (name, fret) = match kind {
                1 => ("Natural", 0.0),
                2 => {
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
    fn read_bend_points(&mut self) -> Result<Bend> {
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

struct ReadNote {
    note: Note,
    dynamic: Option<Dynamic>,
    grace: Option<(Note, Grace)>,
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

/// Guitar Pro 5 also offers some Roland GS drum sounds outside General MIDI's 35–81; this maps
/// them to the nearest General MIDI sound (as alphaTab does).
fn gs_drum(midi: u8) -> u8 {
    match midi {
        27 => 42,
        28 => 60,
        32 => 31,
        other => other,
    }
}

/// Guitar Pro 7's default drum kit ([`model::drums::gm_kit`]) with a last piece for sounds the
/// kit doesn't know, on the snare line.
fn default_drum_kit() -> Vec<DrumPiece> {
    let mut kit = model::drums::gm_kit();
    kit.push(DrumPiece {
        name: "Other".to_string(),
        staff_line: 3,
        midi_note: 38,
    });
    kit
}

/// The piece of [`default_drum_kit`] that plays `midi`.
fn drum_piece(midi: u8) -> u16 {
    let index = model::drums::gm_piece_for(midi).unwrap_or(model::drums::gm_kit().len());
    index as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version() {
        let mut file = vec![24u8];
        file.extend_from_slice(b"FICHIER GUITAR PRO v5.10");
        file.resize(31, 0);
        assert_eq!(version(&file), Some(510));
        file[21] = b'4'; // "v4.10"
        assert_eq!(version(&file), Some(410));
        assert_eq!(version(b"PK\x03\x04"), None);
    }

    #[test]
    fn older_versions_are_refused() {
        let mut file = vec![24u8];
        file.extend_from_slice(b"FICHIER GUITAR PRO v4.06");
        file.resize(64, 0);
        let err = import(&file).unwrap_err();
        assert!(err.to_string().contains("Guitar Pro 4.06"), "{err}");
    }

    #[test]
    fn truncated_files_fail_cleanly() {
        let mut file = vec![24u8];
        file.extend_from_slice(b"FICHIER GUITAR PRO v5.00");
        file.resize(40, 0);
        assert!(
            import(&file)
                .unwrap_err()
                .to_string()
                .contains("ends too early")
        );
    }

    #[test]
    fn drum_kit_lookup() {
        let kit = default_drum_kit();
        assert_eq!(kit[usize::from(drum_piece(38))].name, "Snare (hit)");
        assert_eq!(kit[usize::from(drum_piece(gs_drum(27)))].midi_note, 42);
        assert_eq!(kit[usize::from(drum_piece(100))].name, "Other");
        // Key 51 is the ride's middle, not its edge (the kit tells them apart).
        assert_eq!(kit[usize::from(drum_piece(51))].name, "Ride (middle)");
    }
}

/// The volume and balance lanes of a track from its mix table changes (ADR 0008): the
/// volume in dB relative to the track's start volume, the pan itself. A change that takes
/// beats is a straight ramp from the value held until then, over that many quarter notes.
fn mix_lanes(
    ids: &mut IdGen,
    track: model::Id,
    start: (Option<f32>, Option<f32>),
    volume: &[MixPoint],
    balance: &[MixPoint],
    master_bars: &[model::MasterBar],
) -> Vec<model::AutomationLane> {
    use model::{AutomationTarget, CurveShape};
    let start_db = start.0.map_or(0.0, model::db_from_gp_fader);
    let to_volume = |v: u8| {
        (model::db_from_gp_fader(f32::from(v.min(16)) / 16.0) - start_db)
            .clamp(model::VOLUME_MIN_DB, model::VOLUME_MAX_DB)
    };
    let to_pan = |v: u8| ((f32::from(v.min(16)) - 8.0) / 8.0).clamp(-1.0, 1.0);
    let mut lanes = Vec::new();
    for (target, start_value, points, convert) in [
        (
            AutomationTarget::TrackVolume(track),
            0.0,
            volume,
            &to_volume as &dyn Fn(u8) -> f32,
        ),
        (
            AutomationTarget::TrackPan(track),
            start.1.unwrap_or(0.0),
            balance,
            &to_pan,
        ),
    ] {
        let mut changes = Vec::new();
        let mut held = start_value;
        for point in points {
            let (bar, offset) = locate(master_bars, point.bar, point.position);
            let value = convert(point.value);
            if point.beats > 0 {
                changes.push(crate::automation::Change {
                    bar,
                    offset,
                    value: held,
                    shape: CurveShape::Linear,
                });
                let (bar, offset) = locate(
                    master_bars,
                    point.bar,
                    point.position + Rational::new(i64::from(point.beats), 4),
                );
                changes.push(crate::automation::Change {
                    bar,
                    offset,
                    value,
                    shape: CurveShape::Step,
                });
            } else {
                changes.push(crate::automation::Change {
                    bar,
                    offset,
                    value,
                    shape: CurveShape::Step,
                });
            }
            held = value;
        }
        lanes.extend(crate::automation::lane(
            ids,
            target,
            (start_value, CurveShape::Step),
            changes,
            master_bars.len(),
        ));
    }
    lanes
}

/// The bar and offset `position` whole notes after the start of master bar `bar`, carrying
/// over into the following bars; behind the last bar the bar index is `master_bars.len()`.
fn locate(
    master_bars: &[model::MasterBar],
    mut bar: usize,
    mut position: Rational,
) -> (usize, Rational) {
    while let Some(master) = master_bars.get(bar) {
        let length = master.time_signature.bar_length();
        if position < length {
            break;
        }
        position = position - length;
        bar += 1;
    }
    (bar, position)
}

#[cfg(test)]
mod locate_tests {
    use super::*;

    fn bars(n: usize) -> Vec<model::MasterBar> {
        (0..n)
            .map(|i| model::MasterBar {
                id: model::Id {
                    origin: 0,
                    counter: i as u32,
                },
                time_signature: TimeSignature {
                    numerator: 4,
                    denominator: 4,
                },
                key_signature: model::KeySignature::default(),
                repeat_start: false,
                repeat_end: None,
                alternate_endings: 0,
                targets: Vec::new(),
                jumps: Vec::new(),
                triplet_feel: TripletFeel::None,
                double_bar: false,
                free_time: false,
            })
            .collect()
    }

    #[test]
    fn mix_table_changes_become_relative_volume_and_pan_lanes() {
        let mut ids = IdGen::default();
        let bars = bars(3);
        let track = model::Id {
            origin: 0,
            counter: 77,
        };
        let point = |bar, value, beats| MixPoint {
            bar,
            position: Rational::new(1, 2),
            value,
            beats,
        };
        // The channel starts at volume 13 of 16 and centred. The volume drops to 6 of 16
        // at once in bar 0; in bar 1 it rises back over 4 beats (one bar). The pan swings
        // right in bar 2.
        let lanes = mix_lanes(
            &mut ids,
            track,
            (Some(13.0 / 16.0), Some(0.0)),
            &[point(0, 6, 0), point(1, 13, 4)],
            &[point(2, 16, 0)],
            &bars,
        );
        assert_eq!(lanes.len(), 2);
        let volume: Vec<_> = lanes[0]
            .points
            .iter()
            .map(|p| (p.bar, p.offset, p.value.round() as i32, p.shape))
            .collect();
        use model::CurveShape::{Linear, Step};
        let half = Rational::new(1, 2);
        assert_eq!(
            volume,
            [
                (0, Rational::ZERO, 0, Step),
                (0, half, -13, Step),
                // From the held value, linear over a whole bar, to the start value again.
                (1, half, -13, Linear),
                (2, half, 0, Step),
            ]
        );
        assert_eq!(lanes[1].target, model::AutomationTarget::TrackPan(track));
        let pan: Vec<_> = lanes[1].points.iter().map(|p| (p.bar, p.value)).collect();
        assert_eq!(pan, [(0, 0.0), (2, 1.0)]);
    }

    #[test]
    fn positions_carry_over_into_the_next_bars() {
        let bars = bars(3);
        assert_eq!(
            locate(&bars, 0, Rational::new(1, 2)),
            (0, Rational::new(1, 2))
        );
        assert_eq!(
            locate(&bars, 0, Rational::new(5, 4)),
            (1, Rational::new(1, 4))
        );
        assert_eq!(locate(&bars, 1, Rational::new(2, 1)), (3, Rational::ZERO));
    }
}

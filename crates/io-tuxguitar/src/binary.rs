// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The binary formats of TuxGuitar 1: big-endian numbers, UTF-16 texts, and flag bytes that say
//! which fields follow. Fields that repeat (duration, velocity, time signature, …) are stored
//! only when they change.

use crate::song::{
    Beat, Channel, Chord, Clef, DEFAULT_VELOCITY, Duration, Effects, Feel, GraceNote, HarmonicKind,
    Header, Measure, Note, PERCUSSION_BANK, Song, Tempo, Track, Transition, Voice,
};
use crate::{Error, Result, damaged};

const SIGNATURE: &str = "TuxGuitar File Format - ";

/// The version of a binary TuxGuitar file, e.g. "1.5".
pub(crate) fn version(file: &[u8]) -> Option<String> {
    let text = Reader { rest: file }.short_text().ok()?;
    Some(text.strip_prefix(SIGNATURE)?.trim().to_string())
}

pub(crate) fn read(file: &[u8], version: &str) -> Result<Song> {
    let minor = match version {
        "1.0" => 0,
        "1.1" => 1,
        "1.2" => 2,
        "1.3" => 3,
        // Written by TuxGuitar 1.5; laid out like 1.3.
        "1.5" => 5,
        other => return Err(Error::Version(other.to_string())),
    };
    let mut reader = Reader { rest: file };
    reader.short_text()?;
    Binary { reader, minor }.song()
}

/// What is left to read.
struct Reader<'a> {
    rest: &'a [u8],
}

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (taken, rest) = self
            .rest
            .split_first_chunk()
            .ok_or_else(|| damaged("the file ends too early"))?;
        self.rest = rest;
        Ok(*taken)
    }

    fn u8(&mut self) -> Result<u8> {
        self.take::<1>().map(|[byte]| byte)
    }

    /// An unsigned byte as a number.
    fn byte(&mut self) -> Result<i32> {
        self.u8().map(i32::from)
    }

    fn signed(&mut self) -> Result<i32> {
        self.take().map(|b| i32::from(i8::from_be_bytes(b)))
    }

    fn short(&mut self) -> Result<i32> {
        self.take().map(|b| i32::from(i16::from_be_bytes(b)))
    }

    fn text(&mut self, length: usize) -> Result<String> {
        let mut units = Vec::new();
        for _ in 0..length {
            units.push(u16::from_be_bytes(self.take()?));
        }
        Ok(String::from_utf16_lossy(&units))
    }

    fn short_text(&mut self) -> Result<String> {
        let length = self.u8()?;
        self.text(usize::from(length))
    }

    fn long_text(&mut self) -> Result<String> {
        let length = i32::from_be_bytes(self.take()?);
        let length = usize::try_from(length).map_err(|_| damaged("a text of negative length"))?;
        self.text(length)
    }

    /// Whether one of chorus, reverb, phaser and tremolo is on.
    fn channel_effects(&mut self) -> Result<bool> {
        Ok(self.take::<4>()? != [0; 4])
    }

    fn color(&mut self) -> Result<[u8; 3]> {
        self.take()
    }

    fn points(&mut self, value_offset: i32) -> Result<Vec<(i32, i32)>> {
        let count = self.signed()?;
        (0..count)
            .map(|_| Ok((self.signed()?, self.signed()? + value_offset)))
            .collect()
    }
}

/// What a voice keeps from beat to beat within a bar.
#[derive(Clone, Copy)]
struct Kept {
    flags: u8,
    duration: Duration,
    velocity: i32,
}

struct Binary<'a> {
    reader: Reader<'a>,
    /// The version's second number.
    minor: u8,
}

impl Binary<'_> {
    fn song(mut self) -> Result<Song> {
        let r = &mut self.reader;
        let mut song = Song {
            name: r.short_text()?,
            artist: r.short_text()?,
            album: r.short_text()?,
            author: r.short_text()?,
            ..Song::default()
        };
        if self.minor >= 2 {
            song.date = r.short_text()?;
            song.copyright = r.short_text()?;
            song.writer = r.short_text()?;
            song.transcriber = r.short_text()?;
            song.comments = r.long_text()?;
        }
        if self.minor >= 3 {
            for _ in 0..r.signed()? {
                let channel = self.channel()?;
                song.channels.push(channel);
            }
        }
        let mut last = Header::default();
        for _ in 0..self.reader.short()? {
            last = self.header(&last)?;
            song.headers.push(last.clone());
        }
        for _ in 0..self.reader.signed()? {
            let track = self.track(&mut song.channels, song.headers.len())?;
            song.tracks.push(track);
        }
        Ok(song)
    }

    fn channel(&mut self) -> Result<Channel> {
        let r = &mut self.reader;
        let channel = Channel {
            id: r.short()?,
            bank: r.byte()?,
            program: r.byte()?,
            volume: r.byte()?,
            balance: r.byte()?,
            effects: r.channel_effects()?,
        };
        r.short_text()?; // the name
        for _ in 0..r.short()? {
            r.short_text()?;
            r.long_text()?;
        }
        Ok(channel)
    }

    /// Before version 1.3 every track had its channel inline; its number says whether it is the
    /// percussion channel.
    fn inline_channel(&mut self, channels: &mut Vec<Channel>) -> Result<i32> {
        let r = &mut self.reader;
        let number = r.byte()?;
        r.u8()?; // the channel for its effects
        let id = i32::try_from(channels.len()).unwrap_or(i32::MAX);
        channels.push(Channel {
            id,
            bank: if number == 9 { PERCUSSION_BANK } else { 0 },
            program: r.signed()?,
            volume: r.signed()?,
            balance: r.signed()?,
            effects: r.channel_effects()?,
        });
        Ok(id)
    }

    fn header(&mut self, last: &Header) -> Result<Header> {
        let r = &mut self.reader;
        let flags = r.u8()?;
        let mut header = Header {
            repeat_open: flags & 0x04 != 0,
            repeat_close: 0,
            endings: 0,
            marker: None,
            ..last.clone()
        };
        if flags & 0x01 != 0 {
            header.numerator = r.signed()?;
            header.denominator = r.duration()?.value;
        }
        if flags & 0x02 != 0 {
            header.tempo = Tempo {
                value: r.short()?,
                ..Tempo::default()
            };
        }
        if flags & 0x08 != 0 {
            header.repeat_close = r.short()?;
        }
        if flags & 0x10 != 0 {
            header.endings = u32::from(r.u8()?);
        }
        if flags & 0x20 != 0 {
            header.marker = Some(r.short_text()?);
            r.color()?;
        }
        if flags & 0x40 != 0 {
            header.feel = match r.signed()? {
                2 => Feel::Eighth,
                3 => Feel::Sixteenth,
                _ => Feel::None,
            };
        }
        Ok(header)
    }

    fn track(&mut self, channels: &mut Vec<Channel>, bars: usize) -> Result<Track> {
        let flags = self.reader.u8()?;
        let mut track = Track {
            name: self.reader.short_text()?,
            ..Track::default()
        };
        // Bits for solo, mute and lyrics; version 1.0 has solo and mute in a byte of their own.
        let (sound, has_lyrics) = if self.minor == 0 {
            (self.reader.u8()?, flags & 0x01 != 0)
        } else {
            (flags, flags & 0x04 != 0)
        };
        track.solo = sound & 0x01 != 0;
        track.mute = sound & 0x02 != 0;
        track.channel = if self.minor >= 3 {
            self.reader.short()?
        } else {
            self.inline_channel(channels)?
        };
        let (mut clef, mut key) = (Clef::Treble, 0);
        for _ in 0..bars {
            let flags = self.reader.u8()?;
            let beats = self.beats()?;
            if flags & 0x01 != 0 {
                clef = match self.reader.signed()? {
                    2 => Clef::Bass,
                    3 => Clef::Tenor,
                    4 => Clef::Alto,
                    _ => Clef::Treble,
                };
            }
            if flags & 0x02 != 0 {
                key = self.reader.signed()?;
            }
            track.measures.push(Measure { clef, key, beats });
        }
        let r = &mut self.reader;
        for _ in 0..r.signed()? {
            track.strings.push(r.signed()?);
        }
        track.offset = r.signed()? - 24;
        track.color = r.color()?;
        if has_lyrics {
            track.lyrics = Some((r.short()?, r.long_text()?));
        }
        Ok(track)
    }

    fn beats(&mut self) -> Result<Vec<Beat>> {
        let mut kept = [Kept {
            flags: 0,
            duration: Duration::default(),
            velocity: DEFAULT_VELOCITY,
        }; 2];
        let mut beats = Vec::new();
        loop {
            let flags = self.reader.u8()?;
            beats.push(if self.minor == 0 {
                self.first_beat(flags, &mut kept)?
            } else {
                self.beat(flags, &mut kept)?
            });
            if flags & 0x01 == 0 {
                return Ok(beats);
            }
        }
    }

    /// A beat of version 1.0, which had one voice.
    fn first_beat(&mut self, flags: u8, kept: &mut [Kept; 2]) -> Result<Beat> {
        let [voice, _] = kept;
        if flags & 0x02 != 0 {
            voice.duration = self.reader.duration()?;
        }
        let notes = if flags & 0x04 != 0 {
            self.notes(voice)?
        } else {
            Vec::new()
        };
        let duration = voice.duration;
        self.beat_marks(
            Beat {
                voices: vec![Some(Voice { duration, notes })],
                ..Beat::default()
            },
            flags & 0x08 != 0,
            flags & 0x10 != 0,
        )
    }

    fn beat(&mut self, flags: u8, kept: &mut [Kept; 2]) -> Result<Beat> {
        let mut beat = Beat::default();
        for (voice, shift) in kept.iter_mut().zip([0, 2]) {
            if flags & (0x10 << shift) == 0 {
                beat.voices.push(None);
                continue;
            }
            if flags & (0x20 << shift) != 0 {
                voice.flags = self.reader.u8()?;
            }
            // The flags stay for the beats after this one, "a duration follows" included.
            if voice.flags & 0x02 != 0 {
                voice.duration = self.reader.duration()?;
            }
            let notes = if voice.flags & 0x01 != 0 {
                self.notes(voice)?
            } else {
                Vec::new()
            };
            beat.voices.push(Some(Voice {
                duration: voice.duration,
                notes,
            }));
        }
        if flags & 0x02 != 0 {
            let direction = self.reader.signed()?;
            let value = self.reader.signed()?;
            beat.stroke = (direction != 0).then_some((direction > 0, value));
        }
        self.beat_marks(beat, flags & 0x04 != 0, flags & 0x08 != 0)
    }

    fn beat_marks(&mut self, mut beat: Beat, chord: bool, text: bool) -> Result<Beat> {
        let r = &mut self.reader;
        if chord {
            let strings = r.signed()?;
            beat.chord = Some(Chord {
                name: r.short_text()?,
                first_fret: r.signed()?,
                frets: (0..strings).map(|_| r.signed()).collect::<Result<_>>()?,
            });
        }
        if text {
            beat.text = r.short_text()?;
        }
        Ok(beat)
    }

    fn notes(&mut self, kept: &mut Kept) -> Result<Vec<Note>> {
        let mut notes = Vec::new();
        loop {
            let r = &mut self.reader;
            let flags = r.u8()?;
            let mut note = Note {
                fret: r.signed()?,
                string: r.signed()?,
                tied: flags & 0x02 != 0,
                ..Note::default()
            };
            if flags & 0x08 != 0 {
                kept.velocity = r.signed()?;
            }
            note.velocity = kept.velocity;
            if flags & 0x04 != 0 {
                note.effects = r.effects()?;
            }
            notes.push(note);
            if flags & 0x01 == 0 {
                return Ok(notes);
            }
        }
    }
}

impl Reader<'_> {
    fn duration(&mut self) -> Result<Duration> {
        let flags = self.u8()?;
        let dots = if flags & 0x02 != 0 { 2 } else { flags & 0x01 };
        Ok(Duration {
            dots,
            value: self.signed()?,
            division: if flags & 0x04 != 0 {
                (self.signed()?, self.signed()?)
            } else {
                (1, 1)
            },
        })
    }

    fn effects(&mut self) -> Result<Effects> {
        let [high, middle, low] = self.take()?;
        let flags = u32::from_be_bytes([0, high, middle, low]);
        let has = |bit: u32| flags & bit != 0;
        let mut effects = Effects {
            vibrato: has(0x40),
            dead: has(0x80),
            slide: has(0x100),
            hammer: has(0x200),
            ghost: has(0x400),
            accent: has(0x800),
            heavy_accent: has(0x1000),
            palm_mute: has(0x2000),
            staccato: has(0x4000),
            tapping: has(0x8000),
            slapping: has(0x1_0000),
            popping: has(0x2_0000),
            fade_in: has(0x4_0000),
            let_ring: has(0x8_0000),
            ..Effects::default()
        };
        if has(0x01) {
            effects.bend = Some(self.points(0)?);
        }
        if has(0x02) {
            effects.tremolo_bar = Some(self.points(-12)?);
        }
        if has(0x04) {
            effects.harmonic = self.harmonic()?;
        }
        if has(0x08) {
            effects.grace = Some(self.grace()?);
        }
        if has(0x10) {
            effects.trill = Some(self.signed()?);
            self.u8()?; // how fast
        }
        if has(0x20) {
            effects.tremolo_picking = Some(self.signed()?);
        }
        Ok(effects)
    }

    fn harmonic(&mut self) -> Result<Option<(HarmonicKind, i32)>> {
        let kind = match self.signed()? {
            1 => return Ok(Some((HarmonicKind::Natural, 0))),
            2 => Some(HarmonicKind::Artificial),
            3 => Some(HarmonicKind::Tapped),
            4 => Some(HarmonicKind::Pinch),
            5 => Some(HarmonicKind::Semi),
            _ => None,
        };
        let data = self.signed()?;
        Ok(kind.map(|kind| (kind, data)))
    }

    fn grace(&mut self) -> Result<GraceNote> {
        let flags = self.u8()?;
        let fret = self.signed()?;
        let duration = match self.signed()? {
            2 => 32,
            3 => 16,
            _ => 64,
        };
        self.u8()?; // its velocity
        Ok(GraceNote {
            fret,
            duration,
            transition: match self.signed()? {
                1 => Transition::Slide,
                2 => Transition::Bend,
                3 => Transition::Hammer,
                _ => Transition::None,
            },
            on_beat: flags & 0x02 != 0,
            dead: flags & 0x01 != 0,
        })
    }
}

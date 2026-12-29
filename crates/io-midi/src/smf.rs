// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bytes of a Standard MIDI File: chunks of events with their times, read and written.
//! Nothing here knows about scores.

use crate::{Error, Result, damaged};

/// The meta events we use, by their type byte.
pub(crate) mod meta {
    pub const COPYRIGHT: u8 = 0x02;
    pub const NAME: u8 = 0x03;
    pub const INSTRUMENT: u8 = 0x04;
    pub const LYRIC: u8 = 0x05;
    pub const MARKER: u8 = 0x06;
    pub const PORT: u8 = 0x21;
    pub const END: u8 = 0x2F;
    pub const TEMPO: u8 = 0x51;
    pub const TIME_SIGNATURE: u8 = 0x58;
    pub const KEY_SIGNATURE: u8 = 0x59;
}

/// The controllers we use.
pub(crate) mod control {
    pub const BANK: u8 = 0;
    pub const DATA_ENTRY: u8 = 6;
    pub const VOLUME: u8 = 7;
    pub const PAN: u8 = 10;
    pub const EXPRESSION: u8 = 11;
    pub const DATA_ENTRY_LOW: u8 = 38;
    pub const PEDAL: u8 = 64;
    pub const RPN_LOW: u8 = 100;
    pub const RPN_HIGH: u8 = 101;
}

/// The channel of the drums, counted from 0.
pub(crate) const DRUM_CHANNEL: u8 = 9;
/// The pitch wheel in the middle.
pub(crate) const BEND_CENTER: u16 = 0x2000;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    On {
        channel: u8,
        key: u8,
        velocity: u8,
    },
    Off {
        channel: u8,
        key: u8,
    },
    Control {
        channel: u8,
        controller: u8,
        value: u8,
    },
    Program {
        channel: u8,
        program: u8,
    },
    Bend {
        channel: u8,
        value: u16,
    },
    Meta {
        kind: u8,
        data: Vec<u8>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Event {
    /// Ticks from the start of the song.
    pub at: u64,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct File {
    /// 0: one track with all channels, 1: tracks that sound together.
    pub format: u16,
    /// Ticks in a quarter note.
    pub division: u16,
    pub tracks: Vec<Vec<Event>>,
}

const HEADER: &[u8] = b"MThd";
const TRACK: &[u8] = b"MTrk";

pub(crate) fn is_smf(file: &[u8]) -> bool {
    file.starts_with(HEADER)
}

/// The bytes that are left.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let (taken, rest) = self
            .0
            .split_at_checked(count)
            .ok_or_else(|| damaged("it ends too early"))?;
        self.0 = rest;
        Ok(taken)
    }

    fn byte(&mut self) -> Result<u8> {
        let (&byte, rest) = self
            .0
            .split_first()
            .ok_or_else(|| damaged("it ends too early"))?;
        self.0 = rest;
        Ok(byte)
    }

    /// A big-endian number of `count` bytes.
    fn number(&mut self, count: usize) -> Result<u32> {
        let bytes = self.take(count)?;
        Ok(bytes.iter().fold(0, |n, &b| n << 8 | u32::from(b)))
    }

    /// A number of 7 bits per byte, at most four of them.
    fn variable(&mut self) -> Result<u32> {
        let mut number = 0;
        for _ in 0..4 {
            let byte = self.byte()?;
            number = number << 7 | u32::from(byte & 0x7F);
            if byte < 0x80 {
                return Ok(number);
            }
        }
        Err(damaged("a number is too long"))
    }

    /// A data byte of a channel message.
    fn data(&mut self) -> Result<u8> {
        let byte = self.byte()?;
        if byte < 0x80 {
            Ok(byte)
        } else {
            Err(damaged("a message is cut off"))
        }
    }
}

pub(crate) fn read(file: &[u8]) -> Result<File> {
    let mut bytes = Bytes(file);
    if bytes.take(4).ok() != Some(HEADER) {
        return Err(Error::NotMidi);
    }
    let length = bytes.number(4)? as usize;
    let mut header = Bytes(bytes.take(length)?);
    let format = header.number(2)? as u16;
    let count = header.number(2)?;
    let division = header.number(2)? as u16;
    if format > 1 {
        return Err(Error::Format(format));
    }
    let division = match division {
        0 => return Err(damaged("its quarter notes have no length")),
        // Frames per second (as a negative number) and ticks per frame: the quarter notes of
        // the usual 120 beats a minute, which is the tempo the file then has.
        d if d >= 0x8000 => {
            let frames = u16::from(((d >> 8) as u8 as i8).unsigned_abs());
            (frames * (d & 0xFF) / 2).max(1)
        }
        d => d,
    };
    let mut tracks = Vec::new();
    while (tracks.len() as u32) < count {
        let kind = bytes.take(4)?;
        let length = bytes.number(4)? as usize;
        let chunk = bytes.take(length)?;
        if kind == TRACK {
            tracks.push(events(chunk)?);
        }
    }
    Ok(File {
        format,
        division,
        tracks,
    })
}

fn events(chunk: &[u8]) -> Result<Vec<Event>> {
    let mut bytes = Bytes(chunk);
    let mut events = Vec::new();
    let mut at = 0u64;
    let mut running = 0u8;
    while !bytes.0.is_empty() {
        at += u64::from(bytes.variable()?);
        let status = match bytes.0.first() {
            Some(&byte) if byte >= 0x80 => {
                bytes.byte()?;
                byte
            }
            _ if running != 0 => running,
            _ => return Err(damaged("a message has no kind")),
        };
        let channel = status & 0x0F;
        if status < 0xF0 {
            running = status;
        }
        let kind = match status >> 4 {
            0x8 => {
                let key = bytes.data()?;
                bytes.data()?;
                Kind::Off { channel, key }
            }
            0x9 => {
                let (key, velocity) = (bytes.data()?, bytes.data()?);
                if velocity == 0 {
                    Kind::Off { channel, key }
                } else {
                    Kind::On {
                        channel,
                        key,
                        velocity,
                    }
                }
            }
            0xA => {
                bytes.data()?;
                bytes.data()?;
                continue;
            }
            0xB => Kind::Control {
                channel,
                controller: bytes.data()?,
                value: bytes.data()?,
            },
            0xC => Kind::Program {
                channel,
                program: bytes.data()?,
            },
            0xD => {
                bytes.data()?;
                continue;
            }
            0xE => {
                let (low, high) = (bytes.data()?, bytes.data()?);
                Kind::Bend {
                    channel,
                    value: u16::from(high) << 7 | u16::from(low),
                }
            }
            _ if status == 0xFF => {
                let kind = bytes.byte()?;
                let length = bytes.variable()? as usize;
                let data = bytes.take(length)?.to_vec();
                if kind == meta::END {
                    break;
                }
                Kind::Meta { kind, data }
            }
            _ if status == 0xF0 || status == 0xF7 => {
                let length = bytes.variable()? as usize;
                bytes.take(length)?;
                continue;
            }
            _ => return Err(damaged("a message of an unknown kind")),
        };
        events.push(Event { at, kind });
    }
    Ok(events)
}

fn write_variable(out: &mut Vec<u8>, number: u32) {
    for shift in [21, 14, 7] {
        if number >> shift > 0 {
            out.push((number >> shift) as u8 & 0x7F | 0x80);
        }
    }
    out.push(number as u8 & 0x7F);
}

/// The file's bytes. The events of a track are in the order of their times.
pub(crate) fn write(file: &File) -> Vec<u8> {
    let mut out = HEADER.to_vec();
    out.extend(6u32.to_be_bytes());
    out.extend(file.format.to_be_bytes());
    out.extend((file.tracks.len() as u16).to_be_bytes());
    out.extend(file.division.to_be_bytes());
    for track in &file.tracks {
        let mut chunk = Vec::new();
        let mut now = 0;
        for event in track {
            write_variable(&mut chunk, (event.at.saturating_sub(now)) as u32);
            now = event.at;
            match &event.kind {
                Kind::On {
                    channel,
                    key,
                    velocity,
                } => chunk.extend([0x90 | channel, *key, *velocity]),
                Kind::Off { channel, key } => chunk.extend([0x80 | channel, *key, 64]),
                Kind::Control {
                    channel,
                    controller,
                    value,
                } => chunk.extend([0xB0 | channel, *controller, *value]),
                Kind::Program { channel, program } => chunk.extend([0xC0 | channel, *program]),
                Kind::Bend { channel, value } => {
                    chunk.extend([0xE0 | channel, (value & 0x7F) as u8, (value >> 7) as u8]);
                }
                Kind::Meta { kind, data } => {
                    chunk.extend([0xFF, *kind]);
                    write_variable(&mut chunk, data.len() as u32);
                    chunk.extend(data);
                }
            }
        }
        chunk.extend([0, 0xFF, meta::END, 0]);
        out.extend(TRACK);
        out.extend((chunk.len() as u32).to_be_bytes());
        out.extend(chunk);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read() {
        let numbers = [
            0,
            127,
            128,
            16_383,
            16_384,
            2_097_151,
            2_097_152,
            268_435_455,
        ];
        let mut at = 0;
        let mut track = Vec::new();
        for (k, delta) in numbers.into_iter().enumerate() {
            at += delta;
            let channel = k as u8;
            track.push(Event {
                at,
                kind: match k % 6 {
                    0 => Kind::On {
                        channel,
                        key: 60,
                        velocity: 1,
                    },
                    1 => Kind::Off { channel, key: 127 },
                    2 => Kind::Control {
                        channel,
                        controller: 7,
                        value: 100,
                    },
                    3 => Kind::Program {
                        channel,
                        program: 30,
                    },
                    4 => Kind::Bend {
                        channel,
                        value: 0x1234,
                    },
                    _ => Kind::Meta {
                        kind: meta::NAME,
                        data: vec![b'x'; 200],
                    },
                },
            });
        }
        let file = File {
            format: 1,
            division: 960,
            tracks: vec![track, Vec::new()],
        };
        assert_eq!(read(&write(&file)).unwrap(), file);
    }

    /// Running status, a note-on without velocity, messages we skip, unknown chunks.
    #[test]
    fn a_file_of_another_program() {
        let mut file = b"MThd\0\0\0\x07\0\0\0\x01\0\x60\0junk\0\0\0\x02ab".to_vec();
        let track = [
            0, 0xF0, 2, 1, 0xF7, 0, 0x90, 60, 100, 0x60, 60, 0, 0, 0xA0, 1, 2, 0, 0xD0, 3, 0, 0xFF,
            0x2F, 0,
        ];
        file.extend(b"MTrk\0\0\0");
        file.push(track.len() as u8);
        file.extend(track);
        let read = read(&file).unwrap();
        assert_eq!((read.format, read.division), (0, 96));
        let expected = [
            Event {
                at: 0,
                kind: Kind::On {
                    channel: 0,
                    key: 60,
                    velocity: 100,
                },
            },
            Event {
                at: 96,
                kind: Kind::Off {
                    channel: 0,
                    key: 60,
                },
            },
        ];
        assert_eq!(read.tracks, [expected]);
    }

    #[test]
    fn frames_per_second_become_quarter_notes() {
        let header = |division: [u8; 2]| {
            let mut file = b"MThd\0\0\0\x06\0\x01\0\0".to_vec();
            file.extend(division);
            read(&file).map(|f| f.division).ok()
        };
        assert_eq!(header([0xE7, 40]), Some(500));
        assert_eq!(header([0, 0]), None);
    }
}

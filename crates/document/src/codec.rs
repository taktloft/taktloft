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

/// What a volume at the bottom of its fader was before format level 5 (now
/// [`model::VOLUME_MIN_DB`]).
pub(crate) const OLD_SILENCE_DB: f32 = -60.0;

mod beat;
mod chord;
mod later_marks;
mod master_bar;
mod region;
mod tables;
mod tempo;
mod track;

pub use beat::{beat_id, decode_beat, encode_beat};
pub use chord::{decode_chord, encode_chord};
pub use master_bar::{SectionMark, decode_master_bar, encode_master_bar, master_bar_id};
pub use region::{decode_region, encode_region};
pub use tempo::{
    StoredLane, StoredPoint, StoredTempo, decode_automation, decode_tempo, encode_automation,
    encode_tempo,
};
pub use track::{
    BarProperties, decode_bar_properties, decode_color, decode_drum_groups, decode_drum_lanes,
    decode_id, decode_ids, decode_instrument, decode_tuning, encode_bar_properties, encode_color,
    encode_drum_groups, encode_drum_lanes, encode_id, encode_ids, encode_instrument, encode_tuning,
};

use model::Id;
use timing::{Rational, TimeSignature};

/// Format version of every value written by this code, except beats.
const VERSION: u8 = 1;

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

#[cfg(test)]
fn id(counter: u32) -> Id {
    Id {
        origin: 0xfedc_ba98_7654_3210,
        counter,
    }
}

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

    /// An entry of a table, stored as its position plus one, or 0 for none.
    fn option<T: Copy>(&mut self, table: &[T]) -> Result<Option<T>> {
        let Some(index) = self.u8()?.checked_sub(1) else {
            return Ok(None);
        };
        let found = table.get(usize::from(index)).copied();
        found.map(Some).ok_or_else(|| self.damaged())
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

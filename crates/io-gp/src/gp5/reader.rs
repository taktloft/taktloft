// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The byte reader for Guitar Pro 3–5 files, and the Windows-1252 text decoding.

use super::{Result, gp5_error};
use crate::Error;

pub(super) struct Reader<'a> {
    pub(super) bytes: &'a [u8],
    pub(super) at: usize,
}

impl Reader<'_> {
    pub(super) fn take(&mut self, count: usize) -> Result<&[u8]> {
        let end = self
            .at
            .checked_add(count)
            .filter(|&end| end <= self.bytes.len());
        let end = end.ok_or_else(|| gp5_error("the file ends too early"))?;
        let slice = &self.bytes[self.at..end];
        self.at = end;
        Ok(slice)
    }

    pub(super) fn skip(&mut self, count: usize) -> Result<()> {
        self.take(count).map(|_| ())
    }

    pub(super) fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    pub(super) fn i8(&mut self) -> Result<i8> {
        Ok(self.u8()? as i8)
    }

    pub(super) fn i16(&mut self) -> Result<i16> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    pub(super) fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    /// A count that must be between 0 and `max`.
    pub(super) fn count(&mut self, max: usize, what: &str) -> Result<usize> {
        let value = self.i32()?;
        usize::try_from(value)
            .ok()
            .filter(|&n| n <= max)
            .ok_or_else(|| Error::Gp3To5(format!("{what} {value} is out of range")))
    }

    fn text(bytes: &[u8]) -> String {
        bytes.iter().map(|&b| windows_1252(b)).collect()
    }

    /// A string with a one-byte length in a field of fixed size.
    pub(super) fn string_in_field(&mut self, field: usize) -> Result<String> {
        let length = usize::from(self.u8()?).min(field);
        let bytes = self.take(field)?;
        Ok(Self::text(&bytes[..length]))
    }

    /// A 32-bit field size, then a one-byte length and the text.
    pub(super) fn string_sized(&mut self) -> Result<String> {
        self.skip(4)?;
        let length = usize::from(self.u8()?);
        Ok(Self::text(self.take(length)?))
    }

    /// A 32-bit length (counting the length byte that follows), a length byte, the text.
    pub(super) fn string_int_byte(&mut self) -> Result<String> {
        let length = self.count(1 << 20, "text length")?.saturating_sub(1);
        self.skip(1)?;
        Ok(Self::text(self.take(length)?))
    }

    /// A 32-bit length, then the text.
    pub(super) fn string_int(&mut self) -> Result<String> {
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

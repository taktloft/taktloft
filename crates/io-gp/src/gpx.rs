// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `.gpx` container of Guitar Pro 6: a small file system ("BCFS"), usually compressed
//! ("BCFZ"), that holds the same GPIF score XML as a `.gp` file, in an older revision.
//!
//! What we know about the layout, with sources, is in `knowledge/gp-legacy-formats.md`:
//!
//! - **BCFZ:** the 4-byte magic, then a bit stream. Its first 32 bits are the unpacked length
//!   (little-endian). Then, until that many bytes are out: one flag bit; `1` is a back
//!   reference (a 4-bit word size *n*, then an *n*-bit offset back from the end of the output
//!   and an *n*-bit length, both with their least significant bit first), `0` is a run of
//!   literal bytes (a 2-bit count, least significant bit first, then that many 8-bit bytes).
//!   Bits within a byte are read from the most significant one. The output starts with
//!   "BCFS".
//! - **BCFS:** after the magic, sectors of 4096 bytes. From the second sector on, a sector
//!   whose first word is 2 describes a file: its name (up to 127 bytes, zero-terminated) at
//!   byte 4, its size at byte 0x8C, and from byte 0x94 a zero-terminated list of the sectors
//!   that hold its data, in order.

use crate::Error;

const SECTOR: usize = 0x1000;

/// Upper limit for the unpacked container; real files are well under a megabyte.
const MAX_UNPACKED: usize = 256 * 1024 * 1024;

/// Is this the start of a `.gpx` file?
pub fn is_gpx(file: &[u8]) -> bool {
    file.starts_with(b"BCFZ") || file.starts_with(b"BCFS")
}

/// Unpacks the score XML from the bytes of a `.gpx` file.
pub fn read_score_xml(file: &[u8]) -> Result<String, Error> {
    score_xml(&file_system(file)?)
}

/// The score XML and the `PartConfiguration` entry (which notation each track shows, issue
/// #141; `None` if there is none) of a `.gpx` file.
pub fn read_score(file: &[u8]) -> Result<(String, Option<Vec<u8>>), Error> {
    let file_system = file_system(file)?;
    let parts = find_file(&file_system, "PartConfiguration").ok();
    Ok((score_xml(&file_system)?, parts))
}

fn score_xml(file_system: &[u8]) -> Result<String, Error> {
    let xml = find_file(file_system, "score.gpif")?;
    String::from_utf8(xml).map_err(|_| gpx_error("score.gpif is not UTF-8"))
}

/// The unpacked BCFS file system of a `.gpx` file, after its header.
fn file_system(file: &[u8]) -> Result<Vec<u8>, Error> {
    Ok(match file.get(..4) {
        Some(b"BCFZ") => {
            let unpacked = decompress(&file[4..])?;
            if !unpacked.starts_with(b"BCFS") {
                return Err(gpx_error("the unpacked container isn't a BCFS file system"));
            }
            unpacked[4..].to_vec()
        }
        Some(b"BCFS") => file[4..].to_vec(),
        _ => return Err(gpx_error("no BCFZ or BCFS header")),
    })
}

fn gpx_error(message: &str) -> Error {
    Error::Gpx(message.to_string())
}

struct Bits<'a> {
    bytes: &'a [u8],
    /// Position in bits from the start.
    position: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<usize> {
        let byte = *self.bytes.get(self.position / 8)?;
        let bit = (byte >> (7 - self.position % 8)) & 1;
        self.position += 1;
        Some(bit as usize)
    }

    /// `count` bits, the first one most significant.
    fn msb_first(&mut self, count: usize) -> Option<usize> {
        (0..count).try_fold(0, |value, _| Some((value << 1) | self.bit()?))
    }

    /// `count` bits, the first one least significant.
    fn lsb_first(&mut self, count: usize) -> Option<usize> {
        (0..count).try_fold(0, |value, i| Some(value | (self.bit()? << i)))
    }
}

fn decompress(packed: &[u8]) -> Result<Vec<u8>, Error> {
    let length = packed
        .get(..4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
        .ok_or_else(|| gpx_error("the compressed container is truncated"))?;
    if length > MAX_UNPACKED {
        return Err(gpx_error("the container unpacks to more than 256 MB"));
    }
    let mut bits = Bits {
        bytes: &packed[4..],
        position: 0,
    };
    let mut out = Vec::with_capacity(length);
    // Guitar Pro's own files end the bit stream slightly early at times; what was unpacked
    // until then is kept, as alphaTab does.
    while out.len() < length {
        let Some(flag) = bits.bit() else { break };
        if flag == 1 {
            let Some(width) = bits.msb_first(4) else {
                break;
            };
            let (Some(offset), Some(size)) = (bits.lsb_first(width), bits.lsb_first(width)) else {
                break;
            };
            if offset == 0 || offset > out.len() {
                return Err(gpx_error("a back reference points before the start"));
            }
            let start = out.len() - offset;
            out.extend_from_within(start..start + offset.min(size));
        } else {
            let Some(count) = bits.lsb_first(2) else {
                break;
            };
            for _ in 0..count {
                let Some(byte) = bits.msb_first(8) else { break };
                out.push(byte as u8);
            }
        }
    }
    out.truncate(length);
    Ok(out)
}

fn word(data: &[u8], at: usize) -> Option<usize> {
    let bytes = data.get(at..at + 4)?;
    Some(u32::from_le_bytes(bytes.try_into().unwrap()) as usize)
}

/// The contents of the file called `name` (or ending in `/name`) in a BCFS file system.
fn find_file(data: &[u8], name: &str) -> Result<Vec<u8>, Error> {
    let mut offset = SECTOR;
    while offset + 3 < data.len() {
        let entry = offset;
        if word(data, entry) == Some(2) {
            let raw_name = data.get(entry + 4..entry + 4 + 127).unwrap_or(&[]);
            let end = raw_name
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(raw_name.len());
            let file_name = String::from_utf8_lossy(&raw_name[..end]);
            let size = word(data, entry + 0x8C)
                .filter(|&size| size <= data.len())
                .ok_or_else(|| gpx_error("a file entry has an invalid size"))?;
            let wanted = file_name == name || file_name.ends_with(&format!("/{name}"));
            let mut contents = Vec::with_capacity(if wanted { size } else { 0 });
            for index in 0.. {
                let sector = word(data, entry + 0x94 + 4 * index)
                    .ok_or_else(|| gpx_error("a file entry's sector list has no end"))?;
                if sector == 0 {
                    break;
                }
                let start = sector * SECTOR;
                if start >= data.len() {
                    return Err(gpx_error("a file entry points outside the container"));
                }
                if wanted && contents.len() < size {
                    contents.extend_from_slice(&data[start..(start + SECTOR).min(data.len())]);
                }
                // Data sectors are never file entries: continue after them.
                offset = offset.max(start);
            }
            if wanted {
                contents.truncate(size);
                return Ok(contents);
            }
        }
        offset += SECTOR;
    }
    Err(Error::Gpx(format!("the container has no {name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Packs `data` as BCFZ the simple way: literal runs of up to three bytes, plus one back
    /// reference to test that path.
    fn pack(data: &[u8]) -> Vec<u8> {
        let mut bits = Vec::new();
        let push = |bits: &mut Vec<u8>, value: usize, count: usize, lsb_first: bool| {
            for i in 0..count {
                let shift = if lsb_first { i } else { count - 1 - i };
                bits.push(((value >> shift) & 1) as u8);
            }
        };
        let (head, tail) = data.split_at(data.len() / 2);
        for chunk in head.chunks(3) {
            push(&mut bits, 0, 1, false);
            push(&mut bits, chunk.len(), 2, true);
            for &byte in chunk {
                push(&mut bits, byte as usize, 8, false);
            }
        }
        // The tail repeats the head when the input is a doubled string.
        assert_eq!(head, &tail[..head.len()]);
        push(&mut bits, 1, 1, false);
        push(&mut bits, 15, 4, false);
        push(&mut bits, head.len(), 15, true);
        push(&mut bits, head.len(), 15, true);
        let mut out = b"BCFZ".to_vec();
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        for byte in bits.chunks(8) {
            out.push(
                byte.iter()
                    .enumerate()
                    .fold(0, |acc, (i, &b)| acc | (b << (7 - i))),
            );
        }
        out
    }

    fn file_system(name: &str, contents: &[u8]) -> Vec<u8> {
        let mut fs = b"BCFS".to_vec();
        fs.resize(4 + 3 * SECTOR, 0);
        let entry = 4 + SECTOR;
        fs[entry..entry + 4].copy_from_slice(&2u32.to_le_bytes());
        fs[entry + 4..entry + 4 + name.len()].copy_from_slice(name.as_bytes());
        fs[entry + 0x8C..entry + 0x90].copy_from_slice(&(contents.len() as u32).to_le_bytes());
        fs[entry + 0x94..entry + 0x98].copy_from_slice(&2u32.to_le_bytes());
        let data = 4 + 2 * SECTOR;
        fs[data..data + contents.len()].copy_from_slice(contents);
        fs
    }

    #[test]
    fn reads_an_uncompressed_file_system() {
        let fs = file_system("Content/score.gpif", b"<GPIF/>");
        assert_eq!(read_score_xml(&fs).unwrap(), "<GPIF/>");
    }

    #[test]
    fn unpacks_literals_and_back_references() {
        let packed = pack(b"abcdefgabcdefg");
        assert_eq!(decompress(&packed[4..]).unwrap(), b"abcdefgabcdefg");
    }

    #[test]
    fn rejects_broken_containers() {
        let fs = file_system("Content/other.xml", b"x");
        assert!(
            read_score_xml(&fs)
                .unwrap_err()
                .to_string()
                .contains("no score.gpif")
        );
        assert!(read_score_xml(b"BCFZ").is_err());
        // A back reference before any output.
        let mut bad = b"BCFZ".to_vec();
        bad.extend_from_slice(&10u32.to_le_bytes());
        bad.extend_from_slice(&[0b1000_1100, 0, 0, 0]);
        assert!(read_score_xml(&bad).is_err());
    }
}

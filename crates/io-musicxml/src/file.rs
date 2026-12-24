// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! From the bytes of a file to its XML text and back: plain MusicXML in the encodings programs
//! write, and the compressed form (`.mxl`), a ZIP archive whose `META-INF/container.xml` names
//! the score.

use std::io::{Cursor, Read, Write};

use roxmltree::{Document, ParsingOptions};
use zip::ZipArchive;

use crate::{Error, Result, damaged};

const CONTAINER: &str = "META-INF/container.xml";

/// Upper limit for the unpacked score, against archives that unpack to gigabytes, and for the
/// elements and texts in it: the tree in memory is many times larger than the text.
const MAX_BYTES: u64 = 128 * 1024 * 1024;
const MAX_NODES: u32 = 8_000_000;

/// How much of a file is searched for the root element.
const HEAD_BYTES: usize = 64 * 1024;

const ROOTS: [&str; 2] = ["<score-partwise", "<score-timewise"];

/// The content of a file in an archive; `None` if it has none of that name.
pub fn entry(file: &[u8], name: &str) -> Option<Result<Vec<u8>>> {
    let mut archive = ZipArchive::new(Cursor::new(file)).ok()?;
    let entry = archive.by_name(name).ok()?;
    let mut bytes = Vec::new();
    if let Err(e) = entry.take(MAX_BYTES + 1).read_to_end(&mut bytes) {
        return Some(Err(damaged(e.to_string())));
    }
    if bytes.len() as u64 > MAX_BYTES {
        return Some(Err(damaged("it is too large")));
    }
    Some(Ok(bytes))
}

pub fn is_archive(file: &[u8]) -> bool {
    file.starts_with(b"PK\x03\x04")
}

/// Whether these are the bytes of a MusicXML file, plain or compressed.
pub fn is_musicxml(file: &[u8]) -> bool {
    if is_archive(file) {
        let archive = ZipArchive::new(Cursor::new(file));
        return archive.is_ok_and(|a| a.index_for_name(CONTAINER).is_some());
    }
    let head = decode(file.get(..HEAD_BYTES).unwrap_or(file));
    ROOTS.iter().any(|root| head.contains(root))
}

/// The text of XML bytes: UTF-16 with a byte order mark, UTF-8, or Latin-1.
pub fn decode(bytes: &[u8]) -> String {
    let wide = |of: fn([u8; 2]) -> u16| -> String {
        let units = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .skip(1)
            .map(|&pair| of(pair));
        char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    };
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return wide(u16::from_le_bytes);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return wide(u16::from_be_bytes);
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        // The end of a cut piece, or another encoding.
        Err(e) if bytes.len() - e.valid_up_to() < 4 => String::from_utf8_lossy(bytes).into_owned(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

/// The XML text of a file.
pub(crate) fn text(file: &[u8]) -> Result<String> {
    if !is_musicxml(file) {
        return Err(Error::NotMusicXml);
    }
    if !is_archive(file) {
        if file.len() as u64 > MAX_BYTES {
            return Err(damaged("it is too large"));
        }
        return Ok(decode(file));
    }
    let container = entry(file, CONTAINER).ok_or(Error::NotMusicXml)??;
    let container = decode(&container);
    let container = parse(&container)?;
    let path = container
        .descendants()
        .filter(|n| n.has_tag_name("rootfile"))
        // The first one is the score; others are for example a PDF of it.
        .find_map(|n| n.attribute("full-path"))
        .ok_or_else(|| damaged("the archive doesn't name a score"))?;
    let score = entry(file, path).ok_or_else(|| damaged("the archive has no score"))??;
    Ok(decode(&score))
}

/// Parses XML with a document type but without entities of its own: MusicXML has none, and
/// they are a way to make a small file huge.
pub fn parse(text: &str) -> Result<Document<'_>> {
    if text.contains("<!ENTITY") {
        return Err(damaged("it declares entities"));
    }
    let options = ParsingOptions {
        allow_dtd: true,
        nodes_limit: MAX_NODES,
        ..ParsingOptions::default()
    };
    Document::parse_with_options(text, options).map_err(|e| damaged(e.to_string()))
}

/// Packs a MusicXML document as `.mxl`.
pub fn compress(xml: &str) -> Result<Vec<u8>> {
    use zip::write::SimpleFileOptions;
    let container = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container>\n <rootfiles>\n  \
        <rootfile full-path=\"score.musicxml\" \
        media-type=\"application/vnd.recordare.musicxml+xml\"/>\n </rootfiles>\n</container>\n";
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    // Without the time: the same song makes the same file.
    let plain = SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    let stored = plain.compression_method(zip::CompressionMethod::Stored);
    let packed = plain.compression_method(zip::CompressionMethod::Deflated);
    let mut write = || -> std::result::Result<(), zip::result::ZipError> {
        archive.start_file("mimetype", stored)?;
        archive.write_all(b"application/vnd.recordare.musicxml")?;
        archive.start_file(CONTAINER, packed)?;
        archive.write_all(container.as_bytes())?;
        archive.start_file("score.musicxml", packed)?;
        archive.write_all(xml.as_bytes())?;
        Ok(())
    };
    write().map_err(|e| damaged(e.to_string()))?;
    let bytes = archive.finish().map_err(|e| damaged(e.to_string()))?;
    Ok(bytes.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = "<?xml version=\"1.0\"?><score-partwise><é/></score-partwise>";

    #[test]
    fn encodings() {
        let wide = |of: fn(u16) -> [u8; 2]| -> Vec<u8> {
            "\u{FEFF}"
                .encode_utf16()
                .chain(XML.encode_utf16())
                .flat_map(of)
                .collect()
        };
        let latin: Vec<u8> = XML.chars().map(|c| c as u8).collect();
        let marked = [b"\xEF\xBB\xBF", XML.as_bytes()].concat();
        for file in [
            XML.as_bytes().to_vec(),
            wide(u16::to_le_bytes),
            wide(u16::to_be_bytes),
            latin,
            marked,
        ] {
            assert!(is_musicxml(&file));
            assert_eq!(text(&file).unwrap(), XML);
        }
    }

    #[test]
    fn an_archive_gives_its_score_back() {
        let file = compress(XML).unwrap();
        assert!(is_musicxml(&file));
        assert_eq!(text(&file).unwrap(), XML);
        assert_eq!(compress(XML).unwrap(), file);
    }

    #[test]
    fn other_files_are_not_ours() {
        assert!(!is_musicxml(b"<html/>"));
        assert!(!is_musicxml(b"PK\x03\x04"));
        assert!(matches!(text(b""), Err(Error::NotMusicXml)));
    }

    #[test]
    fn entities_are_refused() {
        let xml = "<!DOCTYPE a [<!ENTITY b \"bbbb\">]><score-partwise>&b;</score-partwise>";
        assert!(matches!(parse(xml), Err(Error::Damaged(_))));
    }
}

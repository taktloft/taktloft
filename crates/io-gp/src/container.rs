// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `.gp` container: a ZIP archive with the score at `Content/score.gpif`.

use std::io::{Cursor, Read};

use crate::Error;

/// Where the score XML lives inside a `.gp` archive.
pub const SCORE_PATH: &str = "Content/score.gpif";

/// Upper limit for the unpacked score XML. Real files are a few MB; the limit only protects
/// against archives that unpack to gigabytes.
const MAX_SCORE_BYTES: u64 = 512 * 1024 * 1024;

/// Unpacks the score XML from the bytes of a `.gp` file.
pub fn read_score_xml(file: &[u8]) -> Result<String, Error> {
    let mut archive = match zip::ZipArchive::new(Cursor::new(file)) {
        Ok(archive) => archive,
        Err(err) => return Err(Error::NotGp7(describe_non_zip(file, &err.to_string()))),
    };
    let entry = archive
        .by_name(SCORE_PATH)
        .map_err(|_| Error::NotGp7(format!("the archive has no {SCORE_PATH}")))?;
    let capacity = entry.size().min(64 * 1024 * 1024) as usize;
    let mut xml = String::with_capacity(capacity);
    entry
        .take(MAX_SCORE_BYTES + 1)
        .read_to_string(&mut xml)
        .map_err(|err| Error::NotGp7(format!("can't unpack {SCORE_PATH}: {err}")))?;
    if xml.len() as u64 > MAX_SCORE_BYTES {
        return Err(Error::NotGp7(format!(
            "{SCORE_PATH} unpacks to more than {MAX_SCORE_BYTES} bytes"
        )));
    }
    Ok(xml)
}

/// Where Guitar Pro keeps which notation each track shows.
pub(crate) const PARTS_PATH: &str = "Content/PartConfiguration";

/// The `PartConfiguration` entry of a `.gp` file (issue #141); `None` if it has none. It is a
/// few bytes per track; larger entries are not read.
pub fn read_part_configuration(file: &[u8]) -> Option<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(file)).ok()?;
    let entry = archive.by_name(PARTS_PATH).ok()?;
    let mut data = Vec::new();
    entry.take(1024 * 1024).read_to_end(&mut data).ok()?;
    Some(data)
}

/// Explains what a file that isn't a ZIP archive probably is.
fn describe_non_zip(file: &[u8], zip_error: &str) -> String {
    if file.len() > 19 && &file[1..19] == b"FICHIER GUITAR PRO" {
        "this is a Guitar Pro 3–5 file (.gp3/.gp4/.gp5)".to_string()
    } else {
        format!("not a ZIP archive ({zip_error})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_zip_files() {
        let err = read_score_xml(b"hello").unwrap_err();
        assert!(err.to_string().contains("not a ZIP archive"), "{err}");
    }

    #[test]
    fn recognizes_older_formats() {
        let mut gp5 = vec![24u8];
        gp5.extend_from_slice(b"FICHIER GUITAR PRO v5.00");
        let err = read_score_xml(&gp5).unwrap_err();
        assert!(err.to_string().contains("Guitar Pro 3–5"), "{err}");
    }
}

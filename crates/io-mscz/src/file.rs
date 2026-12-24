// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! From the bytes of a file to the text of its score: a `.mscz` is a ZIP archive with the
//! `.mscx` (XML), its container and, depending on the version, pictures, the style, sounds and
//! the parts (`Excerpts/`), which this leaves alone.

use std::io::Cursor;

use io_musicxml::xml::children;
use io_musicxml::{decode, entry, is_archive, parse};
use zip::ZipArchive;

use crate::{Error, Result, damaged};

const CONTAINER: &str = "META-INF/container.xml";
const ROOT: &str = "<museScore";
/// How much of a file is searched for the root element.
const HEAD_BYTES: usize = 4096;

fn is_score(name: &str) -> bool {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    extension.is_some_and(|e| e.eq_ignore_ascii_case("mscx"))
}

/// The name of the score in an archive: the one at the top, not a part's.
fn score_name(file: &[u8]) -> Option<String> {
    let archive = ZipArchive::new(Cursor::new(file)).ok()?;
    let names: Vec<String> = archive
        .file_names()
        .filter_map(|name| Some(name.ok()?.to_string()))
        .filter(|name| is_score(name))
        .collect();
    let top = names.iter().filter(|name| !name.contains('/')).min();
    top.or_else(|| names.iter().min()).cloned()
}

/// Whether these are the bytes of a MuseScore file, packed or not.
pub fn is_musescore(file: &[u8]) -> bool {
    if is_archive(file) {
        return score_name(file).is_some();
    }
    decode(file.get(..HEAD_BYTES).unwrap_or(file)).contains(ROOT)
}

/// The XML text of the score.
pub(crate) fn text(file: &[u8]) -> Result<String> {
    if !is_archive(file) {
        return if is_musescore(file) {
            Ok(decode(file))
        } else {
            Err(Error::NotMuseScore)
        };
    }
    let name = score_name(file).ok_or(Error::NotMuseScore)?;
    let score = named_score(file).or_else(|| entry(file, &name));
    let score = score.ok_or_else(|| damaged("the archive has no score"))??;
    Ok(decode(&score))
}

/// The score that the container names.
fn named_score(file: &[u8]) -> Option<io_musicxml::Result<Vec<u8>>> {
    let container = decode(&entry(file, CONTAINER)?.ok()?);
    let container = parse(&container).ok()?;
    let files = container
        .descendants()
        .filter(|n| n.has_tag_name("rootfiles"));
    let paths = files
        .flat_map(|files| children(files, "rootfile"))
        .filter_map(|file| file.attribute("full-path"));
    let path = paths.into_iter().find(|path| is_score(path))?;
    entry(file, path)
}

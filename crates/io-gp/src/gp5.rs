// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Guitar Pro 3, 4 and 5 files (`.gp3`, `.gp4`, `.gp5`): one binary format that grew from version
//! to version, read field by field straight into the [`model`] types.
//!
//! The layout follows alphaTab's reader (`Gp3To5Importer.ts`); what we know, with
//! sources, is in `knowledge/gp-legacy-formats.md`. In short: a version string, the song's
//! texts, page setup, tempo, 64 MIDI channels, the bars of navigation marks, then every
//! master bar, every track, and finally the beats of each bar of each track, two voices per
//! bar. Versions 3 and 4 lack some of these (page setup, navigation marks, the second voice) and
//! store a few values differently: `Gp5::version` decides at each such field.
//! Values are little-endian. Raw values are converted to what the GPIF importer stores
//! (bend units, slide and accent bits), so the rest of Taktloft doesn't care which format a
//! song came from.

mod beats;
mod chords;
mod drums;
mod mix;
mod notes;
mod reader;
mod score;
mod tracks;

use std::collections::BTreeMap;

use model::{Chord, Clef, DirectionJump, DirectionTarget, IdGen, TripletFeel};
use timing::Rational;

use crate::{Error, FileInfo, Import, StoredCounts};
use reader::Reader;

type Result<T> = std::result::Result<T, Error>;

/// The letter before the version is `v`, or `L` in some 4.06 files.
const SIGNATURES: [&[u8]; 2] = [b"FICHIER GUITAR PRO v", b"FICHIER GUITAR PRO L"];

/// Limits that only protect against broken files; real songs stay far below them.
const MAX_BARS: usize = 20_000;
const MAX_TRACKS: usize = 128;
const MAX_BEATS_PER_VOICE: usize = 1_000;
const MAX_POINTS: usize = 64;

/// Is this the start of a Guitar Pro 3–5 file? Returns the version as e.g. 510 for "5.10".
pub fn version(file: &[u8]) -> Option<u32> {
    let length = usize::from(*file.first()?).min(30);
    let text = file.get(1..1 + length)?;
    let rest = SIGNATURES.iter().find_map(|s| text.strip_prefix(*s))?;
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

/// Imports a Guitar Pro 3, 4 or 5 file from its bytes.
pub fn import(file: &[u8]) -> Result<Import> {
    let version = version(file).ok_or_else(|| gp5_error("no Guitar Pro 3–5 header"))?;
    if !(300..600).contains(&version) {
        return Err(Error::Gp3To5(format!(
            "version {}.{:02} of the format is not known",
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
        song_triplet_feel: TripletFeel::None,
        tremolo_picking: 0,
        beat_harmonic: None,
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
    Error::Gp3To5(message.to_string())
}

struct Gp5<'a> {
    data: Reader<'a>,
    version: u32,
    ids: IdGen,
    /// The triplet feel of the whole song: before Guitar Pro 5, bars had none of their own.
    song_triplet_feel: TripletFeel,
    /// Slashes of the current beat's tremolo picking, read with its notes' effects.
    tremolo_picking: u8,
    /// The kind of harmonic Guitar Pro 3 sets for all notes of the current beat.
    beat_harmonic: Option<&'static str>,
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
        file[20] = b'L'; // "L4.10"
        assert_eq!(version(&file), Some(410));
        file[20] = b'x';
        assert_eq!(version(&file), None);
        assert_eq!(version(b"PK\x03\x04"), None);
    }

    #[test]
    fn unknown_versions_are_refused() {
        for (header, name) in [
            (b"FICHIER GUITAR PRO v2.21", "version 2.21"),
            (b"FICHIER GUITAR PRO v6.00", "version 6.00"),
        ] {
            let mut file = vec![24u8];
            file.extend_from_slice(header);
            file.resize(64, 0);
            let err = import(&file).unwrap_err();
            assert!(err.to_string().contains(name), "{err}");
        }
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
}

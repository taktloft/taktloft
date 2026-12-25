// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The marks of a beat that came after beat version 10, so that a beat without them stays as
//! older versions read it.

use super::tables::OCTAVE_SIGNS;
use super::{DecodeError, Reader, Result, Writer};
use model::BeatMarks;

// The later marks of a beat (version 11): a bit for each; what belongs to them follows in the
// order of the bits. A new mark takes the next bit: what doesn't know it says that the file
// is newer.
const LATER_OCTAVE: u16 = 1;

/// Which marks a beat has that came after version 10.
pub(super) fn later_marks(marks: &BeatMarks) -> u16 {
    let mut later = 0;
    if marks.octave.is_some() {
        later |= LATER_OCTAVE;
    }
    later
}

pub(super) fn encode_later_marks(w: &mut Writer, marks: &BeatMarks) {
    w.u16(later_marks(marks));
    if let Some(octave) = marks.octave {
        w.u8(octave as u8);
    }
}

pub(super) fn decode_later_marks(r: &mut Reader, marks: &mut BeatMarks) -> Result<()> {
    let later = r.u16()?;
    if later & !LATER_OCTAVE != 0 {
        return Err(DecodeError::NewerVersion {
            what: "beat",
            version: super::beat::BEAT_VERSION + 1,
        });
    }
    if later & LATER_OCTAVE != 0 {
        marks.octave = Some(r.lookup(&OCTAVE_SIGNS)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{beat::BEAT_VERSION, decode_beat, encode_beat, id};
    use super::*;
    use model::{Beat, BeatProperties, Duration, NoteValue, OctaveSign, Ratio, Tuplet};

    fn beat(marks: BeatMarks) -> Beat {
        let duration = Duration {
            value: NoteValue::Quarter,
            dots: 0,
            tuplet: None,
        };
        let properties = BeatProperties {
            duration,
            grace: None,
            dynamic: Default::default(),
            stroke: None,
            marks,
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
        };
        Beat::rest(id(1), properties)
    }

    #[test]
    fn a_later_mark_makes_the_newest_version_and_no_mark_none() {
        assert_eq!(encode_beat(&beat(BeatMarks::default()))[0], 4);
        for octave in OctaveSign::ALL {
            let mut marked = beat(BeatMarks {
                octave: Some(octave),
                ..BeatMarks::default()
            });
            let bytes = encode_beat(&marked);
            assert_eq!(bytes[0], BEAT_VERSION);
            assert_eq!(decode_beat(&bytes).unwrap(), marked);
            // In a tuplet inside another one, too.
            let tuplet = Tuplet::new(3, 2).inside(Ratio::new(5, 4));
            marked.duration.tuplet = Some(tuplet);
            assert_eq!(decode_beat(&encode_beat(&marked)).unwrap(), marked);
        }
    }

    #[test]
    fn a_mark_from_a_later_version_says_so() {
        let mut bytes = encode_beat(&beat(BeatMarks {
            octave: Some(OctaveSign::Up8),
            ..BeatMarks::default()
        }));
        // The marks are the last thing before the number of notes: u16, then the sign.
        let at = bytes.len() - 4;
        assert_eq!(bytes[at..], [1, 0, 0, 0]);
        bytes[at + 1] = 0x80;
        let error = decode_beat(&bytes).unwrap_err();
        assert!(matches!(error, DecodeError::NewerVersion { version, .. } if version == 12));
        bytes[at + 1] = 0;
        bytes[at + 2] = 9;
        assert!(matches!(
            decode_beat(&bytes),
            Err(DecodeError::Damaged { .. })
        ));
    }

    /// The version has room for beats without a later mark, and nothing follows then.
    #[test]
    fn a_beat_may_have_no_later_mark_after_all() {
        let mut bytes = encode_beat(&beat(BeatMarks {
            octave: Some(OctaveSign::Up8),
            ..BeatMarks::default()
        }));
        let at = bytes.len() - 4;
        bytes[at] = 0;
        bytes.remove(at + 2);
        let plain = beat(BeatMarks::default());
        assert_eq!(decode_beat(&bytes).unwrap(), plain);
    }

    /// Version 10 is written for a tuplet inside another one only, so it always has both.
    #[test]
    fn version_10_without_an_outer_tuplet_is_damaged() {
        let mut nested = beat(BeatMarks::default());
        nested.duration.tuplet = Some(Tuplet::new(3, 2).inside(Ratio::new(5, 4)));
        let mut bytes = encode_beat(&nested);
        assert_eq!(bytes[0], 10);
        let at = bytes.windows(4).position(|w| w == [3, 2, 5, 4]).unwrap();
        bytes[at + 2..at + 4].fill(0);
        assert!(matches!(
            decode_beat(&bytes),
            Err(DecodeError::Damaged { .. })
        ));
    }
}

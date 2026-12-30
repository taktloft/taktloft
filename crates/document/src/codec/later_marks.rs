// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The marks of a beat that came after beat version 10, so that a beat without them stays as
//! older versions read it.

use super::tables::OCTAVE_SIGNS;
use super::{DecodeError, Reader, Result, Writer};
use model::{Beat, BeatMarks, Golpe, Pedal, Rasgueado, Vibrato};

// The later marks of a beat (version 11): a bit for each; what belongs to them follows in the
// order of the bits. A new mark takes the next bit: what doesn't know it says that the file
// is newer.
const OCTAVE: u16 = 1;
const SLASHED: u16 = 1 << 1;
const BAR_VIBRATO: u16 = 1 << 2;
const RASGUEADO: u16 = 1 << 3;
const GOLPE: u16 = 1 << 4;
const LEGATO: u16 = 1 << 5;
/// A note of the beat has the flag for a wide vibrato, which is new with these marks.
const WIDE_NOTES: u16 = 1 << 6;
const GRACE_BY_VALUE: u16 = 1 << 7;
const PEDAL: u16 = 1 << 8;
/// A note of the beat has the flag for a finger, which is new with these marks.
const FINGERS: u16 = 1 << 9;
const ALL: u16 = (1 << 10) - 1;

/// Which marks a beat has that came after version 10.
pub(super) fn later_marks(beat: &Beat) -> u16 {
    let marks = &beat.marks;
    let wide = |note: &model::Note| note.effects.vibrato == Some(Vibrato::Wide);
    let fingered = |note: &model::Note| note.effects.finger.is_some();
    [
        (OCTAVE, marks.octave.is_some()),
        (SLASHED, marks.slashed),
        (BAR_VIBRATO, marks.bar_vibrato.is_some()),
        (RASGUEADO, marks.rasgueado.is_some()),
        (GOLPE, marks.golpe.is_some()),
        (LEGATO, marks.legato),
        (GRACE_BY_VALUE, marks.grace_by_value),
        (WIDE_NOTES, beat.notes.iter().any(wide)),
        (PEDAL, marks.pedal.is_some()),
        (FINGERS, beat.notes.iter().any(fingered)),
    ]
    .into_iter()
    .filter(|&(_, has)| has)
    .map(|(bit, _)| bit)
    .sum()
}

pub(super) fn encode_later_marks(w: &mut Writer, beat: &Beat) {
    w.u16(later_marks(beat));
    let marks = &beat.marks;
    let data = [
        marks.octave.map(|octave| octave as u8),
        marks.bar_vibrato.map(|vibrato| vibrato as u8),
        marks.rasgueado.map(|rasgueado| rasgueado as u8),
        marks.golpe.map(|golpe| golpe as u8),
        marks.pedal.map(|pedal| pedal as u8),
    ];
    for byte in data.into_iter().flatten() {
        w.u8(byte);
    }
}

pub(super) fn decode_later_marks(r: &mut Reader, marks: &mut BeatMarks) -> Result<()> {
    let later = r.u16()?;
    if later & !ALL != 0 {
        return Err(DecodeError::NewerVersion {
            what: "beat",
            version: super::beat::BEAT_VERSION + 1,
        });
    }
    if later & OCTAVE != 0 {
        marks.octave = Some(r.lookup(&OCTAVE_SIGNS)?);
    }
    marks.slashed = later & SLASHED != 0;
    if later & BAR_VIBRATO != 0 {
        marks.bar_vibrato = Some(r.lookup(&VIBRATOS)?);
    }
    if later & RASGUEADO != 0 {
        marks.rasgueado = Some(r.lookup(&Rasgueado::ALL)?);
    }
    if later & GOLPE != 0 {
        marks.golpe = Some(r.lookup(&GOLPES)?);
    }
    if later & PEDAL != 0 {
        marks.pedal = Some(r.lookup(&Pedal::ALL)?);
    }
    marks.legato = later & LEGATO != 0;
    marks.grace_by_value = later & GRACE_BY_VALUE != 0;
    Ok(())
}

const VIBRATOS: [Vibrato; 2] = [Vibrato::Slight, Vibrato::Wide];
const GOLPES: [Golpe; 2] = [Golpe::Finger, Golpe::Thumb];

#[cfg(test)]
mod tests {
    use super::super::{beat::BEAT_VERSION, decode_beat, encode_beat, id};
    use super::*;
    use model::{
        BeatProperties, Duration, Note, NoteEffects, NotePitch, NoteValue, OctaveSign, Ratio,
        Tuplet,
    };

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
    fn every_technique_of_a_beat_round_trips() {
        let mut cases = vec![
            BeatMarks {
                slashed: true,
                ..BeatMarks::default()
            },
            BeatMarks {
                legato: true,
                ..BeatMarks::default()
            },
            BeatMarks {
                grace_by_value: true,
                ..BeatMarks::default()
            },
        ];
        cases.extend(VIBRATOS.map(|vibrato| BeatMarks {
            bar_vibrato: Some(vibrato),
            ..BeatMarks::default()
        }));
        cases.extend(GOLPES.map(|golpe| BeatMarks {
            golpe: Some(golpe),
            ..BeatMarks::default()
        }));
        cases.extend(Rasgueado::ALL.map(|rasgueado| BeatMarks {
            rasgueado: Some(rasgueado),
            ..BeatMarks::default()
        }));
        cases.extend(Pedal::ALL.map(|pedal| BeatMarks {
            pedal: Some(pedal),
            ..BeatMarks::default()
        }));
        cases.push(BeatMarks {
            octave: Some(OctaveSign::Down15),
            slashed: true,
            bar_vibrato: Some(Vibrato::Wide),
            rasgueado: Some(Rasgueado::Peami),
            golpe: Some(Golpe::Thumb),
            legato: true,
            pedal: Some(Pedal::Change),
            ..BeatMarks::default()
        });
        for marks in cases {
            let marked = beat(marks);
            let bytes = encode_beat(&marked);
            assert_eq!(bytes[0], BEAT_VERSION);
            assert_eq!(decode_beat(&bytes), Ok(marked));
        }
    }

    /// Only a wide vibrato needs the new version: a slight one is what version 4 had.
    #[test]
    fn a_wide_vibrato_needs_the_newest_version_and_a_slight_one_does_not() {
        let mut played = beat(BeatMarks::default());
        for (vibrato, version) in [(Vibrato::Slight, 4), (Vibrato::Wide, BEAT_VERSION)] {
            played.notes = vec![Note {
                id: id(2),
                pitch: NotePitch::Fretted { string: 1, fret: 3 },
                tied: false,
                effects: NoteEffects {
                    vibrato: Some(vibrato),
                    ..NoteEffects::default()
                },
            }];
            let bytes = encode_beat(&played);
            assert_eq!(bytes[0], version);
            assert_eq!(decode_beat(&bytes).as_ref(), Ok(&played));
        }
    }

    /// The finger of a note is written with the note; what isn't a finger is damage.
    #[test]
    fn a_finger_needs_the_newest_version() {
        let mut played = beat(BeatMarks::default());
        played.notes = vec![Note {
            id: id(2),
            pitch: NotePitch::Pitched { midi: 60 },
            tied: false,
            effects: NoteEffects::default(),
        }];
        assert_eq!(encode_beat(&played)[0], 4);
        for finger in 1..=5 {
            played.notes[0].effects.finger = Some(finger);
            let mut bytes = encode_beat(&played);
            assert_eq!(bytes[0], BEAT_VERSION);
            assert_eq!(decode_beat(&bytes).as_ref(), Ok(&played));
            // The finger is the last byte of the note.
            let last = bytes.len() - 1;
            assert_eq!(bytes[last], finger);
            for wrong in [0, 6] {
                bytes[last] = wrong;
                let error = decode_beat(&bytes).unwrap_err();
                assert_eq!(error, DecodeError::Damaged { what: "beat" });
            }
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
        for bit in 10..16 {
            let mark = 1u16 << bit;
            bytes[at..at + 2].copy_from_slice(&(mark | OCTAVE).to_le_bytes());
            let error = decode_beat(&bytes).unwrap_err();
            assert!(matches!(error, DecodeError::NewerVersion { version, .. } if version == 12));
        }
        bytes[at..at + 2].copy_from_slice(&OCTAVE.to_le_bytes());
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

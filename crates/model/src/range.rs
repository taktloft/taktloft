// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an instrument can play (#203): the frets of a fretted one, the pitches of an acoustic
//! one. Generous on purpose (advanced players' high notes count as playable), because a mark on
//! a note that a player can play is worse than a missing one. Instruments whose range depends on
//! the model (accordions, synthesizers, …) have none here: every note is playable.

use crate::{Instrument, NotePitch, Staff};

/// The highest fret of a guitar or a bass.
pub const GUITAR_FRETS: u8 = 24;

const BANJO: u8 = 105;

/// First and last General MIDI program (0-based), lowest and highest pitch (MIDI, sounding).
const RANGES: [(u8, u8, u8, u8); 28] = [
    (0, 5, 21, 108),     // pianos: A0–C8
    (8, 8, 60, 108),     // celesta: C4–C8
    (11, 11, 53, 89),    // vibraphone: F3–F6
    (12, 12, 36, 96),    // marimba: C2–C7
    (13, 13, 65, 108),   // xylophone: F4–C8
    (40, 40, 55, 105),   // violin: G3–A7
    (41, 41, 48, 93),    // viola: C3–A6
    (42, 42, 36, 88),    // cello: C2–E6
    (43, 43, 24, 69),    // contrabass, with low C: C1–A4
    (46, 46, 23, 104),   // harp: B0–G♯7
    (47, 47, 36, 64),    // timpani: C2–E4
    (56, 56, 52, 88),    // trumpet: E3–E6
    (57, 57, 34, 77),    // trombone: B♭1–F5
    (58, 58, 24, 65),    // tuba: C1–F4
    (59, 59, 52, 88),    // muted trumpet
    (60, 60, 34, 77),    // French horn: B♭1–F5
    (64, 64, 56, 93),    // soprano saxophone: A♭3–A6
    (65, 65, 49, 88),    // alto saxophone: D♭3–E6
    (66, 66, 44, 83),    // tenor saxophone: A♭2–B5
    (67, 67, 36, 76),    // baritone saxophone: C2–E5
    (68, 68, 58, 93),    // oboe: B♭3–A6
    (69, 69, 52, 84),    // English horn: E3–C6
    (70, 70, 34, 77),    // bassoon: B♭1–F5
    (71, 71, 50, 96),    // clarinet: D3–C7
    (72, 72, 74, 108),   // piccolo: D5–C8
    (73, 73, 59, 101),   // flute: B3–F7
    (110, 110, 55, 105), // fiddle, like the violin
    (114, 114, 36, 96),  // steel drums, from bass to tenor pan: C2–C7
];

/// Whether `instrument` can play `pitch` on `staff`: on a guitar, a bass or a banjo the fret is
/// on the neck (above the capo), another instrument has the pitch. Drum pieces always can.
pub fn can_play(instrument: &Instrument, staff: &Staff, pitch: NotePitch) -> bool {
    let program = instrument.midi_program;
    let sounding = match pitch {
        NotePitch::Drum { .. } => return true,
        NotePitch::Pitched { midi } => u32::from(midi),
        NotePitch::Fretted { string, fret } => {
            let fret = u32::from(fret) + u32::from(staff.capo_fret);
            // Guitars and basses, and the banjo. Every other instrument has its strings only to
            // enter notes on (`instruments`): what counts there is the pitch.
            if instrument.written_octave_up() || program == BANJO {
                return fret <= u32::from(GUITAR_FRETS);
            }
            match staff.tuning.get(usize::from(string)) {
                Some(&open) => u32::from(open) + fret,
                None => return true,
            }
        }
    };
    RANGES
        .iter()
        .find(|(first, last, ..)| (*first..=*last).contains(&program))
        .is_none_or(|&(_, _, low, high)| (u32::from(low)..=u32::from(high)).contains(&sounding))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GpSound, Id, InstrumentKind};

    /// Whether program `program` plays `pitch` on a guitar's strings with capo `capo`.
    fn plays(program: u8, capo: u8, pitch: NotePitch) -> bool {
        let instrument = Instrument {
            kind: InstrumentKind::Fretted,
            gp_type: String::new(),
            midi_program: program,
            midi_bank: 0,
            drum_pieces: Vec::new(),
            pickup: None,
            gp_sound: GpSound::default(),
        };
        let staff = Staff {
            id: Id {
                origin: 0,
                counter: 1,
            },
            tuning: vec![40, 45, 50, 55, 59, 64],
            capo_fret: capo,
            bars: Vec::new(),
            regions: Vec::new(),
            chords: Vec::new(),
        };
        can_play(&instrument, &staff, pitch)
    }

    fn fret(string: u8, fret: u8) -> NotePitch {
        NotePitch::Fretted { string, fret }
    }

    #[test]
    fn a_neck_has_24_frets_counted_from_the_nut() {
        for program in [24, 29, 33, 39, 105] {
            assert!(plays(program, 0, fret(5, 24)), "{program}");
            assert!(!plays(program, 0, fret(5, 25)), "{program}");
            assert!(plays(program, 2, fret(0, 22)), "{program}");
            assert!(!plays(program, 2, fret(0, 23)), "{program}");
        }
    }

    #[test]
    fn other_instruments_are_judged_by_the_pitch_that_sounds() {
        // The violin's lowest note is G3 (55), on a guitar's strings its open third.
        assert!(!plays(40, 0, fret(2, 4)));
        assert!(plays(40, 0, fret(2, 5)));
        assert!(plays(40, 1, fret(2, 4)), "the capo counts");
        assert!(plays(40, 0, NotePitch::Pitched { midi: 55 }));
        assert!(!plays(40, 0, NotePitch::Pitched { midi: 54 }));
        assert!(plays(40, 0, NotePitch::Pitched { midi: 105 }));
        assert!(!plays(40, 0, NotePitch::Pitched { midi: 106 }));
        // A string the staff doesn't have says nothing.
        assert!(plays(40, 0, fret(6, 0)));
        // High frets are fine where the strings are only there to enter notes.
        assert!(plays(40, 0, fret(5, 28)));
    }

    #[test]
    fn what_has_no_range_plays_everything() {
        for midi in [0, 127] {
            assert!(plays(81, 0, NotePitch::Pitched { midi }), "a synth lead");
            assert!(plays(6, 0, NotePitch::Pitched { midi }));
            assert!(!plays(5, 0, NotePitch::Pitched { midi }), "a piano");
        }
        assert!(plays(40, 0, NotePitch::Drum { piece: 0 }));
    }

    #[test]
    fn the_ranges_are_in_order() {
        for (first, last, low, high) in RANGES {
            assert!(first <= last && low < high);
        }
        assert!(RANGES.windows(2).all(|w| w[0].1 < w[1].0));
    }
}

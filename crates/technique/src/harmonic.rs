// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which partial a harmonic sounds: shared by the SoundFont path (a key) and the guitar
//! engine (the string's harmonic number).
//!
//! A harmonic is the string vibrating in `n` equal parts. It sounds `12 · log2(n)` semitones
//! over the pitch the vibrating length starts from: the open string for a natural harmonic,
//! the fretted note for the others.
//!
//! | kind | sounds | notes |
//! |---|---|---|
//! | natural | open string + partial of the node fret | fret 12 → 2nd partial (+12), 7 and 19 → 3rd (+19), 5 and 24 → 4th (+24), 4 and 9 (and 16) → 5th (+28), 3.2 → 6th (+31), 2.7 and 3.9 → 7th (+34) |
//! | artificial, semi, tapped | fretted + the partial of the harmonic's fret | Guitar Pro stores 12 for artificial: +12 |
//! | pinch | fretted + 19 (3rd partial) | a pinch harmonic is a higher partial than the artificial octave |
//!
//! A node no partial up to the 12th lies on (an arbitrary fret) falls back to the plain
//! fretted note.

/// The partial a harmonic sounds and what it is counted from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Partial {
    /// Counted from the open string (natural), else from the fretted note.
    pub over_open: bool,
    /// The harmonic number: 2 is the octave, 3 the octave and a fifth, …
    pub number: u8,
}

impl Partial {
    /// Semitones over the base pitch.
    pub fn semitones(self) -> f64 {
        12.0 * f64::from(self.number).log2()
    }
}

/// The harmonic number for a node at `fret` (the string is touched at that fret's share of
/// its length): the smallest n with a node there.
pub fn harmonic_number(fret: f64) -> Option<u8> {
    if fret <= 0.0 {
        return None;
    }
    let share = 1.0 - (-fret / 12.0).exp2();
    (2..=12u8).find(|&n| {
        let m = (share * f64::from(n)).round();
        m >= 1.0 && (share - m / f64::from(n)).abs() < 0.008
    })
}

/// The partial of a harmonic of Guitar Pro type `kind` with the stored `fret` (the node's
/// fret for a natural harmonic, the interval in frets above the fretted note for the others;
/// 0 for none), on a note `fretted` frets above its open string. `None`: the node is not on
/// a partial, so the note sounds as written.
pub fn partial(kind: &str, fret: f32, fretted: f64) -> Option<Partial> {
    let fret = f64::from(fret);
    if kind.eq_ignore_ascii_case("natural") {
        let node = if fret > 0.0 { fret } else { fretted };
        return harmonic_number(node).map(|number| Partial {
            over_open: true,
            number,
        });
    }
    let number = if kind.eq_ignore_ascii_case("pinch") {
        3
    } else {
        harmonic_number(fret).unwrap_or(2)
    };
    Some(Partial {
        over_open: false,
        number,
    })
}

/// The MIDI key a harmonic sounds, for a string with open key `open` and the note's fretted
/// key `fretted`. `None` if it sounds out of range.
pub fn key(kind: &str, fret: f32, open: u8, fretted: u8) -> u8 {
    match partial(kind, fret, f64::from(fretted) - f64::from(open)) {
        Some(p) => {
            let base = if p.over_open { open } else { fretted };
            let key = f64::from(base) + p.semitones();
            key.round().clamp(0.0, 127.0) as u8
        }
        None => fretted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_nodes() {
        // Open low E (40): fret 12 → +12, 7 and 19 → +19, 5 and 24 → +24, 4 and 9 → +28.
        let k = |fret: u8| key("Natural", f32::from(fret), 40, 40 + fret);
        assert_eq!(k(12), 52);
        assert_eq!(k(7), 59);
        assert_eq!(k(19), 59);
        assert_eq!(k(5), 64);
        assert_eq!(k(24), 64);
        assert_eq!(k(4), 68);
        assert_eq!(k(9), 68);
        // Not a node: as written.
        assert_eq!(k(1), 41);
    }

    #[test]
    fn artificial_tapped_and_pinch() {
        // Fretted at 5 on the low E (45): artificial +12, tapped with its stored fret,
        // pinch +19.
        assert_eq!(key("Artificial", 12.0, 40, 45), 57);
        assert_eq!(key("Tap", 12.0, 40, 45), 57);
        assert_eq!(key("Tap", 7.0, 40, 45), 64);
        assert_eq!(key("Pinch", 12.0, 40, 45), 64);
        assert_eq!(key("Artificial", 0.0, 40, 45), 57);
    }
}

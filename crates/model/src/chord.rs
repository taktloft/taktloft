// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chords: a name and a fretboard diagram that beats refer to, and helpers that name a chord
//! from its notes.
//!
//! A staff keeps a list of chords ([`crate::Staff::chords`]); a beat refers to one by ID
//! ([`crate::Beat::chord`]). Guitar Pro stores them the same way (per staff in the newer
//! formats; the older ones repeat the diagram on every beat, which the importer folds into
//! one chord per distinct diagram).

use crate::Id;

/// A chord a beat can refer to.
#[derive(Clone, Debug, PartialEq)]
pub struct Chord {
    pub id: Id,
    /// What is written above the staff, e.g. "Am7".
    pub name: String,
    pub diagram: ChordDiagram,
    /// Whether the fretboard diagram is drawn; if not, only the name is.
    pub show_diagram: bool,
}

/// A chord shape on the fretboard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChordDiagram {
    /// The fret shown at the top of the grid: 1 for a shape at the nut, higher for a shape
    /// further up the neck (the number is written next to the grid).
    pub first_fret: u8,
    /// Per string, **lowest string first** (like [`crate::Staff::tuning`]): `None` is a
    /// string that isn't played (an x), `Some(0)` an open string, `Some(n)` the absolute
    /// fret `n`, not relative to `first_fret`. Empty for a chord without a shape.
    pub frets: Vec<Option<u8>>,
    /// Per string, the finger that presses it; shorter than `frets` or empty when the chord
    /// has no fingering.
    pub fingers: Vec<Option<Finger>>,
    /// Frets (absolute) where one finger lies across several strings: the bar spans the
    /// lowest to the highest string played at that fret.
    pub barres: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finger {
    Thumb,
    Index,
    Middle,
    Ring,
    Pinky,
}

impl Finger {
    /// 1 to 4 for index to pinky, 0 for the thumb (the digits Guitar Pro prints).
    pub fn digit(self) -> u8 {
        match self {
            Finger::Thumb => 0,
            Finger::Index => 1,
            Finger::Middle => 2,
            Finger::Ring => 3,
            Finger::Pinky => 4,
        }
    }
}

impl ChordDiagram {
    /// Whether the chord has a shape to draw: at least one string is played.
    pub fn has_shape(&self) -> bool {
        self.frets.iter().any(Option::is_some)
    }

    /// Whether any string has a finger.
    pub fn has_fingering(&self) -> bool {
        self.fingers.iter().any(Option::is_some)
    }

    /// The highest fret any string is pressed at (0 if none).
    pub fn highest_fret(&self) -> u8 {
        self.frets.iter().flatten().copied().max().unwrap_or(0)
    }

    /// The lowest and highest string a barre at `fret` spans: those played at that fret.
    pub fn barre_span(&self, fret: u8) -> Option<(usize, usize)> {
        let mut at = self
            .frets
            .iter()
            .enumerate()
            .filter(|(_, f)| **f == Some(fret))
            .map(|(string, _)| string);
        let first = at.next()?;
        let last = at.next_back().unwrap_or(first);
        Some((first, last))
    }
}

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Chord qualities, as the semitones above the root, in the order they are tried: the plainer
/// quality wins when two describe the same notes from the same root.
const QUALITIES: [(&str, &[u8]); 14] = [
    ("", &[0, 4, 7]),
    ("m", &[0, 3, 7]),
    ("7", &[0, 4, 7, 10]),
    ("maj7", &[0, 4, 7, 11]),
    ("m7", &[0, 3, 7, 10]),
    ("sus2", &[0, 2, 7]),
    ("sus4", &[0, 5, 7]),
    ("dim", &[0, 3, 6]),
    ("aug", &[0, 4, 8]),
    ("5", &[0, 7]),
    ("add9", &[0, 2, 4, 7]),
    ("6", &[0, 4, 7, 9]),
    ("m6", &[0, 3, 7, 9]),
    ("9", &[0, 2, 4, 7, 10]),
];

/// The qualities [`name_from_pitches`] knows, as written after the root: "" (major), "m",
/// "7", "maj7", "m7", "sus2", "sus4", "dim", "aug", "5", "add9", "6", "m6", "9".
pub fn chord_qualities() -> impl Iterator<Item = &'static str> {
    QUALITIES.iter().map(|(name, _)| *name)
}

/// Names the chord that sounds these MIDI pitches: root and quality, e.g. "Am7", with a
/// slash and the bass note if the lowest note isn't the root ("C/E"). `None` if they fit no
/// known quality. A seventh or ninth chord may leave out its fifth.
pub fn name_from_pitches(pitches: &[u8]) -> Option<String> {
    let bass = *pitches.iter().min()? % 12;
    let mut present = [false; 12];
    for pitch in pitches {
        present[usize::from(pitch % 12)] = true;
    }
    let mut best: Option<(bool, usize, u8)> = None;
    for root in 0..12u8 {
        if !present[usize::from(root)] {
            continue;
        }
        for (index, (_, intervals)) in QUALITIES.iter().enumerate() {
            if !matches_quality(&present, root, intervals) {
                continue;
            }
            let key = (root != bass, index, root);
            if best.is_none_or(|b| (key.0, key.1) < (b.0, b.1)) {
                best = Some(key);
            }
        }
    }
    let (inverted, index, root) = best?;
    let mut name = format!("{}{}", NOTE_NAMES[usize::from(root)], QUALITIES[index].0);
    if inverted {
        name.push('/');
        name.push_str(NOTE_NAMES[usize::from(bass)]);
    }
    Some(name)
}

fn matches_quality(present: &[bool; 12], root: u8, intervals: &[u8]) -> bool {
    let mut wanted = [false; 12];
    for interval in intervals {
        wanted[usize::from((root + interval) % 12)] = true;
    }
    if *present == wanted {
        return true;
    }
    // A chord with four or more notes may drop its fifth.
    if intervals.len() >= 4 {
        wanted[usize::from((root + 7) % 12)] = false;
        return *present == wanted;
    }
    false
}

/// A diagram of the notes that sound together: `notes` are (string, fret) pairs, string 0
/// being the lowest. Strings without a note are not played. The window starts at the nut
/// unless the shape lies above the fifth fret, then at its lowest pressed fret. A barre is
/// marked where the lowest pressed fret lies on two or more strings with nothing open or
/// lower between them.
pub fn diagram_from_notes(string_count: usize, notes: &[(u8, u8)]) -> ChordDiagram {
    let mut frets = vec![None; string_count];
    for &(string, fret) in notes {
        if let Some(slot) = frets.get_mut(usize::from(string)) {
            *slot = Some(fret);
        }
    }
    let pressed = || frets.iter().flatten().copied().filter(|&f| f > 0);
    let lowest = pressed().min();
    let highest = pressed().max();
    let first_fret = match (lowest, highest) {
        (Some(low), Some(high)) if high > 5 => low,
        _ => 1,
    };
    let mut barres = Vec::new();
    if let Some(low) = lowest {
        let at: Vec<usize> = (0..frets.len())
            .filter(|&s| frets[s] == Some(low))
            .collect();
        if at.len() >= 2 {
            let (first, last) = (at[0], at[at.len() - 1]);
            if frets[first..=last]
                .iter()
                .all(|f| f.is_some_and(|f| f >= low))
            {
                barres.push(low);
            }
        }
    }
    ChordDiagram {
        first_fret,
        frets,
        fingers: Vec::new(),
        barres,
    }
}

/// A chord for the notes sounding together on a fretted staff (`tuning` lowest string
/// first, `capo` fret): its name (empty if it fits no known quality) and its diagram.
pub fn chord_from_notes(tuning: &[u8], capo: u8, notes: &[(u8, u8)]) -> (String, ChordDiagram) {
    let pitches: Vec<u8> = notes
        .iter()
        .filter_map(|&(string, fret)| {
            let open = *tuning.get(usize::from(string))?;
            Some(open.saturating_add(capo).saturating_add(fret))
        })
        .collect();
    let name = name_from_pitches(&pitches).unwrap_or_default();
    (name, diagram_from_notes(tuning.len(), notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STANDARD: [u8; 6] = [40, 45, 50, 55, 59, 64];

    fn name(notes: &[(u8, u8)]) -> String {
        chord_from_notes(&STANDARD, 0, notes).0
    }

    #[test]
    fn names_open_chords() {
        // x02210 A, 022000 Em, x02020 Am7, 320003 G.
        assert_eq!(name(&[(1, 0), (2, 2), (3, 2), (4, 2), (5, 0)]), "A");
        assert_eq!(
            name(&[(0, 0), (1, 2), (2, 2), (3, 0), (4, 0), (5, 0)]),
            "Em"
        );
        assert_eq!(name(&[(1, 0), (2, 2), (3, 0), (4, 1), (5, 0)]), "Am7");
        assert_eq!(name(&[(0, 3), (1, 2), (2, 0), (3, 0), (4, 0), (5, 3)]), "G");
    }

    #[test]
    fn names_the_other_qualities() {
        assert_eq!(
            name_from_pitches(&[48, 55, 60, 64, 67]).as_deref(),
            Some("C")
        );
        assert_eq!(
            name_from_pitches(&[48, 52, 55, 59]).as_deref(),
            Some("Cmaj7")
        );
        assert_eq!(name_from_pitches(&[48, 52, 58]).as_deref(), Some("C7"));
        assert_eq!(name_from_pitches(&[48, 50, 55]).as_deref(), Some("Csus2"));
        assert_eq!(name_from_pitches(&[48, 53, 55]).as_deref(), Some("Csus4"));
        assert_eq!(name_from_pitches(&[48, 51, 54]).as_deref(), Some("Cdim"));
        assert_eq!(name_from_pitches(&[48, 52, 56]).as_deref(), Some("Caug"));
        assert_eq!(name_from_pitches(&[48, 55]).as_deref(), Some("C5"));
        assert_eq!(
            name_from_pitches(&[48, 52, 55, 62]).as_deref(),
            Some("Cadd9")
        );
        assert_eq!(name_from_pitches(&[48, 52, 55, 57]).as_deref(), Some("C6"));
        assert_eq!(name_from_pitches(&[48, 51, 55, 57]).as_deref(), Some("Cm6"));
        assert_eq!(
            name_from_pitches(&[48, 52, 55, 58, 62]).as_deref(),
            Some("C9")
        );
        assert_eq!(name_from_pitches(&[49, 53, 56]).as_deref(), Some("C#"));
    }

    #[test]
    fn inversions_and_unknown_chords() {
        // E in the bass of C major.
        assert_eq!(name_from_pitches(&[40, 48, 55, 60]).as_deref(), Some("C/E"));
        // A bass note that makes another reading plain wins over a slash chord.
        assert_eq!(name_from_pitches(&[45, 48, 52, 55]).as_deref(), Some("Am7"));
        assert_eq!(name_from_pitches(&[48, 49, 50, 51]), None);
        assert_eq!(name_from_pitches(&[]), None);
    }

    #[test]
    fn diagram_marks_played_strings_and_the_window() {
        let d = diagram_from_notes(6, &[(1, 3), (2, 2), (3, 0), (4, 1), (5, 0)]);
        assert_eq!(d.frets, [None, Some(3), Some(2), Some(0), Some(1), Some(0)]);
        assert_eq!(d.first_fret, 1);
        assert!(d.barres.is_empty());
        // A barre chord up the neck: window starts at the lowest pressed fret.
        let f = diagram_from_notes(6, &[(0, 8), (1, 10), (2, 10), (3, 9), (4, 8), (5, 8)]);
        assert_eq!(f.first_fret, 8);
        assert_eq!(f.barres, [8]);
        assert_eq!(f.barre_span(8), Some((0, 5)));
        // An open string between two pressed ones is no barre.
        let g = diagram_from_notes(6, &[(0, 2), (1, 0), (2, 2)]);
        assert!(g.barres.is_empty());
    }

    #[test]
    fn capo_raises_the_sounding_pitch() {
        // The shape of E minor with the capo on 2 sounds F# minor.
        let (name, _) = chord_from_notes(
            &STANDARD,
            2,
            &[(0, 0), (1, 2), (2, 2), (3, 0), (4, 0), (5, 0)],
        );
        assert_eq!(name, "F#m");
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chords.

use super::tables::FINGERS;
use super::{Reader, Result, Writer};
use model::{Chord, ChordDiagram};

/// Format version of chords.
const CHORD_VERSION: u8 = 1;

/// A chord: ID, name, whether the diagram is shown, the window's first fret, the strings
/// (a count, then per string 0 for not played or 1 + fret, and 0 for no finger or 1 + the
/// finger's position in [`FINGERS`]; the fingers may be fewer than the strings), and the
/// barre frets.
pub fn encode_chord(chord: &Chord) -> Vec<u8> {
    let d = &chord.diagram;
    let mut w = Writer::with_version(32 + chord.name.len() + d.frets.len() * 2, CHORD_VERSION);
    w.id(chord.id);
    w.text(&chord.name);
    w.u8(u8::from(chord.show_diagram));
    w.u8(d.first_fret);
    w.u8(d.frets.len() as u8);
    for fret in &d.frets {
        w.u8(fret.map_or(0, |fret| fret.saturating_add(1)));
    }
    w.u8(d.fingers.len() as u8);
    for finger in &d.fingers {
        w.u8(finger.map_or(0, |finger| finger as u8 + 1));
    }
    w.u8(d.barres.len() as u8);
    for fret in &d.barres {
        w.u8(*fret);
    }
    w.bytes
}

pub fn decode_chord(bytes: &[u8]) -> Result<Chord> {
    let mut r = Reader::with_versions(bytes, "chord", CHORD_VERSION)?.0;
    let id = r.id()?;
    let name = r.text()?;
    let show_diagram = r.u8()? != 0;
    let first_fret = r.u8()?;
    let count = r.u8()?;
    let mut frets = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        frets.push(r.u8()?.checked_sub(1));
    }
    let count = r.u8()?;
    let mut fingers = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        fingers.push(match r.u8()? {
            0 => None,
            code => Some(
                *FINGERS
                    .get(usize::from(code - 1))
                    .ok_or_else(|| r.damaged())?,
            ),
        });
    }
    let count = r.u8()?;
    let mut barres = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        barres.push(r.u8()?);
    }
    r.finish()?;
    Ok(Chord {
        id,
        name,
        diagram: ChordDiagram {
            first_fret,
            frets,
            fingers,
            barres,
        },
        show_diagram,
    })
}

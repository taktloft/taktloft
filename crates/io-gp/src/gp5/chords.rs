// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The chord diagrams of Guitar Pro 3 to 5, whose layout changed with every version.

use super::Result;
use super::reader::Reader;

/// A chord as the file has it: the highest string first, always room for 7 strings.
pub(super) struct StoredChord {
    pub(super) name: String,
    pub(super) first_fret: i32,
    /// Negative: not played.
    pub(super) frets: [i32; 7],
    pub(super) barre_count: usize,
    pub(super) barre_frets: [u8; 5],
    /// Negative: none given.
    pub(super) fingers: [i8; 7],
}

impl Reader<'_> {
    /// Reads the chord of a beat. Guitar Pro 3 and 4 have two layouts each; the first byte
    /// tells which: a short one (the name and the frets) that comes from older versions, and
    /// the one the chord editor writes.
    pub(super) fn chord(&mut self, version: u32) -> Result<StoredChord> {
        let mut chord = StoredChord {
            name: String::new(),
            first_fret: 0,
            frets: [-1; 7],
            barre_count: 0,
            barre_frets: [0; 5],
            fingers: [-1; 7],
        };
        let edited = self.u8()? != 0;
        if version < 500 && !edited {
            chord.name = self.string_int_byte()?;
            chord.first_fret = self.i32()?;
            if chord.first_fret > 0 {
                self.frets(&mut chord, if version >= 406 { 7 } else { 6 })?;
            }
            return Ok(chord);
        }
        if version < 400 {
            self.skip(25)?;
            chord.name = self.string_in_field(34)?;
            chord.first_fret = self.i32()?;
            self.frets(&mut chord, 6)?;
            self.skip(36)?;
            return Ok(chord);
        }
        self.skip(16)?;
        chord.name = self.string_in_field(21)?;
        self.skip(4)?;
        chord.first_fret = self.i32()?;
        self.frets(&mut chord, 7)?;
        chord.barre_count = usize::from(self.u8()?);
        for fret in &mut chord.barre_frets {
            *fret = self.u8()?;
        }
        self.skip(5 + 5)?; // where the bars start and end
        self.skip(7 + 1)?; // omitted notes
        for finger in &mut chord.fingers {
            *finger = self.i8()?;
        }
        self.skip(1)?; // show fingering
        Ok(chord)
    }

    fn frets(&mut self, chord: &mut StoredChord, count: usize) -> Result<()> {
        for fret in chord.frets.iter_mut().take(count) {
            *fret = self.i32()?;
        }
        Ok(())
    }
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Strings for instruments that have none: in a Guitar Pro file every note is on one.

use fingering::{Refinger, Stats, midi_of};
use model::{Bar, InstrumentKind, NotePitch, Staff};

/// A staff as it is written.
pub(super) struct Stringed {
    pub tuning: Vec<u8>,
    pub bars: Vec<Bar>,
    /// Whether notes were left out: more at a time than there are strings to hold them.
    pub lost: bool,
}

/// How far up a string notes are put.
const FRETS: i32 = 24;

/// How many strings a tuning made for the notes has.
const STRINGS: i32 = 7;

/// Strings that reach every note from `lowest` to `highest`: a guitar's if they do.
pub(super) fn tuning_for(lowest: u8, highest: u8) -> Vec<u8> {
    let guitar = model::instruments::GUITAR;
    let (low, high) = (i32::from(lowest), i32::from(highest));
    let reaches = |open: &u8| i32::from(*open) + FRETS >= high;
    if guitar.first().is_some_and(|&open| open <= lowest) && guitar.last().is_some_and(reaches) {
        return guitar.to_vec();
    }
    let gaps = STRINGS - 1;
    let step = ((high - FRETS - low + gaps - 1) / gaps).max(5);
    let open = |string: i32| (low + string * step).min(127) as u8;
    (0..STRINGS).map(open).collect()
}

/// Puts the notes of `staff` on strings and takes those that find none out of it.
pub(super) fn onto_strings(staff: &mut Staff) -> Stringed {
    let mut lost = false;
    loop {
        let (tuning, bars, dropped) = strung(&staff.bars);
        staff.bars = bars.clone();
        let voices = staff.bars.iter_mut().flat_map(|bar| &mut bar.voices);
        for note in voices.flat_map(|v| &mut v.beats).flat_map(|b| &mut b.notes) {
            if let Some(midi) = midi_of(&tuning, 0, note.pitch) {
                note.pitch = NotePitch::Pitched { midi: midi as u8 };
            }
        }
        if !dropped {
            return Stringed { tuning, bars, lost };
        }
        // Without those notes the others may be held differently.
        lost = true;
    }
}

/// The bars with their notes on the strings of a tuning, and whether some found none.
fn strung(bars: &[Bar]) -> (Vec<u8>, Vec<Bar>, bool) {
    let pitches = bars.iter().flat_map(Bar::beats).flat_map(|b| &b.notes);
    let pitches = pitches.filter_map(|n| match n.pitch {
        NotePitch::Pitched { midi } => Some(midi),
        _ => None,
    });
    let (lowest, highest) = pitches.fold((127, 0), |(low, high), midi| {
        (midi.min(low), midi.max(high))
    });
    let tuning = if lowest > highest {
        model::instruments::GUITAR.to_vec()
    } else {
        tuning_for(lowest, highest)
    };
    let mut bars = bars.to_vec();
    let mut stats = Stats::default();
    let mut refinger = Refinger::new(&[], 0, InstrumentKind::Fretted, &tuning, 0, 0);
    for slot in 0..4 {
        refinger.start_voice();
        let voices = bars.iter_mut().flat_map(|bar| &mut bar.voices);
        for beat in voices.filter(|v| v.slot == slot).flat_map(|v| &mut v.beats) {
            refinger.beat(beat, &mut stats);
        }
    }
    (tuning, bars, stats.dropped > 0)
}

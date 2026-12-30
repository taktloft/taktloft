// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sustain pedal of a track on the sequences' clock (#238): cut and looped like its notes,
//! and pressed where playback starts in the middle of it.

use audio::{Control, ControlKind};
use playback::{PedalMove, PlayedNote, pedal_down_before};

use crate::EFFECT_CHANNELS;
use crate::timeline::chased;

/// How long after the pedal comes up a note may still be held that was written to end there
/// (a player's scatter, #606): less than until it goes down again ([`playback::PEDAL_CHANGE`]),
/// or the note would ring on into the next harmony.
pub(crate) const HELD_AFTER_LIFT: f64 = 0.02;

/// The moves from performance second `lo` to `hi`, where `lo` is at clock second `base` and
/// the music plays at `speed`: a pedal that is down at `lo` is pressed there, and one that is
/// down at `hi` comes up.
pub(crate) fn place(
    moves: &[PedalMove],
    (lo, hi): (f64, f64),
    base: f64,
    speed: f64,
) -> Vec<PedalMove> {
    // What happens right at `lo` has happened: a pedal lifted there isn't pressed first.
    let first = moves.partition_point(|m| m.seconds < lo + 1e-9);
    let mut down = first.checked_sub(1).is_some_and(|last| moves[last].down);
    let mut placed = Vec::new();
    let mut push = |seconds: f64, down: bool| {
        placed.push(PedalMove {
            seconds: base + (seconds - lo).max(0.0) / speed,
            down,
        });
    };
    if down {
        push(lo, true);
    }
    for m in moves[first..].iter().take_while(|m| m.seconds < hi - 1e-9) {
        push(m.seconds, m.down);
        down = m.down;
    }
    if down && hi.is_finite() {
        push(hi, false);
    }
    placed
}

/// The clock second at which a note that ends at `end` stops: later than that if the pedal is
/// down there (`moves` on the clock).
pub(crate) fn rings_until(moves: &[PedalMove], end: f64) -> f64 {
    if !pedal_down_before(moves, end) {
        return end;
    }
    let mut later = moves.iter().filter(|m| m.seconds >= end - 1e-9);
    later.find(|m| !m.down).map_or(end, |m| m.seconds.max(end))
}

/// Which of `notes` are over at performance second `at`, but still sound there because of the
/// pedal: the last one of each key.
pub(crate) fn held(notes: &[PlayedNote], moves: &[PedalMove], at: f64) -> Vec<bool> {
    let mut last: [Option<usize>; 128] = [None; 128];
    if pedal_down_before(moves, at) {
        for (i, note) in notes.iter().enumerate() {
            if note.start < at - 1e-9 {
                last[usize::from(note.key & 0x7F)] = Some(i);
            }
        }
    }
    let mut held = vec![false; notes.len()];
    for i in last.into_iter().flatten() {
        let end = notes[i].start + notes[i].length;
        held[i] = !chased(&notes[i], at) && rings_until(moves, end) > at + 1e-9;
    }
    held
}

/// The moves as controls of every channel the track's notes are on: its own and those of its
/// bent and swelling notes, which have the same instrument.
pub(crate) fn controls(moves: &[PedalMove], channel: u8, curved: bool) -> Vec<Control> {
    let more = EFFECT_CHANNELS.into_iter().filter(|_| curved);
    let channels: Vec<u8> = std::iter::once(channel).chain(more).collect();
    let mut controls = Vec::with_capacity(moves.len() * channels.len());
    for m in moves {
        controls.extend(channels.iter().map(|&channel| Control {
            time: m.seconds,
            channel,
            kind: ControlKind::Sustain(m.down),
        }));
    }
    controls
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Moves at whole seconds: down at odd positions of the list.
    fn moves(seconds: &[f64]) -> Vec<PedalMove> {
        let all = seconds.iter().enumerate();
        all.map(|(i, &seconds)| PedalMove {
            seconds,
            down: i % 2 == 0,
        })
        .collect()
    }

    fn placed(seconds: &[f64], window: (f64, f64)) -> Vec<(f64, bool)> {
        let placed = place(&moves(seconds), window, 10.0, 2.0);
        placed.iter().map(|m| (m.seconds, m.down)).collect()
    }

    fn note(start: f64, length: f64, key: u8) -> PlayedNote {
        PlayedNote {
            id: model::Id {
                origin: 1,
                counter: 1,
            },
            start,
            strum: None,
            length,
            key,
            velocity: 0.5,
            string: None,
            articulation: None,
            curve: None,
            drum_lane: None,
        }
    }

    #[test]
    fn a_window_starts_and_ends_the_pedal_that_is_down() {
        let all = [1.0, 3.0, 5.0, 7.0];
        let whole = [(10.5, true), (11.5, false), (12.5, true), (13.5, false)];
        assert_eq!(placed(&all, (0.0, f64::INFINITY)), whole);
        // From the middle of the first one to the middle of the second one.
        let cut = [(10.0, true), (10.5, false), (11.5, true), (12.0, false)];
        assert_eq!(placed(&all, (2.0, 6.0)), cut);
        // A pedal lifted right at the start isn't pressed, and moves at the end don't count.
        assert_eq!(placed(&all, (3.0, 5.0)), []);
        assert_eq!(placed(&all, (1.0, 3.0)), [(10.0, true), (11.0, false)]);
        assert_eq!(placed(&all, (3.5, 4.5)), []);
    }

    #[test]
    fn a_note_rings_until_the_pedal_comes_up() {
        let moves = moves(&[1.0, 3.0, 5.0, 7.0]);
        let ends = [0.5, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0].map(|end| rings_until(&moves, end));
        assert_eq!(ends, [0.5, 1.0, 3.0, 3.0, 4.0, 7.0, 8.0]);
    }

    #[test]
    fn what_the_pedal_holds_at_a_time_is_the_last_note_of_each_key() {
        let notes = [
            note(0.0, 0.5, 40), // over before the pedal
            note(1.0, 0.5, 60),
            note(1.5, 0.2, 60), // the same key again
            note(1.5, 9.0, 64), // still held by the finger
            note(2.0, 0.5, 67), // starts there
        ];
        let moves = moves(&[1.0, 3.0]);
        assert_eq!(
            held(&notes, &moves, 2.0),
            [false, false, true, false, false]
        );
        assert_eq!(held(&notes, &moves, 3.5), [false; 5]);
        // Lifted right there.
        assert_eq!(held(&notes, &moves, 3.0), [false; 5]);
    }

    #[test]
    fn the_effect_channels_have_the_pedal_when_notes_bend_or_swell() {
        let one = controls(&moves(&[1.0]), 0, false);
        assert_eq!(one.len(), 1);
        assert_eq!(
            (one[0].channel, one[0].kind),
            (0, ControlKind::Sustain(true))
        );
        let all: Vec<u8> = controls(&moves(&[1.0]), 0, true)
            .iter()
            .map(|c| c.channel)
            .collect();
        assert_eq!(all, [&[0], &EFFECT_CHANNELS[..]].concat());
    }
}

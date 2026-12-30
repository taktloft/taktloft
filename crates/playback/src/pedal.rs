// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sustain pedal of a track in seconds (#238): its marks ([`model::Pedal`]) in the order
//! the bars are played, as the moves of a pianist's foot.

use model::Pedal;
use timing::Rational;

use crate::tempo::TempoMap;

/// The pedal goes down or comes up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PedalMove {
    /// Seconds from the start of the performance.
    pub seconds: f64,
    pub down: bool,
}

/// How long the pedal is up when it is renewed: long enough that every instrument notices and
/// what rang ends, short enough that the new notes are still held.
pub const PEDAL_CHANGE: f64 = 0.05;

/// Whether the pedal is down right before `seconds`.
pub fn pedal_down_before(moves: &[PedalMove], seconds: f64) -> bool {
    let next = moves.partition_point(|m| m.seconds < seconds - 1e-9);
    moves[..next].last().is_some_and(|m| m.down)
}

/// Collects the marks of a track in the order they are played.
#[derive(Default)]
pub(crate) struct Foot {
    /// By time; marks of beats that start together are one.
    marks: Vec<(Rational, Pedal)>,
    /// Where the music jumps (a repeat, say): the time, and whether the pedal is written down
    /// in the bar it goes on with.
    jumps: Vec<(Rational, bool)>,
}

impl Foot {
    pub fn mark(&mut self, at: Rational, mark: Pedal) {
        model::add_pedal(&mut self.marks, at, mark);
    }

    pub fn jump(&mut self, at: Rational, down: bool) {
        self.jumps.push((at, down));
    }

    /// The moves in order of time. A pedal that is never lifted comes up at `end`.
    pub fn moves(&self, end: Rational, tempo: &TempoMap) -> Vec<PedalMove> {
        let mut moves = Vec::new();
        let mut down = false;
        let mut jumps = self.jumps.iter().peekable();
        for &(at, mark) in &self.marks {
            while let Some(&(time, written)) = jumps.next_if(|jump| jump.0 <= at) {
                go_to(&mut moves, &mut down, tempo.seconds(time), written);
            }
            let seconds = tempo.seconds(at);
            match mark.from(down) {
                Some(Pedal::Down) => press(&mut moves, seconds),
                Some(Pedal::Up) => lift(&mut moves, seconds),
                Some(Pedal::Change) => {
                    lift(&mut moves, seconds);
                    press(&mut moves, seconds);
                }
                None => {}
            }
            down = mark.is_down();
        }
        for &(time, written) in jumps {
            go_to(&mut moves, &mut down, tempo.seconds(time), written);
        }
        go_to(&mut moves, &mut down, tempo.seconds(end), false);
        moves
    }
}

fn go_to(moves: &mut Vec<PedalMove>, down: &mut bool, seconds: f64, to: bool) {
    match (*down, to) {
        (false, true) => press(moves, seconds),
        (true, false) => lift(moves, seconds),
        _ => {}
    }
    *down = to;
}

/// The pedal goes down, [`PEDAL_CHANGE`] after it came up at the earliest.
fn press(moves: &mut Vec<PedalMove>, seconds: f64) {
    let earliest = moves.last().map_or(seconds, |m| m.seconds + PEDAL_CHANGE);
    moves.push(PedalMove {
        seconds: seconds.max(earliest),
        down: true,
    });
}

/// The pedal comes up. If it was only about to go down again, it stays up.
fn lift(moves: &mut Vec<PedalMove>, seconds: f64) {
    if moves.last().is_some_and(|m| m.down && m.seconds >= seconds) {
        moves.pop();
    } else {
        moves.push(PedalMove {
            seconds,
            down: false,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tempo::TempoPoint;

    fn quarters(n: i64) -> Rational {
        Rational::new(n, 4)
    }

    /// The moves of `marks` and `jumps` (at quarters, half a second each) in milliseconds.
    fn moves(marks: &[(i64, Pedal)], jumps: &[(i64, bool)], end: i64) -> Vec<(i64, bool)> {
        let tempo = TempoMap::new(&[TempoPoint {
            position: Rational::ZERO,
            qpm: 120.0,
            ramp: false,
        }]);
        let mut foot = Foot::default();
        for &(at, mark) in marks {
            foot.mark(quarters(at), mark);
        }
        for &(at, down) in jumps {
            foot.jump(quarters(at), down);
        }
        foot.moves(quarters(end), &tempo)
            .iter()
            .map(|m| ((m.seconds * 1000.0).round() as i64, m.down))
            .collect()
    }

    #[test]
    fn a_change_is_up_and_soon_down_again() {
        let marks = [(0, Pedal::Down), (2, Pedal::Change), (4, Pedal::Up)];
        let expected = [(0, true), (1000, false), (1050, true), (2000, false)];
        assert_eq!(moves(&marks, &[], 8), expected);
    }

    #[test]
    fn marks_without_a_meaning_do_nothing_and_the_end_lifts() {
        let marks = [(0, Pedal::Up), (1, Pedal::Change), (2, Pedal::Down)];
        let expected = [(500, true), (1000, false), (1050, true), (2000, false)];
        assert_eq!(moves(&marks, &[], 4), expected);
        assert_eq!(moves(&[], &[], 4), []);
    }

    #[test]
    fn after_a_jump_the_pedal_is_as_written_there() {
        // Held into a repeat of bars where it is up, with a new mark later.
        let marks = [(0, Pedal::Down), (6, Pedal::Down)];
        let expected = [(0, true), (2000, false), (3000, true), (4000, false)];
        assert_eq!(moves(&marks, &[(4, false)], 8), expected);
        // The mark is right where it goes on: a change.
        let marks = [(0, Pedal::Down), (4, Pedal::Down)];
        let expected = [(0, true), (2000, false), (2050, true), (4000, false)];
        assert_eq!(moves(&marks, &[(4, false)], 8), expected);
        // Into the middle of a pedal, behind the last mark.
        assert_eq!(moves(&[], &[(4, true)], 6), [(2000, true), (3000, false)]);
        assert_eq!(
            moves(&[(0, Pedal::Down)], &[(4, true)], 6),
            [(0, true), (3000, false)]
        );
    }

    #[test]
    fn changes_faster_than_a_foot_leave_the_pedal_up() {
        let mut moves = Vec::new();
        for at in [0.0, 1.0, 1.02, 1.04] {
            lift(&mut moves, at);
            press(&mut moves, at);
        }
        let downs: Vec<f64> = moves.iter().filter(|m| m.down).map(|m| m.seconds).collect();
        assert_eq!(downs, [PEDAL_CHANGE, 1.0 + PEDAL_CHANGE]);
        assert!(moves.is_sorted_by(|a, b| a.seconds < b.seconds));
        assert!(!pedal_down_before(&moves, 1.01));
    }

    #[test]
    fn the_state_before_a_time_leaves_out_the_move_there() {
        let moves = [(1.0, true), (2.0, false)].map(|(seconds, down)| PedalMove { seconds, down });
        let before = [0.5, 1.0, 1.5, 2.0, 2.5].map(|at| pedal_down_before(&moves, at));
        assert_eq!(before, [false, false, true, true, false]);
        // Up to a nanosecond earlier is there, too.
        let early = 1.0 - 1e-9;
        let moves = [early, 1.0 - 3e-9].map(|seconds| PedalMove {
            seconds,
            down: true,
        });
        assert!(!pedal_down_before(&moves[..1], 1.0));
        assert!(pedal_down_before(&moves[1..], 1.0));
    }
}

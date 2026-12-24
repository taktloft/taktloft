// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Repeat unrolling (plan §10.1): the order master bars are played in.
//!
//! The rules are alphaTab's (knowledge/playback-order.md); `tests/order.rs` checks all 55 of
//! its playback-order cases:
//!
//! - **Repeats:** a close with count `n` plays its range `n` times in total, back to the
//!   repeat start, or to the song start if there is none. A start inside a repeat nests.
//!   Without alternate endings, every close keeps its own count, and when a later close
//!   repeats, the earlier ones count again ("start, A, close, B, close" plays A A B A A B).
//!   A close that has done its repeats doesn't repeat again after a jump.
//! - **Alternate endings:** a bar with endings plays only on the passes in its set; a bar
//!   without a set takes the set of the ending before it, so an ending can span several bars.
//!   Endings only count in a repeat that has a close, and all its closes share one pass
//!   counter. The last close repeats even when its bar is skipped.
//! - **Jumps** (D.C., D.S., D.S.S.) at the end of a bar are taken once each, on the last
//!   pass of any repeat around them. After a jump, repeats play once and only the last
//!   alternate ending plays. "To Coda" and "Fine" only count after a jump "al Coda" or
//!   "al Fine"; a missing target is ignored. Once at the Coda, repeats play normally again.

use std::collections::{HashMap, HashSet};

use model::{DirectionJump, DirectionTarget, MasterBar, Score};
use timing::Rational;

/// One bar as played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Occurrence {
    /// Index into the master bars.
    pub bar: usize,
    /// Which pass of its repeat this is (1 = first); 1 outside repeats.
    pub pass: u32,
    /// Where it starts on the performance timeline, in whole notes.
    pub start: Rational,
    pub length: Rational,
}

impl Occurrence {
    pub fn end(&self) -> Rational {
        self.start + self.length
    }
}

/// Where a jump ends: at "To Coda", "To Double Coda", "Fine", or nowhere (the song end).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Exit {
    None,
    Coda,
    DoubleCoda,
    Fine,
}

/// Where a jump goes, and where it ends.
fn jump_plan(jump: DirectionJump) -> Option<(Option<DirectionTarget>, Exit)> {
    use DirectionJump::*;
    use DirectionTarget::{Segno, SegnoSegno};
    Some(match jump {
        DaCapo => (None, Exit::None),
        DaCapoAlCoda => (None, Exit::Coda),
        DaCapoAlDoubleCoda => (None, Exit::DoubleCoda),
        DaCapoAlFine => (None, Exit::Fine),
        DalSegno => (Some(Segno), Exit::None),
        DalSegnoAlCoda => (Some(Segno), Exit::Coda),
        DalSegnoAlDoubleCoda => (Some(Segno), Exit::DoubleCoda),
        DalSegnoAlFine => (Some(Segno), Exit::Fine),
        DalSegnoSegno => (Some(SegnoSegno), Exit::None),
        DalSegnoSegnoAlCoda => (Some(SegnoSegno), Exit::Coda),
        DalSegnoSegnoAlDoubleCoda => (Some(SegnoSegno), Exit::DoubleCoda),
        DalSegnoSegnoAlFine => (Some(SegnoSegno), Exit::Fine),
        // "To Coda" marks are exits, not jumps.
        DaCoda | DaDoubleCoda => return None,
    })
}

/// The bar with `target`, searching `backwards_first` from `from`, then the other way.
fn find(
    bars: &[MasterBar],
    target: DirectionTarget,
    from: usize,
    backwards_first: bool,
) -> Option<usize> {
    let has = |i: &usize| bars[*i].targets.contains(&target);
    let back = || (0..=from.min(bars.len() - 1)).rev().find(has);
    let forward = || (from..bars.len()).find(has);
    if backwards_first {
        back().or_else(forward)
    } else {
        forward().or_else(back)
    }
}

/// A repeat being played: from its start bar to its closes.
#[derive(Clone, Copy, Debug)]
struct Group {
    open: usize,
    /// 0-based pass, shared by all closes when the repeat has alternate endings.
    pass: u32,
    /// The repeat has alternate endings.
    endings: bool,
    /// Its last close before the next repeat start, if it has one: alternate endings only
    /// count in a repeat that is closed.
    last_close: Option<usize>,
    /// The furthest close played so far.
    closed_through: Option<usize>,
}

impl Group {
    fn new(bars: &[MasterBar], open: usize) -> Group {
        let mut last_close = None;
        for (i, bar) in bars.iter().enumerate().skip(open) {
            if i > open && bar.repeat_start {
                break;
            }
            if bar.repeat_end.is_some() {
                last_close = Some(i);
            }
        }
        Group {
            open,
            pass: 0,
            endings: false,
            last_close,
            closed_through: None,
        }
    }

    /// Whether bar `at` still lies inside this repeat.
    fn contains(&self, at: usize) -> bool {
        self.closed_through.is_none_or(|c| at <= c)
    }
}

/// The highest pass (0-based) any alternate ending from `from` up to the next repeat start
/// plays on: after a jump, that is the only ending played.
fn last_ending_pass(bars: &[MasterBar], from: usize) -> u32 {
    let mut mask = 0u32;
    for (i, bar) in bars.iter().enumerate().skip(from) {
        if i > from && bar.repeat_start {
            break;
        }
        mask |= bar.alternate_endings;
    }
    31 - mask.leading_zeros().min(31)
}

/// What a repeat close does.
enum Close {
    /// Go back to this bar.
    Back(usize),
    /// Carry on with the next bar.
    Continue,
    /// The repeat with alternate endings is over: the bars after it play on every pass.
    Finished,
}

/// Playback state between bars.
struct State<'a> {
    bars: &'a [MasterBar],
    /// Repeats, innermost last.
    stack: Vec<Group>,
    /// Repeats taken at each close (repeats without alternate endings). Kept across jumps, so
    /// a repeat that has been played doesn't repeat again after a Coda.
    plays: HashMap<usize, u32>,
}

impl State<'_> {
    /// The repeat a close or an ending at bar `at` belongs to; a close without a start
    /// repeats from the song start.
    fn group(&mut self, at: usize) -> &mut Group {
        if self.stack.is_empty() {
            let mut g = Group::new(self.bars, 0);
            if g.last_close.is_none_or(|c| c < at) {
                g.last_close = (at..self.bars.len()).find(|&i| self.bars[i].repeat_end.is_some());
            }
            self.stack.push(g);
        }
        self.stack.last_mut().unwrap()
    }

    fn open(&mut self, at: usize) {
        if self.stack.last().is_some_and(|g| g.open == at) {
            return;
        }
        // A start inside a repeat nests; after it, it replaces the finished one.
        while self.stack.last().is_some_and(|g| !g.contains(at)) {
            self.stack.pop();
        }
        let g = Group::new(self.bars, at);
        self.stack.push(g);
    }

    /// Bar `at`, which has a close with `count`, was played (or skipped as the last close of
    /// a repeat with endings).
    fn close(&mut self, at: usize, count: u32) -> Close {
        let nested = self.stack.len() > 1;
        let g = *self.group(at);
        let repeats = if g.endings {
            g.pass + 1 < count
        } else {
            self.plays.get(&at).copied().unwrap_or(0) + 1 < count
        };
        if repeats {
            *self.plays.entry(at).or_insert(0) += 1;
            // Closes inside the range count again from the start.
            self.plays.retain(|&c, _| c < g.open || c >= at);
            let top = self.stack.last_mut().unwrap();
            top.pass += 1;
            top.closed_through = Some(top.closed_through.map_or(at, |c| c.max(at)));
            return Close::Back(g.open);
        }
        let top = self.stack.last_mut().unwrap();
        top.closed_through = Some(top.closed_through.map_or(at, |c| c.max(at)));
        if g.endings && g.last_close == Some(at) {
            return Close::Finished;
        }
        if !g.endings {
            // Bars after the close are outside the repeat.
            top.pass = 0;
            if nested || g.open == at {
                self.stack.pop();
            }
        }
        Close::Continue
    }

    /// Whether a repeat will come back over bar `at` (a jump there waits for that).
    fn will_repeat(&self, at: usize) -> bool {
        let close = (at..self.bars.len())
            .take_while(|&i| i == at || !self.bars[i].repeat_start)
            .find_map(|i| self.bars[i].repeat_end.map(|c| (i, c)));
        let Some((close, count)) = close else {
            return false;
        };
        match self.stack.last() {
            Some(g) if g.endings => g.pass + 1 < count,
            Some(g) if !g.contains(at) => false,
            _ => self.plays.get(&close).copied().unwrap_or(0) + 1 < count,
        }
    }
}

/// A score's bars in the order they are played, a pickup bar at its own length.
pub fn play_order(score: &Score) -> Vec<Occurrence> {
    let mut bars = unroll(&score.master_bars);
    if score.is_pickup(0) {
        let mut position = Rational::ZERO;
        for occurrence in &mut bars {
            occurrence.length = score.bar_length(occurrence.bar);
            occurrence.start = position;
            position = occurrence.end();
        }
    }
    bars
}

/// The bars in the order they are played, each as long as its time signature says. Use
/// [`play_order`] for a score, which may start with a pickup bar.
pub fn unroll(bars: &[MasterBar]) -> Vec<Occurrence> {
    let mut out = Vec::with_capacity(bars.len());
    if bars.is_empty() {
        return out;
    }
    // Guards against files whose jumps would loop forever.
    let limit = bars.len() * 64 + 1024;
    let mut state = State {
        bars,
        stack: Vec::new(),
        plays: HashMap::new(),
    };
    let mut position = Rational::ZERO;
    // Alternate-ending set in force (inherited by bars without their own).
    let mut mask = 0u32;
    // After a D.C./D.S.: where it ends, and the pass whose ending is played.
    let mut jumped: Option<Exit> = None;
    let mut jumped_pass: Option<u32> = None;
    let mut taken: HashSet<usize> = HashSet::new();
    let mut i = 0;
    while i < bars.len() && out.len() < limit {
        let bar = &bars[i];
        if bar.repeat_start {
            if jumped.is_none() {
                state.open(i);
            }
            if state.stack.last().is_none_or(|g| g.open == i) {
                mask = 0;
            }
            jumped_pass = None;
        }
        if bar.alternate_endings != 0 {
            mask = bar.alternate_endings;
            if jumped.is_none() {
                state.group(i).endings = true;
            }
        }
        let (pass, endings_count) = match jumped {
            Some(_) => {
                if mask != 0 && jumped_pass.is_none() {
                    jumped_pass = Some(last_ending_pass(bars, i));
                }
                (jumped_pass.unwrap_or(0), true)
            }
            None => state
                .stack
                .last()
                .map_or((0, false), |g| (g.pass, g.last_close.is_some())),
        };
        if endings_count && mask != 0 && mask & (1u32 << pass.min(31)) == 0 {
            // A skipped last ending that carries the repeat sign still closes the repeat.
            if jumped.is_none()
                && let Some(count) = bar.repeat_end
                && state.stack.last().is_some_and(|g| g.last_close == Some(i))
            {
                match state.close(i, count) {
                    Close::Back(to) => {
                        mask = 0;
                        i = to;
                        continue;
                    }
                    Close::Finished => mask = 0,
                    Close::Continue => {}
                }
            }
            i += 1;
            continue;
        }

        let length = bar.time_signature.bar_length();
        out.push(Occurrence {
            bar: i,
            pass: pass + 1,
            start: position,
            length,
        });
        position += length;

        if let Some(count) = bar.repeat_end
            && jumped.is_none()
        {
            match state.close(i, count) {
                Close::Back(to) => {
                    mask = 0;
                    i = to;
                    continue;
                }
                Close::Finished => mask = 0,
                Close::Continue => {}
            }
        }

        // Exits of a jump.
        match jumped {
            Some(Exit::Fine) if bar.targets.contains(&DirectionTarget::Fine) => break,
            Some(exit @ (Exit::Coda | Exit::DoubleCoda)) => {
                let (mark, target) = if exit == Exit::Coda {
                    (DirectionJump::DaCoda, DirectionTarget::Coda)
                } else {
                    (DirectionJump::DaDoubleCoda, DirectionTarget::DoubleCoda)
                };
                if bar.jumps.contains(&mark)
                    && let Some(to) = find(bars, target, i, false)
                {
                    jumped = None;
                    jumped_pass = None;
                    state.stack.clear();
                    mask = 0;
                    i = to;
                    continue;
                }
            }
            _ => {}
        }

        // Jumps, once each, and only when no repeat will come back over this bar.
        if !taken.contains(&i) && (jumped.is_some() || !state.will_repeat(i)) {
            let plan = bar
                .jumps
                .iter()
                .find_map(|&j| jump_plan(j))
                .and_then(|(target, exit)| {
                    let to = match target {
                        None => Some(0),
                        Some(t) => find(bars, t, i, true),
                    };
                    to.map(|to| (to, exit))
                });
            if let Some((to, exit)) = plan {
                taken.insert(i);
                jumped = Some(exit);
                jumped_pass = None;
                state.stack.clear();
                mask = 0;
                i = to;
                continue;
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{Id, KeySignature, TripletFeel};
    use timing::TimeSignature;

    fn bar() -> MasterBar {
        MasterBar {
            id: Id {
                origin: 1,
                counter: 1,
            },
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            key_signature: KeySignature::default(),
            repeat_start: false,
            repeat_end: None,
            alternate_endings: 0,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel: TripletFeel::None,
            double_bar: false,
            free_time: false,
            fermatas: Vec::new(),
            pickup: false,
        }
    }

    fn order(bars: &[MasterBar]) -> Vec<usize> {
        unroll(bars).iter().map(|o| o.bar).collect()
    }

    fn bars(n: usize) -> Vec<MasterBar> {
        (0..n).map(|_| bar()).collect()
    }

    #[test]
    fn plain_bars_play_once_and_are_contiguous() {
        let played = unroll(&bars(3));
        assert_eq!(played.iter().map(|o| o.bar).collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(played[2].start, Rational::integer(2));
    }

    #[test]
    fn simple_repeat() {
        let mut b = bars(4);
        b[1].repeat_start = true;
        b[2].repeat_end = Some(3);
        assert_eq!(order(&b), [0, 1, 2, 1, 2, 1, 2, 3]);
        let passes: Vec<u32> = unroll(&b).iter().map(|o| o.pass).collect();
        assert_eq!(passes, [1, 1, 1, 2, 2, 3, 3, 1]);
    }

    #[test]
    fn close_without_start_repeats_from_the_song_start() {
        let mut b = bars(3);
        b[1].repeat_end = Some(2);
        assert_eq!(order(&b), [0, 1, 0, 1, 2]);
    }

    #[test]
    fn two_closes_share_a_start() {
        let mut b = bars(3);
        b[0].repeat_start = true;
        b[0].repeat_end = Some(2);
        b[2].repeat_end = Some(2);
        assert_eq!(order(&b), [0, 0, 1, 2, 0, 0, 1, 2]);
    }

    #[test]
    fn alternate_endings_spanning_bars() {
        // |: 0 1 | 2 3 (ending 1, two bars) :| 4 (ending 2) | 5
        let mut b = bars(6);
        b[0].repeat_start = true;
        b[2].alternate_endings = 0b01;
        b[3].repeat_end = Some(2);
        b[4].alternate_endings = 0b10;
        assert_eq!(order(&b), [0, 1, 2, 3, 0, 1, 4, 5]);
    }

    #[test]
    fn three_endings() {
        let mut b = bars(5);
        b[0].repeat_start = true;
        b[1].alternate_endings = 0b001;
        b[1].repeat_end = Some(3);
        b[2].alternate_endings = 0b010;
        b[2].repeat_end = Some(3);
        b[3].alternate_endings = 0b100;
        assert_eq!(order(&b), [0, 1, 0, 2, 0, 3, 4]);
    }

    #[test]
    fn dal_segno_al_coda() {
        // 0 | 1 Segno | 2 To Coda | 3 D.S. al Coda | 4 Coda | 5
        let mut b = bars(6);
        b[1].targets.push(DirectionTarget::Segno);
        b[2].jumps.push(DirectionJump::DaCoda);
        b[3].jumps.push(DirectionJump::DalSegnoAlCoda);
        b[4].targets.push(DirectionTarget::Coda);
        assert_eq!(order(&b), [0, 1, 2, 3, 1, 2, 4, 5]);
    }

    #[test]
    fn da_capo_al_fine_skips_repeats_and_plays_the_last_ending() {
        // |: 0 | 1 (1.) :| 2 (2.) Fine | 3 D.C. al Fine
        let mut b = bars(4);
        b[0].repeat_start = true;
        b[1].alternate_endings = 0b01;
        b[1].repeat_end = Some(2);
        b[2].alternate_endings = 0b10;
        b[2].targets.push(DirectionTarget::Fine);
        b[3].jumps.push(DirectionJump::DaCapoAlFine);
        assert_eq!(order(&b), [0, 1, 0, 2, 3, 0, 2]);
    }

    #[test]
    fn jump_inside_a_repeat_waits_for_the_last_pass() {
        // |: 0 D.C. | 1 :| 2
        let mut b = bars(3);
        b[0].repeat_start = true;
        b[0].jumps.push(DirectionJump::DaCapo);
        b[1].repeat_end = Some(2);
        // First pass: no jump; second pass: jump to 0, then the repeat plays once.
        assert_eq!(order(&b), [0, 1, 0, 0, 1, 2]);
    }

    #[test]
    fn jumps_without_targets_are_ignored_and_loops_end() {
        let mut b = bars(2);
        b[1].jumps.push(DirectionJump::DalSegno);
        assert_eq!(order(&b), [0, 1]);
        let mut b = bars(2);
        b[1].jumps.push(DirectionJump::DaCapo);
        assert_eq!(order(&b), [0, 1, 0, 1]);
    }
}

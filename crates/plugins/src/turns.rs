// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Knobs turned in a plugin's own window (#923). The plugin reports every movement; what undo
//! needs is where the knob was before and where it came to rest: a [`Turn`]. Both formats report
//! the same three things (the hand takes the knob, a value, the hand lets go), but never the
//! value before, so the values are read when the window opens and followed from there.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

/// A knob that was turned, from rest to rest. The values are the plugin's: 0 to 1 for VST3, in
/// the parameter's own range for CLAP.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Turn {
    pub param: u32,
    /// What the plugin calls the knob.
    pub name: String,
    pub from: f64,
    pub to: f64,
}

/// A knob rests when nobody holds it and it hasn't moved for this long: the steps of a mouse
/// wheel are one turn.
const REST: Duration = Duration::from_millis(300);
/// What moves this soon after another knob came along with it (a preset).
const TOGETHER: Duration = Duration::from_millis(50);
/// So long after the host has set a value, the plugin repeating it is no turn.
const ECHO: Duration = Duration::from_millis(500);

/// A parameter of the plugin as it is now: number, name and value.
pub(crate) type Knob = (u32, String, f64);

struct Moving {
    param: u32,
    from: f64,
    held: bool,
    last: Instant,
}

/// Follows the knobs of one plugin while its window is open.
#[derive(Default)]
pub(crate) struct Watch {
    open: bool,
    known: HashMap<u32, (String, f64)>,
    moving: Vec<Moving>,
    /// When the host set a knob, or (`None`) all of them.
    set: HashMap<Option<u32>, Instant>,
}

impl Watch {
    /// The window opens; `knobs` is what it shows.
    pub fn open(&mut self, knobs: Vec<Knob>) {
        self.open = true;
        self.know(knobs);
    }

    /// The window closes: nobody holds a knob any more.
    pub fn close(&mut self) {
        self.open = false;
        for knob in &mut self.moving {
            knob.held = false;
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether no knob moves: the values can be read again ([`Watch::know`]).
    pub fn rests(&self) -> bool {
        self.moving.is_empty()
    }

    /// The values have changed without a hand on them (a preset, a state).
    pub fn know(&mut self, knobs: Vec<Knob>) {
        let knobs = knobs.into_iter();
        self.known = knobs.map(|(id, name, v)| (id, (name, v))).collect();
    }

    /// The host is setting `param` (`None`: all of them, with a state).
    pub fn host_sets(&mut self, param: Option<u32>, value: f64, now: Instant) {
        self.set.retain(|_, at| now.duration_since(*at) < ECHO);
        self.set.insert(param, now);
        self.moving.retain(|k| param.is_some_and(|p| p != k.param));
        if let Some((_, known)) = param.and_then(|p| self.known.get_mut(&p)) {
            *known = value;
        }
    }

    pub fn begin(&mut self, param: u32, now: Instant) {
        if let Some(knob) = self.knob(param, now) {
            knob.held = true;
        }
    }

    pub fn change(&mut self, param: u32, value: f64, now: Instant) {
        let fresh = |k| (self.set.get(&k)).is_some_and(|at| now.duration_since(*at) < ECHO);
        // After a state any value is the host's; of a knob that was set, only that one, which the
        // plugin may have rounded.
        let near = |known: f64| (value - known).abs() <= 0.01 * known.abs().max(1.0);
        let set = (self.known.get(&param)).is_some_and(|(_, known)| near(*known));
        let echo = fresh(None) || (set && fresh(Some(param)));
        let held = self.moving.iter().any(|k| k.param == param);
        if (held || !echo) && value.is_finite() {
            self.knob(param, now);
        }
        if let Some((_, known)) = self.known.get_mut(&param).filter(|_| value.is_finite()) {
            *known = value;
        }
    }

    pub fn end(&mut self, param: u32, now: Instant) {
        if let Some(knob) = self.moving.iter_mut().find(|k| k.param == param) {
            (knob.held, knob.last) = (false, now);
        }
    }

    /// The knob as it moves now; `None` if the window is closed or doesn't show it.
    fn knob(&mut self, param: u32, now: Instant) -> Option<&mut Moving> {
        if let Some(at) = self.moving.iter().position(|k| k.param == param) {
            let knob = self.moving.get_mut(at)?;
            knob.last = now;
            return Some(knob);
        }
        let from = self.known.get(&param).filter(|_| self.open)?.1;
        self.moving.push(Moving {
            param,
            from,
            held: false,
            last: now,
        });
        self.moving.last_mut()
    }

    /// The knobs that have come to rest, with those that moved together with them; empty while
    /// none has. `at_once`: those too that nobody holds but that moved just now.
    pub fn take(&mut self, now: Instant, at_once: bool) -> Vec<Turn> {
        self.moving.sort_by_key(|k| (k.held, k.last));
        let mut end: Option<Instant> = None;
        let count = (self.moving.iter())
            .take_while(|k| {
                let rests = at_once || now.duration_since(k.last) >= REST;
                let along = end.is_some_and(|end| k.last.duration_since(end) <= TOGETHER);
                end = Some(k.last);
                !k.held && (rests || along)
            })
            .count();
        let known = &self.known;
        (self.moving.drain(..count))
            .filter_map(|k| {
                let (name, to) = known.get(&k.param)?;
                let turn = Turn {
                    param: k.param,
                    name: name.trim().to_string(),
                    from: k.from,
                    to: *to,
                };
                (!same(turn.from, turn.to)).then_some(turn)
            })
            .collect()
    }
}

/// Whether two values are one: some plugins count in single precision.
fn same(a: f64, b: f64) -> bool {
    (b - a).abs() <= 1e-6 * a.abs().max(1.0)
}

/// Values on their way to the audio thread. While that takes none (no engine runs), the latest
/// of each knob waits here.
pub(crate) struct Edits {
    queue: rtrb::Producer<(u32, f64)>,
    late: BTreeMap<u32, f64>,
}

impl Edits {
    pub fn new(queue: rtrb::Producer<(u32, f64)>) -> Edits {
        Edits {
            queue,
            late: BTreeMap::new(),
        }
    }

    pub fn send(&mut self, param: u32, value: f64) {
        if !self.late.is_empty() || self.queue.push((param, value)).is_err() {
            self.late.insert(param, value);
        }
    }

    /// Sends what waits, as far as there is room again. Called regularly.
    pub fn send_late(&mut self) {
        while !self.queue.is_full()
            && let Some(edit) = self.late.pop_first()
        {
            let _ = self.queue.push(edit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watch() -> (Watch, Instant) {
        let mut watch = Watch::default();
        watch.open(vec![
            (1, "Cutoff ".into(), 0.5),
            (2, "Drive".into(), 0.0),
            (3, "Mix".into(), 1.0),
        ]);
        (watch, Instant::now())
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn turn(param: u32, name: &str, from: f64, to: f64) -> Turn {
        let name = name.into();
        Turn {
            param,
            name,
            from,
            to,
        }
    }

    #[test]
    fn a_held_knob_is_one_turn_when_it_is_let_go() {
        let (mut w, t) = watch();
        w.begin(1, t);
        w.change(1, 0.6, t + ms(10));
        w.change(1, 0.8, t + ms(5000));
        assert!(w.take(t + ms(9000), false).is_empty(), "still held");
        w.end(1, t + ms(9000));
        assert!(w.take(t + ms(9299), false).is_empty(), "just let go");
        assert!(!w.rests());
        assert_eq!(w.take(t + ms(9300), false), [turn(1, "Cutoff", 0.5, 0.8)]);
        assert!(w.rests());
        // The next one starts where this ended.
        w.change(1, 0.2, t + ms(10_000));
        assert_eq!(w.take(t + ms(10_300), false), [turn(1, "Cutoff", 0.8, 0.2)]);
    }

    #[test]
    fn the_steps_of_a_wheel_are_one_turn() {
        let (mut w, t) = watch();
        for n in 1..=5 {
            let at = t + ms(200 * n);
            w.begin(2, at);
            w.change(2, n as f64 / 10.0, at);
            w.end(2, at);
            assert!(w.take(at + ms(199), false).is_empty());
        }
        assert_eq!(w.take(t + ms(1300), false), [turn(2, "Drive", 0.0, 0.5)]);
    }

    #[test]
    fn what_moves_at_once_goes_together_and_the_rest_by_itself() {
        let (mut w, t) = watch();
        w.change(1, 0.1, t);
        w.change(2, 0.2, t + ms(40));
        w.change(3, 0.3, t + ms(200));
        let both = [turn(1, "Cutoff", 0.5, 0.1), turn(2, "Drive", 0.0, 0.2)];
        assert_eq!(w.take(t + ms(300), false), both);
        assert_eq!(w.take(t + ms(500), false), [turn(3, "Mix", 1.0, 0.3)]);
    }

    #[test]
    fn a_knob_that_just_moved_can_be_taken_at_once_but_not_out_of_the_hand() {
        let (mut w, t) = watch();
        w.begin(1, t);
        w.change(1, 0.1, t);
        w.change(2, 0.2, t + ms(200));
        assert!(w.take(t + ms(201), false).is_empty());
        assert_eq!(w.take(t + ms(201), true), [turn(2, "Drive", 0.0, 0.2)]);
        assert!(!w.rests(), "the other is held");
    }

    #[test]
    fn a_knob_in_the_hand_doesnt_keep_others() {
        let (mut w, t) = watch();
        w.begin(1, t);
        w.change(1, 0.1, t);
        w.change(2, 0.2, t + ms(10));
        assert_eq!(w.take(t + ms(310), false), [turn(2, "Drive", 0.0, 0.2)]);
        // The window closes with the knob in the hand.
        w.close();
        assert!(!w.is_open());
        assert_eq!(w.take(t + ms(320), false), [turn(1, "Cutoff", 0.5, 0.1)]);
    }

    #[test]
    fn what_changed_nothing_or_without_a_window_is_no_turn() {
        let (mut w, t) = watch();
        w.begin(1, t);
        w.change(1, 0.9, t);
        w.change(1, f64::from(0.5f32) + 1e-9, t);
        w.end(1, t);
        w.change(2, f64::NAN, t);
        w.change(77, 0.5, t);
        assert!(w.take(t + ms(400), false).is_empty() && w.rests());
        w.close();
        w.change(1, 0.9, t + ms(500));
        assert!(w.take(t + ms(1000), false).is_empty());
    }

    #[test]
    fn what_the_host_sets_is_no_turn_and_the_next_starts_there() {
        let (mut w, t) = watch();
        w.change(1, 0.9, t);
        w.host_sets(Some(1), 0.5, t + ms(10));
        // The plugin repeats it, rounded.
        w.change(1, 0.505, t + ms(20));
        assert!(w.take(t + ms(400), false).is_empty());
        // Another knob is free, and this one too when a hand takes it.
        w.change(2, 0.4, t + ms(30));
        w.begin(1, t + ms(30));
        w.change(1, 0.7, t + ms(30));
        w.end(1, t + ms(30));
        let both = [turn(1, "Cutoff", 0.505, 0.7), turn(2, "Drive", 0.0, 0.4)];
        let mut turns = w.take(t + ms(400), false);
        turns.sort_by_key(|t| t.param);
        assert_eq!(turns, both);
        // A preset right after it moves it too.
        w.host_sets(Some(1), 0.5, t + ms(500));
        w.change(1, 0.8, t + ms(510));
        assert_eq!(w.take(t + ms(810), false), [turn(1, "Cutoff", 0.5, 0.8)]);
        // A state sets them all.
        w.host_sets(None, 0.0, t + ms(1000));
        w.change(3, 0.1, t + ms(1499));
        assert!(w.take(t + ms(2000), false).is_empty());
        w.change(3, 0.2, t + ms(2000));
        assert_eq!(w.take(t + ms(2300), false), [turn(3, "Mix", 0.1, 0.2)]);
    }

    #[test]
    fn edits_wait_while_the_queue_is_full_and_keep_their_order() {
        let (tx, mut rx) = rtrb::RingBuffer::new(2);
        let mut edits = Edits::new(tx);
        for (param, value) in [(1, 0.1), (1, 0.2), (1, 0.3), (2, 0.4), (1, 0.5)] {
            edits.send(param, value);
        }
        edits.send_late();
        assert_eq!((rx.pop(), rx.pop()), (Ok((1, 0.1)), Ok((1, 0.2))));
        // Room again, but something older waits.
        edits.send(2, 0.6);
        assert!(rx.pop().is_err());
        edits.send_late();
        assert_eq!((rx.pop(), rx.pop()), (Ok((1, 0.5)), Ok((2, 0.6))));
        edits.send(3, 0.7);
        assert_eq!(rx.pop(), Ok((3, 0.7)));
    }
}

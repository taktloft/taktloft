// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! From the pitch wheel to bends, vibrato and the whammy bar.

use std::collections::HashMap;

use model::{Bend, Vibrato};

use crate::smf::{BEND_CENTER, Event, Kind, control};

/// Smaller moves of the wheel, in semitones, are not written.
const AUDIBLE: f32 = 0.15;
/// A vibrato moves the pitch no further than this, and turns at least so often.
const VIBRATO_WIDTH: f32 = 0.6;
const VIBRATO_TURNS: usize = 4;
/// From here on it is a wide one: the player's go 0.25 and 0.5 semitones far.
const WIDE: f32 = 0.375;

/// Where the wheels of a track stand over time.
#[derive(Default)]
pub(crate) struct Wheels(HashMap<u8, Vec<(u64, f32)>>);

/// What a note's part of the wheel means.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Shape {
    pub vibrato: Option<Vibrato>,
    /// The note's bend, or (downwards) the beat's whammy bar.
    pub bend: Option<Bend>,
    pub down: bool,
    /// The wheel moves more than four points can say.
    pub rough: bool,
}

impl Wheels {
    /// Reads the wheel and its range (RPN 0) from the events of a track, in their order.
    pub fn read(events: &[Event]) -> Wheels {
        #[derive(Clone, Copy)]
        struct State {
            rpn: (u8, u8),
            range: f32,
            value: u16,
        }
        let mut wheels: HashMap<u8, Vec<(u64, f32)>> = HashMap::new();
        let mut states: HashMap<u8, State> = HashMap::new();
        for event in events {
            let (Kind::Control { channel, .. } | Kind::Bend { channel, .. }) = event.kind else {
                continue;
            };
            let state = states.entry(channel).or_insert(State {
                rpn: (127, 127),
                range: 2.0,
                value: BEND_CENTER,
            });
            match event.kind {
                Kind::Bend { value, .. } => state.value = value,
                Kind::Control {
                    controller, value, ..
                } => match controller {
                    control::RPN_HIGH => state.rpn.0 = value,
                    control::RPN_LOW => state.rpn.1 = value,
                    control::DATA_ENTRY if state.rpn == (0, 0) => state.range = f32::from(value),
                    _ => continue,
                },
                _ => continue,
            }
            let middle = f32::from(BEND_CENTER);
            let semitones = (f32::from(state.value) - middle) / middle * state.range;
            let wheel = wheels.entry(channel).or_default();
            match wheel.last_mut() {
                Some(last) if last.0 == event.at => last.1 = semitones,
                Some(last) if last.1 == semitones => {}
                None if semitones == 0.0 => {}
                _ => wheel.push((event.at, semitones)),
            }
        }
        Wheels(wheels)
    }

    /// What the wheel of `channel` does from tick `from` to `to`.
    pub fn shape(&self, channel: u8, from: u64, to: u64) -> Shape {
        let Some(wheel) = self.0.get(&channel) else {
            return Shape::default();
        };
        let first = wheel.partition_point(|p| p.0 <= from);
        let last = wheel.partition_point(|p| p.0 < to).max(first);
        let start = first.checked_sub(1).and_then(|i| wheel.get(i));
        let start = start.map_or(0.0, |p| p.1);
        let length = to.saturating_sub(from).max(1) as f32;
        let mut points = vec![(0.0, start)];
        for &(at, value) in wheel.get(first..last).unwrap_or(&[]) {
            points.push(((at - from) as f32 / length * 100.0, value));
        }
        shape(points)
    }
}

/// The shape of a curve: (percent of the note, semitones), each value held until the next.
fn shape(mut points: Vec<(f32, f32)>) -> Shape {
    let Some(&(_, start)) = points.first() else {
        return Shape::default();
    };
    let mut found = Shape::default();
    if turns(&points) >= VIBRATO_TURNS
        && points.iter().all(|p| (p.1 - start).abs() <= VIBRATO_WIDTH)
    {
        let far = points
            .iter()
            .map(|p| (p.1 - start).abs())
            .fold(0.0, f32::max);
        found.vibrato = Some(if far < WIDE {
            Vibrato::Slight
        } else {
            Vibrato::Wide
        });
        points.truncate(1);
    }
    let furthest = |a: f32, b: &(f32, f32)| if b.1.abs() > a.abs() { b.1 } else { a };
    let extreme = points.iter().fold(0.0, furthest);
    if extreme.abs() < AUDIBLE {
        return found;
    }
    found.down = extreme < 0.0;
    if let Some(&(_, end)) = points.last() {
        points.push((100.0, end));
    }
    // The first and the last point, then the one the curve misses most, up to four.
    let mut kept = vec![0, points.len() - 1];
    let worst = |kept: &[usize]| {
        let mut worst = (0.0, 0);
        for pair in kept.windows(2) {
            let &[a, b] = pair else { continue };
            let (Some(&(ta, va)), Some(&(tb, vb))) = (points.get(a), points.get(b)) else {
                continue;
            };
            for (index, &(t, v)) in points.iter().enumerate().take(b).skip(a + 1) {
                let u = if tb > ta { (t - ta) / (tb - ta) } else { 0.0 };
                let miss = (v - (va + (vb - va) * u)).abs();
                if miss > worst.0 {
                    worst = (miss, index);
                }
            }
        }
        worst
    };
    while kept.len() < 4 {
        let (miss, index) = worst(&kept);
        if miss <= AUDIBLE {
            break;
        }
        kept.push(index);
        kept.sort_unstable();
    }
    found.rough = worst(&kept).0 > 3.0 * AUDIBLE;
    let kept: Vec<(f32, f32)> = kept
        .iter()
        .filter_map(|&i| points.get(i))
        // Quarters of a semitone, as they are written, and whole percents.
        .map(|&(t, v)| {
            (
                t.round(),
                (v * 4.0).round() / 4.0 * Bend::VALUE_PER_SEMITONE,
            )
        })
        .collect();
    found.bend = Bend::from_points(&kept);
    found
}

/// How often the curve changes its direction.
fn turns(points: &[(f32, f32)]) -> usize {
    let mut turns = 0;
    let mut up = None;
    for pair in points.windows(2) {
        let &[(_, a), (_, b)] = pair else { continue };
        if a != b && up.replace(b > a).is_some_and(|before| before != (b > a)) {
            turns += 1;
        }
    }
    turns
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bend(at: u64, value: u16) -> Event {
        let channel = 2;
        Event {
            at,
            kind: Kind::Bend { channel, value },
        }
    }

    fn control(controller: u8, value: u8) -> Event {
        let kind = Kind::Control {
            channel: 2,
            controller,
            value,
        };
        Event { at: 0, kind }
    }

    #[test]
    fn a_ramp_of_the_wheel_is_a_bend() {
        // A whole tone up over the first half, with the usual range.
        let mut events: Vec<Event> = (0..=50)
            .map(|k| bend(100 + k, 8192 + k as u16 * 163))
            .collect();
        let shape = Wheels::read(&events).shape(2, 100, 200);
        let points = shape.bend.unwrap().semitone_points();
        assert_eq!(points[0], (0.0, 0.0));
        assert_eq!(*points.last().unwrap(), (1.0, 2.0));
        assert!(
            (points[1].0 - 0.5).abs() < 0.03 && points[1].1 == 2.0,
            "{points:?}"
        );
        assert!(!shape.down && !shape.rough && shape.vibrato.is_none());
        // The next note starts bent; another channel isn't.
        let held = Wheels::read(&events).shape(2, 200, 300).bend.unwrap();
        assert_eq!(held.semitone_points(), [(0.0, 2.0), (1.0, 2.0)]);
        assert_eq!(Wheels::read(&events).shape(1, 100, 200), Shape::default());
        // With a range of an octave it is one, and downwards it is the whammy bar.
        events.splice(0..0, [control(101, 0), control(100, 0), control(6, 12)]);
        events.push(bend(300, 0));
        let wheels = Wheels::read(&events);
        assert_eq!(wheels.shape(2, 200, 300).bend.unwrap().origin.1, 600.0);
        let shape = wheels.shape(2, 300, 400);
        assert_eq!((shape.down, shape.bend.unwrap().origin.1), (true, -600.0));
    }

    #[test]
    fn quick_small_moves_are_a_vibrato() {
        let events: Vec<Event> = (0..40)
            .map(|k| bend(k * 10, if k % 4 < 2 { 8192 } else { 9000 }))
            .collect();
        let shape = Wheels::read(&events).shape(2, 0, 400);
        assert_eq!(shape.vibrato, Some(Vibrato::Slight));
        assert!(shape.bend.is_none());
        let wide: Vec<Event> = (0..40)
            .map(|k| bend(k * 10, if k % 4 < 2 { 8192 } else { 10_200 }))
            .collect();
        let shape = Wheels::read(&wide).shape(2, 0, 400);
        assert_eq!(shape.vibrato, Some(Vibrato::Wide));
        // Far moves are bends, though not all of them can be written.
        let events: Vec<Event> = (0..40)
            .map(|k| bend(k * 10, if k % 4 < 2 { 8192 } else { 16383 }))
            .collect();
        let shape = Wheels::read(&events).shape(2, 0, 400);
        assert!(shape.vibrato.is_none() && shape.bend.is_some() && shape.rough);
    }
}

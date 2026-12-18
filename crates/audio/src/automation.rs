// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Automation on the audio thread (plan §5.3, ADR 0008): volume and pan curves that the graph
//! evaluates once per block and feeds into the mixer's smoothing.
//!
//! A curve is a list of knots (seconds on the transport's clock, a value) joined by straight
//! lines; the player has already turned every curve shape into such lines. Evaluating one is a
//! binary search and a multiplication: nothing allocates, and the arrays the results go into
//! are the graph's own.
//!
//! **Resolution.** The graph asks for the value at the *end* of each block (at most
//! [`crate::MAX_BLOCK`] frames, 21 ms at 48 kHz) and the track's gain follows it through the
//! usual [`crate::mixer::Ramp`], at most 1/512 per sample. A fade therefore runs about one
//! block ahead of the clock at most and is smooth; a jump (a step) is as fast as the ramp
//! (10 ms). After a cue the gains start at the value at the cue's position, without a ramp.

use crate::mixer::{MASTER, db_to_gain};

/// What a lane changes on its channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
    /// In dB, added to the fader's.
    Volume,
    /// -1.0 to 1.0, replacing the fader's.
    Pan,
    DrumVolume(u8),
}

/// A value at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knot {
    pub seconds: f64,
    pub value: f32,
}

/// The curve of one parameter of one channel.
#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    /// Track number in the graph; [`MASTER`] for the master volume.
    pub track: usize,
    pub param: Param,
    /// Sorted by time; at equal times the later one counts from there on.
    pub knots: Vec<Knot>,
}

/// The value of straight lines through `knots` at `seconds`: the first value before the first
/// knot, the last one after the last.
fn value_at(knots: &[Knot], seconds: f64) -> f32 {
    let after = knots.partition_point(|k| k.seconds <= seconds);
    match (after.checked_sub(1).map(|i| knots[i]), knots.get(after)) {
        (None, Some(first)) => first.value,
        (Some(last), None) => last.value,
        (Some(a), Some(b)) => {
            let u = (seconds - a.seconds) / (b.seconds - a.seconds);
            (f64::from(a.value) + (f64::from(b.value) - f64::from(a.value)) * u) as f32
        }
        (None, None) => 0.0,
    }
}

/// All curves of a cue, with the clock they run on: played once, or looped like a
/// [`crate::Sequence`] with the same length and loop start.
#[derive(Clone, Debug, Default)]
pub struct Automation {
    lanes: Vec<Lane>,
    /// Length in frames; 0 for none (never wraps).
    length: u64,
    wrap_to: u64,
    sample_rate: f64,
    clock: Option<std::sync::Arc<dyn crate::PluginClock>>,
}

/// What [`Automation::evaluate`] writes: a gain and a pan per track, and the master gain.
pub struct Levels {
    /// Linear factor on the track's gain (1.0 = none).
    pub gain: Vec<f32>,
    /// A pan that replaces the fader's, or NaN for none.
    pub pan: Vec<f32>,
    /// Linear factor on the master gain.
    pub master: f32,
    pub drums: Vec<Option<[f32; 128]>>,
}

impl Levels {
    /// Room for `tracks` tracks, all neutral.
    pub fn new(tracks: usize) -> Levels {
        Levels {
            gain: vec![1.0; tracks],
            pan: vec![f32::NAN; tracks],
            master: 1.0,
            drums: vec![None; tracks],
        }
    }

    pub fn reset(&mut self) {
        self.gain.fill(1.0);
        self.pan.fill(f32::NAN);
        self.master = 1.0;
        self.drums.fill(None);
    }
}

impl Automation {
    /// Curves played once (their last values hold after the end).
    pub fn once(lanes: Vec<Lane>, sample_rate: f64) -> Automation {
        Automation {
            lanes,
            length: 0,
            wrap_to: 0,
            sample_rate,
            clock: None,
        }
    }

    /// Curves that go back to `loop_from_seconds` after `length_seconds`, like
    /// [`crate::Sequence::looped_with`].
    pub fn looped(
        lanes: Vec<Lane>,
        length_seconds: f64,
        loop_from_seconds: f64,
        sample_rate: f64,
    ) -> Automation {
        let length = ((length_seconds * sample_rate).round() as u64).max(1);
        let wrap_to = ((loop_from_seconds.max(0.0) * sample_rate).round() as u64).min(length - 1);
        Automation {
            lanes,
            length,
            wrap_to,
            sample_rate,
            clock: None,
        }
    }

    pub fn with_clock(mut self, clock: impl crate::PluginClock + 'static) -> Self {
        self.clock = Some(std::sync::Arc::new(clock));
        self
    }

    pub(crate) fn score_position(&self, t: crate::Transport) -> f64 {
        self.clock
            .as_ref()
            .map_or(t.beats / 4., |c| c.score_position(t))
    }
    pub fn transport(&self, position: u64, playing: bool) -> Option<crate::Transport> {
        self.clock
            .as_ref()
            .map(|c| c.at(self.local(position), playing))
    }

    pub fn is_empty(&self) -> bool {
        self.lanes.is_empty()
    }

    pub fn lanes(&self) -> &[Lane] {
        &self.lanes
    }

    /// The frame within the curves at play position `position`.
    fn local(&self, position: u64) -> u64 {
        if self.length == 0 || position < self.length {
            return position;
        }
        let section = self.length - self.wrap_to;
        self.wrap_to + (position - self.length) % section
    }

    /// The values at play position `position` (frames since the cue), written into `out`,
    /// which the caller has reset. Lanes of tracks beyond `out` are ignored.
    pub fn evaluate(&self, position: u64, out: &mut Levels) {
        if self.lanes.is_empty() {
            return;
        }
        let seconds = self.local(position) as f64 / self.sample_rate;
        for lane in &self.lanes {
            if lane.knots.is_empty() {
                continue;
            }
            let value = value_at(&lane.knots, seconds);
            match (lane.track, lane.param) {
                (MASTER, Param::Volume) => out.master = db_to_gain(value),
                (track, Param::Volume) => {
                    if let Some(gain) = out.gain.get_mut(track) {
                        *gain = db_to_gain(value);
                    }
                }
                (track, Param::DrumVolume(key)) => {
                    if key < 128
                        && let Some(lane) = out.drums.get_mut(track)
                    {
                        lane.get_or_insert([1.; 128])[usize::from(key)] = db_to_gain(value);
                    }
                }
                (track, Param::Pan) => {
                    if let Some(pan) = out.pan.get_mut(track) {
                        *pan = value.clamp(-1.0, 1.0);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn knot(seconds: f64, value: f32) -> Knot {
        Knot { seconds, value }
    }

    fn lane(track: usize, param: Param, knots: Vec<Knot>) -> Lane {
        Lane {
            track,
            param,
            knots,
        }
    }

    #[test]
    fn a_volume_lane_gives_a_gain_and_a_pan_lane_a_pan() {
        let lanes = vec![
            lane(0, Param::Volume, vec![knot(0.0, 0.0), knot(2.0, -60.0)]),
            lane(1, Param::Pan, vec![knot(0.0, -1.0), knot(2.0, 1.0)]),
            lane(MASTER, Param::Volume, vec![knot(0.0, -6.0)]),
        ];
        let automation = Automation::once(lanes, 1000.0);
        let mut out = Levels::new(2);
        automation.evaluate(1000, &mut out);
        // Half way down a -60 dB fade: -30 dB.
        assert!((out.gain[0] - db_to_gain(-30.0)).abs() < 1e-6);
        assert_eq!(out.gain[1], 1.0);
        assert!(out.pan[0].is_nan());
        assert_eq!(out.pan[1], 0.0);
        assert!((out.master - db_to_gain(-6.0)).abs() < 1e-6);
        // After the end the last values hold; -60 dB still passes signal.
        out.reset();
        automation.evaluate(10_000, &mut out);
        assert!((out.gain[0] - 0.001).abs() < 1e-8);
        assert_eq!(out.pan[1], 1.0);
        // Lanes of tracks that aren't there are ignored.
        let automation = Automation::once(vec![lane(5, Param::Pan, vec![knot(0.0, 1.0)])], 1000.0);
        out.reset();
        automation.evaluate(0, &mut out);
        assert!(out.pan.iter().all(|p| p.is_nan()));
    }

    #[test]
    fn looped_curves_wrap_to_the_loop_start() {
        // 4 s long, looping back to 2 s: a ramp 0 -> -8 dB over the first 4 s.
        let lanes = vec![lane(
            0,
            Param::Volume,
            vec![knot(0.0, 0.0), knot(4.0, -8.0)],
        )];
        let automation = Automation::looped(lanes, 4.0, 2.0, 1000.0);
        let db = |frame: u64| {
            let mut out = Levels::new(1);
            automation.evaluate(frame, &mut out);
            20.0 * out.gain[0].log10()
        };
        assert!((db(3000) - -6.0).abs() < 1e-3);
        // 5 s is 1 s into the looped section: 3 s on the curve.
        assert!((db(5000) - -6.0).abs() < 1e-3);
        assert!((db(4000) - -4.0).abs() < 1e-3);
        assert!((db(6000) - -4.0).abs() < 1e-3);
    }

    #[test]
    fn an_empty_automation_changes_nothing() {
        let mut out = Levels::new(3);
        Automation::default().evaluate(1234, &mut out);
        assert_eq!(out.gain, [1.0; 3]);
        assert_eq!(out.master, 1.0);
        assert!(Automation::default().is_empty());
    }
}

#[cfg(test)]
#[test]
fn drum_automation_keeps_the_bus_and_other_articulations_at_unity() {
    let a = Automation::once(
        vec![Lane {
            track: 0,
            param: Param::DrumVolume(38),
            knots: vec![
                Knot {
                    seconds: 0.,
                    value: 0.,
                },
                Knot {
                    seconds: 1.,
                    value: -12.,
                },
            ],
        }],
        48000.,
    );
    let mut out = Levels::new(1);
    a.evaluate(24000, &mut out);
    let drums = out.drums[0].unwrap();
    assert_eq!(drums[38], db_to_gain(-6.));
    assert_eq!(drums[36], 1.);
    assert_eq!(out.gain[0], 1.);
    out.reset();
    assert!(out.drums[0].is_none());
}

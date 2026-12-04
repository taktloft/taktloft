// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The mixer's controls: volume, pan, mute and solo per track, and the master volume.
//!
//! The controls are atomics in a [`Mixer`] shared between the main thread (which sets them)
//! and the audio thread (which reads them once per block), so changing a fader never
//! allocates, locks or goes through the command queue. The graph smooths every change
//! ([`Ramp`]): a fader moved in one jump still reaches the output as a ramp of about 10 ms,
//! without clicks.
//!
//! The mixer also keeps the loudest sample of every track and of the master since they were
//! last read ([`Mixer::take_peaks`]), for the level meters: the audio thread raises them with
//! one atomic `fetch_max` per channel and block, the main thread reads and resets them.
//!
//! Where the controls act: after the track's inserts (plugins), before the sum. The master
//! volume acts after the master chain.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// The track number that addresses the master: its chain in [`crate::InsertChange`]s and its
/// volume in automation lanes. Here because both `graph` and `automation` need it, and
/// `graph` uses `automation`.
pub const MASTER: usize = usize::MAX;

/// Gains below this many decibels count as silence (the bottom of a fader).
pub const MIN_DB: f32 = -60.0;

/// Linear gain of a level in decibels; `MIN_DB` and below is exactly silence.
pub fn db_to_gain(db: f32) -> f32 {
    if db <= MIN_DB {
        0.0
    } else {
        10f32.powf(db / 20.0)
    }
}

/// The decibels of a linear gain (`MIN_DB` for silence).
pub fn gain_to_db(gain: f32) -> f32 {
    if gain <= 0.0 {
        MIN_DB
    } else {
        (20.0 * gain.log10()).max(MIN_DB)
    }
}

/// Gains of the left and right channel for a pan from -1.0 (left) to 1.0 (right).
///
/// Constant power: the two gains lie on a quarter circle (`left² + right² = 2`), so the loudness
/// stays the same across the field. They are scaled so the centre has gain 1.0 on both
/// channels, as before there was a pan control; hard to one side that channel is +3 dB and the
/// other is silent.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let pan = if pan.is_finite() {
        pan.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    if pan == 0.0 {
        // Exactly unity, not 0.99999994.
        return (1.0, 1.0);
    }
    let angle = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
    (
        std::f32::consts::SQRT_2 * angle.cos(),
        std::f32::consts::SQRT_2 * angle.sin(),
    )
}

/// One track's controls.
struct Channel {
    /// Linear gain, f32 bits.
    volume: AtomicU32,
    /// -1.0 to 1.0, f32 bits.
    pan: AtomicU32,
    mute: AtomicBool,
    solo: AtomicBool,
    /// Neither silenced by other tracks' solo nor soloable itself (the metronome).
    solo_exempt: AtomicBool,
    /// The loudest sample since the last `take_peaks`, f32 bits (non-negative floats order
    /// like their bit patterns, so `fetch_max` on the bits is a max on the values).
    peak: AtomicU32,
}

impl Channel {
    fn new() -> Channel {
        Channel {
            volume: AtomicU32::new(1.0f32.to_bits()),
            pan: AtomicU32::new(0.0f32.to_bits()),
            mute: AtomicBool::new(false),
            solo: AtomicBool::new(false),
            solo_exempt: AtomicBool::new(false),
            peak: AtomicU32::new(0),
        }
    }
}

/// The controls of every track and the master, shared between threads (wrap in an `Arc`).
pub struct Mixer {
    channels: Box<[Channel]>,
    /// Linear gain, f32 bits.
    master: AtomicU32,
    /// The loudest sample of the left and right master output since the last `take_peaks`.
    master_peak: [AtomicU32; 2],
}

/// Raises a stored peak to `peak`; NaN, infinity and silence change nothing.
fn raise(slot: &AtomicU32, peak: f32) {
    if peak.is_finite() && peak > 0.0 {
        slot.fetch_max(peak.to_bits(), Relaxed);
    }
}

impl Mixer {
    /// Controls for `tracks` tracks: unity volume, centred, nothing muted or soloed.
    pub fn new(tracks: usize) -> Mixer {
        Mixer {
            channels: (0..tracks).map(|_| Channel::new()).collect(),
            master: AtomicU32::new(1.0f32.to_bits()),
            master_peak: [AtomicU32::new(0), AtomicU32::new(0)],
        }
    }

    pub fn len(&self) -> usize {
        self.channels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }

    fn channel(&self, track: usize) -> Option<&Channel> {
        self.channels.get(track)
    }

    /// Linear gain of a track; non-finite or negative values are ignored.
    pub fn set_volume(&self, track: usize, gain: f32) {
        if let Some(c) = self.channel(track)
            && gain.is_finite()
            && gain >= 0.0
        {
            c.volume.store(gain.to_bits(), Relaxed);
        }
    }

    pub fn volume(&self, track: usize) -> f32 {
        self.channel(track)
            .map_or(1.0, |c| f32::from_bits(c.volume.load(Relaxed)))
    }

    /// -1.0 (left) to 1.0 (right).
    pub fn set_pan(&self, track: usize, pan: f32) {
        if let Some(c) = self.channel(track)
            && pan.is_finite()
        {
            c.pan.store(pan.clamp(-1.0, 1.0).to_bits(), Relaxed);
        }
    }

    pub fn pan(&self, track: usize) -> f32 {
        self.channel(track)
            .map_or(0.0, |c| f32::from_bits(c.pan.load(Relaxed)))
    }

    pub fn set_mute(&self, track: usize, mute: bool) {
        if let Some(c) = self.channel(track) {
            c.mute.store(mute, Relaxed);
        }
    }

    pub fn mute(&self, track: usize) -> bool {
        self.channel(track).is_some_and(|c| c.mute.load(Relaxed))
    }

    pub fn set_solo(&self, track: usize, solo: bool) {
        if let Some(c) = self.channel(track) {
            c.solo.store(solo, Relaxed);
        }
    }

    pub fn solo(&self, track: usize) -> bool {
        self.channel(track).is_some_and(|c| c.solo.load(Relaxed))
    }

    /// Marks a track as unaffected by solo (the metronome): other tracks' solo doesn't
    /// silence it, and its own solo doesn't count. Mute still silences it.
    pub fn set_solo_exempt(&self, track: usize, exempt: bool) {
        if let Some(c) = self.channel(track) {
            c.solo_exempt.store(exempt, Relaxed);
        }
    }

    /// Linear gain of the master.
    pub fn set_master(&self, gain: f32) {
        if gain.is_finite() && gain >= 0.0 {
            self.master.store(gain.to_bits(), Relaxed);
        }
    }

    pub fn master(&self) -> f32 {
        f32::from_bits(self.master.load(Relaxed))
    }

    /// Audio thread: a track's loudest sample in this block (after volume and pan).
    pub(crate) fn note_peak(&self, track: usize, peak: f32) {
        if let Some(c) = self.channel(track) {
            raise(&c.peak, peak);
        }
    }

    /// Audio thread: the loudest samples of the master output in this block.
    pub(crate) fn note_master_peak(&self, left: f32, right: f32) {
        raise(&self.master_peak[0], left);
        raise(&self.master_peak[1], right);
    }

    /// The loudest sample (linear, 1.0 is full scale) of every track since the last call, in
    /// `tracks` (cleared and refilled), and of the master's left and right output. Resets
    /// them. Any thread; allocates only if `tracks` has to grow.
    pub fn take_peaks(&self, tracks: &mut Vec<f32>) -> [f32; 2] {
        tracks.clear();
        tracks.extend(
            self.channels
                .iter()
                .map(|c| f32::from_bits(c.peak.swap(0, Relaxed))),
        );
        [
            f32::from_bits(self.master_peak[0].swap(0, Relaxed)),
            f32::from_bits(self.master_peak[1].swap(0, Relaxed)),
        ]
    }

    /// Whether any track that solo applies to is soloed.
    pub fn any_solo(&self) -> bool {
        self.channels
            .iter()
            .any(|c| c.solo.load(Relaxed) && !c.solo_exempt.load(Relaxed))
    }

    /// Whether a track is heard: soloed tracks always are (solo wins over mute); with a solo
    /// somewhere, the others are not; otherwise unmuted ones are. `any_solo` is
    /// [`Mixer::any_solo`], passed in so a block computes it once.
    pub fn audible(&self, track: usize, any_solo: bool) -> bool {
        let Some(c) = self.channel(track) else {
            return true;
        };
        if c.solo_exempt.load(Relaxed) {
            return !c.mute.load(Relaxed);
        }
        c.solo.load(Relaxed) || (!any_solo && !c.mute.load(Relaxed))
    }

    /// The gains a track's left and right channel should have now (0 if it isn't heard).
    pub(crate) fn targets(&self, track: usize, any_solo: bool) -> (f32, f32) {
        self.targets_automated(track, any_solo, 1.0, f32::NAN)
    }

    /// [`Mixer::targets`] with automation (ADR 0008): `gain` multiplies the fader's volume
    /// and `pan`, unless it is NaN, replaces the fader's pan.
    pub(crate) fn targets_automated(
        &self,
        track: usize,
        any_solo: bool,
        gain: f32,
        pan: f32,
    ) -> (f32, f32) {
        if !self.audible(track, any_solo) {
            return (0.0, 0.0);
        }
        let volume = self.volume(track) * gain;
        let pan = if pan.is_nan() { self.pan(track) } else { pan };
        let (left, right) = pan_gains(pan);
        (volume * left, volume * right)
    }
}

/// A gain that follows its target by at most [`Ramp::STEP`] per sample.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ramp {
    current: f32,
}

impl Ramp {
    /// Largest change per sample: a jump from silence to unity takes 512 samples (10.7 ms
    /// at 48 kHz). Louder jumps take proportionally longer.
    pub const STEP: f32 = 1.0 / 512.0;

    /// A ramp that starts at `value` (no ramp-in from silence).
    pub fn at(value: f32) -> Ramp {
        Ramp { current: value }
    }

    #[cfg(test)]
    pub fn current(&self) -> f32 {
        self.current
    }

    /// Adds `input * gain` to `out`, with the gain moving towards `target` (the graph uses
    /// [`Ramp::add_peak`]).
    #[cfg(test)]
    pub fn add(&mut self, out: &mut [f32], input: &[f32], target: f32) {
        self.add_peak(out, input, target);
    }

    /// Like [`Ramp::add`], and returns the largest `|input * gain|` of the block, in the same
    /// pass.
    pub fn add_peak(&mut self, out: &mut [f32], input: &[f32], target: f32) -> f32 {
        let mut peak = 0.0f32;
        if self.current == target {
            if target != 0.0 {
                for (o, x) in out.iter_mut().zip(input) {
                    let y = x * target;
                    *o += y;
                    peak = peak.max(y.abs());
                }
            }
            return peak;
        }
        let mut gain = self.current;
        for (o, x) in out.iter_mut().zip(input) {
            gain = approach(gain, target);
            let y = x * gain;
            *o += y;
            peak = peak.max(y.abs());
        }
        self.current = gain;
        peak
    }

    /// Multiplies `buffer` by the gain, moving towards `target`.
    pub fn scale(&mut self, buffer: &mut [f32], target: f32) {
        if self.current == target {
            if target != 1.0 {
                buffer.iter_mut().for_each(|x| *x *= target);
            }
            return;
        }
        let mut gain = self.current;
        for x in buffer {
            gain = approach(gain, target);
            *x *= gain;
        }
        self.current = gain;
    }

    /// Like [`Ramp::scale`] for two channels that share the gain.
    pub fn scale_stereo(&mut self, left: &mut [f32], right: &mut [f32], target: f32) {
        let mut second = *self;
        self.scale(left, target);
        second.scale(right, target);
    }
}

fn approach(current: f32, target: f32) -> f32 {
    let delta = target - current;
    if delta.abs() <= Ramp::STEP {
        target
    } else {
        current + Ramp::STEP.copysign(delta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_keep_the_loudest_value_and_reset_when_taken() {
        let mixer = Mixer::new(2);
        mixer.note_peak(0, 0.25);
        mixer.note_peak(0, 0.75);
        mixer.note_peak(0, 0.5);
        mixer.note_peak(1, 2.0);
        mixer.note_master_peak(0.1, 0.9);
        mixer.note_master_peak(0.4, 0.2);
        let mut tracks = Vec::new();
        assert_eq!(mixer.take_peaks(&mut tracks), [0.4, 0.9]);
        assert_eq!(tracks, [0.75, 2.0]);
        // Taken: back to silence.
        assert_eq!(mixer.take_peaks(&mut tracks), [0.0, 0.0]);
        assert_eq!(tracks, [0.0, 0.0]);
    }

    #[test]
    fn peaks_ignore_nan_infinity_and_unknown_tracks() {
        let mixer = Mixer::new(1);
        mixer.note_peak(0, 0.5);
        mixer.note_peak(0, f32::NAN);
        mixer.note_peak(0, f32::INFINITY);
        mixer.note_peak(0, -1.0);
        mixer.note_peak(5, 1.0);
        let mut tracks = Vec::new();
        mixer.take_peaks(&mut tracks);
        assert_eq!(tracks, [0.5]);
    }

    #[test]
    fn a_ramp_reports_the_peak_of_the_signal_after_its_gain() {
        let mut ramp = Ramp::at(0.5);
        let mut out = vec![0.0; 4];
        let peak = ramp.add_peak(&mut out, &[1.0, -2.0, 0.5, 0.0], 0.5);
        assert_eq!(peak, 1.0);
        assert_eq!(out, [0.5, -1.0, 0.25, 0.0]);
        // A silent target adds nothing and reports silence.
        let mut silent = Ramp::at(0.0);
        assert_eq!(silent.add_peak(&mut out, &[1.0; 4], 0.0), 0.0);
    }

    #[test]
    fn pan_is_constant_power_with_unity_in_the_centre() {
        assert_eq!(pan_gains(0.0), (1.0, 1.0));
        for i in -20..=20 {
            let (l, r) = pan_gains(i as f32 / 20.0);
            assert!((l * l + r * r - 2.0).abs() < 1e-5, "{i}");
        }
        let (l, r) = pan_gains(-1.0);
        assert!(l > 1.41 && r.abs() < 1e-6);
        let (l, r) = pan_gains(1.0);
        assert!(l.abs() < 1e-6 && r > 1.41);
        // Mirror images, and out of range or garbage input is held to the ends.
        assert!((pan_gains(0.3).0 - pan_gains(-0.3).1).abs() < 1e-6);
        assert_eq!(pan_gains(5.0), pan_gains(1.0));
        assert_eq!(pan_gains(f32::NAN), (1.0, 1.0));
    }

    #[test]
    fn decibels_convert_and_the_bottom_is_silence() {
        assert_eq!(db_to_gain(0.0), 1.0);
        assert!((db_to_gain(-6.0) - 0.5012).abs() < 1e-3);
        assert_eq!(db_to_gain(MIN_DB), 0.0);
        assert_eq!(db_to_gain(-200.0), 0.0);
        assert!((gain_to_db(db_to_gain(3.5)) - 3.5).abs() < 1e-4);
        assert_eq!(gain_to_db(0.0), MIN_DB);
    }

    #[test]
    fn solo_wins_over_mute_and_the_metronome_ignores_solo() {
        let mixer = Mixer::new(4);
        mixer.set_solo_exempt(3, true);
        let heard = |m: &Mixer| -> Vec<bool> {
            let any = m.any_solo();
            (0..4).map(|t| m.audible(t, any)).collect()
        };
        assert_eq!(heard(&mixer), [true, true, true, true]);
        mixer.set_mute(1, true);
        assert_eq!(heard(&mixer), [true, false, true, true]);
        // Solo on track 0: the others go quiet, the metronome stays.
        mixer.set_solo(0, true);
        assert_eq!(heard(&mixer), [true, false, false, true]);
        // A track both muted and soloed is heard.
        mixer.set_solo(1, true);
        assert_eq!(heard(&mixer), [true, true, false, true]);
        // Muting the metronome silences it; soloing it counts for nothing.
        mixer.set_mute(3, true);
        assert_eq!(heard(&mixer), [true, true, false, false]);
        mixer.set_solo(0, false);
        mixer.set_solo(1, false);
        mixer.set_solo(3, true);
        assert_eq!(heard(&mixer), [true, false, true, false]);
        // Unknown tracks are ignored.
        mixer.set_volume(9, 0.5);
        assert!(!mixer.mute(9));
    }

    #[test]
    fn targets_combine_volume_pan_and_audibility() {
        let mixer = Mixer::new(2);
        mixer.set_volume(0, 0.5);
        mixer.set_pan(0, 1.0);
        let (l, r) = mixer.targets(0, false);
        assert!(l.abs() < 1e-6 && (r - 0.5 * std::f32::consts::SQRT_2).abs() < 1e-6);
        mixer.set_mute(0, true);
        assert_eq!(mixer.targets(0, false), (0.0, 0.0));
        mixer.set_volume(0, f32::NAN);
        mixer.set_volume(0, -1.0);
        assert_eq!(mixer.volume(0), 0.5);
    }

    #[test]
    fn automation_scales_the_fader_and_replaces_its_pan() {
        let mixer = Mixer::new(1);
        mixer.set_volume(0, 0.5);
        mixer.set_pan(0, -1.0);
        // Gain on top of the fader, the fader's pan kept (NaN).
        let (l, r) = mixer.targets_automated(0, false, 0.5, f32::NAN);
        assert!((l - 0.25 * std::f32::consts::SQRT_2).abs() < 1e-6 && r.abs() < 1e-6);
        // A pan from the lane wins over the fader's.
        let (l, r) = mixer.targets_automated(0, false, 1.0, 0.0);
        assert_eq!((l, r), (0.5, 0.5));
        // Mute still silences.
        mixer.set_mute(0, true);
        assert_eq!(mixer.targets_automated(0, false, 1.0, 0.0), (0.0, 0.0));
    }

    #[test]
    fn a_ramp_changes_by_a_bounded_step_per_sample() {
        let mut ramp = Ramp::at(0.0);
        let input = vec![1.0; 2000];
        let mut out = vec![0.0; 2000];
        ramp.add(&mut out, &input, 1.0);
        assert!(out[0] > 0.0 && out[0] <= Ramp::STEP * 1.0001);
        for pair in out.windows(2) {
            assert!(pair[1] - pair[0] <= Ramp::STEP * 1.0001);
        }
        assert_eq!(out[511], 1.0);
        assert_eq!(out[1999], 1.0);
        assert_eq!(ramp.current(), 1.0);
    }

    #[test]
    fn a_steady_signal_through_a_jumping_gain_has_bounded_steps_across_blocks() {
        // A full-scale constant (the worst case for clicks) while the gain jumps to zero,
        // in blocks of 100 that continue where the last stopped.
        let mut ramp = Ramp::at(1.0);
        let mut all = Vec::new();
        for _ in 0..8 {
            let mut left = vec![1.0; 100];
            let mut right = vec![1.0; 100];
            ramp.scale_stereo(&mut left, &mut right, 0.0);
            assert_eq!(left, right);
            all.extend(left);
        }
        let mut previous = 1.0;
        for &x in &all {
            assert!((previous - x).abs() <= Ramp::STEP * 1.0001);
            previous = x;
        }
        assert_eq!(all[799], 0.0);
        assert_eq!(ramp.current(), 0.0);
    }
}

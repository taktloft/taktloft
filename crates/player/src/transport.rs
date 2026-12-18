// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plugin timing follows the same unrolled occurrences and rounded loop
//! boundaries as the notes and automation. No score traversal on the audio thread.
use crate::timeline::Timeline;
use audio::{PluginClock, Transport};

#[derive(Debug)]
pub(crate) struct Clock {
    tempo: playback::TempoMap,
    score_starts: Vec<f64>,
    bars: Vec<(f64, f64, timing::TimeSignature)>,
    rate: f64,
    speed: f64,
    first: u64,
    from: f64,
    repeat: Option<(u64, f64)>,
    loop_beats: [f64; 2],
    loop_seconds: [f64; 2],
}
impl Clock {
    pub fn new(t: &Timeline, rate: f64) -> Self {
        let p = &t.performance;
        let bars = p
            .bars
            .iter()
            .enumerate()
            .map(|(i, b)| (p.bar_seconds[i], b.start.to_f64() * 4., t.signatures[i]))
            .collect();
        let range = t.looping.map(|(a, b)| [a, b]).unwrap_or_default();
        let frame = |s| (t.at(s) * rate).round() as u64;
        Self {
            score_starts: {
                let mut lengths = vec![0.; p.bars.iter().map(|b| b.bar + 1).max().unwrap_or(0)];
                for b in &p.bars {
                    lengths[b.bar] = b.length.to_f64();
                }
                let mut start = 0.;
                for x in &mut lengths {
                    let len = *x;
                    *x = start;
                    start += len;
                }
                p.bars.iter().map(|b| lengths[b.bar]).collect()
            },
            tempo: p.tempo.clone(),
            bars,
            rate,
            speed: t.speed,
            first: frame(t.from),
            from: t.from,
            repeat: t
                .looping
                .filter(|_| t.starts_inside_loop())
                .map(|(a, b)| (frame(b), a)),
            loop_beats: range.map(|s| p.tempo.position(s) * 4.),
            loop_seconds: range.map(|s| s / t.speed),
        }
    }
}
impl PluginClock for Clock {
    fn score_position(&self, t: Transport) -> f64 {
        if t.bar < 0 {
            return 0.;
        }
        self.score_starts
            .get(t.bar as usize)
            .copied()
            .unwrap_or_default()
            + (t.beats - t.bar_start) / 4.
    }
    fn at(&self, local: u64, playing: bool) -> Transport {
        let (origin, start) = self
            .repeat
            .filter(|(f, _)| local >= *f)
            .unwrap_or((self.first, self.from));
        let delta = (local as f64 - origin as f64) / self.rate;
        let seconds = start + delta * self.speed;
        let lookup = seconds.max(start);
        let bpm = self.tempo.qpm_at_seconds(lookup) * self.speed;
        let beats = self.tempo.position(lookup) * 4. + delta.min(0.) * bpm / 60.;
        let index = self
            .bars
            .partition_point(|(s, _, _)| *s <= lookup + 0.5 * self.speed / self.rate)
            .saturating_sub(1);
        let (_, mut bar_start, sig) = self.bars.get(index).copied().unwrap_or((
            0.,
            0.,
            timing::TimeSignature {
                numerator: 4,
                denominator: 4,
            },
        ));
        let mut bar = index as i32;
        if delta < 0. {
            let width = 4. * f64::from(sig.numerator) / f64::from(sig.denominator.max(1));
            if width > 0. {
                let diff = ((beats - bar_start) / width).floor().min(0.);
                bar_start += diff * width;
                bar += diff as i32;
            }
        }
        Transport {
            playing,
            bpm,
            seconds: seconds / self.speed,
            beats,
            bar,
            bar_start,
            numerator: sig.numerator,
            denominator: sig.denominator,
            loop_beats: self.loop_beats,
            loop_seconds: self.loop_seconds,
        }
    }
}

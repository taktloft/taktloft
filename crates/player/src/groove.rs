// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Destructive note rewrites would also change the printed score. Apply feel
//! to the compiled drum performance before choosing kit or GM plugin playback.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct Groove {
    pub track: usize,
    pub grid: u32,
    pub quantize: f64,
    pub swing: f64,
    pub unit: u32,
    pub random: f64,
    pub nudge: f64,
    pub human: f64,
}
impl Groove {
    pub(crate) fn valid(&self) -> bool {
        matches!(
            self.grid,
            1 | 2 | 3 | 4 | 6 | 8 | 12 | 16 | 24 | 32 | 48 | 64 | 96
        ) && matches!(self.unit, 8 | 16 | 32)
            && [self.quantize, self.swing, self.random, self.human]
                .iter()
                .all(|v| (0.0..=100.0).contains(v))
            && self.nudge.abs() <= 100.
    }
}
impl crate::plan::Plan {
    pub(crate) fn groove(&mut self, values: &[Groove]) {
        let p = &mut self.timeline.performance;
        for part in p.parts.iter_mut().filter(|part| part.drums) {
            let Some(g) = values.iter().find(|g| g.track == part.track && g.valid()) else {
                continue;
            };
            for (i, n) in part.notes.iter_mut().enumerate() {
                let bar = p
                    .bar_seconds
                    .partition_point(|s| *s <= n.start + 1e-8)
                    .saturating_sub(1);
                let Some(b) = p.bars.get(bar) else { continue };
                let pos = p.tempo.position(n.start) - b.start.to_f64();
                let step = 1. / g.grid as f64;
                let mut t = pos + ((pos / step).round() * step - pos) * g.quantize * 0.01;
                let unit = 1. / g.unit as f64;
                let phase = (t / unit).rem_euclid(2.);
                t += unit * (1. - (phase - 1.).abs()) * g.swing / 300.;
                let noise = |seed: u32| {
                    let mut x = (i as u32).wrapping_mul(2654435761) ^ seed ^ u32::from(n.key);
                    x ^= x >> 16;
                    x = x.wrapping_mul(0x7feb352d);
                    x ^= x >> 15;
                    f64::from(x) / f64::from(u32::MAX) * 2. - 1.
                };
                let feel = noise(1234) * (g.random * 0.30 + g.human * 0.12) + g.nudge;
                let shifted = if (t - pos).abs() < 1e-9 {
                    n.start
                } else {
                    p.tempo.seconds(
                        b.start + timing::Rational::new((t * 96000.).round() as i64, 96000),
                    )
                };
                let end = p.bar_seconds[bar + 1];
                n.start = (shifted + feel * 0.001)
                    .clamp(p.bar_seconds[bar], (end - 0.0001).max(p.bar_seconds[bar]));
                n.velocity =
                    (n.velocity * (1. + (noise(93649) * g.human * 0.002) as f32)).clamp(0., 1.);
            }
            part.notes.sort_by(|a, b| a.start.total_cmp(&b.start));
        }
    }
}

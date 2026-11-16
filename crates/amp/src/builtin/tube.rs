// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-FileCopyrightText: 2009, 2010 Hermann Meyer, James Warden, Andreas Degert
// SPDX-FileCopyrightText: 2011 Pete Shorthose
// SPDX-License-Identifier: GPL-3.0-or-later

//! A 12AX7 triode gain stage, after Guitarix's tube model.
//!
//! Provenance: the circuit and the way it is computed follow Guitarix (GPL-2.0-or-later,
//! combined here under GPL-3.0-or-later): `tools/tube_transfer.py` (© 2009, 2010 Hermann
//! Meyer, James Warden, Andreas Degert; © 2011 Pete Shorthose) tabulates the plate voltage of
//! a common-cathode stage as a function of the grid drive, with Norman Koren's triode equation
//! and a grid-current law from the Virtual Air Guitar project; `guitarix.lib` (`tubestageF`)
//! feeds the cathode voltage back through a lowpass (the bypass capacitor). We compute the
//! table here at start-up instead of shipping Guitarix's generated tables. See ADR 0005,
//! "Built-in amp", and `knowledge/dsp-amp-modelling.md`.

use std::sync::OnceLock;

/// Supply voltage at the plate resistor (V).
const V_PLUS: f64 = 250.0;
/// Plate resistor (Ω).
const R_PLATE: f64 = 100e3;

/// Koren's 12AX7 parameters (Guitarix `tube_transfer.py`).
const MU: f64 = 100.0;
const KX: f64 = 1.4;
const KG1: f64 = 1060.0;
const KP: f64 = 600.0;
const KVB: f64 = 300.0;

/// The table covers grid drives from −`RANGE` to +`RANGE` volts; beyond it the stage is cut
/// off (negative) or held by grid current (positive), so the curve is flat there.
const RANGE: f64 = 6.0;
const POINTS: usize = 2401;

/// Plate current (A) of a 12AX7 after Koren's equation.
fn plate_current(vgk: f64, vpk: f64) -> f64 {
    let z = KP * (1.0 / MU + vgk / (KVB + vpk * vpk).sqrt());
    // ln(1 + e^z) without overflow.
    let softplus = if z > 30.0 { z } else { z.exp().ln_1p() };
    let e1 = vpk / KP * softplus;
    if e1 > 0.0 {
        2.0 * e1.powf(KX) / KG1
    } else {
        0.0
    }
}

/// Grid current (A) when the grid is driven positive (Virtual Air Guitar's law).
fn grid_current(vgk: f64) -> f64 {
    (7.75 * vgk - 10.3).exp()
}

/// Root of an increasing function on `[lo, hi]` by bisection.
fn solve(mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if f(mid) > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Plate voltage for a drive `vi` behind a grid resistor `ri`.
fn plate_voltage(vi: f64, ri: f64) -> f64 {
    let vgk = solve(vi - 100.0, vi, |v| v + ri * grid_current(v) - vi);
    solve(0.0, V_PLUS, |vp| {
        vp + R_PLATE * plate_current(vgk, vp) - V_PLUS
    })
}

/// Plate voltage as a function of grid drive, sampled evenly.
pub(crate) struct TubeTable {
    data: Vec<f32>,
}

impl TubeTable {
    fn new(ri: f64) -> TubeTable {
        let data = (0..POINTS)
            .map(|i| {
                let vi = -RANGE + 2.0 * RANGE * i as f64 / (POINTS - 1) as f64;
                plate_voltage(vi, ri) as f32
            })
            .collect();
        TubeTable { data }
    }

    /// The table for a stage whose grid resistor is `ri`: 68 kΩ (first stage) or 250 kΩ
    /// (later stages), as in Guitarix. Built once per process (a few milliseconds).
    pub(crate) fn get(ri: GridResistor) -> &'static TubeTable {
        static TABLES: OnceLock<[TubeTable; 2]> = OnceLock::new();
        let tables = TABLES.get_or_init(|| [TubeTable::new(68e3), TubeTable::new(250e3)]);
        match ri {
            GridResistor::R68k => &tables[0],
            GridResistor::R250k => &tables[1],
        }
    }

    /// Plate voltage for grid drive `v` (linear interpolation, clamped to the table).
    #[inline]
    pub(crate) fn lookup(&self, v: f32) -> f32 {
        let scale = (POINTS - 1) as f32 / (2.0 * RANGE as f32);
        let x = ((v + RANGE as f32) * scale).clamp(0.0, (POINTS - 2) as f32);
        let i = x as usize;
        let frac = x - i as f32;
        let a = self.data[i];
        let b = self.data[i + 1];
        a + (b - a) * frac
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GridResistor {
    R68k,
    R250k,
}

/// One common-cathode 12AX7 stage. Input and output are in volts: the input is the grid
/// drive, the output the plate voltage's swing around its resting point (inverted, as in the
/// circuit).
#[derive(Clone)]
pub(crate) struct Triode {
    table: &'static TubeTable,
    /// `Rk / Rp`: turns the plate resistor's voltage drop into the cathode voltage.
    rk_over_rp: f32,
    /// One-pole coefficient of the cathode bypass capacitor.
    bypass: f32,
    /// Cathode voltage (state) and its resting value.
    vk: f32,
    vk_rest: f32,
    vp_rest: f32,
}

impl Triode {
    /// `rk`: cathode resistor (Ω); `bypass_hz`: corner of the cathode bypass capacitor
    /// (`1 / (2π·Rk·Ck)`; low = fully bypassed, more gain in the bass); `fs`: the rate the
    /// stage runs at.
    pub(crate) fn new(ri: GridResistor, rk: f64, bypass_hz: f64, fs: f64) -> Triode {
        let table = TubeTable::get(ri);
        let rk_over_rp = rk / R_PLATE;
        // Resting point: the cathode voltage that the plate current through Rk produces.
        let vk_rest = solve(0.0, 10.0, |vk| {
            vk - (V_PLUS - f64::from(table.lookup(-vk as f32))) * rk_over_rp
        });
        let vp_rest = table.lookup(-vk_rest as f32);
        Triode {
            table,
            rk_over_rp: rk_over_rp as f32,
            bypass: one_pole_coefficient(bypass_hz, fs),
            vk: vk_rest as f32,
            vk_rest: vk_rest as f32,
            vp_rest,
        }
    }

    #[inline]
    pub(crate) fn process(&mut self, grid: f32) -> f32 {
        let vp = self.table.lookup(grid - self.vk);
        let target = (V_PLUS as f32 - vp) * self.rk_over_rp;
        self.vk += self.bypass * (target - self.vk);
        vp - self.vp_rest
    }

    pub(crate) fn reset(&mut self) {
        self.vk = self.vk_rest;
    }

    /// Resting cathode voltage (V), for tests.
    #[cfg(test)]
    pub(crate) fn bias(&self) -> f32 {
        self.vk_rest
    }
}

/// Coefficient `a` of a one-pole lowpass `y += a·(x − y)` with corner `hz` at rate `fs`.
pub(crate) fn one_pole_coefficient(hz: f64, fs: f64) -> f32 {
    (1.0 - (-2.0 * std::f64::consts::PI * hz / fs).exp()) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_falls_and_saturates() {
        let t = TubeTable::get(GridResistor::R68k);
        // Plate voltage falls as the grid rises.
        let mut last = f32::INFINITY;
        for i in -60..=60 {
            let v = t.lookup(i as f32 * 0.1);
            assert!(v <= last + 1e-3, "{i}: {v} after {last}");
            last = v;
        }
        // Cut off near the supply, held by grid current well above ground.
        assert!(t.lookup(-6.0) > 245.0);
        let low = t.lookup(6.0);
        assert!(low > 5.0 && low < 120.0, "{low}");
        // Beyond the table: flat.
        assert_eq!(t.lookup(20.0), t.lookup(6.0));
    }

    #[test]
    fn the_stage_has_the_gain_of_a_12ax7() {
        // Fully bypassed cathode (1.5 kΩ): a small signal gets ~35 dB (μ·Rp/(Rp+ra) with
        // ra ≈ 60 kΩ gives about 60×).
        let fs = 192_000.0;
        let mut stage = Triode::new(GridResistor::R68k, 1500.0, 3.0, fs);
        assert!(stage.bias() > 0.8 && stage.bias() < 2.0, "{}", stage.bias());
        let (mut peak_in, mut peak_out) = (0.0f32, 0.0f32);
        for n in 0..(fs as usize / 10) {
            let x = 0.01 * (2.0 * std::f32::consts::PI * 1000.0 * n as f32 / fs as f32).sin();
            let y = stage.process(x);
            if n > fs as usize / 20 {
                peak_in = peak_in.max(x.abs());
                peak_out = peak_out.max(y.abs());
            }
        }
        let gain = peak_out / peak_in;
        assert!(gain > 40.0 && gain < 80.0, "gain {gain}");
    }
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deterministic noise for how a player varies (#606): the same seed, channel and position
//! always give the same value, so a performance doesn't depend on the order its notes are
//! drawn in, nor on where playback starts, and a track plays the same every time.

/// A random value in [−1, 1) for a knot (SplitMix64 finalizer).
pub fn hash(seed: u32, channel: u32, i: i64) -> f64 {
    let mut z = (u64::from(seed) << 32 | u64::from(channel))
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(i as u64);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

/// A smooth random curve between −1 and 1: random values at whole `x`, joined by cosine
/// interpolation. The same `seed`, `channel` and `x` always give the same value.
pub fn smooth_noise(seed: u32, channel: u32, x: f64) -> f64 {
    let i = x.floor();
    let f = x - i;
    let a = hash(seed, channel, i as i64);
    let b = hash(seed, channel, i as i64 + 1);
    let w = 0.5 - 0.5 * (std::f64::consts::PI * f).cos();
    a + (b - a) * w
}

/// The seed of everything random about a track (its player and, for the guitar engine, its
/// instrument), taken from the track's ID, not its place in the score: a track sounds the
/// same in every export, after it is moved and when other tracks are added or removed, and
/// two tracks playing the same part are two different players. Never 0.
pub fn track_seed(origin: u64, counter: u32) -> u32 {
    let mixed = hash(origin as u32 ^ (origin >> 32) as u32, counter, 0x7A11);
    ((mixed + 1.0) * f64::from(u32::MAX / 2)) as u32 | 1
}

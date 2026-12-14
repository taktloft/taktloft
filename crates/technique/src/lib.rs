// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the playback compiler (`crates/playback`) and the guitar engine (`crates/guitar`)
//! must agree on, in one copy: how a written technique turns into notes. They use only
//! [`timing`], so both sit above them without depending on each other (ADR 0009, #465).
//!
//! - [`repeat`]: trills and tremolo picking, one written note performed as many short ones;
//! - [`curve`]: per-note curves of pitch and loudness (bends, whammy bar, slides, vibrato,
//!   fades);
//! - [`harmonic`]: which partial a harmonic sounds;
//! - [`noise`]: the deterministic noise players' variations are drawn from (#606).

pub mod curve;
pub mod harmonic;
pub mod noise;
pub mod repeat;

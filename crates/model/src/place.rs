// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A place in the music, as the editor names one to the player.

use timing::Rational;

use crate::Id;

/// What starts at one time in one bar of one staff: what an edit is heard by (#768).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeatPlace {
    pub staff: Id,
    /// A master bar ID, or the ID of a local bar of a meter region.
    pub bar: Id,
    /// From the bar start, in whole notes.
    pub offset: Rational,
}

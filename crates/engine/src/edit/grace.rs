// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Grace notes (#797): a technique of a beat like any other. The beat keeps its notes, its
//! effects and its note value, and takes no room in the bar.

use model::{BeatProperties, Duration, Grace, NoteValue};

/// Makes the beat a grace beat, played as `grace` says, or a normal one again. A new grace beat
/// is a sixteenth, or shorter if it was.
pub(crate) fn set(p: &mut BeatProperties, grace: Option<Grace>) {
    if grace.is_some() && p.grace.is_none() {
        let sixteenth = Duration {
            value: NoteValue::Sixteenth,
            dots: 0,
            tuplet: None,
        };
        if p.duration.length() > sixteenth.length() {
            p.duration = sixteenth;
        }
        p.marks.grace_by_value = true;
    }
    p.grace = grace;
    p.marks.grace_by_value &= grace.is_some();
}

/// Gives the beat a note value. A grace beat is heard for it from then on, also an imported one.
pub(crate) fn set_duration(p: &mut BeatProperties, duration: Duration) {
    p.marks.grace_by_value |= p.grace.is_some() && p.duration != duration;
    p.duration = duration;
}

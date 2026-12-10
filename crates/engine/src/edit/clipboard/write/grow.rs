// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Making room for a paste that runs past the end of the song (#469): the bars it needs are
//! appended, so nothing of the clip is cut off.

use document::{Document, Error, Op};
use model::{Id, MasterBarProperties, TripletFeel};
use timing::{Rational, TimeSignature};

use crate::edit::cursor::staff_of;

use super::super::Clip;

/// How far the paste reaches into the song's bars.
pub(super) enum Reach {
    /// Bar to bar: the clip's bars go into the bars from timeline index `first` on.
    Bars { first: usize },
    /// By time: from `t0` for the clip's length.
    Time { t0: Rational },
}

/// Appends the bars the paste of `clip` onto `staves` needs at the end of the song. A new bar
/// takes the meter of the clip bar that lands in it (whole bars), else the meter of the song's
/// last bar; its key is the last bar's, and it has no repeats, jumps or other marks, as
/// `insert_bars` makes them.
pub(super) fn append_missing_bars(
    doc: &mut Document,
    clip: &Clip,
    staves: &[Id],
    reach: Reach,
) -> Result<(), Error> {
    let score = doc.score();
    let Some(last) = score.master_bars.last() else {
        return Ok(());
    };
    // The clip bar each appended bar receives: the bars the song has from the paste on come
    // first. With a clip of beats there are none and every new bar takes the last bar's meter.
    let mut needed = 0usize;
    let mut first_new_clip_bar = 0usize;
    for &staff_id in staves {
        let Some((_, staff)) = staff_of(score, staff_id) else {
            continue;
        };
        let timeline = score.staff_timeline(staff);
        let (count, from_clip_bar) = match reach {
            Reach::Bars { first } => {
                let have = timeline.len().saturating_sub(first);
                (clip.master.len().saturating_sub(have), have)
            }
            Reach::Time { t0 } => {
                let end = t0 + clip.length;
                let song_end = timeline
                    .last()
                    .map_or(Rational::ZERO, |b| b.start + b.time_signature.bar_length());
                // The clip bar the song's end falls in, for the new bars' meters.
                let have = clip_bar_at(clip, song_end - t0);
                let mut at = song_end;
                let mut count = 0;
                while at < end {
                    at += meter(clip, have + count, last.time_signature).bar_length();
                    count += 1;
                }
                (count, have)
            }
        };
        if count > needed {
            needed = count;
            first_new_clip_bar = from_clip_bar;
        }
    }
    if needed == 0 {
        return Ok(());
    }
    let bars = (0..needed)
        .map(|j| MasterBarProperties {
            time_signature: meter(clip, first_new_clip_bar + j, last.time_signature),
            key_signature: last.key_signature,
            repeat_start: false,
            repeat_end: None,
            alternate_endings: 0,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel: TripletFeel::None,
            double_bar: false,
            free_time: false,
        })
        .collect();
    doc.apply(Op::InsertMasterBars { before: None, bars })?;
    Ok(())
}

/// The meter of the clip's bar `i` (whole bars), else `fallback`.
fn meter(clip: &Clip, i: usize, fallback: TimeSignature) -> TimeSignature {
    if clip.whole_bars {
        clip.master.get(i).map_or(fallback, |p| p.time_signature)
    } else {
        fallback
    }
}

/// The first clip bar that starts at or after `offset` (whole notes into the clip): the one a
/// bar appended there receives. Always 0 for a clip of beats.
fn clip_bar_at(clip: &Clip, offset: Rational) -> usize {
    if !clip.whole_bars {
        return 0;
    }
    let mut at = Rational::ZERO;
    for (i, properties) in clip.master.iter().enumerate() {
        if offset <= at {
            return i;
        }
        at += properties.time_signature.bar_length();
    }
    clip.master.len()
}

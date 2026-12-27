// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The playback compiler's timeline for the guitar engine (#465): which beats of a guitar or
//! bass track sound when. The engine (`crates/guitar`) performs them ([`guitar::score`]) and
//! knows nothing of repeats, tempo maps or bar feel; this is where they meet.

use std::ops::Range;

use ::guitar::score::{BarSlots, Error, Options, Performance, Slot, compile_slots};
use model::Score;
use playback::staff::StaffBars;
use playback::{BarFeel, Occurrence, bars_once, beat_times};
use timing::Rational;

/// The beats of `score.tracks[track]` (first staff) in the bars `range` of `bars` (all bars in
/// the order they are played), as they sound: triplet feel, grace notes, the section's groove and hairpins applied, and inside a meter
/// region the region's local bars that start in each master bar. Empty if the track has no
/// staff.
pub fn bar_slots<'a>(
    score: &'a Score,
    track: usize,
    bars: &[Occurrence],
    range: Range<usize>,
) -> Vec<BarSlots<'a>> {
    let Some(staff) = score.tracks.get(track).and_then(|t| t.staves.first()) else {
        return Vec::new();
    };
    let staff_bars = StaffBars::new(score, staff);
    let hairpins = playback::hairpin::ramps(score, staff);
    let mut times = Vec::new();
    range
        .map(|index| {
            let occurrence = &bars[index];
            let feel = BarFeel::of(score, occurrence.bar, occurrence.length);
            let placed_bars = staff_bars.in_master(occurrence.bar);
            let mut slots = Vec::new();
            for (placed, voice, around) in staff_bars.voices(score, bars, index) {
                let beat_unit =
                    Rational::new(1, i64::from(placed.time_signature.denominator.max(1)));
                beat_times(
                    &feel,
                    &placed.within(occurrence),
                    voice,
                    &around,
                    &mut times,
                );
                slots.extend(times.iter().map(|time| {
                    Slot {
                        voice,
                        beat: time.beat,
                        offset: time.offset,
                        start: time.start,
                        end: time.end,
                        beat_unit,
                        gain: time.gain,
                        hairpin: voice
                            .beats
                            .get(time.beat)
                            .and_then(|beat| hairpins.get(&beat.id))
                            .map(|ramp| (ramp.start, ramp.end)),
                    }
                }));
            }
            BarSlots {
                start: occurrence.start,
                end: occurrence.end(),
                bars: placed_bars.iter().map(|p| p.bar).collect(),
                slots,
            }
        })
        .collect()
}

/// Compiles `bars` (master bar indices) of `score.tracks[track]` (first staff), played once
/// in order with the score's tempo, starting at 0 seconds: for tools that render a bit of a
/// track without the player (`tonecheck`).
pub fn compile_once(
    score: &Score,
    track: usize,
    bars: Range<usize>,
    sample_rate: u32,
    options: &Options,
) -> Result<Performance, Error> {
    let once = bars_once(score, bars);
    let slots = bar_slots(score, track, &once.bars, 0..once.bars.len());
    compile_slots(
        score,
        track,
        &slots,
        &|position| once.tempo.seconds(position),
        sample_rate,
        options,
    )
}

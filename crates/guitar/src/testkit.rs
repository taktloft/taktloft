// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the tests need to play bars of a score: the playback compiler's timeline, which the
//! engine itself doesn't know (#465). Like the player's `guitar_score::compile_once`, which
//! tools use; a crate that depends on `guitar` can't give its unit tests that, because their
//! types would differ from the ones under test.

use std::ops::Range;

use model::Score;
use playback::staff::StaffBars;
use playback::{BarFeel, bars_once, beat_times};
use timing::Rational;

use crate::score::{BarSlots, Error, Options, Performance, Slot, compile_slots};

/// Compiles `bars` (master bar indices) of `score.tracks[track]` (first staff), played once
/// in order with the score's tempo, starting at 0 seconds.
pub fn compile(
    score: &Score,
    track: usize,
    bars: Range<usize>,
    sample_rate: u32,
    options: &Options,
) -> Result<Performance, Error> {
    let once = bars_once(score, bars);
    let mut slots = Vec::new();
    if let Some(staff) = score.tracks.get(track).and_then(|t| t.staves.first()) {
        let staff_bars = StaffBars::new(score, staff);
        let hairpins = playback::hairpin::ramps(score, staff);
        let mut times = Vec::new();
        for (index, occurrence) in once.bars.iter().enumerate() {
            let feel = BarFeel::of(score, occurrence.bar, occurrence.length);
            let placed_bars = staff_bars.in_master(occurrence.bar);
            let mut bar_slots = Vec::new();
            for (placed, voice, around) in staff_bars.voices(score, &once.bars, index) {
                let beat_unit =
                    Rational::new(1, i64::from(placed.time_signature.denominator.max(1)));
                beat_times(
                    &feel,
                    &placed.within(occurrence),
                    voice,
                    &around,
                    &mut times,
                );
                bar_slots.extend(times.iter().map(|time| {
                    Slot {
                        voice,
                        beat: time.beat,
                        offset: time.offset,
                        start: time.start,
                        end: time.end,
                        beat_unit,
                        gain: time.gain,
                        hairpin: hairpins
                            .get(&voice.beats[time.beat].id)
                            .map(|ramp| (ramp.start, ramp.end)),
                    }
                }));
            }
            slots.push(BarSlots {
                start: occurrence.start,
                end: occurrence.end(),
                bars: placed_bars.iter().map(|p| p.bar).collect(),
                slots: bar_slots,
            });
        }
    }
    compile_slots(
        score,
        track,
        &slots,
        &|position| once.tempo.seconds(position),
        sample_rate,
        options,
    )
}

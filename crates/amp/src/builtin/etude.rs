// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The guitar engine's étude played once, as the DI signal the presets' tests run on. The
//! engine doesn't know the playback compiler's timeline (#465), so this puts the étude's bars
//! on it (the player does that for the real thing; `amp` can't depend on `player`, even for
//! its tests, which would make a cycle).

use guitar::score::{BarSlots, Options, Performance, Slot, compile_slots};
use model::Score;
use playback::staff::StaffBars;
use playback::{BarFeel, bars_once, beat_times};
use timing::Rational;

/// `track` of `score` (first staff), bars `bars`, played once at the score's tempo, 48 kHz.
pub fn compile(score: &Score, track: usize, bars: std::ops::Range<usize>) -> Performance {
    let once = bars_once(score, bars);
    let staff = &score.tracks[track].staves[0];
    let staff_bars = StaffBars::new(score, staff);
    let mut times = Vec::new();
    let mut slots = Vec::new();
    for (index, occurrence) in once.bars.iter().enumerate() {
        let feel = BarFeel::of(score, occurrence.bar, occurrence.length);
        let placed_bars = staff_bars.in_master(occurrence.bar);
        let mut bar_slots = Vec::new();
        for (placed, voice, around) in staff_bars.voices(score, &once.bars, index) {
            let beat_unit = Rational::new(1, i64::from(placed.time_signature.denominator.max(1)));
            beat_times(
                &feel,
                &placed.within(occurrence),
                voice,
                &around,
                &mut times,
            );
            bar_slots.extend(times.iter().map(|time| Slot {
                voice,
                beat: time.beat,
                offset: time.offset,
                start: time.start,
                end: time.end,
                beat_unit,
                gain: time.gain,
                hairpin: None,
            }));
        }
        slots.push(BarSlots {
            start: occurrence.start,
            end: occurrence.end(),
            bars: placed_bars.iter().map(|p| p.bar).collect(),
            slots: bar_slots,
        });
    }
    compile_slots(
        score,
        track,
        &slots,
        &|position| once.tempo.seconds(position),
        48_000,
        &Options::default(),
    )
    .expect("the étude compiles")
}

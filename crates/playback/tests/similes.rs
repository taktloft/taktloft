// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A simile sign (#179) plays what the bars it repeats play.

use std::path::Path;

use model::{Score, Simile};
use playback::Performance;
use proptest::prelude::*;

/// The song with the repeated bars written out in place of the signs, without hairpins: those
/// look at the beats of the next bar as it is written.
fn written_out(mut score: Score) -> (Score, Score) {
    for staff in score.tracks.iter_mut().flat_map(|t| &mut t.staves) {
        let voices = staff.bars.iter_mut().flat_map(|b| &mut b.voices);
        for beat in voices.flat_map(|v| &mut v.beats) {
            beat.marks.hairpin = None;
        }
    }
    let mut out = score.clone();
    for (track, own) in out.tracks.iter_mut().zip(&score.tracks) {
        for (staff, own) in track.staves.iter_mut().zip(&own.staves) {
            for index in 0..staff.bars.len() {
                let sign = score.simile(own, index);
                let from = sign.and_then(|s| index.checked_sub(s.back()));
                if let Some(from) = from {
                    // Already written out, if that is a sign too.
                    staff.bars[index].voices = staff.bars[from].voices.clone();
                }
                staff.bars[index].simile = None;
            }
        }
    }
    (score, out)
}

fn same(score: Score) -> Result<usize, TestCaseError> {
    let (signs, out) = written_out(score);
    let (a, b) = (Performance::compile(&signs), Performance::compile(&out));
    prop_assert_eq!(&a.bar_seconds, &b.bar_seconds);
    let mut count = 0;
    for (a, b) in a.parts.iter().zip(&b.parts) {
        prop_assert_eq!(format!("{:?}", a.notes), format!("{:?}", b.notes));
        count += a.notes.len();
    }
    Ok(count)
}

#[test]
fn a_guitar_pro_song_with_signs_plays_on() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp");
    let file = std::fs::read(dir.join("simile-mark.gp")).unwrap();
    let score = io_gp::import(&file).unwrap().score;
    let bars = &score.tracks[0].staves[0].bars;
    let written: usize = bars
        .iter()
        .flat_map(|b| b.beats())
        .map(|b| b.notes.len())
        .sum();
    let played = same(score).unwrap();
    assert!(written > 0 && played > written, "{played} of {written}");
}

/// The metronome and the beat of the playhead don't look at what a bar holds.
#[test]
fn the_beats_go_on_through_a_sign() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp");
    let file = std::fs::read(dir.join("simile-mark.gp")).unwrap();
    let score = io_gp::import(&file).unwrap().score;
    let staff = &score.tracks[0].staves[0];
    let performance = Performance::compile(&score);
    let mut signs = 0;
    for (k, occurrence) in performance.bars.iter().enumerate() {
        if score.simile(staff, occurrence.bar).is_none() {
            continue;
        }
        signs += 1;
        let clicks = performance.metronome(k..k + 1);
        assert_eq!(clicks.len(), performance.beats_of(k) as usize);
        for (beat, click) in (1..).zip(&clicks) {
            let cursor = performance.locate(click.start).unwrap();
            assert_eq!(
                (cursor.bar, performance.beat_at(&cursor).0),
                (occurrence.bar, beat)
            );
        }
    }
    assert!(signs > 0);
}

proptest! {
    #[test]
    fn a_sign_plays_like_the_bars_written_out(score in testgen::score()) {
        same(score)?;
    }

    /// Signs in every bar but the first: each plays the first one again.
    #[test]
    fn signs_after_signs_play_the_first_bar(mut score in testgen::score()) {
        for staff in score.tracks.iter_mut().flat_map(|t| &mut t.staves) {
            for bar in staff.bars.iter_mut().skip(1) {
                bar.voices.clear();
                bar.simile = Some(Simile::Single);
            }
        }
        same(score)?;
    }
}

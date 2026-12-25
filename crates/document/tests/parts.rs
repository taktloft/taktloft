// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is left of a song when only some of its tracks are kept ([`Score::keep_tracks`]).

use model::{Bar, Score};
use proptest::prelude::*;

/// The tracks without their first bars.
fn later_bars(score: &Score, tracks: &[usize]) -> Vec<Vec<Bar>> {
    let staves = tracks.iter().flat_map(|&t| &score.tracks[t].staves);
    staves.map(|s| s.bars[1..].to_vec()).collect()
}

/// Whether note values can fill any rest of the pickup: 32nds, or a usual tuplet's.
fn sayable(song: &Score) -> bool {
    let den = song.bar_length(0).den();
    let staves = song.tracks.iter().flat_map(|t| &t.staves);
    let voices = staves
        .filter_map(|s| s.bars.first())
        .flat_map(|b| &b.voices);
    let mut left = voices.map(|v| (song.bar_length(0) - v.length()).den());
    let fine = |den: i64| den.trailing_zeros() > 5 || den >> den.trailing_zeros() > 15;
    !fine(den) && !left.any(fine)
}

proptest! {
    /// The bars of a part start where they do in the whole song, and only its first bar can
    /// get rests.
    #[test]
    fn a_part_starts_its_bars_with_the_song(
        song in testgen::score(),
        choice in prop::collection::vec(any::<bool>(), 8),
    ) {
        let count = song.tracks.len();
        let wanted: Vec<usize> = (0..count).filter(|&t| choice[t % choice.len()]).collect();
        let mut part = song.clone();
        part.keep_tracks(&wanted);
        let ids = |score: &Score| -> Vec<_> { score.tracks.iter().map(|t| t.id).collect() };
        let kept: Vec<_> = wanted.iter().map(|&t| song.tracks[t].id).collect();
        prop_assert_eq!(ids(&part), kept);
        let all: Vec<usize> = (0..wanted.len()).collect();
        prop_assert_eq!(later_bars(&part, &all), later_bars(&song, &wanted));
        if !wanted.is_empty() && sayable(&song) {
            prop_assert_eq!(part.master_bar_starts(), song.master_bar_starts());
        }
    }
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! MIDI has no fermatas (#175): the file is slower as long as one holds.

use std::path::Path;

use model::{Fermata, FermataKind, Score};
use timing::Rational;

/// The tempo of the file again as (bar, place in the bar, quarters per minute).
fn tempos(score: &Score) -> Vec<(usize, Rational, f64)> {
    let file = io_midi::export(score.clone(), None, &mut |_| true).unwrap();
    let back = io_midi::import(&file).unwrap().score;
    let changes = back.tempo_changes.iter();
    changes
        .map(|c| (c.bar, c.offset, c.quarters_per_minute.round()))
        .collect()
}

#[test]
fn a_fermata_is_a_slower_tempo_until_the_next_note() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp");
    let file = std::fs::read(dir.join("anacrusis.gp")).unwrap();
    let mut score = io_gp::import(&file).unwrap().score;
    let start = (0, Rational::ZERO, 120.0);
    assert_eq!(tempos(&score), [start]);
    let quarter = Rational::new(1, 4);
    score.master_bars[1].fermatas = vec![Fermata::new(quarter, FermataKind::Medium)];
    let half = Rational::new(1, 2);
    assert_eq!(
        tempos(&score),
        [start, (1, quarter, 60.0), (1, half, 120.0)]
    );
    // It holds where a gradual change is on its way too.
    score.tempo_changes[0].ramp_to_next = true;
    let mut faster = score.tempo_changes[0].clone();
    faster.id = model::IdGen::new(77).next_id();
    (faster.bar, faster.offset) = (1, Rational::new(3, 4));
    faster.quarters_per_minute = 170.0;
    faster.ramp_to_next = false;
    score.tempo_changes.push(faster);
    // From 120 to 170 in 5 quarters: 150 where the fermata begins, 160 where it ends.
    let found = tempos(&score);
    assert!(found.contains(&(1, quarter, 75.0)), "{found:?}");
    assert!(found.contains(&(1, half, 160.0)), "{found:?}");
}

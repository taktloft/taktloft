// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Simile signs (#179): in the middle of the bar, or on the line between the two bars.

use model::Simile;

use super::*;

/// Four bars; these have a sign and no beats.
fn with_signs(signs: &[(usize, Simile)]) -> Score {
    let mut score = guitar_score(4);
    for &(bar, simile) in signs {
        let bar = &mut score.tracks[0].staves[0].bars[bar];
        bar.voices.clear();
        bar.simile = Some(simile);
    }
    score
}

/// The middle (x, y) of each such sign in a column.
fn middles(column: &Column, sign: Smufl) -> Vec<(f32, f32)> {
    let glyph = GlyphId::from(sign);
    let bbox = glyph.metrics().bbox;
    let found = column.display.glyphs.iter().filter(|g| g.glyph == glyph);
    found
        .map(|g| {
            let x = g.x + (bbox[0] + bbox[2]) / 2.0 * g.size;
            (x, g.y + (bbox[1] + bbox[3]) / 2.0 * g.size)
        })
        .collect()
}

#[test]
fn a_single_sign_is_in_the_middle_of_its_bar_on_both_staves() {
    let score = with_signs(&[(2, Simile::Single)]);
    let layout = all_columns(&score);
    let column = layout.column(2).unwrap();
    let signs = middles(column, Smufl::Repeat1Bar);
    assert_eq!(signs.len(), 2);
    for (&(x, y), staff) in signs.iter().zip(layout.staves()) {
        assert!(
            (x - column.width / 2.0).abs() < 0.01,
            "{x} of {}",
            column.width
        );
        assert!((y - (staff.top + staff.bottom()) / 2.0).abs() < 0.01);
    }
    assert!(middles(layout.column(1).unwrap(), Smufl::Repeat1Bar).is_empty());
}

#[test]
fn a_double_sign_is_on_the_line_between_its_bars() {
    let both = [(2, Simile::DoubleFirst), (3, Simile::DoubleSecond)];
    let layout = all_columns(&with_signs(&both));
    let first = layout.column(2).unwrap();
    let signs = middles(first, Smufl::Repeat2Bars);
    assert_eq!(signs.len(), 2);
    assert!(signs.iter().all(|s| (s.0 - first.width).abs() < 0.2));
    assert!(middles(layout.column(3).unwrap(), Smufl::Repeat2Bars).is_empty());
    // Half of it is none.
    let layout = all_columns(&with_signs(&both[..1]));
    assert!(middles(layout.column(2).unwrap(), Smufl::Repeat2Bars).is_empty());
}

#[test]
fn a_bar_with_a_sign_is_wide_enough_for_it() {
    let layout = all_columns(&with_signs(&[(1, Simile::Single)]));
    let bbox = GlyphId::from(Smufl::Repeat1Bar).metrics().bbox;
    let sign = (bbox[2] - bbox[0]) * crate::column::MUSIC;
    assert!(layout.column(1).unwrap().width > sign + 2.0);
}

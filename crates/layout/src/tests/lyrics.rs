// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lyrics below the staff.

use super::*;

#[test]
fn lyrics_get_lines_below_the_standard_staff_and_a_hyphen_between_syllables() {
    let mut score = guitar_score(2);
    let before = Layout::new(&score, Options::default());
    let staff = score.tracks[0].staves[0].id;
    let bar_id = score.master_bars[0].id;
    assert!(before.lanes()[0].lyrics.is_none());

    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    beats[0].lyrics = vec!["Hel-".to_string()];
    beats[1].lyrics = vec!["lo".to_string()];
    assert!(
        before.bar_needs_new_lanes(&score, staff, bar_id),
        "the first syllable needs its lane"
    );
    let layout = all_columns(&score);
    assert!(!layout.bar_needs_new_lanes(&score, staff, bar_id));
    // Standard notation above the tab: the lyrics go below the standard staff.
    let lanes = layout.lanes();
    assert_eq!(lanes[0].lyric_lines, 1);
    assert!(lanes[1].lyrics.is_none());
    let baseline = lanes[0].lyrics.expect("a lyric lane");
    assert!(baseline > layout.staves()[0].bottom());
    assert!(baseline < layout.staves()[1].top, "between the two staves");
    assert!(layout.staves()[1].top > before.staves()[1].top);
    // No lyrics in a plain staff's technique lanes.
    assert_eq!(lanes[1].techniques(), crate::Lanes::default());

    let column = layout.column(0).unwrap();
    let on_line = |g: &&crate::display::GlyphItem| (g.y - baseline).abs() < 0.01;
    let drawn: Vec<_> = column.display.glyphs.iter().filter(on_line).collect();
    assert_eq!(drawn.len(), 5, "Hel and lo");
    let hyphens: Vec<_> = column
        .display
        .quads
        .iter()
        .filter(|q| (q.y1 - (baseline - 0.35)).abs() < 0.01)
        .collect();
    assert_eq!(hyphens.len(), 1);
    // The hyphen lies between the two syllables: right of "Hel", left of "lo".
    let h = glyph_x(&drawn, 'H');
    let l = glyph_x(&drawn[3..], 'l');
    assert!(hyphens[0].x1 > h && hyphens[0].x2 < l);

    // A second line needs more room.
    score.tracks[0].staves[0].bars[0].voices[0].beats[2].lyrics =
        vec![String::new(), "x".to_string()];
    assert!(layout.bar_needs_new_lanes(&score, staff, bar_id));
    let layout = all_columns(&score);
    assert_eq!(layout.lanes()[0].lyric_lines, 2);

    // Without standard notation the lyrics sit below the tab.
    score.tracks[0].notation = Notation::TAB_ONLY;
    let layout = {
        let mut layout = Layout::new(&score, Options::default());
        layout.lay_out(&score, 0..1);
        layout
    };
    assert_eq!(layout.staves().len(), 1);
    let lyrics = layout.lanes()[0].lyrics.unwrap();
    assert!(lyrics > layout.staves()[0].bottom());
}

fn glyph_x(glyphs: &[&crate::display::GlyphItem], character: char) -> f32 {
    glyphs
        .iter()
        .find(|g| g.glyph == text_glyph(character))
        .expect("the character")
        .x
}

#[test]
fn a_melisma_extender_is_a_line_and_scores_without_lyrics_are_unchanged() {
    let mut score = guitar_score(1);
    let plain = all_columns(&score);
    let plain_height = plain.height();
    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    beats[0].lyrics = vec!["la".to_string()];
    beats[1].lyrics = vec!["_".to_string()];
    let layout = all_columns(&score);
    assert!(layout.height() > plain_height);
    let baseline = layout.lanes()[0].lyrics.unwrap();
    let column = layout.column(0).unwrap();
    // "_" itself is not written; its line is.
    assert_eq!(glyph_count(column, text_glyph('_')), 0);
    assert!(
        column
            .display
            .quads
            .iter()
            .any(|q| (q.y1 - (baseline - 0.25)).abs() < 0.01 && q.x2 > q.x1)
    );
}

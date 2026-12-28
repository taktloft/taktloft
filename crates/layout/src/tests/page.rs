// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The page view: systems, justification and breaking again after an edit.

use super::*;

pub(super) fn paged(score: &Score, width: f32) -> Layout {
    let mut layout = Layout::new(score, Options::default());
    layout.set_page(score, width);
    layout
}

#[test]
fn systems_cover_every_bar_once_and_none_is_wider_than_the_view() {
    let score = guitar_score(40);
    let width = 120.0;
    let layout = paged(&score, width);
    let systems = layout.systems();
    assert!(systems.len() > 3, "{} systems", systems.len());
    assert_eq!(systems[0].first, 0);
    assert_eq!(systems.last().unwrap().end, 40);
    for pair in systems.windows(2) {
        assert_eq!(pair[0].end, pair[1].first);
    }
    for (k, system) in systems.iter().enumerate() {
        assert!(system.end > system.first);
        assert!(
            system.width <= width + 1e-3,
            "system {k} is {} wide",
            system.width
        );
        // The first system's first column has its own clef; the others get a start.
        assert_eq!(system.start_width == 0.0, k == 0);
        assert!(system.scale >= 1.0);
    }
}

#[test]
fn systems_are_justified_except_the_last_which_stretches_a_little() {
    let score = guitar_score(40);
    let width = 120.0;
    let layout = paged(&score, width);
    let systems = layout.systems();
    let (last, others) = systems.split_last().unwrap();
    for system in others {
        // Stretched to the full width, give or take the cap.
        assert!(
            (system.width - width).abs() < 0.01 || system.scale >= 1.99,
            "{system:?}"
        );
    }
    assert!(last.scale <= 1.3 + 1e-4, "{last:?}");
    // The offsets are consistent with the widths.
    let offsets = layout.offsets();
    assert_eq!(offsets.len(), 41);
    for system in systems {
        assert_eq!(offsets[system.first], system.start_width);
        assert!(
            offsets[system.first..system.end]
                .windows(2)
                .all(|w| w[0] < w[1])
        );
    }
}

#[test]
fn a_stretched_column_keeps_its_glyphs_and_widens_only_the_space_between_beats() {
    let score = guitar_score(40);
    let mut layout = paged(&score, 120.0);
    let (_, system) = layout.system_of(1).unwrap();
    assert!(system.scale > 1.0);
    layout.ensure_shown(&score, &[1]);
    let natural = layout.column(1).unwrap().clone();
    let shown = layout.shown_column(1).unwrap();
    assert_eq!(shown.display.glyphs.len(), natural.display.glyphs.len());
    assert_eq!(shown.fixed, natural.fixed);
    let expected = natural.fixed + (natural.width - natural.fixed) * system.scale;
    assert!((shown.width - expected).abs() < 1e-3);
    for (a, b) in natural.beats.iter().zip(&shown.beats) {
        let x = natural.fixed + (a.x - natural.fixed) * system.scale;
        assert!((b.x - x).abs() < 1e-3);
        // A note's head is as wide as before.
        assert!(((b.x1 - b.x0) - (a.x1 - a.x0)).abs() < 1e-3);
    }
    // A wide view fits everything in one system, stretched at most a little.
    let wide = paged(&score, 5000.0);
    assert!(wide.systems().len() == 1 || wide.systems().last().unwrap().scale <= 1.3 + 1e-4);
}

#[test]
fn a_system_starts_with_clefs_and_the_key_but_the_time_signature_only_where_it_changes() {
    let mut score = guitar_score(40);
    score
        .stylesheet
        .set_switch(model::Switch::GuitarClefEight, true);
    for bar in &mut score.master_bars[..20] {
        bar.key_signature.accidentals = 2;
    }
    let mut layout = paged(&score, 120.0);
    let systems = layout.systems().to_vec();
    assert!(systems.len() > 4);
    let mut keyed = 0;
    for system in &systems[1..] {
        let start = layout.start_column(system.first).unwrap();
        // A clef on the standard staff and the tab clef.
        assert_eq!(glyph_count(start, Smufl::GClef8vb), 1);
        assert_eq!(glyph_count(start, Smufl::SixStringTabClef), 1);
        assert_eq!(glyph_count(start, Smufl::TimeSig4), 0, "no time signature");
        assert!((start.width - system.start_width).abs() < 1e-4);
        // The key in force: sharps while the previous bar has them.
        let sharps = glyph_count(start, Smufl::AccidentalSharp);
        assert_eq!(sharps, if system.first <= 20 { 2 } else { 0 });
        keyed += sharps;
        // The column itself draws no clef: it follows the start.
        layout.ensure_shown(&score, &[system.first]);
        let first = layout.shown_column(system.first).unwrap();
        assert_eq!(glyph_count(first, Smufl::GClef8vb), 0);
        assert_eq!(glyph_count(first, Smufl::TimeSig4), 0);
    }
    assert!(keyed > 0);
    // The song's first column has its clef, key and time signature itself.
    layout.ensure_shown(&score, &[0]);
    let first = layout.shown_column(0).unwrap();
    assert_eq!(glyph_count(first, Smufl::GClef8vb), 1);
    assert_eq!(
        glyph_count(first, Smufl::TimeSig4),
        4,
        "two staves, two digits"
    );
}

#[test]
fn an_ending_that_goes_on_in_the_next_system_continues_its_bracket() {
    let mut score = guitar_score(40);
    for bar in &mut score.master_bars[8..14] {
        bar.alternate_endings = 0b1;
    }
    let layout = paged(&score, 100.0);
    let y = layout.system_lanes().volta.unwrap();
    let mut continued = 0;
    for system in layout.systems().to_vec().iter().skip(1) {
        let start = layout.start_column(system.first).unwrap();
        let line = start.display.quads.iter().any(|q| {
            q.y1 == y && q.y2 == y && q.x1 == 0.0 && (q.x2 - system.start_width).abs() < 1e-3
        });
        let inside = (9..14).contains(&system.first);
        assert_eq!(line, inside, "system at bar {}", system.first);
        continued += usize::from(line);
    }
    assert!(continued > 0, "the test needs a break inside the ending");
}

#[test]
fn an_edit_breaks_again_from_its_system_and_agrees_with_a_fresh_break() {
    let mut score = guitar_score(60);
    let mut layout = paged(&score, 120.0);
    // Wide bars early on push bars into the next systems.
    let beats = &mut score.tracks[0].staves[0].bars[2].voices[0].beats;
    for (k, beat) in beats.iter_mut().enumerate() {
        beat.notes[0].pitch = fretted(k as u8, 12 + k as u8);
    }
    let bar_id = score.master_bars[2].id;
    let changed = layout.relayout_bar(&score, bar_id);
    let first = *changed.first().unwrap();
    let last = *changed.last().unwrap();
    let updated = layout.rebreak(&score, first..last + 1);
    assert!(!updated.is_empty());
    let fresh = paged(&score, 120.0);
    for index in 0..fresh.systems().len() {
        assert_eq!(
            layout.placement(index),
            fresh.placement(index),
            "system {index}"
        );
    }
    assert_eq!(layout.systems(), fresh.systems());
    assert_eq!(layout.offsets(), fresh.offsets());
}

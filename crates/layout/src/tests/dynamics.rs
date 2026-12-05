// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dynamics under the staff.

use super::*;

/// Sets the dynamics of the beats of bar `bar` of the first staff.
pub(super) fn set_dynamics(score: &mut Score, bar: usize, dynamics: &[Dynamic]) {
    let beats = &mut score.tracks[0].staves[0].bars[bar].voices[0].beats;
    for (beat, &dynamic) in beats.iter_mut().zip(dynamics) {
        beat.dynamic = dynamic;
    }
}

#[test]
fn dynamics_are_drawn_under_the_standard_staff_where_they_change() {
    let plain = Layout::new(&guitar_score(2), Options::default());
    assert!(plain.lanes().iter().all(|l| l.dynamics.is_none()));

    let mut score = guitar_score(2);
    set_dynamics(
        &mut score,
        0,
        &[Dynamic::MF, Dynamic::F, Dynamic::F, Dynamic::P],
    );
    set_dynamics(
        &mut score,
        1,
        &[Dynamic::P, Dynamic::MF, Dynamic::MF, Dynamic::MF],
    );
    let layout = all_columns(&score);
    let (standard, tab) = (layout.staves()[0], layout.staves()[1]);
    let baseline = layout.lanes()[0].dynamics.expect("a dynamics lane");
    assert!(baseline > standard.bottom() + 2.0 && baseline < tab.top);
    assert!(
        layout.lanes()[1].dynamics.is_none(),
        "not under the tab too"
    );
    // The tab moves down only if the room below the standard staff isn't enough.
    assert!(tab.top >= plain.staves()[1].top);

    // Bar 1: f where it changes (the first mf isn't drawn), then p.
    let first = layout.column(0).unwrap();
    assert_eq!(glyph_count(first, Smufl::DynamicForte), 1);
    assert_eq!(glyph_count(first, Smufl::DynamicPiano), 1);
    assert_eq!(glyph_count(first, Smufl::DynamicMF), 0);
    let mark = first
        .display
        .glyphs
        .iter()
        .find(|g| g.glyph == Smufl::DynamicForte.into())
        .unwrap();
    assert_eq!(mark.y, baseline);
    // Bar 2: p goes on from bar 1, mf comes back once.
    let second = layout.column(1).unwrap();
    assert_eq!(glyph_count(second, Smufl::DynamicPiano), 0);
    assert_eq!(glyph_count(second, Smufl::DynamicMF), 1);
}

#[test]
fn rests_carry_no_dynamic() {
    let mut score = guitar_score(1);
    set_dynamics(
        &mut score,
        0,
        &[Dynamic::F, Dynamic::FF, Dynamic::F, Dynamic::F],
    );
    score.tracks[0].staves[0].bars[0].voices[0].beats[1]
        .notes
        .clear();
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::DynamicForte), 1);
    assert_eq!(glyph_count(column, Smufl::DynamicFF), 0);
}

#[test]
fn dynamics_go_under_the_tab_without_standard_notation_and_under_drums() {
    let mut score = guitar_score(1);
    set_dynamics(&mut score, 0, &[Dynamic::PP]);
    score.tracks[0].notation = Notation::TAB_ONLY;
    let mut tab_only = Layout::new(&score, Options::default());
    let tab = tab_only.staves()[0];
    assert_eq!(tab.kind, StaffKind::Tab);
    assert!(tab_only.lanes()[0].dynamics.expect("a dynamics lane") > tab.bottom());
    tab_only.lay_out(&score, 0..1);
    assert_eq!(
        glyph_count(tab_only.column(0).unwrap(), Smufl::DynamicPP),
        1
    );

    let mut ids = IdGen::default();
    let mut hits: Vec<Beat> = (0..4)
        .map(|_| {
            beat(
                &mut ids,
                NoteValue::Quarter,
                &[NotePitch::Drum { piece: 0 }],
            )
        })
        .collect();
    hits[2].dynamic = Dynamic::FFF;
    let drums = Score {
        master_bars: vec![master_bar(&mut ids, ts(4, 4))],
        tracks: vec![track(&mut ids, InstrumentKind::Drums, vec![bar(hits)])],
        ..Score::default()
    };
    let layout = all_columns(&drums);
    assert_eq!(layout.staves()[0].kind, StaffKind::Percussion);
    assert!(layout.lanes()[0].dynamics.expect("a dynamics lane") > layout.staves()[0].bottom());
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::DynamicFFF), 1);
    assert_eq!(
        glyph_count(column, Smufl::DynamicMF),
        1,
        "back to mf after it"
    );
}

#[test]
fn the_stylesheet_hides_dynamics_and_a_first_dynamic_needs_new_lanes() {
    let plain = guitar_score(1);
    let layout = Layout::new(&plain, Options::default());
    let mut score = plain.clone();
    set_dynamics(&mut score, 0, &[Dynamic::P]);
    let (staff, bar) = (score.tracks[0].staves[0].id, score.master_bars[0].id);
    assert!(layout.bar_needs_new_lanes(&score, staff, bar));

    score
        .stylesheet
        .set_switch(model::Switch::HideDynamics, true);
    let hidden = all_columns(&score);
    assert!(hidden.lanes().iter().all(|l| l.dynamics.is_none()));
    assert_eq!(
        glyph_count(hidden.column(0).unwrap(), Smufl::DynamicPiano),
        0
    );
    assert_eq!(
        hidden.staves(),
        Layout::new(&plain, Options::default()).staves()
    );
    let mut plain_hidden = plain;
    plain_hidden
        .stylesheet
        .set_switch(model::Switch::HideDynamics, true);
    let layout = Layout::new(&plain_hidden, Options::default());
    assert!(!layout.bar_needs_new_lanes(&score, staff, bar));
}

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

/// Every beat of these bars of a staff is a rest from here on.
fn rests(score: &mut Score, track: usize, bars: std::ops::Range<usize>) {
    for bar in &mut score.tracks[track].staves[0].bars[bars] {
        for beat in bar.voices.iter_mut().flat_map(|v| &mut v.beats) {
            beat.notes.clear();
        }
    }
}

/// The whole of bar `bar` in one dynamic, in the voice at `voice` of a track's first staff.
fn set_bar(score: &mut Score, track: usize, bar: usize, voice: usize, dynamic: Dynamic) {
    for beat in &mut score.tracks[track].staves[0].bars[bar].voices[voice].beats {
        beat.dynamic = dynamic;
    }
}

fn marks(layout: &Layout, column: usize) -> [usize; 3] {
    [Smufl::DynamicPiano, Smufl::DynamicMF, Smufl::DynamicForte]
        .map(|glyph| glyph_count(layout.column(column).unwrap(), glyph))
}

/// After every edit the layout is what laying out the whole song anew gives.
fn assert_fresh(layout: &Layout, score: &Score) {
    let fresh = all_columns(score);
    for index in 0..score.master_bars.len() {
        assert_eq!(layout.column(index), fresh.column(index), "column {index}");
    }
}

#[test]
fn a_changed_dynamic_redraws_the_mark_after_bars_of_rests() {
    // f, 70 bars of rests, f (no mark), f.
    let mut score = guitar_score(73);
    for bar in 0..73 {
        set_bar(&mut score, 0, bar, 0, Dynamic::F);
    }
    rests(&mut score, 0, 1..71);
    let mut layout = all_columns(&score);
    let original = score.clone();
    assert_eq!(marks(&layout, 71), [0, 0, 0]);

    let edited = score.master_bars[0].id;
    set_bar(&mut score, 0, 0, 0, Dynamic::P);
    // Only the edited bar and the one with the next note, not the rests between or after.
    assert_eq!(layout.relayout_bar(&score, edited), vec![0, 71]);
    assert_eq!(marks(&layout, 71), [0, 0, 1]);
    assert_fresh(&layout, &score);

    // Undo takes it away again.
    assert_eq!(layout.relayout_bar(&original, edited), vec![0, 71]);
    assert_eq!(marks(&layout, 71), [0, 0, 0]);
    assert_fresh(&layout, &original);
}

#[test]
fn an_edit_that_keeps_the_dynamic_in_force_lays_out_nothing_further_on() {
    let mut score = guitar_score(6);
    for bar in 0..6 {
        set_bar(&mut score, 0, bar, 0, Dynamic::F);
    }
    rests(&mut score, 0, 1..4);
    let mut layout = all_columns(&score);
    let edited = score.master_bars[0].id;
    // Another dynamic inside the bar, the same at its end.
    set_dynamics(&mut score, 0, &[Dynamic::P, Dynamic::P]);
    assert_eq!(layout.relayout_bar(&score, edited), vec![0]);
    assert_fresh(&layout, &score);
    // A target that isn't laid out yet is left for later.
    let mut partial = Layout::new(&score, Options::default());
    partial.lay_out(&score, 0..2);
    set_bar(&mut score, 0, 0, 0, Dynamic::P);
    assert_eq!(partial.relayout_bar(&score, edited), vec![0]);
    assert!(partial.column(4).is_none());
}

#[test]
fn notes_deleted_from_and_entered_into_a_bar_change_the_dynamic_after_it() {
    // mf bar 1 (nothing drawn), f bar 2, rests, f bar 5.
    let mut score = guitar_score(5);
    set_bar(&mut score, 0, 1, 0, Dynamic::F);
    set_bar(&mut score, 0, 4, 0, Dynamic::F);
    rests(&mut score, 0, 2..4);
    let with_notes = score.clone();
    let mut layout = all_columns(&score);
    assert_eq!(marks(&layout, 4), [0, 0, 0]);
    let edited = score.master_bars[1].id;

    rests(&mut score, 0, 1..2);
    assert_eq!(layout.relayout_bar(&score, edited), vec![1, 4]);
    assert_eq!(marks(&layout, 4), [0, 0, 1]);
    assert_fresh(&layout, &score);

    assert_eq!(layout.relayout_bar(&with_notes, edited), vec![1, 4]);
    assert_eq!(marks(&layout, 4), [0, 0, 0]);
    assert_fresh(&layout, &with_notes);
}

#[test]
fn each_voice_and_staff_has_its_own_next_note() {
    // Two tracks; the first has a second voice. All f in bar 1, then rests: the first voice
    // comes back in bar 4, the second in bar 5, the other track in bar 6.
    let mut score = guitar_score(7);
    let mut ids = IdGen::new(77);
    let mut other = score.tracks[0].clone();
    other.id = ids.next_id();
    for staff in &mut other.staves {
        staff.id = ids.next_id();
    }
    for bar in &mut score.tracks[0].staves[0].bars {
        let mut second = bar.voices[0].clone();
        second.slot = 1;
        bar.voices.push(second);
    }
    score.tracks.push(other);
    for bar in 0..7 {
        for (track, voice) in [(0, 0), (0, 1), (1, 0)] {
            set_bar(&mut score, track, bar, voice, Dynamic::F);
            let back = [3, 4, 5][track * 2 + voice];
            if (1..back).contains(&bar) {
                for beat in &mut score.tracks[track].staves[0].bars[bar].voices[voice].beats {
                    beat.notes.clear();
                }
            }
        }
    }
    let original = score.clone();
    let edited = score.master_bars[0].id;
    let changed = |edits: &[(usize, usize)]| {
        let mut score = original.clone();
        for &(track, voice) in edits {
            set_bar(&mut score, track, 0, voice, Dynamic::P);
        }
        let mut layout = all_columns(&original);
        let there = layout.relayout_bar(&score, edited);
        assert_fresh(&layout, &score);
        let back = layout.relayout_bar(&original, edited);
        assert_fresh(&layout, &original);
        assert_eq!(there, back, "undo");
        there
    };
    assert_eq!(changed(&[(0, 0)]), vec![0, 3]);
    assert_eq!(changed(&[(0, 1)]), vec![0, 4]);
    assert_eq!(changed(&[(1, 0)]), vec![0, 5]);
    assert_eq!(changed(&[(0, 0), (0, 1), (1, 0)]), vec![0, 3, 4, 5]);
}

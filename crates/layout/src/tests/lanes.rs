// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lanes above and below the staves and the system lanes.

use super::*;

#[test]
fn a_staff_gets_lanes_only_for_the_techniques_it_uses() {
    let plain = guitar_score(1);
    let mut muted = guitar_score(1);
    muted.tracks[0].staves[0].bars[0].voices[0].beats[0].notes[0]
        .effects
        .palm_mute = true;
    let plain = Layout::new(&plain, Options::default());
    let muted_layout = Layout::new(&muted, Options::default());
    let tab = 1;
    assert_eq!(plain.lanes()[tab], crate::Lanes::default());
    let lanes = muted_layout.lanes()[tab];
    let palm_mute = lanes.palm_mute.expect("a palm mute lane");
    assert!(lanes.let_ring.is_none() && lanes.bend.is_none());
    let staff = muted_layout.staves()[tab];
    assert!(palm_mute < staff.top);
    assert!(palm_mute > muted_layout.staves()[0].bottom());
    // The tab moves down to make room.
    assert!(staff.top > plain.staves()[tab].top);

    let mut layout = muted_layout;
    layout.lay_out(&muted, 0..1);
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, text_glyph('M')), 1, "P.M.");
}

#[test]
fn a_note_far_above_the_staff_moves_the_bar_number_up() {
    let plain = Layout::new(&guitar_score(1), Options::default());
    let mut high = guitar_score(1);
    first_beat(&mut high).notes[0].pitch = fretted(5, 24);
    let high = Layout::new(&high, Options::default());
    let (a, b) = (plain.staves()[0], high.staves()[0]);
    // The bar numbers keep clear of the ledger lines.
    assert!(high.system_lanes().bar_number - b.top < plain.system_lanes().bar_number - a.top);
    // Notes below the staff never take room away.
    let mut low = guitar_score(1);
    first_beat(&mut low).notes[0].pitch = fretted(0, 0);
    let low = Layout::new(&low, Options::default());
    assert!(low.staves()[1].top >= plain.staves()[1].top);
}

#[test]
fn reach_above_and_below_the_five_lines() {
    let mut ids = IdGen::default();
    let bar_of = |ids: &mut IdGen, pitch| bar(vec![beat(ids, NoteValue::Quarter, &[pitch])]);
    let tuning = [40, 45, 50, 55, 59, 64];
    // Written an octave up: open high E is E5, inside the staff.
    let inside = [bar_of(&mut ids, fretted(5, 0))];
    assert_eq!(
        crate::notation::pitch_reach(inside.iter(), &tuning, 0, true),
        (0.0, 0.0)
    );
    // Fret 24 on the high string: E7, far above the top line.
    let high = [bar_of(&mut ids, fretted(5, 24))];
    let (above, below) = crate::notation::pitch_reach(high.iter(), &tuning, 0, true);
    assert!(above >= 3.0 && below == 0.0, "{above} {below}");
    // The low E string, open: E3 written as E4, one ledger line below the staff.
    let low = [bar_of(&mut ids, fretted(0, 0))];
    let (above, below) = crate::notation::pitch_reach(low.iter(), &tuning, 0, true);
    assert!(above == 0.0 && below >= 0.5, "{above} {below}");
}

#[test]
fn labels_of_a_lane_never_overlap() {
    use crate::column::marks::spread;
    // Two labels 0.5 apart, each 2 wide: the second moves right of the first.
    let lefts = spread(&[10.0, 10.5, 30.0], &[2.0, 2.0, 2.0]);
    assert!(lefts[1] >= lefts[0] + 2.0);
    assert_eq!(lefts[2], 29.0, "a label with room stays centred");
    assert_eq!(spread(&[5.0], &[2.0]), vec![4.0]);
}

#[test]
fn a_section_name_is_cut_short_before_the_next_section() {
    use crate::column::fit_text;
    assert_eq!(fit_text("Intro", 1.5, 100.0), "Intro");
    let cut = fit_text("A very long section name", 1.5, 8.0);
    assert!(cut.ends_with("..") && cut.len() < 24);
    assert!(crate::glyphs::text_width(&cut) * 1.5 <= 8.0);
    assert_eq!(fit_text("Intro", 1.5, 0.1), "");
}

#[test]
fn a_bar_with_a_sign_and_a_jump_gets_a_second_row_of_directions() {
    let mut score = guitar_score(2);
    score.sections.push(model::Section {
        id: IdGen::default().next_id(),
        first_bar: 0,
        letter: String::new(),
        name: "Intro".into(),
        groove: None,
    });
    let plain = Layout::new(&score, Options::default());
    assert_eq!(plain.system_lanes().direction_rows, 0);
    score.master_bars[0]
        .targets
        .push(model::DirectionTarget::Segno);
    score.master_bars[0]
        .jumps
        .push(model::DirectionJump::DaCapo);
    let layout = Layout::new(&score, Options::default());
    assert_eq!(layout.system_lanes().direction_rows, 2);
    // A sign alone fits one row.
    score.master_bars[0].jumps.clear();
    let single = Layout::new(&score, Options::default());
    assert_eq!(single.system_lanes().direction_rows, 1);
    // The section name above the directions moves up by the second row.
    let section =
        |l: &Layout| l.system_lanes().section.unwrap() - l.system_lanes().direction.unwrap();
    assert!(section(&layout) < section(&single), "the lane is taller");
}

#[test]
fn bar_targets_say_which_voices_are_full() {
    let mut score = guitar_score(3);
    // Bar 1 has only three quarters; bar 2 gets a second voice with one half note.
    score.tracks[0].staves[0].bars[1].voices[0].beats.pop();
    let mut ids = IdGen::new(9);
    let half = beat(&mut ids, NoteValue::Half, &[fretted(0, 0)]);
    score.tracks[0].staves[0].bars[2].voices.push(model::Voice {
        slot: 1,
        beats: vec![half],
    });
    let layout = all_columns(&score);
    let full = |column: usize| layout.column(column).unwrap().bars[0].full;
    assert_eq!(full(0), 0b0001, "four quarters fill voice 0");
    assert_eq!(full(1), 0, "three quarters don't");
    assert_eq!(full(2), 0b0001, "a half note in voice 1 doesn't fill it");
}

#[test]
fn the_first_ending_mark_or_section_outdates_the_system_lanes() {
    let mut score = guitar_score(2);
    let layout = Layout::new(&score, Options::default());
    assert!(!layout.system_lanes_outdated(&score));
    score.master_bars[1].alternate_endings = 0b10;
    assert!(
        layout.system_lanes_outdated(&score),
        "the endings need their lane"
    );
    let layout = Layout::new(&score, Options::default());
    assert!(!layout.system_lanes_outdated(&score));
    // A second ending on another bar fits the lane that is there.
    score.master_bars[0].alternate_endings = 0b01;
    assert!(!layout.system_lanes_outdated(&score));
    score.master_bars[0]
        .targets
        .push(model::DirectionTarget::Segno);
    assert!(
        layout.system_lanes_outdated(&score),
        "a mark needs the direction lane"
    );
    let layout = Layout::new(&score, Options::default());
    // A jump on the same bar as the sign needs the second row.
    score.master_bars[0]
        .jumps
        .push(model::DirectionJump::DaCapo);
    assert!(layout.system_lanes_outdated(&score));
    // Removing everything again gives the room back.
    let layout = Layout::new(&score, Options::default());
    for bar in &mut score.master_bars {
        bar.alternate_endings = 0;
        bar.targets.clear();
        bar.jumps.clear();
    }
    assert!(layout.system_lanes_outdated(&score));
}

#[test]
fn a_staffs_first_palm_mute_needs_a_new_lane() {
    let mut score = guitar_score(2);
    let layout = Layout::new(&score, Options::default());
    let staff = score.tracks[0].staves[0].id;
    let bar = score.master_bars[1].id;
    assert!(!layout.bar_needs_new_lanes(&score, staff, bar));
    score.tracks[0].staves[0].bars[1].voices[0].beats[0].notes[0]
        .effects
        .palm_mute = true;
    assert!(layout.bar_needs_new_lanes(&score, staff, bar));
    // Once the layout has the lane, another palm mute fits it.
    let layout = Layout::new(&score, Options::default());
    score.tracks[0].staves[0].bars[0].voices[0].beats[0].notes[0]
        .effects
        .palm_mute = true;
    assert!(!layout.bar_needs_new_lanes(&score, staff, score.master_bars[0].id));
}

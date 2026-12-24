// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chord names, diagrams and fingerings.

use super::*;

fn chord(ids: &mut IdGen, name: &str, frets: &[Option<u8>], show_diagram: bool) -> model::Chord {
    model::Chord {
        id: ids.next_id(),
        name: name.to_string(),
        diagram: model::ChordDiagram {
            first_fret: 1,
            frets: frets.to_vec(),
            fingers: Vec::new(),
            barres: Vec::new(),
        },
        show_diagram,
    }
}

const OPEN_C: [Option<u8>; 6] = [None, Some(3), Some(2), Some(0), Some(1), Some(0)];

#[test]
fn the_first_chord_gets_a_lane_and_a_diagram_is_drawn() {
    let mut score = guitar_score(2);
    let before = Layout::new(&score, Options::default());
    assert!(before.system_lanes().chord_name.is_none());
    assert!(before.system_lanes().chord_diagram.is_none());

    let mut ids = IdGen::new(7);
    let c = chord(&mut ids, "C", &OPEN_C, true);
    let id = c.id;
    score.tracks[0].staves[0].chords.push(c);
    // A chord that no beat uses needs no lane.
    assert!(!before.system_lanes_outdated(&score));
    score.tracks[0].staves[0].bars[0].voices[0].beats[0].chord = Some(id);
    assert!(
        before.system_lanes_outdated(&score),
        "the first chord needs its lane"
    );

    let mut layout = all_columns(&score);
    assert!(!layout.system_lanes_outdated(&score));
    let lanes = layout.system_lanes();
    assert!(
        lanes.chord_name.is_none(),
        "only diagrams: no name-only row"
    );
    let top = lanes.chord_diagram.expect("a lane for the diagram");
    assert!(top < lanes.bar_number, "above the bar numbers");
    assert!(
        layout.staves()[0].top > before.staves()[0].top,
        "the staves move down for it"
    );
    layout.lay_out(&score, 0..2);
    let column = layout.column(0).unwrap();
    // C is x32010: one x, two open strings, three pressed.
    assert_eq!(glyph_count(column, Smufl::FretboardX), 1);
    assert_eq!(glyph_count(column, Smufl::FretboardO), 2);
    assert_eq!(glyph_count(column, Smufl::FretboardFilledCircle), 3);
    // The name sits above the diagram.
    let name = column
        .display
        .glyphs
        .iter()
        .find(|g| g.glyph == text_glyph('C'))
        .expect("the name");
    assert!(name.y < top);
    // The second column has no chord.
    assert_eq!(
        glyph_count(layout.column(1).unwrap(), Smufl::FretboardFilledCircle),
        0
    );

    // Hiding the diagram leaves the name, in a lane of its own just above the staff.
    score.tracks[0].staves[0].chords[0].show_diagram = false;
    let mut layout = all_columns(&score);
    let lanes = layout.system_lanes();
    assert!(lanes.chord_diagram.is_none());
    assert!(lanes.chord_name.is_some());
    layout.lay_out(&score, 0..1);
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::FretboardFilledCircle), 0);
    assert_eq!(glyph_count(column, text_glyph('C')), 1);

    // The stylesheet hides every diagram: names only.
    score.tracks[0].staves[0].chords[0].show_diagram = true;
    score
        .stylesheet
        .set_switch(model::Switch::HideChordDiagrams, true);
    let mut layout = all_columns(&score);
    assert!(layout.system_lanes().chord_diagram.is_none());
    layout.lay_out(&score, 0..1);
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::FretboardFilledCircle), 0);
    assert_eq!(glyph_count(column, text_glyph('C')), 1);
}

#[test]
fn a_barre_chord_up_the_neck_shows_its_first_fret_and_a_bar() {
    let mut score = guitar_score(1);
    let mut ids = IdGen::new(7);
    let mut f = chord(
        &mut ids,
        "F",
        &[Some(8), Some(10), Some(10), Some(9), Some(8), Some(8)],
        true,
    );
    f.diagram.first_fret = 8;
    f.diagram.barres = vec![8];
    let id = f.id;
    score.tracks[0].staves[0].chords.push(f);
    score.tracks[0].staves[0].bars[0].voices[0].beats[0].chord = Some(id);
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::FretboardFilledCircle), 6);
    // The number of the first fret is text, drawn next to the grid.
    assert_eq!(glyph_count(column, text_glyph('8')), 1);
    let above_staves = layout.staves()[0].top;
    let bars = column
        .display
        .quads
        .iter()
        .filter(|q| q.thickness == 0.7 && q.y1 < above_staves)
        .count();
    assert_eq!(bars, 1);
}

#[test]
fn only_a_shown_track_writes_its_chords() {
    let mut score = guitar_score(1);
    let second = score.tracks[0].clone();
    score.tracks.push(second);
    let mut ids = IdGen::new(7);
    let c = chord(&mut ids, "C", &OPEN_C, true);
    let id = c.id;
    score.tracks[1].staves[0].chords.push(c);
    score.tracks[1].staves[0].bars[0].voices[0].beats[0].chord = Some(id);
    let only = |track: usize| Options {
        tracks: Some(vec![track]),
        ..Options::default()
    };
    assert!(
        Layout::new(&score, only(0))
            .system_lanes()
            .chord_diagram
            .is_none()
    );
    assert!(
        Layout::new(&score, only(1))
            .system_lanes()
            .chord_diagram
            .is_some()
    );
    // With both shown, the chords of the second track are written above its own staff, and
    // the first track gets no room for them.
    let both = Layout::new(&score, Options::default());
    assert!(both.system_lanes().chord_diagram.is_none());
    assert!(both.lanes().iter().all(|l| l.chord_name.is_none()));
    let drawn = both
        .lanes()
        .iter()
        .position(|l| l.chord_diagram.is_some())
        .expect("a lane above the second track");
    assert!(
        both.model_staves[1].standard == Some(drawn) || both.model_staves[1].tab == Some(drawn)
    );
}

#[test]
fn every_track_with_chords_writes_them_above_its_own_staff() {
    let mut score = guitar_score(2);
    let second = score.tracks[0].clone();
    score.tracks.push(second);
    let mut ids = IdGen::new(7);
    let plain = Layout::new(&score, Options::default());
    for (track, show_diagram) in [(0, true), (1, false)] {
        let c = chord(&mut ids, "C", &OPEN_C, show_diagram);
        let id = c.id;
        score.tracks[track].staves[0].chords.push(c);
        score.tracks[track].staves[0].bars[0].voices[0].beats[0].chord = Some(id);
    }
    let mut layout = all_columns(&score);
    assert!(!layout.system_lanes_outdated(&score));
    assert!(plain.system_lanes_outdated(&score));
    // The first track's diagram is in the system lanes, the second track's name in its own.
    let first_top = layout.system_lanes().chord_diagram.expect("first track");
    let drawn = layout.model_staves[1]
        .standard
        .unwrap_or_else(|| layout.model_staves[1].tab.unwrap());
    let second_name = layout.lanes()[drawn].chord_name.expect("second track");
    let second_staff = layout.staves()[drawn].top;
    assert!(first_top < layout.staves()[0].top);
    assert!(second_name < second_staff && second_name > layout.staves()[0].bottom());
    assert!(layout.lanes()[drawn].chord_diagram.is_none());
    // Both tracks' staves are pushed down by their own chord rows, and no further.
    assert!(layout.staves()[drawn].top - plain.staves()[drawn].top > 1.5);
    layout.lay_out(&score, 0..1);
    let column = layout.column(0).unwrap();
    // Two names (one with a diagram, one without), one diagram: C is x32010.
    assert_eq!(glyph_count(column, text_glyph('C')), 2);
    assert_eq!(glyph_count(column, Smufl::FretboardFilledCircle), 3);
    let ys: Vec<f32> = column
        .display
        .glyphs
        .iter()
        .filter(|g| g.glyph == text_glyph('C'))
        .map(|g| g.y)
        .collect();
    assert!(ys.iter().any(|&y| y < layout.staves()[0].top));
    assert!(
        ys.iter()
            .any(|&y| y > layout.staves()[0].bottom() && y < second_staff)
    );

    // Without chords on the second track it takes no room.
    score.tracks[1].staves[0].bars[0].voices[0].beats[0].chord = None;
    let one = all_columns(&score);
    assert!(
        one.lanes()
            .iter()
            .all(|l| l.chord_name.is_none() && l.chord_diagram.is_none())
    );
    assert!(
        (one.staves()[drawn].top
            - one.staves()[0].top
            - (plain.staves()[drawn].top - plain.staves()[0].top))
            .abs()
            < 1e-3
    );
}

#[test]
fn fingering_adds_height_only_when_the_chord_has_it() {
    let mut score = guitar_score(1);
    let mut ids = IdGen::new(7);
    let mut c = chord(&mut ids, "C", &OPEN_C, true);
    let id = c.id;
    score.tracks[0].staves[0].bars[0].voices[0].beats[0].chord = Some(id);
    score.tracks[0].staves[0].chords.push(c.clone());
    let mut without = all_columns(&score);
    without.lay_out(&score, 0..1);
    let counts = |layout: &Layout| {
        ['1', '2', '3', 'T'].map(|c| glyph_count(layout.column(0).unwrap(), text_glyph(c)))
    };
    let before = counts(&without);
    let top_without = without.staves()[0].top;

    c.diagram.fingers = vec![
        None,
        Some(model::Finger::Ring),
        Some(model::Finger::Middle),
        None,
        Some(model::Finger::Index),
        Some(model::Finger::Thumb),
    ];
    score.tracks[0].staves[0].chords[0] = c;
    assert!(without.system_lanes_outdated(&score));
    let mut with = all_columns(&score);
    assert!(with.staves()[0].top > top_without + 1.0);
    assert!(!with.system_lanes_outdated(&score));
    // The diagram's top stays where it is relative to the name; the room grows below it.
    with.lay_out(&score, 0..1);
    // Each finger written once more (the thumb as T).
    let after = counts(&with);
    for k in 0..4 {
        assert_eq!(after[k], before[k] + 1, "finger {k}");
    }
    // Fingering of a chord whose diagram is hidden takes no room.
    score.tracks[0].staves[0].chords[0].show_diagram = false;
    let hidden = all_columns(&score);
    assert!(hidden.staves()[0].top < top_without);
}

/// Two bars that have the chord C twice, then once; `value` for the choice `choice`.
fn repeated(choice: model::Choice, value: &'static str) -> Layout {
    let mut score = guitar_score(3);
    let mut ids = IdGen::new(7);
    let c = chord(&mut ids, "C", &OPEN_C, true);
    let id = c.id;
    let staff = &mut score.tracks[0].staves[0];
    staff.chords.push(c);
    staff.bars[0].voices[0].beats[0].chord = Some(id);
    staff.bars[0].voices[0].beats[2].chord = Some(id);
    staff.bars[2].voices[0].beats[0].chord = Some(id);
    score.stylesheet.set_choice(choice, value);
    all_columns(&score)
}

/// How many diagrams and names of the chord C each bar has.
fn written(layout: &Layout) -> [(usize, usize); 3] {
    [0, 1, 2].map(|bar| {
        let column = layout.column(bar).unwrap();
        (
            glyph_count(column, Smufl::FretboardX),
            glyph_count(column, text_glyph('C')),
        )
    })
}

#[test]
fn a_repeated_chord_can_be_shorter() {
    let with = |value| written(&repeated(model::Choice::ChordRepeat, value));
    assert_eq!(with("diagram"), [(2, 2), (0, 0), (1, 1)]);
    assert_eq!(with("name"), [(1, 2), (0, 0), (0, 1)]);
    assert_eq!(with("nothing"), [(1, 1), (0, 0), (0, 0)]);
}

#[test]
fn a_chord_further_on_follows_an_edit_before_it() {
    let mut score = guitar_score(4);
    let mut ids = IdGen::new(7);
    let c = chord(&mut ids, "C", &OPEN_C, true);
    let id = c.id;
    let staff = &mut score.tracks[0].staves[0];
    staff.chords.push(c);
    staff.bars[0].voices[0].beats[0].chord = Some(id);
    staff.bars[3].voices[0].beats[0].chord = Some(id);
    score
        .stylesheet
        .set_choice(model::Choice::ChordRepeat, "nothing");
    let mut layout = all_columns(&score);
    let shown = |layout: &Layout| glyph_count(layout.column(3).unwrap(), Smufl::FretboardX);
    assert_eq!(shown(&layout), 0);
    score.tracks[0].staves[0].bars[0].voices[0].beats[0].chord = None;
    let laid_out = layout.relayout_bar(&score, score.master_bars[0].id);
    assert!(laid_out.contains(&3));
    assert_eq!(shown(&layout), 1);
}

#[test]
fn chords_in_the_list_only_are_names_above_the_staves() {
    let layout = repeated(model::Choice::ChordPlace, "list");
    assert_eq!(written(&layout), [(0, 2), (0, 0), (0, 1)]);
}

#[test]
fn diagrams_have_three_sizes() {
    let size = |value| {
        let layout = repeated(model::Choice::ChordSize, value);
        let glyphs = &layout.column(0).unwrap().display.glyphs;
        let sign = glyphs.iter().find(|g| g.glyph == Smufl::FretboardX.into());
        (sign.unwrap().size, layout.height())
    };
    let [small, medium, large] = ["small", "medium", "large"].map(size);
    assert!(small.0 < medium.0 && medium.0 < large.0);
    assert!(
        small.1 < medium.1 && medium.1 < large.1,
        "and need that room"
    );
}

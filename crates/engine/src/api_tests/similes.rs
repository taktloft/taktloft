// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Simile signs (#179): set in the Bar tab for the cursor's bar or the selected ones.

use model::Simile::{self, DoubleFirst, DoubleSecond, Single};

use super::*;
use crate::edit::{Problem, Selection};

/// The target of a bar of the first staff, without a beat: a bar with a sign has none.
fn on(engine: &Engine, bar: usize) -> Value {
    let score = engine.document().score();
    json!({"cursor": {
        "staff": score.tracks[0].staves[0].id.to_string(),
        "bar": score.master_bars[bar].id.to_string(),
        "voice": 0,
        "string": 255,
    }})
}

fn sign(engine: &mut Engine, target: Value, name: Option<&str>) -> Result<Vec<u8>, Error> {
    set(engine, target, json!({"bar": {"simile": name}}))
}

/// The signs of the first bars, and how many beats each has.
fn signs(engine: &Engine, bars: usize) -> Vec<(Option<Simile>, usize)> {
    let score = engine.document().score();
    let staff = &score.tracks[0].staves[0];
    let of = |bar: usize| (score.simile(staff, bar), staff.bars[bar].beats().count());
    (0..bars).map(of).collect()
}

fn problem(answer: Result<Vec<u8>, Error>) -> Problem {
    match answer {
        Err(Error::Rejected(problem, _)) => problem,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_sign_takes_the_place_of_the_notes_in_one_step() {
    let mut engine = Engine::demo();
    let before = engine.document().score().clone();
    let at = on(&engine, 1);
    assert_eq!(inspect(&engine, at.clone())["bar"]["simile"], Value::Null);
    sign(&mut engine, at.clone(), Some("single")).unwrap();
    assert_eq!(signs(&engine, 2)[1], (Some(Single), 0));
    assert_eq!(inspect(&engine, at.clone())["bar"]["simile"], "single");
    undo(&mut engine);
    assert_eq!(engine.document().score(), &before);
    redo(&mut engine);
    sign(&mut engine, at, None).unwrap();
    assert_eq!(signs(&engine, 2)[1], (None, 0));
    let wrong = on(&engine, 1);
    assert!(sign(&mut engine, wrong, Some("triple")).is_err());
}

#[test]
fn a_double_sign_takes_the_next_bar_too_and_goes_as_a_whole() {
    let mut engine = Engine::demo();
    let at = on(&engine, 2);
    sign(&mut engine, at, Some("double")).unwrap();
    let both = [(Some(DoubleFirst), 0), (Some(DoubleSecond), 0)];
    assert_eq!(signs(&engine, 4)[2..], both);
    let second = on(&engine, 3);
    assert_eq!(inspect(&engine, second.clone())["bar"]["simile"], "double");
    // A single one on the second bar takes the first one's half away.
    sign(&mut engine, second.clone(), Some("single")).unwrap();
    assert_eq!(signs(&engine, 4)[2..], [(None, 0), (Some(Single), 0)]);
    undo(&mut engine);
    sign(&mut engine, second, None).unwrap();
    assert_eq!(signs(&engine, 4)[2..], [(None, 0), (None, 0)]);
}

#[test]
fn a_selection_gets_a_sign_per_bar_or_per_two() {
    let mut engine = Engine::demo();
    let bars = bars_selection(&engine, 2, 6);
    sign(&mut engine, bars.clone(), Some("double")).unwrap();
    let kinds: Vec<_> = signs(&engine, 7).iter().map(|s| s.0).collect();
    let two = [Some(DoubleFirst), Some(DoubleSecond)];
    assert_eq!(kinds, [&[None, None], &two[..], &two, &[None]].concat());
    assert!(signs(&engine, 7)[6].1 > 0, "the odd one keeps its notes");
    sign(&mut engine, bars, Some("single")).unwrap();
    assert!(
        signs(&engine, 7)[2..]
            .iter()
            .all(|s| *s == (Some(Single), 0))
    );
}

#[test]
fn a_sign_needs_bars_to_repeat() {
    let mut engine = Engine::demo();
    let last = engine.document().score().master_bars.len() - 1;
    for (bar, name, expected) in [
        (0, "single", Problem::SimileFirst),
        (1, "double", Problem::SimileFirst),
        (last, "double", Problem::SimileLast),
    ] {
        let at = on(&engine, bar);
        assert_eq!(problem(sign(&mut engine, at, Some(name))), expected);
    }
    // Not where a track has its own meter.
    let score = engine.document().score();
    let mut staves = score.tracks.iter().flat_map(|t| &t.staves);
    let staff = staves.find(|s| !s.regions.is_empty()).unwrap();
    let mut at = on(&engine, 0);
    at["cursor"]["staff"] = json!(staff.id.to_string());
    at["cursor"]["bar"] = json!(staff.regions[0].first_bar.to_string());
    let refused = problem(sign(&mut engine, at, Some("single")));
    assert_eq!(refused, Problem::SimileRegion);
}

#[test]
fn a_copy_has_the_notes_and_a_duplicate_the_signs_that_still_mean_the_same() {
    let mut engine = Engine::demo();
    let count = signs(&engine, 1)[0].1;
    let bars = bars_selection(&engine, 1, 2);
    sign(&mut engine, bars, Some("single")).unwrap();
    let score = engine.document().score();
    let id = |bar: usize| score.master_bars[bar].id;
    let selection = Selection {
        start_bar: id(1),
        start_beat: None,
        end_bar: id(2),
        end_beat: None,
        staves: vec![score.tracks[0].staves[0].id],
        voices: 15,
        pieces: None,
        notes: None,
        whole_bars: true,
        whole_tracks: false,
    };
    let clip = crate::edit::copy(score, &selection).unwrap();
    assert_eq!(clip.staves[0].voices[0].len(), 2 * count);
    let cursor = crate::edit::CursorRef {
        staff: selection.staves[0],
        bar: selection.start_bar,
        voice: 0,
        beat: None,
        string: 255,
    };
    let mut command = EditCommand::new(EditCode::Duplicate, cursor);
    command.selection = Some(selection);
    engine.edit(&encode_edit(&command)).unwrap();
    // The first copy has other bars before it than the original, the second doesn't.
    let expected = [
        (Some(Single), 0),
        (Some(Single), 0),
        (None, count),
        (Some(Single), 0),
    ];
    assert_eq!(signs(&engine, 5)[1..], expected);
}

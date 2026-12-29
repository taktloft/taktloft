// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of copying, pasting and merging.

use super::*;

pub(super) fn copy(engine: &mut Engine, selection: &Selection) -> String {
    let mut bytes = Vec::new();
    encode_selection(selection, &mut bytes);
    engine.copy(&bytes).unwrap()
}

#[test]
fn copy_answers_with_ascii_tab_and_pasting_without_a_clip_says_so() {
    let mut engine = engine();
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    let paste = EditCommand::new(EditCode::Paste, at);
    let outcome = run(&mut engine, &paste);
    assert_eq!(outcome.problems[0].0, Problem::ClipboardEmpty);

    let wanted = selection(&engine, &[2], 0, 0, 1);
    let json = copy(&mut engine, &wanted);
    assert!(json.starts_with("{\"text\":\""), "{json}");
    assert!(json.contains("\"bars\":1,\"staves\":1"), "{json}");
    // Four strings of the bass, the highest first, with the open strings' names.
    let text = engine.clipboard.as_ref().unwrap().text.clone();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert!(
        lines[0].starts_with("G|") && lines[3].starts_with("E|"),
        "{text}"
    );
    assert!(lines[3].matches('0').count() >= 7, "{text}");
    assert!(lines.iter().all(|l| l.ends_with('|')));

    // Another window's text: the header with a clip, or something else.
    let own = engine.clipboard_text().unwrap();
    assert!(own.starts_with("taktloft-clip 1\n"));
    let clip = Clip::from_text(&own).unwrap();
    assert_eq!(clip.staves, engine.clipboard.as_ref().unwrap().staves);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.text = Some("not a clip".to_string());
    assert_eq!(
        run(&mut engine, &paste).problems[0].0,
        Problem::ClipboardEmpty
    );
    // Our own ASCII tab, as a clipboard may hand it back (CR LF, a line break at the end),
    // pastes our clip.
    paste.text = Some(text.replace('\n', "\r\n") + "\r\n");
    assert!(run(&mut engine, &paste).problems.is_empty());
}

#[test]
fn pasting_over_two_bars_copies_the_content() {
    let mut engine = engine();
    let wanted = selection(&engine, &[0, 2], 0, 1, 15);
    copy(&mut engine, &wanted);
    // Paste over bars 4 and 5 of guitar 1 and the bass below it? Staves follow the order the
    // UI shows: guitar 1, guitar 2. So guitar 1's clip goes to guitar 1, the bass's to
    // guitar 2, which is the second staff after the cursor's.
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 0;
    let order = engine
        .layout()
        .model_staves()
        .iter()
        .map(|s| s.id)
        .collect::<Vec<_>>();
    assert_eq!(order[0], at.staff);
    let (_, outcome) = engine.edit_v2_outcome(&paste).unwrap();
    for offset in 0..2 {
        assert_eq!(
            strip(beats(&engine, 0, 4 + offset, 0)),
            strip(beats(&engine, 0, offset, 0)),
            "bar {offset}"
        );
    }
    // Fresh IDs: a copy is never the same objects twice.
    assert_ne!(beats(&engine, 0, 4, 0)[0].id, beats(&engine, 0, 0, 0)[0].id);
    // The cursor is at the start of the pasted range, which is selected.
    let selection = outcome.selection.unwrap();
    assert_eq!(selection.start_bar, bar(&engine, 4));
    assert_eq!(selection.end_bar, bar(&engine, 5));
    assert_eq!(outcome.cursor.unwrap().bar, bar(&engine, 4));
    // One undo step.
    let before_paste = {
        run(&mut engine, &EditCommand::new(EditCode::Undo, at));
        score(&engine).clone()
    };
    assert_ne!(
        strip(beats(&engine, 0, 4, 0)),
        strip(beats(&engine, 0, 0, 0)),
        "undone"
    );
    run(&mut engine, &EditCommand::new(EditCode::Redo, at));
    assert_ne!(score(&engine), &before_paste);
}

/// A ring break (#697) is part of the beat and comes along with a copy.
#[test]
fn a_ring_break_is_copied_with_its_beat() {
    let mut engine = engine();
    let on = cursor(&engine, 0, 0, 0, Some(0), 1);
    let toggle = EditCommand {
        a: 14,
        ..EditCommand::new(EditCode::ToggleBeatEffect, on)
    };
    run(&mut engine, &toggle);
    assert!(beats(&engine, 0, 0, 0)[0].marks.ring_break);
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    run(&mut engine, &EditCommand::new(EditCode::Paste, at));
    assert!(beats(&engine, 0, 4, 0)[0].marks.ring_break);
    assert!(!beats(&engine, 0, 4, 0)[1].marks.ring_break);
}

#[test]
fn pasting_part_of_a_bar_overwrites_from_the_cursor() {
    let mut engine = engine();
    // Two eighths of the bass (bar 0, beats 0 and 1) go over beats 4 and 5 of bar 1.
    let mut sel = selection(&engine, &[2], 0, 0, 1);
    sel.whole_bars = false;
    sel.start_beat = Some(beat_id(&engine, 2, 0, 0, 0));
    sel.end_beat = Some(beat_id(&engine, 2, 0, 0, 1));
    copy(&mut engine, &sel);
    let before = beats(&engine, 2, 1, 0).to_vec();
    let at = cursor(&engine, 2, 1, 0, Some(4), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 0;
    // Bass is the third staff; the order starts at the cursor's staff, which is the first
    // clip staff's target.
    run(&mut engine, &paste);
    let after = beats(&engine, 2, 1, 0);
    assert_eq!(after.len(), before.len());
    assert_eq!(strip(&after[..4]), strip(&before[..4]));
    assert_eq!(strip(&after[6..]), strip(&before[6..]));
    assert_eq!(strip(&after[4..6]), strip(&beats(&engine, 2, 0, 0)[..2]));
}

#[test]
fn inserting_whole_bars_makes_bars_for_all_tracks() {
    let mut engine = engine();
    let wanted = selection(&engine, &[0, 1, 2, 3], 8, 10, 15);
    copy(&mut engine, &wanted);
    let clip = engine.clipboard.as_ref().unwrap();
    assert_eq!(clip.master.len(), 3);
    assert_eq!(clip.staves.len(), 4);
    let at = cursor(&engine, 0, 2, 0, Some(0), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 1;
    run(&mut engine, &paste);
    assert_eq!(score(&engine).master_bars.len(), 35);
    for track in &score(&engine).tracks {
        assert_eq!(track.staves[0].bars.len(), 35);
    }
    assert_eq!(
        strip(beats(&engine, 0, 2, 0)),
        strip(beats(&engine, 0, 8 + 3, 0))
    );
    assert_eq!(
        strip(beats(&engine, 3, 4, 1)),
        strip(beats(&engine, 3, 10 + 3, 1))
    );
    assert_eq!(
        score(&engine).master_bars[2].properties(),
        score(&engine).master_bars[8 + 3].properties()
    );
    assert_eq!(
        engine.document().score(),
        &engine.document().read_from_store().unwrap()
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine).master_bars.len(), 32);
}

/// A drum staff with a kick and snare groove in quarters in bar 0 and hi-hat eighths in bar 1.
fn merge_engine() -> Engine {
    let mut score = crate::demo::score();
    let drums = &mut score.tracks[3].staves[0];
    let hit = |score: &mut Score, pieces: &[u16], value: NoteValue| -> Beat {
        let _ = score;
        Beat {
            id: Id {
                origin: 99,
                counter: 0,
            },
            duration: Duration {
                value,
                dots: 0,
                tuplet: None,
            },
            grace: None,
            dynamic: model::Dynamic::MF,
            stroke: None,
            marks: Default::default(),
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
            notes: pieces
                .iter()
                .map(|&piece| model::Note {
                    id: Id {
                        origin: 99,
                        counter: 1,
                    },
                    pitch: NotePitch::Drum { piece },
                    tied: false,
                    effects: Default::default(),
                })
                .collect(),
        }
    };
    let mut dummy = Score::default();
    let quarters: Vec<Beat> = [0u16, 1, 0, 1]
        .iter()
        .map(|&p| hit(&mut dummy, &[p], NoteValue::Quarter))
        .collect();
    let eighths: Vec<Beat> = (0..8)
        .map(|_| hit(&mut dummy, &[2], NoteValue::Eighth))
        .collect();
    drums.bars[0].voices = vec![Voice {
        slot: 0,
        beats: quarters,
    }];
    drums.bars[1].voices = vec![Voice {
        slot: 0,
        beats: eighths,
    }];
    // Unique IDs for the hand-made beats.
    let mut counter = 1_000_000;
    for bar in &mut drums.bars[..2] {
        for beat in bar.voices.iter_mut().flat_map(|v| &mut v.beats) {
            beat.id = Id { origin: 0, counter };
            counter += 1;
            for note in &mut beat.notes {
                note.id = Id { origin: 0, counter };
                counter += 1;
            }
        }
    }
    Engine::from_score(score).unwrap()
}

#[test]
fn merging_hi_hat_eighths_onto_a_groove_keeps_the_hits_in_place() {
    let mut engine = merge_engine();
    let mut sel = selection(&engine, &[3], 1, 1, 1);
    sel.whole_bars = false;
    copy(&mut engine, &sel);
    let at = cursor(&engine, 3, 0, 0, Some(0), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 2;
    let outcome = run(&mut engine, &paste);
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let merged = beats(&engine, 3, 0, 0);
    assert_eq!(merged.len(), 8);
    let pieces = |b: &Beat| -> Vec<u16> {
        let mut p: Vec<u16> = b
            .notes
            .iter()
            .filter_map(|n| match n.pitch {
                NotePitch::Drum { piece } => Some(piece),
                _ => None,
            })
            .collect();
        p.sort();
        p
    };
    // Beats 0, 2, 4, 6 (the old quarters) have the hi-hat as well; the others only the hi-hat.
    assert_eq!(pieces(&merged[0]), vec![0, 2]);
    assert_eq!(pieces(&merged[2]), vec![1, 2]);
    assert_eq!(pieces(&merged[4]), vec![0, 2]);
    assert_eq!(pieces(&merged[6]), vec![1, 2]);
    for odd in [1, 3, 5, 7] {
        assert_eq!(pieces(&merged[odd]), vec![2]);
    }
    // The first half of each old quarter is the hit, the second half a rest of the kick.
    assert!(merged.iter().all(|b| b.duration.value == NoteValue::Eighth));
    let total: Rational = merged.iter().map(Beat::bar_fill).sum();
    assert_eq!(total, Rational::ONE);
    assert_eq!(
        engine.document().score(),
        &engine.document().read_from_store().unwrap()
    );
}

#[test]
fn a_merge_that_cannot_be_written_as_durations_goes_into_another_voice() {
    let engine = merge_engine();
    // Bar 1 becomes five quarter-quintuplet beats (1/5 each).
    let quintuplet = Duration {
        value: NoteValue::Quarter,
        dots: 0,
        tuplet: Some(model::Tuplet {
            actual: 5,
            normal: 4,
        }),
    };
    let mut score = score(&engine).clone();
    let template = score.tracks[3].staves[0].bars[1].voices[0].beats[0].clone();
    let mut beats_list = Vec::new();
    for k in 0..5u32 {
        let mut beat = template.clone();
        beat.id = Id {
            origin: 0,
            counter: 2_000_000 + k,
        };
        for note in &mut beat.notes {
            note.id = Id {
                origin: 0,
                counter: 3_000_000 + k,
            };
        }
        beat.duration = quintuplet;
        beats_list.push(beat);
    }
    score.tracks[3].staves[0].bars[1].voices[0].beats = beats_list;
    let mut engine = Engine::from_score(score).unwrap();
    let mut sel = selection(&engine, &[3], 1, 1, 1);
    sel.whole_bars = false;
    copy(&mut engine, &sel);
    let at = cursor(&engine, 3, 0, 0, Some(0), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 2;
    let before_voice0 = strip(beats(&engine, 3, 0, 0));
    let outcome = run(&mut engine, &paste);
    assert!(
        outcome.problems.iter().any(|p| p.0 == Problem::Layered),
        "{:?}",
        outcome.problems
    );
    // Voice 0 is as it was; the clip's five beats are in voice 2 (voice 1 is the kick).
    assert_eq!(strip(beats(&engine, 3, 0, 0)), before_voice0);
    let layered = (1..4u8)
        .map(|v| beats(&engine, 3, 0, v))
        .find(|b| b.len() == 5 && b[0].duration == quintuplet)
        .expect("the clip is layered into a free voice");
    assert_eq!(layered.len(), 5);
}

#[test]
fn a_clip_goes_with_the_user_to_another_song() {
    let mut demo = engine();
    let mut blank = Engine::blank("Guitar");
    // Guitar 1's first bar, whole, voice 1.
    let wanted = selection(&demo, &[0], 0, 0, 1);
    copy(&mut demo, &wanted);
    blank.take_over_from(&mut demo);
    assert!(demo.clipboard.is_none());
    let paste = EditCommand::new(EditCode::Paste, cursor(&blank, 0, 0, 0, None, 0));
    run(&mut blank, &paste);
    // The beats are the same; the chord of the first one came along into the new song.
    let unchorded = |beats: &[Beat]| -> Vec<Beat> {
        strip(beats)
            .into_iter()
            .map(|mut b| {
                b.chord = None;
                b
            })
            .collect()
    };
    assert_eq!(
        unchorded(beats(&blank, 0, 0, 0)),
        unchorded(beats(&demo, 0, 0, 0))
    );
    let chords = &score(&blank).tracks[0].staves[0].chords;
    assert_eq!(chords.len(), 1);
    assert_eq!(beats(&blank, 0, 0, 0)[0].chord, Some(chords[0].id));
    assert_eq!(chords[0].name, "E5");
}

#[test]
fn a_pasted_beat_brings_its_chord_into_the_other_staff() {
    let mut engine = engine();
    // Guitar 1's first beat shows E5; guitar 2 has no chords.
    assert!(beats(&engine, 0, 0, 0)[0].chord.is_some());
    assert!(score(&engine).tracks[1].staves[0].chords.is_empty());
    let before = score(&engine).clone();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 1, 4, 0, Some(0), 0);
    run(&mut engine, &EditCommand::new(EditCode::Paste, at));

    let guitar2 = &score(&engine).tracks[1].staves[0];
    assert_eq!(guitar2.chords.len(), 1);
    let source = &score(&engine).tracks[0].staves[0];
    let original = &source.chords[source
        .chords
        .iter()
        .position(|c| Some(c.id) == beats(&engine, 0, 0, 0)[0].chord)
        .unwrap()];
    assert_eq!(guitar2.chords[0].name, original.name);
    assert_eq!(guitar2.chords[0].diagram, original.diagram);
    // The pasted beat refers to guitar 2's own chord, not to guitar 1's.
    let pasted = beats(&engine, 1, 4, 0)[0].chord;
    assert_eq!(pasted, Some(guitar2.chords[0].id));
    assert_ne!(pasted, beats(&engine, 0, 0, 0)[0].chord);

    // Pasting again finds the chord there: no second copy of it.
    let at = cursor(&engine, 1, 5, 0, Some(0), 0);
    run(&mut engine, &EditCommand::new(EditCode::Paste, at));
    assert_eq!(score(&engine).tracks[1].staves[0].chords.len(), 1);
    assert_eq!(beats(&engine, 1, 5, 0)[0].chord, pasted);

    // Both pastes are taken back, chord and all, one step each.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);

    // Within one staff the chord stays the same entry.
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 9, 0, Some(0), 0);
    run(&mut engine, &EditCommand::new(EditCode::Paste, at));
    assert_eq!(score(&engine).tracks[0].staves[0].chords.len(), 3);
    assert_eq!(
        beats(&engine, 0, 9, 0)[0].chord,
        beats(&engine, 0, 0, 0)[0].chord
    );
}

#[test]
fn a_clip_as_text_carries_its_chords() {
    let mut engine = engine();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let text = engine.clipboard_text().unwrap();
    let clip = Clip::from_text(&text).unwrap();
    assert_eq!(clip.staves[0].chords.len(), 1);
    assert_eq!(clip.staves, engine.clipboard.as_ref().unwrap().staves);
}

#[test]
fn whole_tracks_are_copied_and_pasted_hidden_tracks_too() {
    let mut engine = engine();
    // Only guitar 1 and the drums are shown: guitar 2 and the bass are hidden.
    engine.show_tracks(Some(vec![0, 3]));
    let shown: Vec<_> = engine
        .layout()
        .model_staves()
        .iter()
        .map(|s| s.track)
        .collect();
    assert_eq!(shown, [0, 3]);
    // A bar of the song where guitar 2 differs from bar 0: the paste has to change it.
    let target = (1..32)
        .find(|&k| strip(beats(&engine, 1, k, 0)) != strip(beats(&engine, 1, 0, 0)))
        .unwrap();
    let before = strip(beats(&engine, 1, target, 0));

    // The shown staves, not as whole tracks: the paste goes onto the shown staves, as before.
    let mut wanted = selection(&engine, &[0, 3], 0, 0, 15);
    copy(&mut engine, &wanted);
    let plain = engine.clipboard.as_ref().unwrap();
    assert_eq!(plain.staves.len(), 2);
    assert!(!plain.whole_tracks);

    // All four tracks as whole tracks: the hidden ones are copied too.
    wanted.staves = (0..4).map(|t| staff(&engine, t)).collect();
    wanted.whole_tracks = true;
    let json = copy(&mut engine, &wanted);
    assert!(json.contains("\"staves\":4"), "{json}");
    assert!(engine.clipboard.as_ref().unwrap().whole_tracks);

    // Pasted at the first guitar, it goes onto all four tracks, the hidden ones too.
    let at = cursor(&engine, 0, target, 0, Some(0), 0);
    let outcome = run(&mut engine, &EditCommand::new(EditCode::Paste, at));
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    for track in 0..4 {
        assert_eq!(
            strip(beats(&engine, track, target, 0)),
            strip(beats(&engine, track, 0, 0)),
            "track {track}"
        );
    }
    assert_ne!(
        strip(beats(&engine, 1, target, 0)),
        before,
        "the hidden guitar changed"
    );
    // What it pasted is selected as whole tracks, so copying it takes them all again.
    let pasted = outcome.selection.unwrap();
    assert!(pasted.whole_tracks);
    assert_eq!(pasted.staves, wanted.staves);
    // One undo takes it all back.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(strip(beats(&engine, 1, target, 0)), before);
}

#[test]
fn a_selection_may_name_hidden_staves_clearing_clears_them() {
    // Cutting from the track overview clears the hidden tracks it copied.
    let mut engine = engine();
    engine.show_tracks(Some(vec![0]));
    let mut wanted = selection(&engine, &[0, 1], 0, 0, 15);
    wanted.whole_tracks = true;
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let mut clear = EditCommand::new(EditCode::ClearSelection, at);
    clear.selection = Some(wanted);
    assert!(
        beats(&engine, 1, 0, 0).iter().any(|b| !b.notes.is_empty()),
        "guitar 2 has notes in bar 0"
    );
    run(&mut engine, &clear);
    assert!(beats(&engine, 0, 0, 0).iter().all(|b| b.notes.is_empty()));
    assert!(beats(&engine, 1, 0, 0).iter().all(|b| b.notes.is_empty()));
    assert!(
        beats(&engine, 2, 0, 0).iter().any(|b| !b.notes.is_empty()),
        "the bass was not selected"
    );
}

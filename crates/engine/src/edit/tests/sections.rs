// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of duplicating, moving and deleting sections.

use super::*;

use super::copy_paste::copy;

#[test]
fn duplicating_a_section_copies_bars_tempo_regions_and_the_section() {
    let mut engine = engine();
    // A tempo change in the section "Odd part" (bars 16 to 23).
    let tempo = model::Tempo {
        quarters_per_minute: 150.0,
        beats_per_minute: 150.0,
        beat_unit: Rational::new(1, 4),
        ramp_to_next: false,
        text: "Più mosso".into(),
    };
    let third = bar(&engine, 18);
    {
        // Through the document, the way a later tempo command will.
        let mut doc = document::Document::from_score(score(&engine).clone()).unwrap();
        doc.apply(document::Op::AddTempoChange {
            bar: third,
            offset: Rational::new(1, 4),
            tempo,
        })
        .unwrap();
        engine = Engine::from_score(doc.score().clone()).unwrap();
    }
    let section = score(&engine)
        .sections
        .iter()
        .find(|s| s.name == "Odd part")
        .unwrap()
        .id;
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let mut command = EditCommand::new(EditCode::SectionDuplicate, at);
    command.section = Some(SectionTail {
        section,
        before: None,
    });
    let outcome = run(&mut engine, &command);
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let s = score(&engine);
    assert_eq!(s.master_bars.len(), 40);
    assert_eq!(outcome.cursor.unwrap().bar, s.master_bars[32].id);
    // The tempo change came along, at the same place of the copy.
    let copied: Vec<_> = s.tempo_changes.iter().filter(|c| c.bar >= 32).collect();
    assert_eq!(copied.len(), 1);
    assert_eq!((copied[0].bar, copied[0].offset), (34, Rational::new(1, 4)));
    assert_eq!(copied[0].text, "Più mosso");

    // Whole bars copied as text keep the tempo change and its text.
    let wanted = selection(&engine, &[0], 18, 18, 1);
    copy(&mut engine, &wanted);
    let clip = Clip::from_text(&engine.clipboard_text().unwrap()).unwrap();
    assert_eq!(clip.tempo.len(), 1);
    assert_eq!(clip.tempo[0].1.text, "Più mosso");
    let s = score(&engine);
    // The section, with a new ID.
    let last = s.sections.last().unwrap();
    assert_eq!((last.first_bar, last.name.as_str()), (32, "Odd part"));
    assert_ne!(last.id, section);
    // The 7/8 region of guitar 2, and the content of its bars.
    let guitar2 = &s.tracks[1].staves[0];
    assert_eq!(guitar2.regions.len(), 2);
    let (old, new) = (&guitar2.regions[0], &guitar2.regions[1]);
    let (old, new) = if old.first_bar == bar(&engine, 16) {
        (old, new)
    } else {
        (new, old)
    };
    assert_eq!(new.first_bar, s.master_bars[32].id);
    assert_eq!(new.bars.len(), old.bars.len());
    assert_eq!(
        strip(&new.bars[3].bar.voices[0].beats),
        strip(&old.bars[3].bar.voices[0].beats)
    );
    // Ordinary bars too.
    assert_eq!(
        strip(&s.tracks[0].staves[0].bars[35].voices[0].beats),
        strip(&s.tracks[0].staves[0].bars[19].voices[0].beats)
    );
    assert_eq!(
        engine.document().score(),
        &engine.document().read_from_store().unwrap()
    );
    // One undo step takes all of it back.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine).master_bars.len(), 32);
    assert_eq!(score(&engine).tracks[1].staves[0].regions.len(), 1);
}

#[test]
fn a_region_across_the_edge_stops_a_duplicate() {
    let mut engine = engine();
    // Bars 14 to 17 cut the region of bars 16 to 22.
    let mut command = EditCommand::new(EditCode::Duplicate, cursor(&engine, 0, 0, 0, Some(0), 0));
    command.selection = Some(selection(&engine, &[0], 14, 17, 15));
    let before = score(&engine).clone();
    let outcome = run(&mut engine, &command);
    assert_eq!(outcome.problems[0].0, Problem::RegionCrossesSection);
    assert_eq!(score(&engine), &before);
}

#[test]
fn moving_a_section_keeps_its_notes_and_deleting_refuses_at_the_last_bar() {
    let mut engine = engine();
    let verse = score(&engine).sections[1].id;
    let first_ids: Vec<Id> = score(&engine).master_bars[8..16]
        .iter()
        .map(|b| b.id)
        .collect();
    let notes: Vec<Id> = beats(&engine, 0, 8, 0).iter().map(|b| b.id).collect();
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let mut command = EditCommand::new(EditCode::SectionMove, at);
    command.section = Some(SectionTail {
        section: verse,
        before: Some(bar(&engine, 24)),
    });
    run(&mut engine, &command);
    let s = score(&engine);
    assert_eq!(s.master_bars.len(), 32);
    assert_eq!(
        s.master_bars[16..24]
            .iter()
            .map(|b| b.id)
            .collect::<Vec<_>>(),
        first_ids
    );
    // The notes went with the bars.
    let moved: Vec<Id> = s.tracks[0].staves[0].bars[16].voices[0]
        .beats
        .iter()
        .map(|b| b.id)
        .collect();
    assert_eq!(moved, notes);
    assert_eq!(
        s.sections
            .iter()
            .map(|x| x.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Intro", "Odd part", "Verse", "Chorus"]
    );
    // Moving into itself changes nothing.
    command.section = Some(SectionTail {
        section: verse,
        before: Some(s.master_bars[18].id),
    });
    let before = score(&engine).clone();
    run(&mut engine, &command);
    assert_eq!(score(&engine), &before);

    // Deleting a section removes its bars; deleting everything is refused.
    let mut delete = EditCommand::new(EditCode::SectionDelete, at);
    delete.section = Some(SectionTail {
        section: verse,
        before: None,
    });
    run(&mut engine, &delete);
    assert_eq!(score(&engine).master_bars.len(), 24);
    // One section covering the whole song: removing the others first.
    let mut all = EditCommand::new(EditCode::DeleteBars, at);
    all.selection = Some(selection(&engine, &[0], 0, 23, 15));
    let outcome = run(&mut engine, &all);
    assert_eq!(outcome.problems[0].0, Problem::LastBar);
}

#[test]
fn duplicating_and_moving_a_section_carry_its_groove() {
    use model::{Groove, GrooveTemplate, SwingGrid};

    let mut engine = engine();
    let groove = Groove {
        grid: SwingGrid::Sixteenth,
        swing: Rational::new(7, 12),
        template: Some(GrooveTemplate::Funk16ths),
        amount: 80,
    };
    let verse = score(&engine).sections[1].id;
    {
        let mut doc = document::Document::from_score(score(&engine).clone()).unwrap();
        doc.apply(document::Op::SetSectionGroove {
            bar: bar(&engine, 8),
            groove: Some(groove),
        })
        .unwrap();
        engine = Engine::from_score(doc.score().clone()).unwrap();
    }
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let groove_of = |engine: &Engine, name: &str| {
        score(engine)
            .sections
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.groove)
    };

    // A copy at the end of the song has the groove too, and so does the original.
    let mut command = EditCommand::new(EditCode::SectionDuplicate, at);
    command.section = Some(SectionTail {
        section: verse,
        before: None,
    });
    let outcome = run(&mut engine, &command);
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let s = score(&engine);
    let copy = s.sections.last().unwrap();
    assert_eq!((copy.first_bar, copy.name.as_str()), (32, "Verse"));
    assert_eq!(copy.groove, Some(groove));
    assert_eq!(s.sections[1].groove, Some(groove));
    assert_eq!(groove_of(&engine, "Chorus"), Some(None));
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine).sections.len(), 4);

    // Moving the verse behind the odd part takes its groove along and leaves the others alone.
    let mut command = EditCommand::new(EditCode::SectionMove, at);
    command.section = Some(SectionTail {
        section: verse,
        before: Some(bar(&engine, 24)),
    });
    run(&mut engine, &command);
    let s = score(&engine);
    let names: Vec<_> = s.sections.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(names, vec!["Intro", "Odd part", "Verse", "Chorus"]);
    assert_eq!(s.sections[2].groove, Some(groove));
    assert_eq!(s.sections[1].groove, None);
    assert_eq!(s.sections[3].groove, None);
}

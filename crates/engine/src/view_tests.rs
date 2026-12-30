// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the UI holds after an edit is what the layout draws (#167, #168).

use std::collections::BTreeMap;

use layout::Column;
use model::NotePitch;

use crate::protocol::{Command, CommandKind, FLAG_RESET, encode_command};
use crate::{Engine, ViewMode};

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn u32(&mut self) -> usize {
        let (value, rest) = self.0.split_at(4);
        self.0 = rest;
        u32::from_le_bytes(value.try_into().unwrap()) as usize
    }
    fn f32(&mut self) -> f32 {
        f32::from_bits(self.u32() as u32)
    }
    fn skip(&mut self, bytes: usize) {
        self.0 = &self.0[bytes..];
    }
}

/// An answer without `FLAG_RESET`: the height and staff tops of each system (one in the
/// horizontal view), the columns to drop, and the columns that came.
struct Answer {
    systems: Vec<(f32, Vec<f32>)>,
    dropped: Vec<usize>,
    columns: Vec<usize>,
    /// Where each system is on paper: its page and its top there.
    on_pages: Vec<(usize, f32)>,
}

fn read(message: &[u8]) -> Answer {
    let mut r = Reader(message);
    r.skip(8);
    assert_eq!(r.u32() as u32 & FLAG_RESET, 0);
    r.skip(4 + 16 + 4);
    let columns = r.u32();
    r.skip((columns + 1) * 4);
    let (count, staves) = (r.u32(), r.u32());
    let mut systems = Vec::new();
    for _ in 0..count.max(1) {
        r.skip(if count > 0 { 20 } else { 0 });
        systems.push((r.f32(), (0..staves).map(|_| r.f32()).collect()));
    }
    r.skip(4);
    let pages = r.u32();
    r.skip(if pages > 0 { 16 } else { 0 });
    let ends: Vec<usize> = (0..pages).map(|_| r.u32()).collect();
    let mut on_pages = Vec::new();
    for system in 0..if pages > 0 { count } else { 0 } {
        on_pages.push((ends.partition_point(|&end| end <= system), r.f32()));
    }
    let dropped = (0..r.u32()).map(|_| r.u32()).collect();
    let mut came = Vec::new();
    for _ in 0..r.u32() {
        came.push(r.u32());
        r.skip(4);
        let [glyphs, quads, bars, beats, notes, texts, bands] = std::array::from_fn(|_| r.u32());
        r.skip(bands * 8 + glyphs * 16 + quads * 24 + bars * 20 + beats * 36 + notes * 24);
        r.skip(texts * 28);
    }
    Answer {
        systems,
        dropped,
        columns: came,
        on_pages,
    }
}

/// The start of a system is sent under its first column's number with this bit.
const START: usize = 1 << 31;

/// The texts of a page are sent under its number with this bit.
const PAGE: usize = 1 << 30;

/// The columns a UI holds.
#[derive(Default)]
struct Held(BTreeMap<usize, Column>);

impl Held {
    fn drawn(engine: &Engine, index: usize) -> Option<Column> {
        let score = engine.document().score();
        match index & (START | PAGE) {
            PAGE => {
                let page = index - PAGE;
                let there = page < engine.layout().pages().len();
                there.then(|| engine.layout().page_text(score, page).into())
            }
            0 => engine.layout().placed_column(index),
            _ => engine.layout().placed_start(index - START),
        }
    }

    fn take(&mut self, engine: &Engine, message: &[u8]) -> Answer {
        let answer = read(message);
        for &index in &answer.dropped {
            self.0.remove(&index);
            self.0.remove(&(START | index));
        }
        for &index in &answer.columns {
            self.0.insert(index, Self::drawn(engine, index).unwrap());
        }
        answer
    }

    /// Everything held is what the layout draws now. (A start that isn't one any more is
    /// never drawn.)
    fn check(&self, engine: &Engine) {
        for (&index, column) in &self.0 {
            if let Some(drawn) = Self::drawn(engine, index) {
                assert!(*column == drawn, "column {index:#x} is stale");
            }
        }
    }
}

/// Puts the first note of a guitar bar on another fret.
fn set_fret(engine: &mut Engine, bar: usize, fret: u8) -> Vec<u8> {
    let score = engine.document().score();
    let staff = &score.tracks[0].staves[0];
    let beat = &staff.bars[bar].voices[0].beats[0];
    let note = &beat.notes[0];
    let NotePitch::Fretted { string, .. } = note.pitch else {
        panic!("a guitar");
    };
    let command = Command {
        kind: CommandKind::SetFret,
        voice: 0,
        string,
        fret,
        staff: staff.id,
        bar: score.master_bars[bar].id,
        beat: beat.id,
        note: Some(note.id),
    };
    engine.edit(&encode_command(&command)).unwrap()
}

#[test]
fn after_every_edit_the_ui_holds_what_is_drawn() {
    for mode in [ViewMode::Page, ViewMode::Horizontal, ViewMode::Paper] {
        let mut engine = Engine::from_document(small_pages());
        engine.view(90.0, mode);
        let mut held = Held::default();
        let all = 0..engine.layout().column_count();
        let message = engine.columns(all);
        held.take(&engine, &message);
        // Low, high and very high notes: systems get taller and shorter, bars wider.
        for (bar, fret) in [(0, 24), (5, 30), (5, 0), (12, 27), (0, 0), (31, 24)] {
            let message = set_fret(&mut engine, bar, fret);
            let answer = held.take(&engine, &message);
            held.check(&engine);
            assert!(answer.columns.contains(&bar));
            assert!(answer.dropped.is_empty(), "a short song is sent whole");
            for (k, (height, tops)) in answer.systems.iter().enumerate() {
                let placement = engine.layout().placement(k).unwrap();
                assert_eq!(
                    (*height, &tops[..]),
                    (placement.height(), placement.staff_tops())
                );
            }
            let on_pages: Vec<(usize, f32)> = (0..engine.layout().systems().len())
                .filter_map(|k| engine.layout().system_on_page(k))
                .map(|(page, at)| (page, at[1]))
                .collect();
            assert_eq!(answer.on_pages, on_pages);
            assert_eq!(on_pages.is_empty(), mode != ViewMode::Paper);
        }
    }
}

/// The demo song on pages with two or three systems, with page numbers, and chords both in
/// the list and above the staves.
fn small_pages() -> document::Document {
    let mut score = crate::demo::score();
    score.stylesheet.staff_size = 4.0;
    score.stylesheet.footer[1] = "%PAGE% of %PAGES%".into();
    score
        .stylesheet
        .set_choice(model::Choice::ChordPlace, "both");
    document::Document::from_score(score).unwrap()
}

#[test]
fn the_ui_gets_the_texts_of_the_pages_its_columns_are_on() {
    let mut engine = Engine::from_document(small_pages());
    engine.view(90.0, ViewMode::Paper);
    let pages = engine.layout().pages().to_vec();
    assert!(pages.len() > 2, "{} pages", pages.len());
    let column = engine.layout().systems()[pages[2].systems.start].first;
    let texts = |answer: Answer| -> Vec<usize> {
        let texts = answer.columns.iter().filter(|&i| i & PAGE != 0);
        texts.map(|i| i - PAGE).collect()
    };
    let first = engine.columns(column..column + 1);
    assert_eq!(texts(read(&first)), [2]);
    // Once is enough.
    let again = engine.columns(column..column + 1);
    assert!(texts(read(&again)).is_empty());
    // Another title: the texts of every page the UI has, and the new places of the systems.
    let before = read(&again).on_pages;
    let subtitle = document::Op::SetMeta {
        field: model::MetaField::Subtitle,
        text: "A second line".into(),
    };
    engine.document.apply(subtitle).unwrap();
    let (flags, columns) = engine.relayout();
    assert_eq!(flags & FLAG_RESET, 0);
    assert!(columns.is_empty());
    assert!(engine.pages_out.contains(&0) && engine.pages_out.contains(&2));
    let after = engine.layout().system_on_page(0).unwrap().1[1];
    assert!(after > before[0].1 + 1.0);
}

#[test]
fn what_an_edit_moves_far_away_is_dropped_not_sent() {
    // Many staves: the demo's tracks five times.
    let mut score = crate::demo::score();
    let tracks = score.tracks.clone();
    let mut ids = model::IdGen::default();
    for _ in 0..100_000 {
        ids.next_id();
    }
    for track in tracks.iter().cycle().take(4 * tracks.len()) {
        let mut track = track.clone();
        track.id = ids.next_id();
        for staff in &mut track.staves {
            staff.id = ids.next_id();
            staff.regions.clear();
        }
        score.tracks.push(track);
    }
    // The bar to edit starts on the highest string.
    score.tracks[0].staves[0].bars[20].voices[0].beats[0].notes[0].pitch =
        NotePitch::Fretted { string: 5, fret: 0 };
    let mut engine = Engine::from_document(document::Document::from_score(score).unwrap());
    engine.view(90.0, ViewMode::Horizontal);
    let mut held = Held::default();
    let count = engine.layout().column_count();
    let message = engine.columns(0..count);
    held.take(&engine, &message);
    // A note far above the staff: every staff moves, so every column looks different.
    let mut dropped = Vec::new();
    for fret in [24, 60] {
        let message = set_fret(&mut engine, 20, fret);
        let answer = held.take(&engine, &message);
        held.check(&engine);
        dropped.extend(answer.dropped);
    }
    assert!(!dropped.is_empty());
    // The nearest bars came, the farthest went.
    assert!(held.0.contains_key(&19) && held.0.contains_key(&21));
    assert!(dropped.contains(&0));
    // Asked for again, they come.
    let message = engine.columns(0..count);
    assert_eq!(held.take(&engine, &message).columns.len(), count);
    held.check(&engine);
}

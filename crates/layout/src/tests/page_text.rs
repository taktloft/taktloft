// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts of the pages: title block, chords, header, footer and track names.

use super::*;
use crate::Options;
use crate::glyphs::GlyphId;
use crate::tests::guitar_score;

fn on_paper(score: &Score) -> Layout {
    let mut layout = Layout::new(score, Options::default());
    layout.set_paper(score);
    layout
}

/// The lines of text on a page, from top to bottom.
fn lines(score: &Score, page: usize) -> Vec<String> {
    lines_of(&on_paper(score), score, page)
}

fn lines_of(layout: &Layout, score: &Score, page: usize) -> Vec<String> {
    let list = layout.page_text(score, page);
    let mut found: Vec<(f32, String)> = Vec::new();
    for item in &list.glyphs {
        let Some(c) = (' '..'\u{180}').find(|&c| crate::glyphs::text_glyph(c) == item.glyph) else {
            continue;
        };
        match found.last_mut().filter(|(y, _)| *y == item.y) {
            Some((_, text)) => text.push(c),
            None => found.push((item.y, c.into())),
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
        .into_iter()
        .map(|(_, text)| text.replace(' ', ""))
        .collect()
}

fn titled() -> Score {
    let mut score = guitar_score(200);
    score.meta.title = "Title".into();
    score.meta.artist = "Artist".into();
    score.meta.words = "Poet".into();
    score.meta.music = "Composer".into();
    score.stylesheet.header = Default::default();
    score.stylesheet.footer = Default::default();
    score
}

#[test]
fn the_first_page_begins_with_the_title_block() {
    let mut score = titled();
    assert_eq!(
        lines(&score, 0),
        ["Title", "Artist", "WordsbyPoet", "MusicbyComposer"]
    );
    assert!(lines(&score, 1).is_empty());
    // The album only when it is switched on, and only if there is one.
    score.stylesheet.set_switch(Switch::ShowAlbum, true);
    assert_eq!(lines(&score, 0).len(), 4);
    score.meta.album = "Album".into();
    assert_eq!(lines(&score, 0)[1..3], ["Artist", "Album"]);
    score.stylesheet.set_switch(Switch::ShowAlbum, false);
    assert_eq!(lines(&score, 0).len(), 4);
    let top = on_paper(&score).pages()[0].tops[0];
    score.meta.words = "Composer".into();
    assert_eq!(lines(&score, 0)[2], "WordsandmusicbyComposer");
    for switch in [Switch::ShowTitle, Switch::ShowArtist, Switch::ShowCredits] {
        score.stylesheet.set_switch(switch, false);
    }
    assert!(lines(&score, 0).is_empty());
    assert!(on_paper(&score).pages()[0].tops[0] < top - 5.0);
}

#[test]
fn a_tuning_that_is_not_the_usual_one_is_written() {
    let mut score = titled();
    let staff = &mut score.tracks[0].staves[0];
    staff.tuning[0] -= 2;
    staff.capo_fret = 3;
    assert!(lines(&score, 0).contains(&"Tuning:DADGBE,Capo:fret3WordsbyPoet".to_string()));
    score.stylesheet.set_switch(Switch::ShowTuning, false);
    assert!(!lines(&score, 0).iter().any(|line| line.contains("Tuning")));
}

#[test]
fn a_part_has_the_name_of_its_track() {
    let mut score = titled();
    score.meta = Meta::default();
    score.tracks[0].name = "Lead".into();
    let mut second = score.tracks[0].clone();
    second.name = "Rhythm".into();
    let part = |score: &Score, tracks: Vec<usize>| {
        let options = Options {
            tracks: Some(tracks),
            ..Options::default()
        };
        let mut layout = Layout::new(score, options);
        layout.set_paper(score);
        lines_of(&layout, score, 0)
    };
    // The only track of a song needs no name.
    assert!(part(&score, vec![0]).is_empty());
    score.tracks.push(second);
    assert_eq!(part(&score, vec![1]), ["Rhythm"]);
    score.tracks[1].staves[0].capo_fret = 2;
    assert_eq!(part(&score, vec![1]), ["Rhythm", "Capo:fret2"]);
    score.stylesheet.set_choice(Choice::TrackNames, "never");
    assert_eq!(part(&score, vec![1]), ["Capo:fret2"]);
}

#[test]
fn header_and_footer_have_page_numbers() {
    let mut score = titled();
    score.meta = Meta::default();
    score.stylesheet.header[0] = "Top".into();
    score.stylesheet.footer[1] = "%PAGE%/%PAGES%".into();
    let count = on_paper(&score).pages().len();
    assert_eq!(lines(&score, 0), [format!("1/{count}")]);
    assert_eq!(lines(&score, 1), ["Top".to_string(), format!("2/{count}")]);
    score.stylesheet.set_switch(Switch::HeaderFirstPage, true);
    assert_eq!(lines(&score, 0).len(), 2);
}

#[test]
fn the_font_and_the_sizes_are_the_stylesheets() {
    let mut score = titled();
    let first = |score: &Score| on_paper(score).page_text(score, 0).glyphs[0];
    let sans = first(&score);
    assert_eq!(sans.size, TITLE);
    score.stylesheet.set_choice(Choice::Font, "serif");
    let serif = first(&score);
    assert_ne!(sans.glyph, serif.glyph);
    assert!(GlyphId::name(serif.glyph).starts_with("serif"));
    let amount = model::Amount::TextSize(TextStyle::Title);
    score.stylesheet.set_amount(amount, 150.0);
    assert_eq!(first(&score).size, TITLE * 1.5);
}

#[test]
fn a_track_name_goes_on_two_lines_before_it_is_cut() {
    assert_eq!(name_lines("Bass", 1.5), ["Bass"]);
    assert_eq!(
        name_lines("Rhythm guitar left", 1.5),
        ["Rhythm", "guitar left"]
    );
    let long = name_lines("Contrabassoonandmanyotherthings", 1.5);
    assert_eq!(long.len(), 1);
    assert!(text_width(&long[0]) * 1.5 <= NAME_MOST);
}

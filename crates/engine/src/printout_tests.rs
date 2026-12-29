// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_part_has_its_own_pages() {
    let score = crate::demo::score();
    let mut all = Printout::new(score.clone(), None);
    let mut part = Printout::new(score, Some(vec![2]));
    assert!(part.page_count() < all.page_count());
    assert_eq!(part.page_mm(), [210.0, 297.0]);
    let (whole, bass) = (all.svg(0).unwrap(), part.svg(0).unwrap());
    assert!(whole.contains("id=\"gClef8vb\"") && whole.contains("id=\"fClef"));
    assert!(!bass.contains("id=\"gClef") && bass.contains("id=\"fClef"));
    assert!(part.svg(part.page_count()).is_none());
    assert!(part.svg(part.page_count() - 1).is_some());
}

#[test]
fn a_pdf_has_every_page_and_can_be_given_up() {
    let mut printout = Printout::new(crate::demo::score(), Some(vec![0]));
    let mut done = Vec::new();
    let pdf = printout.pdf(|pages| {
        done.push(pages);
        true
    });
    let pdf = pdf.unwrap().unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert_eq!(done, (1..=printout.page_count()).collect::<Vec<_>>());
    let count = format!("/Count {}", printout.page_count());
    assert!(pdf.windows(count.len()).any(|w| w == count.as_bytes()));
    assert_eq!(printout.pdf(|pages| pages < 2).unwrap(), None);
}

/// What is asked before printing: only what the pages show counts (#756).
#[test]
fn characters_without_a_glyph_are_named() {
    let mut score = crate::demo::score();
    let missing = |score: &Score, tracks| Printout::new(score.clone(), tracks).missing_characters();
    assert_eq!(missing(&score, None), []);
    score.meta.title = "Straße, Οδός, улица, 5 €, F♯, 道\u{FE0F}".into();
    score.meta.notices = "not on the page: 里".into();
    score.tracks[1].name = "弦".into();
    let bar = score.tracks[0].staves[0].bars.iter_mut();
    let beat = bar.flat_map(|b| &mut b.voices).flat_map(|v| &mut v.beats);
    beat.last().unwrap().text = "終わり, 終".into();
    assert_eq!(missing(&score, None), ['り', 'わ', '弦', '終', '道']);
    // The bass alone: without the text and the name.
    assert_eq!(missing(&score, Some(vec![2])), ['道']);
    score.stylesheet.set_switch(model::Switch::ShowTitle, false);
    score.stylesheet.header = Default::default();
    assert_eq!(missing(&score, Some(vec![2])), []);
}

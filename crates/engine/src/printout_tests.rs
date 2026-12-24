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

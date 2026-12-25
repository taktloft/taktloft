// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tuplets inside others (#181), as other programs write them. What Taktloft writes comes back in
//! `crates/engine/tests/checklist_time.rs`.

use io_musicxml::import_text;
use model::{Ratio, Tuplet};

/// `<time-modification>`, and what is in `<notations>`.
type Note<'a> = ((u32, u32), &'a str);

/// The tuplets of the notes of one bar.
fn read(notes: &[Note]) -> Vec<Option<Tuplet>> {
    let notes: String = notes
        .iter()
        .map(|((actual, normal), notations)| {
            format!(
                "<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>\
                 <voice>1</voice><type>eighth</type><time-modification>\
                 <actual-notes>{actual}</actual-notes><normal-notes>{normal}</normal-notes>\
                 </time-modification><notations>{notations}</notations></note>"
            )
        })
        .collect();
    let text = format!(
        "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list>\
         <score-part id=\"P1\"><part-name>P</part-name></score-part></part-list><part id=\"P1\">\
         <measure number=\"1\"><attributes><divisions>1000</divisions></attributes>{notes}\
         </measure></part></score-partwise>"
    );
    let score = import_text(&text).unwrap().score;
    let beats = &score.tracks[0].staves[0].bars[0].voices[0].beats;
    let heard = beats.iter().filter(|b| !b.is_rest());
    heard.map(|b| b.duration.tuplet).collect()
}

const START: &str = "<tuplet type=\"start\" number=\"1\"/>";
const STOP: &str = "<tuplet type=\"stop\" number=\"1\"/>";
const START_INNER: &str = "<tuplet type=\"start\" number=\"2\"/>";
const STOP_INNER: &str = "<tuplet type=\"stop\" number=\"2\"/>";

/// A bracket that begins and says its ratio.
fn named(number: u8, actual: u32, normal: u32) -> String {
    format!(
        "<tuplet type=\"start\" number=\"{number}\">\
         <tuplet-actual><tuplet-number>{actual}</tuplet-number></tuplet-actual>\
         <tuplet-normal><tuplet-number>{normal}</tuplet-number></tuplet-normal></tuplet>"
    )
}

const FIVE: Tuplet = Tuplet::new(5, 4);
const NESTED: Tuplet = Tuplet::new(3, 2).inside(Ratio::new(5, 4));

#[test]
fn the_notes_of_the_outer_one_say_its_ratio() {
    let (five, both) = ((5, 4), (15, 8));
    let all = read(&[
        (five, START),
        (both, START_INNER),
        (both, ""),
        (both, STOP_INNER),
        (five, ""),
        (five, STOP),
        // Outside of any bracket the product is all there is.
        (both, ""),
    ]);
    let (five, nested) = (Some(FIVE), Some(NESTED));
    let merged = Some(Tuplet::new(15, 8));
    assert_eq!(all, [five, nested, nested, nested, five, five, merged]);
}

#[test]
fn brackets_that_begin_together_need_their_numbers() {
    let both = (15, 8);
    let begin = format!("{START_INNER}{START}");
    let all = read(&[(both, &begin), (both, STOP_INNER), ((5, 4), STOP)]);
    let merged = Some(Tuplet::new(15, 8));
    assert_eq!(all, [merged, merged, Some(FIVE)]);
    let begin = format!("{}{}", named(2, 3, 2), named(1, 5, 4));
    let all = read(&[(both, &begin), (both, STOP_INNER), ((5, 4), STOP)]);
    assert_eq!(all, [Some(NESTED), Some(NESTED), Some(FIVE)]);
}

#[test]
fn a_named_ratio_is_kept_if_it_is_right() {
    let begin = |own: (u32, u32)| format!("{}{}", named(1, 5, 4), named(2, own.0, own.1));
    let end = format!("{STOP_INNER}{STOP}");
    // 6:4 is as long as 3:2, and what the bracket says.
    let all = read(&[((30, 16), &begin((6, 4))), ((30, 16), &end)]);
    let six = Some(Tuplet::new(6, 4).inside(Ratio::new(5, 4)));
    assert_eq!(all, [six, six]);
    // One that doesn't fit the notes is wrong.
    let all = read(&[((15, 8), &begin((7, 4))), ((15, 8), &end)]);
    assert_eq!(all, [Some(NESTED), Some(NESTED)]);
    // Notes that are in the outer one alone.
    let all = read(&[((5, 4), &begin((3, 2))), ((5, 4), &end)]);
    assert_eq!(all, [Some(FIVE), Some(FIVE)]);
}

/// The product of two ratios can be larger than any number of a tuplet.
#[test]
fn large_products_are_taken_apart_or_reduced() {
    let begin = format!("{}{}", named(1, 9, 8), named(2, 11, 8));
    let end = format!("{STOP_INNER}{STOP}");
    let all = read(&[((99, 64), &begin), ((99, 64), &end), ((96, 64), "")]);
    let nested = Some(Tuplet::new(11, 8).inside(Ratio::new(9, 8)));
    assert_eq!(all, [nested, nested, Some(Tuplet::new(3, 2))]);
    let all = read(&[((99, 64), ""), ((4, 4), ""), ((0, 2), "")]);
    assert_eq!(all, [None, None, None]);
}

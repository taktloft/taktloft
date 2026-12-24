// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-FileCopyrightText: Daniel Kuschny and contributors (alphaTab's test cases in CASES)
// SPDX-License-Identifier: GPL-3.0-or-later AND MPL-2.0

//! Bar order against alphaTab's playback tests.
//!
//! The cases and their expected orders come from alphaTab's
//! `packages/alphatab/test/audio/MidiPlaybackController.test.ts` (MPL-2.0, © Daniel Kuschny
//! and contributors, read 2026-11-16; knowledge/playback-order.md). The cases stay under
//! MPL-2.0 (`LICENSES/MPL-2.0.txt`), the rest of the file is GPL. Each case is a bar list in
//! alphaTex: `\ro` repeat open, `\rc n` repeat close, `\ae n` or `\ae (a b)` alternate
//! endings, `\jump X` a direction. Notes are ignored; every `|` ends a bar.

use std::path::Path;

use model::{DirectionJump, DirectionTarget, Id, KeySignature, MasterBar, TripletFeel};
use timing::TimeSignature;

fn bar() -> MasterBar {
    MasterBar {
        id: Id {
            origin: 1,
            counter: 1,
        },
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        key_signature: KeySignature::default(),
        repeat_start: false,
        repeat_end: None,
        alternate_endings: 0,
        targets: Vec::new(),
        jumps: Vec::new(),
        triplet_feel: TripletFeel::None,
        double_bar: false,
        free_time: false,
        fermatas: Vec::new(),
        pickup: false,
    }
}

fn direction(name: &str, bar: &mut MasterBar) {
    use DirectionJump::*;
    use DirectionTarget::*;
    let target = match name.to_ascii_lowercase().as_str() {
        "segno" => Some(Segno),
        "segnosegno" => Some(SegnoSegno),
        "coda" => Some(Coda),
        "doublecoda" => Some(DoubleCoda),
        "fine" => Some(Fine),
        _ => None,
    };
    if let Some(t) = target {
        bar.targets.push(t);
        return;
    }
    let jump = match name {
        "DaCapo" => DaCapo,
        "DaCapoAlCoda" => DaCapoAlCoda,
        "DaCapoAlDoubleCoda" => DaCapoAlDoubleCoda,
        "DaCapoAlFine" => DaCapoAlFine,
        "DalSegno" => DalSegno,
        "DalSegnoAlCoda" => DalSegnoAlCoda,
        "DalSegnoAlDoubleCoda" => DalSegnoAlDoubleCoda,
        "DalSegnoAlFine" => DalSegnoAlFine,
        "DalSegnoSegno" => DalSegnoSegno,
        "DalSegnoSegnoAlCoda" => DalSegnoSegnoAlCoda,
        "DalSegnoSegnoAlDoubleCoda" => DalSegnoSegnoAlDoubleCoda,
        "DalSegnoSegnoAlFine" => DalSegnoSegnoAlFine,
        "DaCoda" => DaCoda,
        "DaDoubleCoda" => DaDoubleCoda,
        other => panic!("unknown direction {other}"),
    };
    bar.jumps.push(jump);
}

fn parse(tex: &str) -> Vec<MasterBar> {
    let mut parts: Vec<&str> = tex.split('|').collect();
    if parts.last().is_some_and(|p| p.trim().is_empty()) {
        parts.pop();
    }
    parts
        .into_iter()
        .map(|text| {
            let mut b = bar();
            let mut tokens = text.split_whitespace().peekable();
            while let Some(token) = tokens.next() {
                match token {
                    "\\ro" => b.repeat_start = true,
                    "\\rc" => b.repeat_end = tokens.next().and_then(|n| n.parse().ok()),
                    "\\ae" => {
                        let first = tokens.next().unwrap();
                        let mut numbers = vec![first.trim_start_matches('(').to_string()];
                        if first.starts_with('(') && !first.ends_with(')') {
                            for t in tokens.by_ref() {
                                numbers.push(t.to_string());
                                if t.ends_with(')') {
                                    break;
                                }
                            }
                        }
                        for n in numbers {
                            let n: u32 = n.trim_end_matches(')').parse().unwrap();
                            b.alternate_endings |= 1 << (n - 1);
                        }
                    }
                    "\\jump" => direction(tokens.next().unwrap(), &mut b),
                    _ => {}
                }
            }
            b
        })
        .collect()
}

fn order(bars: &[MasterBar]) -> Vec<usize> {
    playback::unroll(bars).iter().map(|o| o.bar).collect()
}

const SEGNO_CODA: &str = r"\ro :1 r | \rc 2 r | r | \jump Segno r | \ro \rc 2 r | \jump DaCoda r | r | r | \jump DalSegnoAlCoda r | r | \jump Coda r | r | \ro \rc 2 r";

#[rustfmt::skip]
const CASES: &[(&str, &str, &[usize])] = &[
    ("repeat", r"\ro 1.3 | 5.3 | \rc 2 1.3 | \ro \rc 3 1.3", &[0, 1, 2, 0, 1, 2, 3, 3, 3]),
    ("alternate-endings", r"\ro \ae 1 1.1.1 | \ae 2 2.1 | \ae 3 3.1 | 4.3.4*4 | \ae 1 1.1.1 | \ae 2 2.1 | \ae 3 3.1 | 4.3.4*4 | \ae (1 3) 1.1.1 | \ae 2 \rc 3 2.1", &[0, 4, 8, 1, 5, 9, 2, 3, 6, 7, 8]),
    ("multiple-closes", r"r | \ro r | \rc 2 r | r | r | \rc 2 r | r | \ro r | \rc 2 r | r | r", &[0, 1, 2, 1, 2, 3, 4, 5, 1, 2, 1, 2, 3, 4, 5, 6, 7, 8, 7, 8, 9, 10]),
    ("nested-repeats", r"\ro r | \ro r | \rc 2 r | r | \rc 2 r | r | \ro r | \ro r | \rc 2 r | r | \rc 2 r", &[0, 1, 2, 1, 2, 3, 4, 0, 1, 2, 1, 2, 3, 4, 5, 6, 7, 8, 7, 8, 9, 10, 6, 7, 8, 7, 8, 9, 10]),
    ("alternate-endings-1046", r"\ro :1 r | \ae 1 r | \ae 2 \rc 2 r | \ro r | \ae 1 r | \ae (2 3 4) \rc 4 r | r", &[0, 1, 0, 2, 3, 4, 3, 5, 3, 5, 3, 5, 6]),
    ("endings-repeat-sign-in-all", r"\ro :1 r | \ae 1 \rc 2 r | \ae 2 \rc 2 r | r", &[0, 1, 0, 2, 3]),
    ("three-endings-sign-in-all", r"\ro :1 r | \ae 1 \rc 3 r | \ae 2 \rc 3 r | \ae 3 \rc 3 r | r", &[0, 1, 0, 2, 0, 3, 4]),
    ("three-endings-last-without-sign", r"\ro :1 r | \ae 1 \rc 3 r | \ae 2 \rc 3 r | \ae 3 r | r", &[0, 1, 0, 2, 0, 3, 4]),
    ("combined-ending", r"\ro :1 r | \ae (1 2) \rc 3 r | \ae 3 r | r", &[0, 1, 0, 1, 0, 2, 3]),
    ("multi-bar-first-ending", r"\ro :1 r | \ae 1 r | \ae 1 \rc 2 r | \ae 2 r | r", &[0, 1, 2, 0, 3, 4]),
    ("multi-bar-second-ending-with-sign", r"\ro :1 r | \ae 1 \rc 2 r | \ae 2 r | \ae 2 \rc 2 r | r", &[0, 1, 0, 2, 3, 4]),
    ("sign-only-in-last-ending", r"\ro :1 r | \ae 1 r | \ae 2 r | \ae 3 \rc 3 r | r", &[0, 1, 0, 2, 0, 3, 4]),
    ("endings-at-score-end", r"\ro :1 r | \ae 1 \rc 2 r | \ae 2 r", &[0, 1, 0, 2]),
    ("endings-without-repeat-start", r":1 r | \ae 1 \rc 2 r | \ae 2 r | r", &[0, 1, 0, 2, 3]),
    ("endings-without-repeat-end", r"\ro :1 r | \ae 1 r | \ae 2 r | r", &[0, 1, 2, 3]),
    ("start-without-end", r"\ro :1 r | r | r", &[0, 1, 2]),
    ("start-without-end-then-repeat", r"\ro :1 r | r | \ro r | \rc 2 r | r", &[0, 1, 2, 3, 2, 3, 4]),
    ("end-on-first-bar", r"\rc 2 :1 r | r", &[0, 0, 1]),
    ("da-capo", r"\ro :1 r | \rc 2 r | \jump DaCapo r | r", &[0, 1, 0, 1, 2, 0, 1, 2, 3]),
    ("da-capo-al-fine", r"\ro :1 r | \rc 2 r | \jump fine r | \jump DaCapoAlFine r | r", &[0, 1, 0, 1, 2, 3, 0, 1, 2]),
    ("da-capo-al-coda", r"\ro :1 r | \rc 2 r | \jump DaCoda r | \jump DaCapoAlCoda r | \jump Coda r", &[0, 1, 0, 1, 2, 3, 0, 1, 2, 4]),
    ("da-capo-al-double-coda", r"\ro :1 r | \rc 2 r | \jump DaDoubleCoda r | \jump DaCapoAlDoubleCoda r | \jump DoubleCoda r", &[0, 1, 0, 1, 2, 3, 0, 1, 2, 4]),
    ("dal-segno", r"\ro :1 r | \rc 2 r | \jump Segno r | \ro \rc 2 r | \jump DalSegno r | r", &[0, 1, 0, 1, 2, 3, 3, 4, 2, 3, 4, 5]),
    ("dal-segno-al-coda", SEGNO_CODA, &[0, 1, 0, 1, 2, 3, 4, 4, 5, 6, 7, 8, 3, 4, 5, 10, 11, 12, 12]),
    ("dal-segno-al-coda-missing-target", r"\ro :1 r | \rc 2 r | r | \jump Segno r | \ro \rc 2 r | \jump DaCoda r | r | r | \jump DalSegnoAlCoda r | r | r | r | \ro \rc 2 r", &[0, 1, 0, 1, 2, 3, 4, 4, 5, 6, 7, 8, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]),
    ("dal-segno-al-double-coda", r"\ro :1 r | \rc 2 r | r | \jump Segno r | \ro \rc 2 r | \jump DaDoubleCoda r | r | r | \jump DalSegnoAlDoubleCoda r | r | \jump DoubleCoda r | r | \ro \rc 2 r", &[0, 1, 0, 1, 2, 3, 4, 4, 5, 6, 7, 8, 3, 4, 5, 10, 11, 12, 12]),
    ("dal-segno-al-fine", r"\ro :1 r | \rc 2 r | r | \jump Segno r | \ro \rc 2 r | \jump Fine | r | r | \jump DalSegnoAlFine r | r |", &[0, 1, 0, 1, 2, 3, 4, 4, 5, 6, 7, 8, 3, 4, 5]),
    ("dal-segno-segno", r"\ro :1 r | \rc 2 r | \jump SegnoSegno r | \ro \rc 2 r | \jump DalSegnoSegno r | r", &[0, 1, 0, 1, 2, 3, 3, 4, 2, 3, 4, 5]),
    ("dal-segno-segno-missing-target", r"\ro :1 r | \rc 2 r | r | \ro \rc 2 r | \jump DalSegnoSegno r | r | \ro \rc 2 r", &[0, 1, 0, 1, 2, 3, 3, 4, 5, 6, 6]),
    ("dal-segno-segno-al-coda", r"\ro :1 r | \rc 2 r | r | \jump SegnoSegno r | \ro \rc 2 r | \jump DaCoda r | r | r | \jump DalSegnoSegnoAlCoda r | r | \jump Coda r | r | \ro \rc 2 r", &[0, 1, 0, 1, 2, 3, 4, 4, 5, 6, 7, 8, 3, 4, 5, 10, 11, 12, 12]),
    ("dal-segno-segno-al-fine", r"\ro :1 r | \rc 2 r | r | \jump SegnoSegno r | \ro \rc 2 r | \jump Fine | r | r | \jump DalSegnoSegnoAlFine r | r |", &[0, 1, 0, 1, 2, 3, 4, 4, 5, 6, 7, 8, 3, 4, 5]),
    ("da-capo-al-coda-on-repeat-end", r"\ro :1 r | \jump DaCoda r | \rc 2 \jump DaCapoAlCoda r | \jump Coda r", &[0, 1, 2, 0, 1, 2, 0, 1, 3]),
    ("da-capo-on-repeat-end", r"\ro :1 r | \rc 3 \jump DaCapo r | r", &[0, 1, 0, 1, 0, 1, 0, 1, 2]),
    ("dal-segno-on-repeat-end", r"\ro :1 r | \jump Segno r | \rc 2 \jump DalSegno r | r", &[0, 1, 2, 0, 1, 2, 1, 2, 3]),
    ("da-capo-al-fine-on-repeat-end", r"\ro :1 r | \jump Fine r | \rc 2 \jump DaCapoAlFine r | r", &[0, 1, 2, 0, 1, 2, 0, 1]),
    ("dal-segno-al-coda-on-repeat-end", r":1 r | \ro \jump Segno r | \jump DaCoda r | \rc 2 \jump DalSegnoAlCoda r | \jump Coda r", &[0, 1, 2, 3, 1, 2, 3, 1, 2, 4]),
    ("da-capo-inside-repeat", r"\ro :1 r | \jump DaCapo r | \rc 2 r | r", &[0, 1, 2, 0, 1, 0, 1, 2, 3]),
    ("fine-on-repeat-end-after-da-capo", r"\ro :1 r | \rc 2 \jump Fine r | \jump DaCapoAlFine r | r", &[0, 1, 0, 1, 2, 0, 1]),
    ("to-coda-on-repeat-end-after-da-capo", r"\ro :1 r | \rc 2 \jump DaCoda r | \jump DaCapoAlCoda r | \jump Coda r", &[0, 1, 0, 1, 2, 0, 1, 3]),
    ("da-capo-in-first-ending-not-taken", r":1 r | \ro r | \ae 1 \rc 2 \jump DaCapo r | \ae 2 r | r", &[0, 1, 2, 1, 3, 4]),
    ("da-capo-al-coda-reached-again", r":1 r | \jump DaCoda r | \jump Coda r | \jump DaCapoAlCoda r | r", &[0, 1, 2, 3, 0, 1, 2, 3, 4]),
    ("dal-segno-al-coda-reached-again", r":1 r | \jump Segno r | \jump DaCoda r | \jump Coda r | \jump DalSegnoAlCoda r | r", &[0, 1, 2, 3, 4, 1, 2, 3, 4, 5]),
    ("coda-before-to-coda", r":1 r | \jump Coda r | r | \jump DaCoda r | \jump DaCapoAlCoda r | r", &[0, 1, 2, 3, 4, 0, 1, 2, 3, 1, 2, 3, 4, 5]),
    ("da-capo-al-coda-missing-to-coda", r":1 r | r | \jump DaCapoAlCoda r | \jump Coda r", &[0, 1, 2, 0, 1, 2, 3]),
    ("da-capo-al-fine-missing-fine", r":1 r | \jump DaCapoAlFine r | r", &[0, 1, 0, 1, 2]),
    ("chained-jumps", r":1 r | \jump Fine r | \jump Segno r | \jump DaCoda r | \jump DalSegnoAlCoda r | \jump Coda r | \jump DaCapoAlFine r", &[0, 1, 2, 3, 4, 2, 3, 5, 6, 0, 1]),
    ("da-capo-in-second-ending", r":1 r | \ro r | \ae 1 \rc 2 r | \ae 2 \jump DaCapo r | r", &[0, 1, 2, 1, 3, 0, 1, 3, 4]),
    ("to-coda-in-second-ending", r"\ro :1 r | \ae 1 \rc 2 r | \ae 2 \jump DaCoda r | \jump DaCapoAlCoda r | \jump Coda r", &[0, 1, 0, 2, 3, 0, 2, 4]),
    ("to-coda-in-skipped-first-ending", r"\ro :1 r | \ae 1 \rc 2 \jump DaCoda r | \ae 2 r | \jump DaCapoAlCoda r | \jump Coda r", &[0, 1, 0, 2, 3, 0, 2, 3, 4]),
    ("dal-segno-into-repeat-with-endings", r"\ro :1 r | \jump Segno r | \ae 1 \rc 2 r | \ae 2 r | \jump DalSegno r | r", &[0, 1, 2, 0, 1, 3, 4, 1, 3, 4, 5]),
    ("da-capo-after-endings-sign-in-all", r"\ro :1 r | \ae 1 \rc 2 r | \ae 2 \rc 2 r | \jump DaCapo r | r", &[0, 1, 0, 2, 3, 0, 2, 3, 4]),
    ("da-capo-after-multi-bar-first-ending", r"\ro :1 r | \ae 1 r | \ae 1 \rc 2 r | \ae 2 r | \jump DaCapo r | r", &[0, 1, 2, 0, 3, 4, 0, 3, 4, 5]),
    ("dal-segno-into-endings-sign-in-all", r"\ro :1 r | \jump Segno r | \ae 1 \rc 2 r | \ae 2 \rc 2 r | \jump DalSegno r | r", &[0, 1, 2, 0, 1, 3, 4, 1, 3, 4, 5]),
    ("interleaved-repeat-and-jump", r":1 r | \jump Segno r | \ro \rc 2 r | \jump DaCoda r | r | \jump DalSegnoAlCoda r | r | \jump Coda r | \rc 2 r | r | \ro \rc 2 r", &[0, 1, 2, 2, 3, 4, 5, 6, 7, 8, 0, 1, 2, 2, 3, 4, 5, 1, 2, 3, 7, 8, 9, 10, 10]),
];

#[test]
fn alphatab_cases() {
    let mut failed = Vec::new();
    for (name, tex, expected) in CASES {
        let got = order(&parse(tex));
        if got != *expected {
            failed.push(format!(
                "{name}:\n  expected {expected:?}\n  got      {got:?}"
            ));
        }
    }
    // Two sections of the Segno/Coda case one after the other: each jump finds its own marks.
    let twice = format!("{SEGNO_CODA} | {SEGNO_CODA}");
    let got = order(&parse(&twice));
    let first = [0, 1, 0, 1, 2, 3, 4, 4, 5, 6, 7, 8, 3, 4, 5, 10, 11, 12, 12];
    let expected: Vec<usize> = first
        .iter()
        .copied()
        .chain(first.iter().map(|b| b + 13))
        .collect();
    if got != expected {
        failed.push(format!(
            "multiple-jumps-same-target:\n  expected {expected:?}\n  got      {got:?}"
        ));
    }
    assert!(
        failed.is_empty(),
        "{} of {} cases differ:\n{}",
        failed.len(),
        CASES.len() + 1,
        failed.join("\n")
    );
}

#[test]
fn alphatab_files() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp5");
    for (file, expected) in [
        ("repeat-close.gp5", &[0, 1, 0, 1, 2][..]),
        ("repeat-close-multi.gp5", &[0, 1, 0, 1, 0, 1, 0, 1, 2]),
        ("repeat-close-without-start-at-beginning.gp5", &[0, 1, 0, 1]),
        (
            "repeat-close-alternate-endings.gp5",
            &[0, 1, 0, 2, 3, 0, 1, 0, 4],
        ),
    ] {
        let bytes = std::fs::read(dir.join(file)).unwrap();
        let score = io_gp::import(&bytes).unwrap().score;
        assert_eq!(order(&score.master_bars), expected, "{file}");
    }
}

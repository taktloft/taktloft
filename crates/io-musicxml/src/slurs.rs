// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Slurs over several beats (#185). MusicXML marks their two ends, Taktloft each beat a slur goes
//! on from ([`model::BeatMarks::legato`]).

use std::collections::BTreeMap;

use model::{ImportIssue, ImportReport};

use crate::write::Xml;
use crate::xml::{Node, children, elements};

/// The numbers of our slurs are above those of hammer-ons and slides ([`crate::links`]), which
/// have slurs of their own.
const FIRST_NUMBER: usize = 7;

/// The slurs that are open while a part is read: their numbers, by staff and voice.
#[derive(Default)]
pub(crate) struct Slurs {
    open: BTreeMap<(usize, String), Vec<String>>,
}

impl Slurs {
    /// Reads the ends of slurs at a note or rest. Answers whether a slur goes on from it.
    pub fn read(
        &mut self,
        note: Node,
        voice: &(usize, String),
        grace: bool,
        report: &mut ImportReport,
    ) -> bool {
        let notations = || children(note, "notations").flat_map(elements);
        let ends = |kind: &'static str| -> Vec<String> {
            let slurs = notations().filter(|n| n.tag_name().name() == "slur");
            let of = slurs.filter(|n| n.attribute("type") == Some(kind));
            of.map(|n| n.attribute("number").unwrap_or("1").to_string())
                .collect()
        };
        for number in ends("stop") {
            // It can end in another voice than it began in.
            let own = self.open.get(voice).is_some_and(|o| o.contains(&number));
            for (key, open) in &mut self.open {
                if !own || key == voice {
                    open.retain(|n| *n != number);
                }
            }
        }
        // A hammer-on, pull-off or slide says it already.
        let starts = |n: Node| n.attribute("type") == Some("start");
        let joined = notations().any(|n| match n.tag_name().name() {
            "slide" | "glissando" => starts(n),
            "technical" => elements(n)
                .any(|t| matches!(t.tag_name().name(), "hammer-on" | "pull-off") && starts(t)),
            _ => false,
        });
        for number in ends("start") {
            // (Other programs stay below our numbers.)
            if joined && number.parse().is_ok_and(|n: usize| n < FIRST_NUMBER) {
                continue;
            }
            if grace {
                // From a grace note to its note.
                report.add(ImportIssue::Slurs);
                continue;
            }
            let open = self.open.entry(voice.clone()).or_default();
            if !open.contains(&number) {
                open.push(number);
            }
        }
        !grace && self.open.get(voice).is_some_and(|open| !open.is_empty())
    }
}

/// Writes the end of a slur at a beat of voice `slot`, or its start: `before` says whether one
/// comes from the beat before, `now` whether one goes on from this one.
pub(crate) fn write(xml: &mut Xml, slot: usize, before: bool, now: bool) {
    let number = (FIRST_NUMBER + slot).to_string();
    for (is, kind) in [(before && !now, "stop"), (now && !before, "start")] {
        if is {
            xml.empty("slur", &[("type", kind), ("number", &number)]);
        }
    }
}

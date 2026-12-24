// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Simile signs (#179) as MusicXML has them: `<measure-repeat>` says in one measure that signs
//! begin, each for so many measures, and in the first measure without one that they stopped.

use model::{ImportIssue, ImportReport, Simile};

use crate::write::Xml;
use crate::xml::{Node, content};

/// The sign over one or two bars, by how many it is for and which of them this is.
fn sign(measures: usize, place: usize) -> Option<Simile> {
    match (measures, place) {
        (1, _) => Some(Simile::Single),
        (2, 0) => Some(Simile::DoubleFirst),
        (2, _) => Some(Simile::DoubleSecond),
        _ => None,
    }
}

/// The signs that go on in a part: per staff for how many measures each is, and in which
/// measure they began.
#[derive(Default)]
pub(crate) struct Running {
    staves: Vec<Option<(usize, usize)>>,
}

impl Running {
    /// Reads a `<measure-repeat>` for one staff (0-based), or for all `count` of them.
    pub fn read(&mut self, node: Node, staff: Option<usize>, count: usize, index: usize) {
        self.staves.resize(count.max(self.staves.len()), None);
        let starts = node.attribute("type") != Some("stop");
        let measures: usize = content(node).parse().unwrap_or(1);
        for (place, running) in self.staves.iter_mut().enumerate() {
            if staff.is_none_or(|staff| staff == place) {
                *running = starts.then_some((measures.max(1), index));
            }
        }
    }

    /// The signs of a measure, by staff. Those for more than two measures are left out.
    pub fn signs(&self, index: usize, report: &mut ImportReport) -> Vec<Option<Simile>> {
        let of = |running: &Option<(usize, usize)>| {
            let (measures, began) = (*running)?;
            let place = (index - began) % measures;
            let sign = sign(measures, place);
            if sign.is_none() && place == 0 {
                report.add(ImportIssue::SimileMarks);
            }
            sign
        };
        self.staves.iter().map(of).collect()
    }
}

/// Writes what changes at a measure into its `<attributes>`: for how many measures the signs
/// before it were and those from here on are. `staff` is 0-based, `None` for the only one.
pub fn write(xml: &mut Xml, staff: Option<usize>, before: Option<usize>, now: Option<usize>) {
    if before == now {
        return;
    }
    let number = staff.map(|staff| (staff + 1).to_string());
    let attributes: Vec<_> = number.iter().map(|n| ("number", n.as_str())).collect();
    if before.is_some() {
        xml.inside("measure-style", &attributes, |xml| {
            xml.empty("measure-repeat", &[("type", "stop")]);
        });
    }
    if let Some(measures) = now {
        xml.inside("measure-style", &attributes, |xml| {
            let slashes = measures.to_string();
            let attributes = [("type", "start"), ("slashes", slashes.as_str())];
            xml.text_with("measure-repeat", &attributes, measures);
        });
    }
}

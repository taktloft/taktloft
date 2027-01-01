// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lists of steps that the undo and redo buttons show (#865).

use document::{Replay, StepInfo};
use model::Id;

use crate::Engine;
use crate::api::{History, HistoryStep};
use crate::edit::{self, CursorRef};
use crate::to_json;

/// As many steps as a list shows.
const SHOWN: usize = 20;

impl Engine {
    /// The latest steps to undo and to redo, as [`History`] JSON.
    pub fn history(&self) -> String {
        let list = |undo: bool| {
            let steps = self.document().steps(undo, SHOWN);
            steps.into_iter().map(|s| self.listed(undo, s)).collect()
        };
        to_json(&History {
            undo: list(true),
            redo: list(false),
        })
    }

    fn listed(&self, undone: bool, step: StepInfo) -> HistoryStep {
        let nowhere = Id {
            origin: 0,
            counter: 0,
        };
        let cursor = CursorRef {
            staff: nowhere,
            bar: nowhere,
            voice: 0,
            beat: None,
            string: 255,
        };
        let replay = Replay {
            step: step.id,
            undone,
            kind: step.kind,
            values: None,
            touched: step.touched,
            also: step.also,
        };
        let place = edit::place(self.document().score(), &replay, &cursor);
        HistoryStep {
            step: replay.step as u32,
            kind: replay.kind.name(),
            bar: place
                .cursor
                .filter(|_| place.in_score)
                .map(|c| self.column_of(c.bar)),
            track: place.track,
            master: place.master,
            bus: place.bus,
            knobs: replay.touched.knobs,
            also: replay.also,
        }
    }
}

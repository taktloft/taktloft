// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Undo and redo of any step, not only the latest (#865): a step is taken back with the later
//! ones that build on it, and made again with the earlier ones it builds on.
//!
//! Both stacks have what must go first on top: a step only ever needs steps above it to go
//! with it, whichever stack it is on.

use crate::step::Step;
use crate::{Document, Error, Replay, StepKind, Touched};

/// A step that can be undone or redone, as a list of them shows it.
#[derive(Clone, PartialEq, Debug)]
pub struct StepInfo {
    /// Its number, for [`Document::undo_step`] and [`Document::redo_step`].
    pub id: u64,
    pub kind: StepKind,
    /// What it is about, as far as its undo (or redo) names it.
    pub touched: Touched,
    /// How many other steps go with it.
    pub also: usize,
}

/// The places in `steps` of the one at `at` and of those above it that meet it, or one that
/// goes with it; the topmost first.
fn together(steps: &[Step], at: usize) -> Vec<usize> {
    let mut taken = vec![at];
    for (index, step) in steps.iter().enumerate().skip(at + 1) {
        if taken
            .iter()
            .any(|&t| steps[t].footprint.meets(&step.footprint))
        {
            taken.push(index);
        }
    }
    taken.reverse();
    taken
}

/// The places of the top step and of those under it that went together with it last time.
fn latest(steps: &[Step]) -> Vec<usize> {
    let Some(top) = steps.last() else {
        return Vec::new();
    };
    let with = |step: &&Step| top.with.is_some() && step.with == top.with;
    let count = steps.iter().rev().take_while(with).count().max(1);
    (steps.len() - count..steps.len()).rev().collect()
}

impl Document {
    /// Takes back this replica's latest operation. Operations of other replicas stay, also
    /// those made after it. Returns `false` if there is nothing to undo. Steps that were made
    /// again together just before are taken back together.
    ///
    /// Parts of the operation that others have made pointless in the meantime are skipped:
    /// a fret can't be set back on a note that somebody deleted.
    pub fn undo(&mut self) -> Result<bool, Error> {
        let places = latest(&self.undo_steps);
        self.go(true, &places)
    }

    /// Applies the latest undone operation again, with those that were undone together with
    /// it. Returns `false` if there is nothing to redo.
    pub fn redo(&mut self) -> Result<bool, Error> {
        let places = latest(&self.redo_steps);
        self.go(false, &places)
    }

    /// Takes back the step with this number, with the later ones that build on it. Returns
    /// `false` if there is no such step to undo.
    pub fn undo_step(&mut self, id: u64) -> Result<bool, Error> {
        self.pick(true, id)
    }

    /// Makes the undone step with this number again, with the earlier ones it builds on.
    /// Returns `false` if there is no such step to redo.
    pub fn redo_step(&mut self, id: u64) -> Result<bool, Error> {
        self.pick(false, id)
    }

    /// The latest steps that can be undone (or redone), at most `most`: the next one first.
    pub fn steps(&self, undo: bool, most: usize) -> Vec<StepInfo> {
        let steps = self.stack(undo);
        let first = steps.len().saturating_sub(most);
        let info = |at: usize| {
            let step = &steps[at];
            let mut touched = Touched::default();
            step.actions.iter().for_each(|action| touched.add(action));
            StepInfo {
                id: step.id,
                kind: step.kind,
                touched,
                also: together(steps, at).len() - 1,
            }
        };
        (first..steps.len()).rev().map(info).collect()
    }

    fn stack(&self, undo: bool) -> &Vec<Step> {
        if undo {
            &self.undo_steps
        } else {
            &self.redo_steps
        }
    }

    fn pick(&mut self, undo: bool, id: u64) -> Result<bool, Error> {
        let steps = self.stack(undo);
        let at = steps.iter().position(|step| step.id == id);
        let places = at.map_or(Vec::new(), |at| together(steps, at));
        let with = (places.len() > 1).then_some(id);
        for &place in &places {
            let steps = if undo {
                &mut self.undo_steps
            } else {
                &mut self.redo_steps
            };
            steps[place].with = with;
        }
        self.go(undo, &places)
    }

    /// Undoes or redoes the steps at `places` (the topmost first), as one replay: it is called
    /// after the step the others went with.
    fn go(&mut self, undo: bool, places: &[usize]) -> Result<bool, Error> {
        self.last_created.clear();
        let mut all: Option<Replay> = None;
        for &place in places {
            let step = if undo {
                self.undo_steps.remove(place)
            } else {
                self.redo_steps.remove(place)
            };
            let named = step.with.is_none_or(|id| id == step.id);
            let inverse = self.perform_step(step, undo)?;
            if undo {
                self.redo_steps.push(inverse);
            } else {
                self.undo_steps.push(inverse);
            }
            let Some(replay) = self.replay.take() else {
                continue;
            };
            all = Some(match all {
                None => replay,
                Some(mut all) => {
                    // The names are those of the step that the others went with.
                    let knobs = if named {
                        replay.touched.knobs.clone()
                    } else {
                        std::mem::take(&mut all.touched.knobs)
                    };
                    all.touched.append(replay.touched);
                    all.touched.knobs = knobs;
                    all.values = None;
                    all.also += 1;
                    if named {
                        (all.step, all.kind) = (replay.step, replay.kind);
                    }
                    all
                }
            });
        }
        self.replay = all;
        Ok(!places.is_empty())
    }
}

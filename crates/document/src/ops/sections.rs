// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Operations on the sections that start at a bar.

use model::Id;

use super::{Action, Op};
use crate::codec::{self, SectionMark};
use crate::schema;
use crate::{Document, Error};

impl Document {
    pub(super) fn perform_sections(&mut self, op: Op) -> Result<(Option<Id>, Action), Error> {
        match op {
            Op::SetSection { bar, section } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let index = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                let stored = schema::stored_master_bar(&list, index)?;
                let (master, old) = codec::decode_master_bar(&stored)?;
                let mark = match section {
                    Some(text) => Some(SectionMark {
                        id: match &old {
                            Some(old) => old.id,
                            None => self.new_id(),
                        },
                        letter: text.letter,
                        name: text.name,
                        // Renaming a section keeps its groove.
                        groove: old.as_ref().and_then(|old| old.groove),
                    }),
                    None => None,
                };
                list.set(index, codec::encode_master_bar(&master, mark.as_ref()))?;
                Ok((
                    mark.as_ref().map(|mark| mark.id),
                    Action::PutSection { bar, mark: old },
                ))
            }
            Op::SetSectionGroove { bar, groove } => {
                if groove.is_some_and(|g| !g.is_valid()) {
                    return Err(Error::InvalidScore(
                        "a groove swings between 50 and 75 percent and has an amount up to 100"
                            .into(),
                    ));
                }
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let index = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                let stored = schema::stored_master_bar(&list, index)?;
                let (master, old) = codec::decode_master_bar(&stored)?;
                let Some(old) = old else {
                    return Err(Error::NotFound("section", bar));
                };
                let mark = SectionMark {
                    groove,
                    ..old.clone()
                };
                list.set(index, codec::encode_master_bar(&master, Some(&mark)))?;
                Ok((
                    None,
                    Action::PutSection {
                        bar,
                        mark: Some(old),
                    },
                ))
            }
            _ => unreachable!("`perform_op` sends only sections operations here"),
        }
    }
}

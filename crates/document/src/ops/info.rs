// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Operations on the score's style and its information fields.

use model::Id;

use super::{Action, Op};
use crate::{Document, Error};
use crate::{schema, style};

impl Document {
    pub(super) fn perform_info(&mut self, op: Op) -> Result<(Option<Id>, Action), Error> {
        match op {
            Op::SetStyle { field, value } => {
                if let Some(value) = &value
                    && !model::Stylesheet::default().set(field, value.clone())
                {
                    return Err(Error::InvalidScore(format!(
                        "{value:?} is not a value for the stylesheet's {}",
                        field.key()
                    )));
                }
                let old = style::stored(&self.store, field);
                style::write_field(&self.store, field, value.as_ref())?;
                Ok((None, Action::Op(Op::SetStyle { field, value: old })))
            }
            Op::SetMeta { field, text } => {
                let map = self.store.get_map(schema::META);
                let key = schema::meta_key(field);
                let old = match map.get(key) {
                    Some(value) => schema::text_value(&value, "song information")?,
                    None => String::new(),
                };
                if text.is_empty() {
                    if map.get(key).is_some() {
                        map.delete(key)?;
                    }
                } else {
                    map.insert(key, text.as_str())?;
                }
                Ok((None, Action::Op(Op::SetMeta { field, text: old })))
            }
            Op::SetHumanize { humanize } => {
                let map = self.store.get_map(schema::META);
                let old = match map.get(schema::HUMANIZE) {
                    Some(value) => schema::humanize(&value)?,
                    None => model::Humanize::FULL,
                };
                if humanize == model::Humanize::FULL {
                    if map.get(schema::HUMANIZE).is_some() {
                        map.delete(schema::HUMANIZE)?;
                    }
                } else {
                    map.insert(schema::HUMANIZE, i64::from(humanize.percent()))?;
                }
                Ok((None, Action::Op(Op::SetHumanize { humanize: old })))
            }
            _ => unreachable!("`perform_op` sends only info operations here"),
        }
    }
}

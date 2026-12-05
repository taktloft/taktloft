// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The stylesheet in the editor's JSON (issue #145): the inspection's `"stylesheet"` object
//! has one entry per [`StyleField`], under its key (`"paper": "a4"`, `"marginTop": 15`,
//! `"barNumbers": true`, …), and a change (`set.stylesheet`) names the fields it sets, with
//! `null` for "back to the default". The UI's types of both are generated from
//! [`StyleField::all`] (`crate::typescript`).

use document::Op;
use model::{StyleField, StyleValue, Stylesheet};
use serde_json::{Map, Value};

use crate::Error;

fn value_json(value: StyleValue) -> Value {
    match value {
        StyleValue::Bool(on) => Value::Bool(on),
        StyleValue::Number(n) => {
            // Millimetres to a tenth, without float noise (6.5, not 6.500000476).
            let rounded = (f64::from(n) * 10.0).round() / 10.0;
            serde_json::Number::from_f64(rounded).map_or(Value::Null, Value::Number)
        }
        StyleValue::Text(text) => Value::String(text),
    }
}

/// Every field of a stylesheet, by key.
pub fn stylesheet_json(style: &Stylesheet) -> Map<String, Value> {
    let mut out = Map::new();
    for field in StyleField::all() {
        out.insert(field.key(), value_json(style.get(field)));
    }
    out
}

/// Reads a stylesheet change: the fields it names and their values (`None`: the default).
/// An unknown key, or a value that doesn't suit its field, refuses the whole change.
pub fn parse_change(
    change: &Map<String, Value>,
) -> Result<Vec<(StyleField, Option<StyleValue>)>, Error> {
    let mut out = Vec::with_capacity(change.len());
    for (key, value) in change {
        let field = StyleField::from_key(key)
            .ok_or_else(|| Error::Request(format!("not a stylesheet setting: {key}")))?;
        let value = match value {
            Value::Null => None,
            Value::Bool(on) => Some(StyleValue::Bool(*on)),
            Value::Number(n) => Some(StyleValue::Number(n.as_f64().unwrap_or(f64::NAN) as f32)),
            Value::String(text) => Some(StyleValue::Text(text.clone())),
            _ => {
                return Err(Error::Request(format!(
                    "not a value for the stylesheet's {key}"
                )));
            }
        };
        if let Some(value) = &value
            && !Stylesheet::default().set(field, value.clone())
        {
            return Err(Error::Request(format!(
                "not a value for the stylesheet's {key}: {value:?}"
            )));
        }
        out.push((field, value));
    }
    Ok(out)
}

/// The operations of a stylesheet change: only for the fields whose value would change.
pub fn change_ops(style: &Stylesheet, change: &Map<String, Value>) -> Result<Vec<Op>, Error> {
    let defaults = Stylesheet::default();
    Ok(parse_change(change)?
        .into_iter()
        .filter(|(field, value)| {
            let wanted = value.clone().unwrap_or_else(|| defaults.get(*field));
            wanted != style.get(*field)
        })
        .map(|(field, value)| Op::SetStyle { field, value })
        .collect())
}

/// A stylesheet from a change applied to the defaults (the user's default stylesheet for a
/// new song). Settings it can't use (one a later version saved) are skipped.
pub fn from_change(change: &Map<String, Value>) -> Stylesheet {
    let mut style = Stylesheet::default();
    for (key, value) in change {
        let one = Map::from_iter([(key.clone(), value.clone())]);
        if let Ok(parsed) = parse_change(&one) {
            for (field, value) in parsed {
                if let Some(value) = value {
                    style.set(field, value);
                }
            }
        }
    }
    style
}

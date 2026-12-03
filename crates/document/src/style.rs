// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The stylesheet in the store (issue #145; `model::Stylesheet`).
//!
//! ```text
//! "style"   map   <field key> → bool | f64 | string   ("paper", "marginTop", "barNumbers", …)
//! ```
//!
//! One entry per field, so two people changing different settings at the same time both
//! keep theirs (last writer wins per field). A field without an entry has its default; a
//! song that never touched its stylesheet has an empty map. Keys this app doesn't know (a
//! switch added by a later version) and values it can't use are skipped, not misread, and
//! stay in the store: older readers ignore the map's new keys, so new fields need no new
//! format level.

use loro::{LoroDoc, LoroValue, ValueOrContainer};
use model::{StyleField, StyleValue, Stylesheet};

use crate::Error;

pub(crate) const STYLE: &str = "style";

fn to_loro(value: &StyleValue) -> LoroValue {
    match value {
        StyleValue::Bool(on) => LoroValue::Bool(*on),
        StyleValue::Number(n) => LoroValue::Double(f64::from(*n)),
        StyleValue::Text(text) => LoroValue::from(text.as_str()),
    }
}

fn from_loro(value: &LoroValue) -> Option<StyleValue> {
    match value {
        LoroValue::Bool(on) => Some(StyleValue::Bool(*on)),
        LoroValue::Double(n) => Some(StyleValue::Number(*n as f32)),
        LoroValue::I64(n) => Some(StyleValue::Number(*n as f32)),
        LoroValue::String(text) => Some(StyleValue::Text(text.to_string())),
        _ => None,
    }
}

/// The stylesheet the store holds: the defaults, with every entry that can be read set.
pub(crate) fn read_stylesheet(doc: &LoroDoc) -> Stylesheet {
    let mut style = Stylesheet::default();
    doc.get_map(STYLE).for_each(|key, value| {
        if let (Some(field), ValueOrContainer::Value(value)) = (StyleField::from_key(key), value)
            && let Some(value) = from_loro(&value)
        {
            // A value out of range keeps the default.
            style.set(field, value);
        }
    });
    style
}

/// What the store holds for a field: `None` if it has no entry (the default applies).
pub(crate) fn stored(doc: &LoroDoc, field: StyleField) -> Option<StyleValue> {
    match doc.get_map(STYLE).get(&field.key())? {
        ValueOrContainer::Value(value) => from_loro(&value),
        ValueOrContainer::Container(_) => None,
    }
}

/// Writes a field, or removes its entry (`None`: back to the default).
pub(crate) fn write_field(
    doc: &LoroDoc,
    field: StyleField,
    value: Option<&StyleValue>,
) -> Result<(), Error> {
    let map = doc.get_map(STYLE);
    let key = field.key();
    match value {
        Some(value) => map.insert(&key, to_loro(value))?,
        None => {
            if map.get(&key).is_some() {
                map.delete(&key)?;
            }
        }
    }
    Ok(())
}

/// Writes a whole stylesheet into an empty store: only the fields that differ from the
/// defaults, so a song with the default stylesheet keeps an empty map.
pub(crate) fn write_stylesheet(doc: &LoroDoc, style: &Stylesheet) -> Result<(), Error> {
    let defaults = Stylesheet::default();
    for field in StyleField::all() {
        let value = style.get(field);
        if value != defaults.get(field) {
            write_field(doc, field, Some(&value))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::Switch;

    #[test]
    fn round_trip_and_unknown_keys() {
        let doc = LoroDoc::new();
        let mut style = Stylesheet::default();
        style.set_switch(Switch::HideTabRhythm, true);
        style.staff_size = 6.5;
        style.header[1] = "%TITLE%".into();
        write_stylesheet(&doc, &style).unwrap();
        assert_eq!(doc.get_map(STYLE).len(), 3);
        // A key of a later version and a value of the wrong kind are skipped.
        doc.get_map(STYLE).insert("hideSomethingNew", true).unwrap();
        doc.get_map(STYLE).insert("landscape", "yes").unwrap();
        assert_eq!(read_stylesheet(&doc), style);
        write_field(&doc, StyleField::StaffSize, None).unwrap();
        assert_eq!(read_stylesheet(&doc).staff_size, 7.0);
        assert_eq!(stored(&doc, StyleField::StaffSize), None);
        assert_eq!(
            stored(&doc, StyleField::Switch(Switch::HideTabRhythm)),
            Some(StyleValue::Bool(true))
        );
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Helpers for reading the XML tree and for the errors of the import.

use super::Result;
use crate::Error;
use roxmltree::Node;
use std::str::FromStr;

pub(super) fn elements<'a, 'input>(
    node: Node<'a, 'input>,
) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children().filter(|n| n.is_element())
}

pub(super) fn child_named<'a, 'input>(
    node: Node<'a, 'input>,
    name: &str,
) -> Option<Node<'a, 'input>> {
    elements(node).find(|c| c.has_tag_name(name))
}

/// Trimmed text of an element (CDATA included); empty if it has none.
pub(super) fn text<'a>(node: Node<'a, '_>) -> &'a str {
    node.text().unwrap_or_default().trim()
}

pub(super) fn child_text<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    child_named(node, name).map(text)
}

pub(super) fn gpif_id(node: Node) -> Result<i64> {
    let id = node
        .attribute("id")
        .ok_or_else(|| format_error(format!("a <{}> has no id", node.tag_name().name())))?;
    parse(id)
}

pub(super) fn parse<T: FromStr>(text: &str) -> Result<T> {
    text.trim().parse().map_err(|_| bad_number(text))
}

pub(super) fn parse_attr<T: FromStr>(node: Node, name: &str) -> Result<Option<T>> {
    node.attribute(name).map(parse).transpose()
}

/// A whitespace-separated list of integers, as GPIF uses for references.
pub(super) fn id_list(text: &str) -> Result<Vec<i64>> {
    text.split_whitespace().map(parse).collect()
}

pub(super) fn format_error(message: String) -> Error {
    Error::Format(message)
}

pub(super) fn bad_number(text: &str) -> Error {
    format_error(format!("\"{text}\" is not a valid number here"))
}

pub(super) fn missing(from: &str, from_id: i64, what: &str, id: i64) -> Error {
    if from_id >= 0 {
        format_error(format!(
            "{from} {from_id} refers to {what} {id}, which doesn't exist"
        ))
    } else {
        format_error(format!(
            "a {from} refers to {what} {id}, which doesn't exist"
        ))
    }
}

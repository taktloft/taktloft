// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shorthands for reading the XML tree.

use std::str::FromStr;

pub(crate) type Node<'a> = roxmltree::Node<'a, 'a>;

pub(crate) fn children<'a>(node: Node<'a>, name: &'static str) -> impl Iterator<Item = Node<'a>> {
    node.children().filter(move |n| n.has_tag_name(name))
}

pub(crate) fn child<'a>(node: Node<'a>, name: &'static str) -> Option<Node<'a>> {
    children(node, name).next()
}

/// The element children.
pub(crate) fn elements<'a>(node: Node<'a>) -> impl Iterator<Item = Node<'a>> {
    node.children().filter(Node::is_element)
}

/// The text of an element, without the space around it.
pub(crate) fn content<'a>(node: Node<'a>) -> &'a str {
    node.text().unwrap_or_default().trim()
}

/// The text of a child; empty if there is none.
pub(crate) fn text<'a>(node: Node<'a>, name: &'static str) -> &'a str {
    child(node, name).map_or("", content)
}

/// The number in a child.
pub(crate) fn number<T: FromStr>(node: Node, name: &'static str) -> Option<T> {
    text(node, name).parse().ok()
}

pub(crate) fn attribute<T: FromStr>(node: Node, name: &str) -> Option<T> {
    node.attribute(name)?.trim().parse().ok()
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes GPIF: elements in the order they are written, one per line, as Guitar Pro does.

use std::fmt::Display;

pub(super) struct Xml {
    out: String,
    open: Vec<&'static str>,
}

/// Whether XML 1.0 can hold the character.
fn allowed(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{FFFD}' | '\u{10000}'..)
}

/// `text` without the characters XML can't hold, and with one kind of line break.
pub(super) fn clean(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    text.chars().filter(|&c| allowed(c)).collect()
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().filter(|&c| allowed(c)) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            c => out.push(c),
        }
    }
    out
}

impl Xml {
    pub fn new() -> Xml {
        Xml {
            out: String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n"),
            open: Vec::new(),
        }
    }

    /// Elements to be put into a document later ([`Xml::append`]).
    pub fn part() -> Xml {
        Xml {
            out: String::new(),
            open: Vec::new(),
        }
    }

    pub fn append(&mut self, part: Xml) {
        self.out.push_str(&part.finish());
    }

    fn tag(&mut self, name: &str, attributes: &[(&str, &dyn Display)]) {
        self.out.push('<');
        self.out.push_str(name);
        for (name, value) in attributes {
            let value = escape(&value.to_string());
            self.out.push_str(&format!(" {name}=\"{value}\""));
        }
    }

    /// An element with elements inside: those that `inside` writes.
    pub fn node(
        &mut self,
        name: &'static str,
        attributes: &[(&str, &dyn Display)],
        inside: impl FnOnce(&mut Xml),
    ) {
        self.start(name, attributes);
        inside(self);
        self.end();
    }

    /// Opens an element; [`Xml::end`] closes it.
    pub fn start(&mut self, name: &'static str, attributes: &[(&str, &dyn Display)]) {
        self.tag(name, attributes);
        self.out.push_str(">\n");
        self.open.push(name);
    }

    pub fn end(&mut self) {
        if let Some(name) = self.open.pop() {
            self.out.push_str(&format!("</{name}>\n"));
        }
    }

    pub fn empty(&mut self, name: &str, attributes: &[(&str, &dyn Display)]) {
        self.tag(name, attributes);
        self.out.push_str(" />\n");
    }

    pub fn leaf(&mut self, name: &str, value: impl Display) {
        self.leaf_with(name, &[], value);
    }

    pub fn leaf_with(
        &mut self,
        name: &str,
        attributes: &[(&str, &dyn Display)],
        value: impl Display,
    ) {
        self.tag(name, attributes);
        let value = escape(&value.to_string());
        self.out.push_str(&format!(">{value}</{name}>\n"));
    }

    /// A text of the person who wrote the song.
    pub fn text(&mut self, name: &str, text: &str) {
        let text = clean(text).replace("]]>", "]]]]><![CDATA[>");
        self.out
            .push_str(&format!("<{name}><![CDATA[{text}]]></{name}>\n"));
    }

    /// `<Property name="…">` with one element inside.
    pub fn property(&mut self, name: &str, tag: &str, value: impl Display) {
        self.node("Property", &[("name", &name)], |xml| xml.leaf(tag, value));
    }

    /// A property that is there or not.
    pub fn flag(&mut self, name: &str) {
        self.node("Property", &[("name", &name)], |xml| {
            xml.empty("Enable", &[])
        });
    }

    pub fn finish(mut self) -> String {
        while !self.open.is_empty() {
            self.end();
        }
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_elements_attributes_and_texts() {
        let mut xml = Xml::new();
        xml.start("A", &[("id", &1), ("name", &"<\"&\n\u{1}>")]);
        xml.leaf("B", "x < y");
        xml.text("C", "a]]>b\r\nc\u{0}\rd");
        xml.empty("D", &[("e", &true)]);
        xml.property("Fret", "Fret", 3);
        xml.flag("Muted");
        assert_eq!(
            xml.finish(),
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
             <A id=\"1\" name=\"&lt;&quot;&amp;&#10;&gt;\">\n<B>x &lt; y</B>\n\
             <C><![CDATA[a]]]]><![CDATA[>b\nc\nd]]></C>\n<D e=\"true\" />\n\
             <Property name=\"Fret\">\n<Fret>3</Fret>\n</Property>\n\
             <Property name=\"Muted\">\n<Enable />\n</Property>\n</A>\n"
        );
    }

    #[test]
    fn leaves_out_what_xml_cannot_hold() {
        assert_eq!(
            clean("a\u{1f}\u{fffe}\u{ffff}b\u{fffd}\u{10000}"),
            "ab\u{fffd}\u{10000}"
        );
        assert_eq!(escape("a\tb\rc\u{b}"), "a&#9;b&#13;c");
    }
}

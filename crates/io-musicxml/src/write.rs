// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A small XML writer: elements in the order they are written, indented, with escaped text.

pub struct Xml {
    out: String,
    open: Vec<&'static str>,
    /// Whether the innermost element has only text or nothing so far.
    bare: bool,
}

/// `text` for the content of an element or an attribute. Characters XML can't hold are left out.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push(' '),
            '\n' => out.push_str("&#10;"),
            c if c < ' ' || matches!(c, '\u{FFFE}' | '\u{FFFF}') => {}
            c => out.push(c),
        }
    }
    out
}

impl Xml {
    pub fn new(head: &str) -> Xml {
        Xml {
            out: head.to_string(),
            open: Vec::new(),
            bare: false,
        }
    }

    fn line(&mut self) {
        if !self.out.is_empty() && !self.out.ends_with('\n') {
            self.out.push('\n');
        }
        for _ in 0..self.open.len() {
            self.out.push(' ');
        }
    }

    fn tag(&mut self, name: &str, attributes: &[(&str, &str)]) {
        self.line();
        self.out.push('<');
        self.out.push_str(name);
        for (name, value) in attributes {
            self.out.push_str(&format!(" {name}=\"{}\"", escape(value)));
        }
    }

    /// Opens an element; [`Xml::end`] closes it.
    pub fn start(&mut self, name: &'static str, attributes: &[(&str, &str)]) {
        self.tag(name, attributes);
        self.out.push('>');
        self.open.push(name);
        self.bare = true;
    }

    pub fn end(&mut self) {
        if let Some(name) = self.open.pop() {
            if !std::mem::take(&mut self.bare) {
                self.line();
            }
            self.out.push_str(&format!("</{name}>"));
        }
    }

    /// What `content` writes, inside an element.
    pub fn inside(
        &mut self,
        name: &'static str,
        attributes: &[(&str, &str)],
        content: impl FnOnce(&mut Xml),
    ) {
        self.start(name, attributes);
        content(self);
        self.end();
    }

    /// An element without content.
    pub fn empty(&mut self, name: &str, attributes: &[(&str, &str)]) {
        self.tag(name, attributes);
        self.out.push_str("/>");
        self.bare = false;
    }

    /// An element with text.
    pub fn text(&mut self, name: &str, text: impl ToString) {
        self.text_with(name, &[], text);
    }

    pub fn text_with(&mut self, name: &str, attributes: &[(&str, &str)], text: impl ToString) {
        self.tag(name, attributes);
        let text = escape(&text.to_string());
        self.out.push_str(&format!(">{text}</{name}>"));
        self.bare = false;
    }

    /// An element around lines another writer has made; none if there are none.
    pub fn raw(&mut self, name: &'static str, lines: &str) {
        if lines.trim().is_empty() {
            return;
        }
        self.inside(name, &[], |xml| {
            for line in lines.trim_end().lines() {
                xml.line();
                xml.out.push_str(line);
            }
            xml.bare = false;
        });
    }

    /// How long the text is so far.
    pub fn size(&self) -> usize {
        self.out.len()
    }

    pub fn finish(mut self) -> String {
        while !self.open.is_empty() {
            self.end();
        }
        self.out.push('\n');
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elements_and_escapes() {
        let mut xml = Xml::new("<!-- -->\n");
        xml.start("a", &[("b", "\"<\u{1}\n")]);
        xml.text("c", "x & y");
        xml.inside("d", &[], |_| {});
        xml.inside("d", &[], |xml| xml.empty("e", &[]));
        let expected = "<!-- -->\n<a b=\"&quot;&lt;&#10;\">\n <c>x &amp; y</c>\n <d></d>\n <d>\n  <e/>\n </d>\n</a>\n";
        assert_eq!(xml.finish(), expected);
    }
}

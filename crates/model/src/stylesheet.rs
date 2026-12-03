// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The stylesheet of a song (issue #145, Guitar Pro's File → Stylesheet): how it looks on
//! paper and which notation the score shows. It is stored with the song (`document`'s
//! `style` map), so a band sees the same score everywhere.
//!
//! Every setting is a [`StyleField`] with a key (the same in the store and in the editor's
//! JSON) and a [`StyleValue`]. The notation switches are a [`Switch`] each: **adding one**
//! means a variant of [`Switch`] with its key and default ([`Switch::ALL`], [`Switch::key`],
//! [`Switch::default_on`]); the store, the JSON and the defaults follow from that, and the
//! code that draws the notation asks [`Stylesheet::switch`].

use crate::{Meta, MetaField};

/// Paper sizes. Sizes in millimetres, portrait.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Paper {
    #[default]
    A4,
    A3,
    A5,
    Letter,
    Legal,
    Tabloid,
}

impl Paper {
    pub const ALL: [Paper; 6] = [
        Paper::A4,
        Paper::A3,
        Paper::A5,
        Paper::Letter,
        Paper::Legal,
        Paper::Tabloid,
    ];

    /// Its key in the store and the JSON.
    pub fn key(self) -> &'static str {
        match self {
            Paper::A4 => "a4",
            Paper::A3 => "a3",
            Paper::A5 => "a5",
            Paper::Letter => "letter",
            Paper::Legal => "legal",
            Paper::Tabloid => "tabloid",
        }
    }

    pub fn from_key(key: &str) -> Option<Paper> {
        Paper::ALL.into_iter().find(|p| p.key() == key)
    }

    /// Width and height in millimetres, portrait.
    pub fn size_mm(self) -> (f32, f32) {
        match self {
            Paper::A4 => (210.0, 297.0),
            Paper::A3 => (297.0, 420.0),
            Paper::A5 => (148.0, 210.0),
            Paper::Letter => (215.9, 279.4),
            Paper::Legal => (215.9, 355.6),
            Paper::Tabloid => (279.4, 431.8),
        }
    }
}

/// A notation switch of the stylesheet: on or off for the whole song.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Switch {
    /// Guitar Pro's "Hide rhythm in tablature when standard notation is visible": a tab
    /// staff under a five-line staff shows only the frets.
    HideTabRhythm,
    /// Chords show their name only, never the fretboard diagram.
    HideChordDiagrams,
    /// Bar numbers above the first staff.
    BarNumbers,
    /// Guitar Pro's "Hide dynamics": no ppp … fff under the staves (they still play).
    HideDynamics,
    /// Guitar Pro's "Hide tempo": no tempo marks (♩ = 120) above the system (they still play).
    HideTempo,
}

impl Switch {
    /// Every switch, in the order the stylesheet lists them.
    pub const ALL: [Switch; 5] = [
        Switch::HideTabRhythm,
        Switch::HideChordDiagrams,
        Switch::HideDynamics,
        Switch::HideTempo,
        Switch::BarNumbers,
    ];

    /// Its key in the store and the JSON.
    pub fn key(self) -> &'static str {
        match self {
            Switch::HideTabRhythm => "hideTabRhythm",
            Switch::HideChordDiagrams => "hideChordDiagrams",
            Switch::BarNumbers => "barNumbers",
            Switch::HideDynamics => "hideDynamics",
            Switch::HideTempo => "hideTempo",
        }
    }

    /// Whether it is on in a song that doesn't set it.
    pub fn default_on(self) -> bool {
        match self {
            Switch::HideTabRhythm
            | Switch::HideChordDiagrams
            | Switch::HideDynamics
            | Switch::HideTempo => false,
            Switch::BarNumbers => true,
        }
    }

    fn bit(self) -> u64 {
        1 << (self as u32)
    }
}

/// The three places of a header or footer line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

impl Align {
    pub const ALL: [Align; 3] = [Align::Left, Align::Center, Align::Right];

    fn index(self) -> usize {
        self as usize
    }

    fn suffix(self) -> &'static str {
        match self {
            Align::Left => "Left",
            Align::Center => "Center",
            Align::Right => "Right",
        }
    }
}

/// One setting of the stylesheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StyleField {
    Paper,
    Landscape,
    MarginTop,
    MarginBottom,
    MarginLeft,
    MarginRight,
    /// The height of a five-line staff, in millimetres (the size of the music on paper).
    StaffSize,
    /// A text of the header line of every page, with `%TITLE%`-style fields ([`fill_in`]).
    Header(Align),
    Footer(Align),
    Switch(Switch),
}

/// Margins can be 0 to this many millimetres.
pub const MAX_MARGIN_MM: f32 = 100.0;
/// The staff size can be this small and this large, in millimetres.
pub const STAFF_SIZE_MM: (f32, f32) = (3.0, 12.0);
/// A header or footer text is at most this many characters.
pub const MAX_LINE_CHARS: usize = 200;

impl StyleField {
    /// Every field, in the order the stylesheet lists them.
    pub fn all() -> Vec<StyleField> {
        let mut out = vec![
            StyleField::Paper,
            StyleField::Landscape,
            StyleField::MarginTop,
            StyleField::MarginBottom,
            StyleField::MarginLeft,
            StyleField::MarginRight,
            StyleField::StaffSize,
        ];
        out.extend(Align::ALL.map(StyleField::Header));
        out.extend(Align::ALL.map(StyleField::Footer));
        out.extend(Switch::ALL.map(StyleField::Switch));
        out
    }

    /// Its key in the store and the JSON ("marginTop", "headerLeft", "barNumbers", …).
    pub fn key(self) -> String {
        match self {
            StyleField::Paper => "paper".into(),
            StyleField::Landscape => "landscape".into(),
            StyleField::MarginTop => "marginTop".into(),
            StyleField::MarginBottom => "marginBottom".into(),
            StyleField::MarginLeft => "marginLeft".into(),
            StyleField::MarginRight => "marginRight".into(),
            StyleField::StaffSize => "staffSize".into(),
            StyleField::Header(a) => format!("header{}", a.suffix()),
            StyleField::Footer(a) => format!("footer{}", a.suffix()),
            StyleField::Switch(s) => s.key().into(),
        }
    }

    pub fn from_key(key: &str) -> Option<StyleField> {
        StyleField::all().into_iter().find(|f| f.key() == key)
    }
}

/// The value of a [`StyleField`]: switches and the orientation are `Bool`, margins and the
/// staff size `Number` (millimetres), the paper and the header and footer texts `Text`.
#[derive(Clone, Debug, PartialEq)]
pub enum StyleValue {
    Bool(bool),
    Number(f32),
    Text(String),
}

/// How a song looks on paper and which notation it shows. See the module documentation.
#[derive(Clone, Debug, PartialEq)]
pub struct Stylesheet {
    pub paper: Paper,
    pub landscape: bool,
    /// Top, bottom, left, right, in millimetres.
    pub margins: [f32; 4],
    pub staff_size: f32,
    pub header: [String; 3],
    pub footer: [String; 3],
    /// The switches that are on (bits of [`Switch`]).
    switches: u64,
}

impl Default for Stylesheet {
    fn default() -> Stylesheet {
        Stylesheet {
            paper: Paper::A4,
            landscape: false,
            margins: [15.0, 15.0, 15.0, 15.0],
            staff_size: 7.0,
            header: Default::default(),
            footer: ["%COPYRIGHT%".into(), "%PAGE%/%PAGES%".into(), String::new()],
            switches: Switch::ALL
                .iter()
                .filter(|s| s.default_on())
                .fold(0, |bits, s| bits | s.bit()),
        }
    }
}

impl Stylesheet {
    pub fn switch(&self, switch: Switch) -> bool {
        self.switches & switch.bit() != 0
    }

    pub fn set_switch(&mut self, switch: Switch, on: bool) {
        if on {
            self.switches |= switch.bit();
        } else {
            self.switches &= !switch.bit();
        }
    }

    pub fn get(&self, field: StyleField) -> StyleValue {
        match field {
            StyleField::Paper => StyleValue::Text(self.paper.key().into()),
            StyleField::Landscape => StyleValue::Bool(self.landscape),
            StyleField::MarginTop => StyleValue::Number(self.margins[0]),
            StyleField::MarginBottom => StyleValue::Number(self.margins[1]),
            StyleField::MarginLeft => StyleValue::Number(self.margins[2]),
            StyleField::MarginRight => StyleValue::Number(self.margins[3]),
            StyleField::StaffSize => StyleValue::Number(self.staff_size),
            StyleField::Header(a) => StyleValue::Text(self.header[a.index()].clone()),
            StyleField::Footer(a) => StyleValue::Text(self.footer[a.index()].clone()),
            StyleField::Switch(s) => StyleValue::Bool(self.switch(s)),
        }
    }

    /// Sets a field. A value of the wrong kind or out of range (a margin over
    /// [`MAX_MARGIN_MM`], an unknown paper, …) is refused: `false`, nothing changes.
    pub fn set(&mut self, field: StyleField, value: StyleValue) -> bool {
        let margin = |n: f32| (n.is_finite() && (0.0..=MAX_MARGIN_MM).contains(&n)).then_some(n);
        let line = |text: String| (text.chars().count() <= MAX_LINE_CHARS).then_some(text);
        match (field, value) {
            (StyleField::Paper, StyleValue::Text(key)) => match Paper::from_key(&key) {
                Some(paper) => self.paper = paper,
                None => return false,
            },
            (StyleField::Landscape, StyleValue::Bool(on)) => self.landscape = on,
            (
                StyleField::MarginTop
                | StyleField::MarginBottom
                | StyleField::MarginLeft
                | StyleField::MarginRight,
                StyleValue::Number(n),
            ) => {
                let Some(n) = margin(n) else { return false };
                let index = match field {
                    StyleField::MarginTop => 0,
                    StyleField::MarginBottom => 1,
                    StyleField::MarginLeft => 2,
                    _ => 3,
                };
                self.margins[index] = n;
            }
            (StyleField::StaffSize, StyleValue::Number(n)) => {
                if !(n.is_finite() && (STAFF_SIZE_MM.0..=STAFF_SIZE_MM.1).contains(&n)) {
                    return false;
                }
                self.staff_size = n;
            }
            (StyleField::Header(a), StyleValue::Text(text)) => match line(text) {
                Some(text) => self.header[a.index()] = text,
                None => return false,
            },
            (StyleField::Footer(a), StyleValue::Text(text)) => match line(text) {
                Some(text) => self.footer[a.index()] = text,
                None => return false,
            },
            (StyleField::Switch(s), StyleValue::Bool(on)) => self.set_switch(s, on),
            _ => return false,
        }
        true
    }

    /// The paper's width and height in millimetres, turned for landscape.
    pub fn page_mm(&self) -> (f32, f32) {
        let (w, h) = self.paper.size_mm();
        if self.landscape { (h, w) } else { (w, h) }
    }

    /// The width between the left and right margins, in staff spaces (a staff is four
    /// spaces high): the width a system has on paper.
    pub fn content_width(&self) -> f32 {
        let width = self.page_mm().0 - self.margins[2] - self.margins[3];
        width.max(0.0) / (self.staff_size / 4.0)
    }
}

/// The fields a header or footer text can use, as Guitar Pro writes them: the song
/// information, and `%PAGE%` and `%PAGES%`.
pub const TEXT_FIELDS: [&str; 10] = [
    "%TITLE%",
    "%SUBTITLE%",
    "%ARTIST%",
    "%ALBUM%",
    "%WORDS%",
    "%MUSIC%",
    "%TABBER%",
    "%COPYRIGHT%",
    "%PAGE%",
    "%PAGES%",
];

/// A header or footer text with its fields filled in for page `page` of `pages`. Unknown
/// `%…%` words are kept as they are.
pub fn fill_in(text: &str, meta: &Meta, page: usize, pages: usize) -> String {
    let mut out = text.to_string();
    for (field, value) in [
        ("%TITLE%", meta.get(MetaField::Title)),
        ("%SUBTITLE%", meta.get(MetaField::Subtitle)),
        ("%ARTIST%", meta.get(MetaField::Artist)),
        ("%ALBUM%", meta.get(MetaField::Album)),
        ("%WORDS%", meta.get(MetaField::Words)),
        ("%MUSIC%", meta.get(MetaField::Music)),
        ("%TABBER%", meta.get(MetaField::Tabber)),
        ("%COPYRIGHT%", meta.get(MetaField::Copyright)),
    ] {
        out = out.replace(field, value);
    }
    out.replace("%PAGES%", &pages.to_string())
        .replace("%PAGE%", &page.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_and_are_unique() {
        let all = StyleField::all();
        for field in &all {
            assert_eq!(StyleField::from_key(&field.key()), Some(*field));
        }
        let mut keys: Vec<String> = all.iter().map(|f| f.key()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), all.len());
        for paper in Paper::ALL {
            assert_eq!(Paper::from_key(paper.key()), Some(paper));
        }
    }

    #[test]
    fn set_checks_kind_and_range() {
        let mut style = Stylesheet::default();
        assert!(style.switch(Switch::BarNumbers));
        assert!(!style.switch(Switch::HideTabRhythm));
        assert!(style.set(
            StyleField::Switch(Switch::BarNumbers),
            StyleValue::Bool(false)
        ));
        assert!(!style.switch(Switch::BarNumbers));
        assert!(!style.set(StyleField::MarginTop, StyleValue::Number(-1.0)));
        assert!(!style.set(StyleField::MarginTop, StyleValue::Bool(true)));
        assert!(!style.set(StyleField::StaffSize, StyleValue::Number(20.0)));
        assert!(!style.set(StyleField::Paper, StyleValue::Text("b5".into())));
        assert!(style.set(StyleField::Paper, StyleValue::Text("letter".into())));
        assert!(style.set(StyleField::Landscape, StyleValue::Bool(true)));
        assert_eq!(style.page_mm(), (279.4, 215.9));
        assert!(style.set(
            StyleField::Header(Align::Right),
            StyleValue::Text("%ARTIST%".into())
        ));
        assert_eq!(
            style.get(StyleField::Header(Align::Right)),
            StyleValue::Text("%ARTIST%".into())
        );
    }

    #[test]
    fn content_width_in_staff_spaces() {
        // A4 portrait, 15 mm margins, 7 mm staves: 180 mm / 1.75 mm.
        let style = Stylesheet::default();
        assert!((style.content_width() - 180.0 / 1.75).abs() < 1e-3);
    }

    #[test]
    fn fields_are_filled_in() {
        let meta = Meta {
            title: "Song".into(),
            copyright: "© Band".into(),
            ..Meta::default()
        };
        assert_eq!(
            fill_in("%TITLE% – %PAGE%/%PAGES% %COPYRIGHT% %X%", &meta, 2, 5),
            "Song – 2/5 © Band %X%"
        );
    }
}

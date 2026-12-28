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
//! code that draws the notation asks [`Stylesheet::switch`]. Settings with a few named values
//! are a [`Choice`], numbers an [`Amount`] (`choices.rs`), in the same way.

use crate::{Meta, MetaField};

mod choices;

pub use choices::{Amount, Choice, TextStyle};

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
    /// A size of its own: [`Amount::PaperWidth`] × [`Amount::PaperHeight`].
    Custom,
}

impl Paper {
    pub const ALL: [Paper; 7] = [
        Paper::A4,
        Paper::A3,
        Paper::A5,
        Paper::Letter,
        Paper::Legal,
        Paper::Tabloid,
        Paper::Custom,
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
            Paper::Custom => "custom",
        }
    }

    pub fn from_key(key: &str) -> Option<Paper> {
        Paper::ALL.into_iter().find(|p| p.key() == key)
    }

    /// Width and height in millimetres, portrait; `None` for a size of its own.
    pub fn size_mm(self) -> Option<(f32, f32)> {
        Some(match self {
            Paper::A4 => (210.0, 297.0),
            Paper::A3 => (297.0, 420.0),
            Paper::A5 => (148.0, 210.0),
            Paper::Letter => (215.9, 279.4),
            Paper::Legal => (215.9, 355.6),
            Paper::Tabloid => (279.4, 431.8),
            Paper::Custom => return None,
        })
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
    /// The title and subtitle on the first page.
    ShowTitle,
    /// The artist on the first page.
    ShowArtist,
    /// The album on the first page (#822).
    ShowAlbum,
    /// Who wrote the words and the music, on the first page.
    ShowCredits,
    /// The tuning and the capo on the first page.
    ShowTuning,
    /// The header line also on the first page, which has the title block.
    HeaderFirstPage,
    /// The last system reaches the right margin, too.
    StretchLast,
    /// The systems of a page are spread down to its bottom margin.
    SpreadSystems,
    /// Two slanted strokes between the systems of a page.
    DivideSystems,
    /// 4/4 and 2/2 as C and ¢.
    CommonTime,
    /// Section names in a frame.
    SectionFrame,
    /// Rests in the tab.
    TabRests,
    /// The rhythm of a tab that stands alone, without standard notation.
    TabStems,
    /// The word TAB at the start of a tab staff.
    TabClef,
    /// The 8 below the clef of guitars and basses, which sound an octave lower than written.
    /// Usual guitar notation, and Guitar Pro, leave it out (#823).
    GuitarClefEight,
    /// Beams are level instead of following the notes.
    FlatBeams,
    /// The marks for a triplet feel or a groove.
    FeelMarks,
    /// Crescendo and decrescendo hairpins.
    Hairpins,
    /// The free texts above the beats.
    FreeTexts,
    /// The lyrics.
    Lyrics,
    /// Down and up strokes of the pick.
    PickStrokes,
    /// H and P over hammer-ons and pull-offs.
    LegatoLetters,
    /// The dashed line after P.M. and let ring.
    TechniqueLines,
    /// The names of the chords.
    ChordNames,
    /// The finger numbers in chord diagrams.
    ChordFingers,
    /// The signs for open and muted strings over chord diagrams.
    ChordOpenMuted,
}

impl Switch {
    /// Every switch, in the order the stylesheet lists them.
    pub const ALL: [Switch; 31] = [
        Switch::HideTabRhythm,
        Switch::HideChordDiagrams,
        Switch::HideDynamics,
        Switch::HideTempo,
        Switch::BarNumbers,
        Switch::ShowTitle,
        Switch::ShowArtist,
        Switch::ShowAlbum,
        Switch::ShowCredits,
        Switch::ShowTuning,
        Switch::HeaderFirstPage,
        Switch::StretchLast,
        Switch::SpreadSystems,
        Switch::DivideSystems,
        Switch::CommonTime,
        Switch::SectionFrame,
        Switch::TabRests,
        Switch::TabStems,
        Switch::TabClef,
        Switch::GuitarClefEight,
        Switch::FlatBeams,
        Switch::FeelMarks,
        Switch::Hairpins,
        Switch::FreeTexts,
        Switch::Lyrics,
        Switch::PickStrokes,
        Switch::LegatoLetters,
        Switch::TechniqueLines,
        Switch::ChordNames,
        Switch::ChordFingers,
        Switch::ChordOpenMuted,
    ];

    /// Its key in the store and the JSON.
    pub fn key(self) -> &'static str {
        match self {
            Switch::HideTabRhythm => "hideTabRhythm",
            Switch::HideChordDiagrams => "hideChordDiagrams",
            Switch::BarNumbers => "barNumbers",
            Switch::HideDynamics => "hideDynamics",
            Switch::HideTempo => "hideTempo",
            Switch::ShowTitle => "showTitle",
            Switch::ShowArtist => "showArtist",
            Switch::ShowAlbum => "showAlbum",
            Switch::ShowCredits => "showCredits",
            Switch::ShowTuning => "showTuning",
            Switch::HeaderFirstPage => "headerFirstPage",
            Switch::StretchLast => "stretchLastSystem",
            Switch::SpreadSystems => "spreadSystems",
            Switch::DivideSystems => "divideSystems",
            Switch::CommonTime => "commonTime",
            Switch::SectionFrame => "sectionFrame",
            Switch::TabRests => "tabRests",
            Switch::TabStems => "tabStems",
            Switch::TabClef => "tabClef",
            Switch::GuitarClefEight => "guitarClefEight",
            Switch::FlatBeams => "flatBeams",
            Switch::FeelMarks => "feelMarks",
            Switch::Hairpins => "hairpins",
            Switch::FreeTexts => "freeTexts",
            Switch::Lyrics => "lyrics",
            Switch::PickStrokes => "pickStrokes",
            Switch::LegatoLetters => "legatoLetters",
            Switch::TechniqueLines => "techniqueLines",
            Switch::ChordNames => "chordNames",
            Switch::ChordFingers => "chordFingers",
            Switch::ChordOpenMuted => "chordOpenMuted",
        }
    }

    /// Whether it is on in a song that doesn't set it.
    pub fn default_on(self) -> bool {
        match self {
            Switch::HideTabRhythm
            | Switch::HideChordDiagrams
            | Switch::HideDynamics
            | Switch::HideTempo
            | Switch::HeaderFirstPage
            | Switch::StretchLast
            | Switch::SpreadSystems
            | Switch::DivideSystems
            | Switch::CommonTime
            | Switch::SectionFrame
            | Switch::FlatBeams
            | Switch::GuitarClefEight
            | Switch::ShowAlbum => false,
            Switch::BarNumbers
            | Switch::ShowTitle
            | Switch::ShowArtist
            | Switch::ShowCredits
            | Switch::ShowTuning
            | Switch::TabRests
            | Switch::TabStems
            | Switch::TabClef
            | Switch::FeelMarks
            | Switch::Hairpins
            | Switch::FreeTexts
            | Switch::Lyrics
            | Switch::PickStrokes
            | Switch::LegatoLetters
            | Switch::TechniqueLines
            | Switch::ChordNames
            | Switch::ChordFingers
            | Switch::ChordOpenMuted => true,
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
    Choice(Choice),
    Amount(Amount),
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
        out.extend(Choice::ALL.map(StyleField::Choice));
        out.extend(Amount::ALL.map(StyleField::Amount));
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
            StyleField::Choice(c) => c.key().into(),
            StyleField::Amount(a) => a.key().into(),
        }
    }

    pub fn from_key(key: &str) -> Option<StyleField> {
        StyleField::all().into_iter().find(|f| f.key() == key)
    }
}

/// The value of a [`StyleField`]: switches and the orientation are `Bool`, margins and the
/// staff size `Number` (millimetres), the paper and the header and footer texts `Text`; a
/// [`Choice`] is the `Text` of its option's key, an [`Amount`] a `Number`.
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
    /// The chosen option of each [`Choice`], in the order of [`Choice::ALL`].
    choices: [&'static str; Choice::ALL.len()],
    /// Each [`Amount`], in the order of [`Amount::ALL`].
    amounts: [f32; Amount::ALL.len()],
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
            choices: Choice::ALL.map(Choice::default_option),
            amounts: Amount::ALL.map(Amount::default_value),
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

    /// The key of the chosen option.
    pub fn choice(&self, choice: Choice) -> &'static str {
        self.choices[choice as usize]
    }

    /// Chooses the option with the key `option`; `false` if there is none.
    pub fn set_choice(&mut self, choice: Choice, option: &str) -> bool {
        let known = choice.options().iter().find(|o| **o == option);
        if let Some(option) = known {
            self.choices[choice as usize] = option;
        }
        known.is_some()
    }

    pub fn amount(&self, amount: Amount) -> f32 {
        self.amounts[amount.index()]
    }

    /// Sets a number; `false` if it is out of range.
    pub fn set_amount(&mut self, amount: Amount, value: f32) -> bool {
        let (low, high) = amount.range();
        let fits = (low..=high).contains(&value);
        if fits {
            self.amounts[amount.index()] = value;
        }
        fits
    }

    /// The size of a kind of text as a factor: 1 is the usual one.
    pub fn text_size(&self, style: TextStyle) -> f32 {
        self.amount(Amount::TextSize(style)) / 100.0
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
            StyleField::Choice(c) => StyleValue::Text(self.choice(c).into()),
            StyleField::Amount(a) => StyleValue::Number(self.amount(a)),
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
            (StyleField::Choice(c), StyleValue::Text(key)) => return self.set_choice(c, &key),
            (StyleField::Amount(a), StyleValue::Number(n)) => return self.set_amount(a, n),
            _ => return false,
        }
        true
    }

    /// The paper's width and height in millimetres, turned for landscape.
    pub fn page_mm(&self) -> (f32, f32) {
        let (w, h) = self.paper.size_mm().unwrap_or((
            self.amount(Amount::PaperWidth),
            self.amount(Amount::PaperHeight),
        ));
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
mod tests;

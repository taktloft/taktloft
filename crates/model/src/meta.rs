// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Title, artist and the other fields of the song, and how much its players humanize.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meta {
    pub title: String,
    pub subtitle: String,
    pub artist: String,
    pub album: String,
    pub words: String,
    pub music: String,
    pub copyright: String,
    pub tabber: String,
    pub instructions: String,
    pub notices: String,
    /// How much the players vary timing, strength and touch (#586).
    pub humanize: Humanize,
}

/// How much the players humanize, in percent: 0 is machine-exact, 100 (the default, and what
/// a song that doesn't say gets) the full amount (`guitar::hand`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Humanize(u8);

impl Humanize {
    pub const FULL: Humanize = Humanize(100);
    pub const NONE: Humanize = Humanize(0);

    /// The amount in percent; above 100 counts as 100.
    pub fn new(percent: u8) -> Humanize {
        Humanize(percent.min(100))
    }

    pub fn percent(self) -> u8 {
        self.0
    }

    /// The amount from 0 to 1.
    pub fn amount(self) -> f64 {
        f64::from(self.0) / 100.0
    }
}

impl Default for Humanize {
    fn default() -> Humanize {
        Humanize::FULL
    }
}

/// One text field of [`Meta`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetaField {
    Title,
    Subtitle,
    Artist,
    Album,
    Words,
    Music,
    Copyright,
    Tabber,
    Instructions,
    Notices,
}

impl MetaField {
    /// Every field, in the order the store lists them.
    pub const ALL: [MetaField; 10] = [
        MetaField::Title,
        MetaField::Subtitle,
        MetaField::Artist,
        MetaField::Album,
        MetaField::Words,
        MetaField::Music,
        MetaField::Copyright,
        MetaField::Tabber,
        MetaField::Instructions,
        MetaField::Notices,
    ];
}

impl Meta {
    pub fn get(&self, field: MetaField) -> &str {
        match field {
            MetaField::Title => &self.title,
            MetaField::Subtitle => &self.subtitle,
            MetaField::Artist => &self.artist,
            MetaField::Album => &self.album,
            MetaField::Words => &self.words,
            MetaField::Music => &self.music,
            MetaField::Copyright => &self.copyright,
            MetaField::Tabber => &self.tabber,
            MetaField::Instructions => &self.instructions,
            MetaField::Notices => &self.notices,
        }
    }

    pub fn set(&mut self, field: MetaField, text: String) {
        let target = match field {
            MetaField::Title => &mut self.title,
            MetaField::Subtitle => &mut self.subtitle,
            MetaField::Artist => &mut self.artist,
            MetaField::Album => &mut self.album,
            MetaField::Words => &mut self.words,
            MetaField::Music => &mut self.music,
            MetaField::Copyright => &mut self.copyright,
            MetaField::Tabber => &mut self.tabber,
            MetaField::Instructions => &mut self.instructions,
            MetaField::Notices => &mut self.notices,
        };
        *target = text;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_fields_are_read_and_written() {
        let mut meta = Meta::default();
        for (index, field) in MetaField::ALL.into_iter().enumerate() {
            meta.set(field, format!("text {index}"));
        }
        for (index, field) in MetaField::ALL.into_iter().enumerate() {
            assert_eq!(meta.get(field), format!("text {index}"));
        }
        assert_eq!(meta.title, "text 0");
        assert_eq!(meta.notices, "text 9");
    }

    #[test]
    fn humanize_is_full_unless_set() {
        assert_eq!(Meta::default().humanize, Humanize::FULL);
        assert_eq!(Humanize::new(250).percent(), 100);
        assert_eq!(Humanize::new(40).amount(), 0.4);
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Title, artist and the other fields of the song.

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
}

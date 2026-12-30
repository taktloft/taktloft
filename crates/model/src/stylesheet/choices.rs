// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The stylesheet's settings with a few named values ([`Choice`]) and those that are a
//! number in a range ([`Amount`]): distances and text sizes (issues #143, #146 and #150).
//!
//! **Adding one** means a variant with its key, its options or range, and its default; the
//! store, the JSON and the UI's types follow from that.

/// A setting that is one of a few named values. [`super::Stylesheet::choice`] gives the
/// chosen one's key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Choice {
    /// Where the names of the tracks stand on paper, if the pages show more than one track:
    /// `first` (before the first system), `every` (system) or `never`.
    TrackNames,
    /// Which bars have a number, if [`super::Switch::BarNumbers`] is on: `every` bar, the
    /// first of a `system` (in the horizontal line, which has only one, every bar), or every
    /// fifth (`five`).
    BarNumbering,
    /// Where chord diagrams stand on paper: `above` the score, in a `list` on the first
    /// page, or `both`.
    ChordPlace,
    /// The size of the diagrams above the score.
    ChordSize,
    /// The size of the diagrams in the list on the first page.
    ChordListSize,
    /// How many frets a diagram shows; one that needs more has more.
    ChordFrets,
    /// What a chord shows that is the same as the one before it: its `diagram`, its `name`
    /// only, or `nothing`.
    ChordRepeat,
    /// The typeface of all texts: `sans` or `serif`.
    Font,
    /// Where the small clef of a clef change stands: `before` or `after` the bar line (#823).
    ClefChanges,
    /// How the marks of the sustain pedal look: `lines`, or the `classic` signs (#238).
    PedalMarks,
}

impl Choice {
    pub const ALL: [Choice; 10] = [
        Choice::TrackNames,
        Choice::BarNumbering,
        Choice::ChordPlace,
        Choice::ChordSize,
        Choice::ChordListSize,
        Choice::ChordFrets,
        Choice::ChordRepeat,
        Choice::Font,
        Choice::ClefChanges,
        Choice::PedalMarks,
    ];

    /// Its key in the store and the JSON.
    pub fn key(self) -> &'static str {
        match self {
            Choice::TrackNames => "trackNames",
            Choice::BarNumbering => "barNumbering",
            Choice::ChordPlace => "chordPlace",
            Choice::ChordSize => "chordSize",
            Choice::ChordListSize => "chordListSize",
            Choice::ChordFrets => "chordFrets",
            Choice::ChordRepeat => "chordRepeat",
            Choice::Font => "font",
            Choice::ClefChanges => "clefChanges",
            Choice::PedalMarks => "pedalMarks",
        }
    }

    /// The keys of its values, in the order they are offered.
    pub fn options(self) -> &'static [&'static str] {
        match self {
            Choice::TrackNames => &["first", "every", "never"],
            Choice::BarNumbering => &["every", "system", "five"],
            Choice::ChordPlace => &["above", "list", "both"],
            Choice::ChordSize | Choice::ChordListSize => &["small", "medium", "large"],
            Choice::ChordFrets => &["4", "5", "6"],
            Choice::ChordRepeat => &["diagram", "name", "nothing"],
            Choice::Font => &["sans", "serif"],
            Choice::ClefChanges => &["before", "after"],
            Choice::PedalMarks => &["lines", "classic"],
        }
    }

    /// The value it has in a song that doesn't set it.
    pub fn default_option(self) -> &'static str {
        match self {
            Choice::TrackNames => "every",
            Choice::BarNumbering => "every",
            Choice::ChordPlace => "above",
            Choice::ChordSize | Choice::ChordListSize => "medium",
            Choice::ChordFrets => "5",
            Choice::ChordRepeat => "diagram",
            Choice::Font => "sans",
            Choice::ClefChanges => "before",
            Choice::PedalMarks => "lines",
        }
    }
}

/// The kinds of text in the score, each with a size of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextStyle {
    Title,
    /// Artist, words, music and tuning, in the title block.
    Credits,
    HeaderFooter,
    TrackNames,
    Sections,
    Tempo,
    BarNumbers,
    Chords,
    FreeText,
    Lyrics,
}

impl TextStyle {
    pub const ALL: [TextStyle; 10] = [
        TextStyle::Title,
        TextStyle::Credits,
        TextStyle::HeaderFooter,
        TextStyle::TrackNames,
        TextStyle::Sections,
        TextStyle::Tempo,
        TextStyle::BarNumbers,
        TextStyle::Chords,
        TextStyle::FreeText,
        TextStyle::Lyrics,
    ];

    fn key(self) -> &'static str {
        match self {
            TextStyle::Title => "sizeTitle",
            TextStyle::Credits => "sizeCredits",
            TextStyle::HeaderFooter => "sizeHeaderFooter",
            TextStyle::TrackNames => "sizeTrackNames",
            TextStyle::Sections => "sizeSections",
            TextStyle::Tempo => "sizeTempo",
            TextStyle::BarNumbers => "sizeBarNumbers",
            TextStyle::Chords => "sizeChords",
            TextStyle::FreeText => "sizeFreeText",
            TextStyle::Lyrics => "sizeLyrics",
        }
    }
}

/// A setting that is a number in a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Amount {
    /// The width and height of the paper of [`super::Paper::Custom`], in millimetres.
    PaperWidth,
    PaperHeight,
    /// The least room between two systems, in staff spaces.
    SystemGap,
    /// The least distance from a track's last line to the next track's first, in staff
    /// spaces. Notes and marks between them push them further apart.
    TrackDistance,
    /// The same between the staves of one track: notation and its tab.
    StaffDistance,
    /// The size of a kind of text, in percent of the usual one.
    TextSize(TextStyle),
}

impl Amount {
    pub const ALL: [Amount; 15] = [
        Amount::PaperWidth,
        Amount::PaperHeight,
        Amount::SystemGap,
        Amount::TrackDistance,
        Amount::StaffDistance,
        Amount::TextSize(TextStyle::Title),
        Amount::TextSize(TextStyle::Credits),
        Amount::TextSize(TextStyle::HeaderFooter),
        Amount::TextSize(TextStyle::TrackNames),
        Amount::TextSize(TextStyle::Sections),
        Amount::TextSize(TextStyle::Tempo),
        Amount::TextSize(TextStyle::BarNumbers),
        Amount::TextSize(TextStyle::Chords),
        Amount::TextSize(TextStyle::FreeText),
        Amount::TextSize(TextStyle::Lyrics),
    ];

    /// Its key in the store and the JSON.
    pub fn key(self) -> &'static str {
        match self {
            Amount::PaperWidth => "paperWidth",
            Amount::PaperHeight => "paperHeight",
            Amount::SystemGap => "systemGap",
            Amount::TrackDistance => "trackDistance",
            Amount::StaffDistance => "staffDistance",
            Amount::TextSize(style) => style.key(),
        }
    }

    /// The smallest and the largest value.
    pub fn range(self) -> (f32, f32) {
        match self {
            Amount::PaperWidth | Amount::PaperHeight => (80.0, 600.0),
            Amount::SystemGap => (0.0, 20.0),
            Amount::TrackDistance | Amount::StaffDistance => (2.0, 20.0),
            Amount::TextSize(_) => (50.0, 200.0),
        }
    }

    /// The value it has in a song that doesn't set it.
    pub fn default_value(self) -> f32 {
        match self {
            Amount::PaperWidth => 210.0,
            Amount::PaperHeight => 297.0,
            Amount::SystemGap => 4.0,
            Amount::TrackDistance => 6.0,
            Amount::StaffDistance => 4.5,
            Amount::TextSize(_) => 100.0,
        }
    }

    pub(super) fn index(self) -> usize {
        match self {
            Amount::PaperWidth => 0,
            Amount::PaperHeight => 1,
            Amount::SystemGap => 2,
            Amount::TrackDistance => 3,
            Amount::StaffDistance => 4,
            Amount::TextSize(style) => 5 + style as usize,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_offers_its_default() {
        for (index, choice) in Choice::ALL.into_iter().enumerate() {
            assert_eq!(choice as usize, index);
            assert!(choice.options().contains(&choice.default_option()));
        }
    }

    #[test]
    fn every_amount_has_a_place_and_a_default_in_its_range() {
        for (index, amount) in Amount::ALL.into_iter().enumerate() {
            assert_eq!(amount.index(), index);
            let (low, high) = amount.range();
            assert!(low < high && (low..=high).contains(&amount.default_value()));
        }
        assert_eq!(Amount::ALL.len(), 5 + TextStyle::ALL.len());
    }
}

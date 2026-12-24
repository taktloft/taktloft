// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Texts: MuseScore writes them with fonts, bold and music symbols in the middle.

use io_musicxml::xml::{Node, child, content};

/// The text without its formatting; symbols are left out.
pub(crate) fn plain(node: Node) -> String {
    let texts = node.descendants().filter(|n| n.is_text());
    let texts = texts.filter(|n| !n.parent().is_some_and(|p| p.has_tag_name("sym")));
    let texts: String = texts.filter_map(|n| n.text()).collect();
    model::one_line(&texts)
}

/// The text in the `<text>` of an element.
pub(crate) fn of(node: Node) -> String {
    child(node, "text").map(plain).unwrap_or_default()
}

/// The note of a metronome mark by its symbol.
const NOTES: [(&str, &str); 7] = [
    ("metNoteDoubleWhole", "breve"),
    ("metNoteWhole", "whole"),
    ("metNoteHalf", "half"),
    ("metNoteQuarter", "quarter"),
    ("metNote8th", "eighth"),
    ("metNote16th", "16th"),
    ("metNote32nd", "32nd"),
];

/// What a tempo mark says: the words before the metronome mark, and the note it counts.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TempoText {
    pub words: String,
    pub unit: Option<(&'static str, bool)>,
}

pub(crate) fn tempo(node: Node) -> TempoText {
    let Some(text) = child(node, "text") else {
        return TempoText {
            words: String::new(),
            unit: None,
        };
    };
    let symbols = || {
        let all = text.descendants().filter(|n| n.has_tag_name("sym"));
        all.map(|n| (n, content(n)))
    };
    let note = |name: &str| NOTES.iter().find(|(symbol, _)| name.starts_with(symbol));
    let found = symbols().find_map(|(node, name)| Some((node, note(name)?.1)));
    // Without a number after it, it is something else, such as "♪ = ♪".
    let all = plain(text);
    let counted = all.contains('=') && all.chars().any(|c| c.is_ascii_digit());
    let Some((symbol, unit)) = found.filter(|_| counted) else {
        return TempoText {
            words: all,
            unit: None,
        };
    };
    let notes = symbols().filter(|(_, name)| note(name).is_some()).count();
    let dotted = notes == 1 && symbols().any(|(_, name)| name == "metAugmentationDot");
    let before: String = text
        .descendants()
        .take_while(|n| *n != symbol)
        .filter(|n| n.is_text() && !n.parent().is_some_and(|p| p.has_tag_name("sym")))
        .filter_map(|n| n.text())
        .collect();
    let words = model::one_line(&before);
    TempoText {
        words: words.trim_end_matches(['(', ' ']).to_string(),
        unit: Some((unit, dotted)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use io_musicxml::parse;

    fn tempo_of(text: &str) -> (String, Option<(&'static str, bool)>) {
        let xml = format!("<Tempo><text>{text}</text></Tempo>");
        let document = parse(&xml).unwrap();
        let found = tempo(document.root_element());
        (found.words, found.unit)
    }

    #[test]
    fn tempo_texts() {
        let of = |words: &str, unit| (words.to_string(), unit);
        let quarter = Some(("quarter", false));
        assert_eq!(
            tempo_of("<sym>metNoteQuarterUp</sym> = 120"),
            of("", quarter)
        );
        assert_eq!(
            tempo_of("<b>Slow</b> (<sym>metNoteQuarterUp</sym><sym>metAugmentationDot</sym> = 60)"),
            of("Slow", Some(("quarter", true)))
        );
        assert_eq!(tempo_of("Andante"), of("Andante", None));
        assert_eq!(
            tempo_of("<sym>metNote8thUp</sym> = <sym>metNoteQuarterUp</sym>"),
            of("=", None)
        );
        assert_eq!(tempo_of(""), of("", None));
    }

    #[test]
    fn texts_lose_their_formatting() {
        let xml = "<a><text><font size=\"12\"/>One <i>two</i><sym>coda</sym>\n three</text></a>";
        let document = parse(xml).unwrap();
        assert_eq!(of(document.root_element()), "One two three");
    }
}

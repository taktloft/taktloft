// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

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

#[test]
fn choices_and_amounts_check_their_values() {
    let mut style = Stylesheet::default();
    let place = StyleField::Choice(Choice::ChordPlace);
    assert_eq!(style.get(place), StyleValue::Text("above".into()));
    assert!(style.set(place, StyleValue::Text("both".into())));
    assert_eq!(style.choice(Choice::ChordPlace), "both");
    assert!(!style.set(place, StyleValue::Text("below".into())));
    assert_eq!(style.choice(Choice::ChordPlace), "both");
    let size = StyleField::Amount(Amount::TextSize(TextStyle::Lyrics));
    assert!(style.set(size, StyleValue::Number(150.0)));
    assert_eq!(style.text_size(TextStyle::Lyrics), 1.5);
    assert_eq!(style.text_size(TextStyle::Title), 1.0);
    for value in [49.0, 201.0, f32::NAN] {
        assert!(!style.set(size, StyleValue::Number(value)));
    }
    assert_eq!(style.get(size), StyleValue::Number(150.0));
}

#[test]
fn a_paper_size_of_its_own() {
    let mut style = Stylesheet {
        paper: Paper::Custom,
        ..Stylesheet::default()
    };
    assert!(style.set_amount(Amount::PaperWidth, 100.0));
    assert!(style.set_amount(Amount::PaperHeight, 300.0));
    assert_eq!(style.page_mm(), (100.0, 300.0));
    style.landscape = true;
    assert_eq!(style.page_mm(), (300.0, 100.0));
}

#[test]
fn a_new_song_has_the_usual_look() {
    let style = Stylesheet::default();
    let off: Vec<&str> = Switch::ALL
        .into_iter()
        .filter(|s| !style.switch(*s))
        .map(Switch::key)
        .collect();
    assert_eq!(
        off,
        [
            "hideTabRhythm",
            "hideChordDiagrams",
            "hideDynamics",
            "hideTempo",
            "showAlbum",
            "headerFirstPage",
            "stretchLastSystem",
            "spreadSystems",
            "divideSystems",
            "commonTime",
            "sectionFrame",
            "guitarClefEight",
            "flatBeams",
        ]
    );
}

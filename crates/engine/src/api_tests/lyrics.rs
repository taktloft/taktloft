// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of lyrics in the inspector.

use super::*;

use super::chords::cursor_at;

#[test]
fn the_lyrics_text_joins_the_syllables_of_each_bar_into_words() {
    let engine = Engine::demo();
    let lyrics: Value = serde_json::from_str(&engine.lyrics_text()).unwrap();
    let list = lyrics.as_array().unwrap();
    assert!(!list.is_empty());
    let first = &list[0];
    assert_eq!(first["track"], 0);
    assert_eq!(first["line"], 0);
    let text = first["text"].as_str().unwrap();
    assert!(text.starts_with("Up "), "{text}");
    // No hyphen is left between the syllables of a word, and no line is empty.
    assert!(list.iter().all(|e| {
        let t = e["text"].as_str().unwrap();
        !t.is_empty() && !t.contains("- ") && !t.ends_with('-')
    }));
    // A word split over beats is joined: "ev-" "ery" reads "every".
    assert!(
        list.iter()
            .any(|e| e["text"].as_str().unwrap().contains("every")),
        "{lyrics}"
    );
}

#[test]
fn the_inspector_shows_the_lyrics_of_the_beat_and_the_first_syllable_gives_the_staff_a_lane() {
    use crate::edit::{CursorRef, EditCode, EditCommand};
    let mut engine = Engine::demo();
    // The demo's first guitar has lyrics from its third bar on; the second has none.
    let score = engine.document().score().clone();
    let staff = &score.tracks[1].staves[0];
    let beat = staff.bars[0].voices[0].beats[0].id;
    let target = json!({"cursor": {
        "staff": staff.id.to_string(),
        "bar": score.master_bars[0].id.to_string(),
        "voice": 0,
        "beat": beat.to_string(),
        "string": 255,
    }});
    let first = inspect(&engine, cursor_at(&engine, 2, 0));
    assert_eq!(first["beats"]["lyrics"][0], "Up");
    let info = inspect(&engine, target.clone());
    assert_eq!(info["beats"]["lyrics"], json!(["", "", "", "", ""]));
    assert_eq!(info["beats"]["sung"], true);

    let drawn = |engine: &Engine| {
        let model = engine
            .layout()
            .model_staves()
            .iter()
            .find(|s| s.id == staff.id)
            .unwrap();
        model.standard.unwrap()
    };
    assert_eq!(engine.layout().lanes()[drawn(&engine)].lyric_lines, 0);
    let cursor = CursorRef {
        staff: staff.id,
        bar: score.master_bars[0].id,
        voice: 0,
        beat: Some(beat),
        string: 255,
    };
    let mut command = EditCommand::new(EditCode::SetLyric, cursor);
    command.text = Some("Hel-".into());
    command.b = 1;
    engine.edit_v2(&command).unwrap();
    let info = inspect(&engine, target);
    assert_eq!(info["beats"]["lyrics"], json!(["Hel-", "", "", "", ""]));
    // The layout is rebuilt with a lane for the line.
    let lanes = engine.layout().lanes()[drawn(&engine)];
    assert_eq!(lanes.lyric_lines, 1);
    assert!(lanes.lyrics.is_some());
}

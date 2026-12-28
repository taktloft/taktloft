// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The main song of the test checklist (#729): `docs/testing/m05/files/m05-test-song.tlft` is
//! the song that `fixtures/m05_song.rs` makes, and has what the checklist's steps look at.
//! `letters.tlft` is [`letters`].
//!
//! After a change of the song, write the file again and check the steps in
//! `docs/testing/m05/README.md`:
//!
//! ```text
//! TAKTLOFT_UPDATE_SONG=1 cargo test -p engine --test checklist
//! ```

use engine::native::{FORMAT_LEVEL, NativeOut, write};
use engine::{Engine, Opened};
use model::{Dynamic, Hairpin, MAX_STRUM_EARLY, Meta, Score, StrokeKind, TripletFeel};
use timing::Rational;

#[path = "fixtures/m05_song.rs"]
mod m05_song;

const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/testing/m05/files/");

#[test]
fn the_files_are_the_songs() {
    is_in_file(m05_song::score(), "m05-test-song.tlft");
    is_in_file(letters(), "letters.tlft");
}

/// The first bars of the guitar with texts in many scripts (#756). The Chinese characters are
/// the only ones that can't be drawn.
fn letters() -> Score {
    const BARS: usize = 4;
    let mut song = m05_song::score();
    song.master_bars.truncate(BARS);
    song.tracks.truncate(1);
    song.tempo_changes.truncate(1);
    song.sections.truncate(1);
    song.sections[0].name = "Припев".into();
    song.meta = Meta {
        title: "Größe № 5 – Ωκεανός 海".into(),
        subtitle: "F♯, B♭ and C♮ for 3 €".into(),
        artist: "Čeněk Żółć, Đặng Thị Ơn, Дмитрий Щукин".into(),
        ..Meta::default()
    };
    let staff = &mut song.tracks[0].staves[0];
    staff.bars.truncate(BARS);
    let names = [("Em", "F♯m7"), ("C", "B♭")];
    for (old, new) in names {
        let mut chords = staff.chords.iter_mut();
        chords.find(|c| c.name == old).unwrap().name = new.into();
    }
    let words = ["При-", "вет,", "μου-", "σι-", "κή,", "tiếng", "Việt", "歌"];
    let mut words = words.iter();
    for bar in &mut staff.bars {
        for beat in &mut bar.voices[0].beats {
            beat.text.clear();
            beat.lyrics = words.next().map(|w| w.to_string()).into_iter().collect();
        }
    }
    staff.bars[2].voices[0].beats[0].text = "αργά, медленно, ½ ♯".into();
    song
}

fn is_in_file(score: Score, name: &str) {
    let path = format!("{FILES}{name}");
    let made = Engine::from_score(score).unwrap();
    let song = made.document().score();
    if std::env::var_os("TAKTLOFT_UPDATE_SONG").is_some() {
        let file = write(&NativeOut {
            title: &song.meta.title,
            level: FORMAT_LEVEL,
            snapshot: &made.document().snapshot().unwrap(),
            ..Default::default()
        });
        std::fs::write(&path, file.unwrap()).unwrap();
    }
    let (opened, kind) = Engine::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
    assert!(matches!(kind, Opened::Native));
    assert!(
        opened.document().score() == song,
        "{name} isn't the song of the code: see the head of this test"
    );
}

/// Every bar that has notes is full.
#[test]
fn the_bars_are_full() {
    let song = m05_song::score();
    for track in &song.tracks {
        assert_eq!(track.staves[0].bars.len(), song.master_bars.len());
        for (n, bar) in track.staves[0].bars.iter().enumerate() {
            for voice in &bar.voices {
                let fill: Rational = voice.beats.iter().map(|b| b.bar_fill()).sum();
                assert_eq!(fill, Rational::ONE, "{}, bar {}", track.name, n + 1);
            }
        }
    }
}

/// The bars that the checklist's steps name hold what the steps say (bars count from 1).
#[test]
fn the_song_has_what_the_steps_look_at() {
    let song = m05_song::score();
    let names: Vec<_> = song.tracks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Guitar", "Tab guitar", "Strings", "Bass", "Drums"]);
    assert_eq!(song.master_bars.len(), 52);
    let beats = |track: usize, bar: usize| {
        let staff = &song.tracks[track].staves[0];
        &staff.bars[bar - 1].voices[0].beats
    };
    let texts = |bar: usize| -> Vec<_> {
        let texts = beats(0, bar).iter().map(|b| b.text.as_str());
        texts.filter(|t| !t.is_empty()).collect()
    };
    let near = ["clean", "let ring", "near the bridge", "hold the last note"];
    assert_eq!(texts(5), near);
    assert_eq!(texts(6), ["rubato"]);
    let bar = |bar: usize| &song.master_bars[bar - 1];
    assert!(bar(6).free_time && !bar(7).free_time);
    assert_eq!(bar(12).repeat_end, Some(2));
    assert_eq!(bar(17).triplet_feel, TripletFeel::Triplet8th);
    assert_eq!(bar(39).time_signature.denominator, 2);
    assert!(song.section_at(20).unwrap().groove.is_some());

    // The same chord twice, then another one.
    assert_eq!(beats(0, 1)[0].chord, beats(0, 2)[0].chord);
    assert_ne!(beats(0, 2)[0].chord, beats(0, 3)[0].chord);
    let strums = |bar: usize| {
        let kinds = beats(0, bar).iter().map(|b| b.stroke.unwrap().kind);
        kinds.collect::<Vec<_>>()
    };
    let brush = |length, early| StrokeKind::Brush { length, early };
    let (natural, eighth) = (Rational::ZERO, Rational::new(1, 8));
    assert_eq!(strums(7), [brush(natural, 0), brush(eighth, 0)]);
    let quarter = Rational::new(1, 4);
    let slow = [brush(quarter, 0), brush(quarter, MAX_STRUM_EARLY)];
    assert_eq!(strums(8), slow);

    // f, two empty bars, f; and a held chord that swells over a bar line.
    for bar in [25, 28] {
        assert_eq!(beats(0, bar)[0].dynamic, Dynamic::F);
    }
    for track in &song.tracks {
        assert!(
            track.staves[0].bars[25..27]
                .iter()
                .all(|b| b.voices.is_empty())
        );
    }
    for bar in [33, 34] {
        let held = &beats(2, bar)[0];
        assert_eq!(held.marks.hairpin, Some(Hairpin::Crescendo));
        assert!(held.notes.iter().all(|n| n.tied == (bar == 34)));
    }
}

/// The step about letters says that only these two are shown as `?`.
#[test]
fn two_letters_have_no_glyph() {
    let printout = engine::printout::Printout::new(letters(), None);
    assert_eq!(printout.missing_characters(), ['歌', '海']);
}

/// The arpeggio of bar 5 and what follows comes back from a MIDI file in one voice (#819).
#[test]
fn arpeggios_come_back_from_midi_in_one_voice() {
    let mut song = m05_song::score();
    song.tracks.truncate(1);
    let file = io_midi::export(song, None, &mut |_| true).unwrap();
    let read = io_midi::import(&file).unwrap().score;
    for bar in [5, 6] {
        let voices = &read.tracks[0].staves[0].bars[bar - 1].voices;
        assert_eq!(voices.len(), 1, "bar {bar}");
        let beats = &voices[0].beats;
        assert!(beats.iter().all(|b| !b.is_rest()), "bar {bar}");
        let rings = |b: &model::Beat| b.notes.iter().all(|n| n.effects.let_ring);
        // Bar 6 has nothing that rings.
        assert_eq!(beats.iter().any(rings), bar != 6, "bar {bar}");
    }
}

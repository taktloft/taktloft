// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files of single tracks of a song that starts with a pickup bar (#399): two quarters before
//! 4/4. A track that has nothing in the pickup starts as late as in the whole song.

use std::path::Path;

use engine::{Engine, io_gp, io_midi, io_musicxml};
use model::{Bar, IdGen, Score};
use timing::Rational;

/// The song with a second track that says nothing about the pickup, and a third one that is
/// shorter in it.
fn song() -> Score {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp");
    let file = std::fs::read(dir.join("anacrusis.gp")).unwrap();
    let mut score = io_gp::import(&file).unwrap().score;
    let mut ids = IdGen::default();
    for beats in [0, 1] {
        let mut track = score.tracks[0].clone();
        track.id = ids.next_id();
        track.staves[0].id = ids.next_id();
        track.staves[0].bars[0].voices[0].beats.truncate(beats);
        score.tracks.push(track);
    }
    score
}

fn length(bar: &Bar) -> Rational {
    let voices = bar.voices.iter().map(model::Voice::length);
    voices.max().unwrap_or(Rational::ZERO)
}

#[test]
fn a_part_has_the_pickup_of_the_whole_song() {
    let song = song();
    let half = Rational::new(1, 2);
    assert_eq!(song.bar_length(0), half);
    for track in 0..3 {
        let part = Some(&[track][..]);
        let go = &mut |_: f64| true;
        let gp = io_gp::export(song.clone(), part, go).unwrap().unwrap();
        let staves = io_musicxml::Staves::Shown;
        let musicxml = io_musicxml::export(song.clone(), part, staves, go).unwrap();
        let midi = io_midi::export(song.clone(), part, go).unwrap();
        let files = [
            ("gp", gp),
            ("musicxml", musicxml.into_bytes()),
            ("midi", midi),
        ];
        for (format, file) in files {
            let (opened, _) = Engine::from_bytes(&file).unwrap();
            let read = opened.document().score();
            let what = format!("track {track} as {format}");
            assert_eq!(read.tracks.len(), 1, "{what}");
            // MIDI has no sign for a pickup: a short bar without notes stays a short bar.
            let silent = track == 1 && format == "midi";
            assert_eq!(read.is_pickup(0), !silent, "{what}");
            assert_eq!(read.bar_length(0), half, "{what}");
            let second = &read.tracks[0].staves[0].bars[1];
            assert_eq!(length(second), Rational::ONE, "{what}");
        }
    }
}

/// The step of `docs/testing/m06/02-time.md`: the bass of the test song has only a rest in the
/// pickup.
#[test]
fn the_bass_of_the_test_song_starts_with_the_pickup() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/testing/m06/files");
    let file = std::fs::read(dir.join("time.tlft")).unwrap();
    let (song, _) = Engine::from_bytes(&file).unwrap();
    let song = song.document().score().clone();
    let quarter = Rational::new(1, 4);
    assert_eq!(song.bar_length(0), quarter);
    let staves = io_musicxml::Staves::Shown;
    let bass = io_musicxml::export(song, Some(&[1]), staves, &mut |_| true).unwrap();
    let (opened, _) = Engine::from_bytes(bass.as_bytes()).unwrap();
    let read = opened.document().score();
    assert!(read.is_pickup(0));
    assert_eq!(read.bar_length(0), quarter);
}

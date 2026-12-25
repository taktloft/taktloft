// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! One song with every notation TuxGuitar has, in each version of its format (`files/README.md`).

use model::{
    Beat, Bend, Clef, Dynamic, Fade, Grace, ImportIssue, InstrumentKind, Note, NotePitch,
    NoteValue, Score, Slap, StrokeDirection, StrokeKind, TripletFeel, articulation, slide,
};
use timing::Rational;

fn song(version: &str) -> Score {
    let path = format!(
        "{}/tests/files/song-{version}.tg",
        env!("CARGO_MANIFEST_DIR")
    );
    let file = std::fs::read(path).unwrap();
    assert!(io_tuxguitar::is_tuxguitar(&file));
    let import = io_tuxguitar::import(&file).unwrap();
    assert!(import.report.is_empty(), "{version}: {:?}", import.report);
    import.score
}

/// The beats of a bar (from 1) of the guitar's first voice.
fn guitar(score: &Score, bar: usize) -> &[Beat] {
    &score.tracks[0].staves[0].bars[bar - 1].voices[0].beats
}

fn note(score: &Score, bar: usize, beat: usize) -> &Note {
    &guitar(score, bar)[beat].notes[0]
}

fn drums(score: &Score, bar: usize, beat: usize) -> Vec<&str> {
    let track = &score.tracks[2];
    let beat = &track.staves[0].bars[bar - 1].voices[0].beats[beat];
    let piece = |note: &Note| match note.pitch {
        NotePitch::Drum { piece } => &*track.instrument.drum_pieces[usize::from(piece)].name,
        other => panic!("{other:?}"),
    };
    beat.notes.iter().map(piece).collect()
}

#[test]
fn the_song_and_its_bars() {
    let score = song("2.0");
    assert_eq!(score.meta.title, "Import test");
    assert_eq!(score.meta.artist, "Taktloft");
    assert_eq!(score.meta.album, "Example files");
    assert_eq!(score.meta.words, "Taktloft contributors");
    assert_eq!(score.meta.music, "Taktloft contributors");
    assert_eq!(score.meta.copyright, "GPL-3.0-or-later");
    assert_eq!(score.meta.tabber, "");
    assert_eq!(score.meta.notices, "Made for testing the import.\n2026");

    let bars = &score.master_bars;
    let times: Vec<String> = bars.iter().map(|b| b.time_signature.to_string()).collect();
    assert_eq!(times[3..8], ["4/4", "3/4", "3/4", "3/4", "4/4"]);
    assert!(bars.iter().all(|b| b.key_signature.accidentals == 1));
    let repeats: Vec<_> = bars[4..7]
        .iter()
        .map(|b| (b.repeat_start, b.repeat_end, b.alternate_endings))
        .collect();
    assert_eq!(
        repeats,
        [(true, None, 0), (false, Some(2), 1), (false, None, 2)]
    );
    let feels: Vec<_> = bars[6..].iter().map(|b| b.triplet_feel).collect();
    let eighths = TripletFeel::Triplet8th;
    assert_eq!(
        feels,
        [TripletFeel::None, eighths, eighths, TripletFeel::None]
    );
    let sections: Vec<_> = score
        .sections
        .iter()
        .map(|s| (s.first_bar, s.name.as_str()))
        .collect();
    assert_eq!(sections, [(0, "Single notes"), (4, "Chords"), (7, "Marks")]);
    let tempos: Vec<_> = score
        .tempo_changes
        .iter()
        .map(|t| {
            (
                t.bar,
                t.quarters_per_minute,
                t.beats_per_minute,
                t.beat_unit,
            )
        })
        .collect();
    assert_eq!(
        tempos,
        [
            (0, 96.0, 96.0, Rational::new(1, 4)),
            (7, 120.0, 240.0, Rational::new(1, 8))
        ]
    );
}

#[test]
fn tracks() {
    let score = song("2.0");
    let [guitar, bass, drums] = &score.tracks[..] else {
        panic!("{} tracks", score.tracks.len());
    };
    assert_eq!(guitar.name, "Guitar");
    assert_eq!(guitar.color, [200, 60, 60]);
    assert_eq!(guitar.instrument.kind, InstrumentKind::Fretted);
    assert_eq!(guitar.instrument.midi_program, 27);
    let sound = &guitar.instrument.gp_sound;
    assert_eq!(sound.mixer_volume, Some(110.0 / 127.0));
    assert_eq!(sound.mixer_pan, Some(-24.0 / 63.0));
    assert_eq!(guitar.staves[0].tuning, [40, 45, 50, 55, 59, 64]);
    assert!(guitar.notation.tab);

    assert_eq!(bass.staves[0].tuning, [28, 33, 38, 43]);
    assert_eq!(bass.staves[0].bars[9].clef, Clef::Bass);
    assert_eq!(bass.instrument.gp_sound.mixer_pan, Some(0.0));

    assert_eq!(drums.instrument.kind, InstrumentKind::Drums);
    assert_eq!(drums.instrument.gp_type, "drumKit");
    assert!(!drums.notation.tab && drums.staves[0].tuning.is_empty());
    assert_eq!(drums.staves[0].bars[0].clef, Clef::Neutral);
}

#[test]
fn notes_and_their_effects() {
    let score = song("2.0");
    // Bar 1: open strings, louder and louder.
    let bar = guitar(&score, 1);
    let dynamics: Vec<_> = bar.iter().map(|b| b.dynamic).collect();
    assert_eq!(
        dynamics,
        [Dynamic::P, Dynamic::MP, Dynamic::F, Dynamic::FFF]
    );
    for (string, beat) in (0..).zip(bar) {
        assert_eq!(beat.notes[0].pitch, NotePitch::Fretted { string, fret: 0 });
        assert_eq!(beat.notes[0].effects, model::NoteEffects::default());
    }
    // Bar 2: a triplet, a bend, vibrato, a slide.
    let tuplet = guitar(&score, 2)[2].duration.tuplet.unwrap();
    assert_eq!((tuplet.actual, tuplet.normal), (3, 2));
    let full = (50.0, 2.0 * Bend::VALUE_PER_SEMITONE);
    assert_eq!(
        note(&score, 2, 3).effects.bend,
        Some(Bend {
            origin: (0.0, 0.0),
            middle1: full,
            middle2: full,
            destination: (100.0, full.1),
        })
    );
    assert!(note(&score, 2, 4).effects.vibrato.is_some());
    assert_eq!(note(&score, 2, 5).effects.slide_flags, slide::SHIFT);
    assert_eq!(note(&score, 2, 6).effects.slide_flags, 0);
    // Bar 3.
    let effects = |beat| note(&score, 3, beat).effects.clone();
    assert!(effects(0).hammer_pull && !effects(1).hammer_pull);
    assert!(effects(2).palm_mute && !effects(1).palm_mute);
    assert!(effects(4).let_ring && effects(6).dead && effects(7).ghost);
    // Bar 4: a harmonic, a grace note, a trill, tremolo picking.
    let harmonic = note(&score, 4, 0).effects.harmonic.clone().unwrap();
    assert_eq!((&*harmonic.kind, harmonic.fret), ("Natural", 12.0));
    let grace = &guitar(&score, 4)[1];
    assert_eq!(grace.grace, Some(Grace::BeforeBeat));
    assert_eq!(grace.duration.value, NoteValue::ThirtySecond);
    assert_eq!(
        grace.notes[0].pitch,
        NotePitch::Fretted { string: 4, fret: 7 }
    );
    assert!(grace.notes[0].effects.hammer_pull);
    assert_eq!(note(&score, 4, 3).effects.trill, Some(7));
    assert_eq!(guitar(&score, 4)[4].marks.tremolo_picking, 2);
    // Bar 8: staccato, two accents and a rest.
    let accents: Vec<_> = (0..3)
        .map(|beat| note(&score, 8, beat).effects.accent_flags)
        .collect();
    assert_eq!(
        accents,
        [
            articulation::STACCATO,
            articulation::ACCENT,
            articulation::HEAVY_ACCENT
        ]
    );
    assert!(guitar(&score, 8)[3].notes.is_empty());
    // Bar 9.
    let marks: Vec<_> = guitar(&score, 9)
        .iter()
        .map(|b| (b.marks.slap, b.marks.fade))
        .collect();
    assert_eq!(
        marks,
        [
            (Some(Slap::Slap), None),
            (Some(Slap::Pop), None),
            (Some(Slap::Tap), None),
            (None, Some(Fade::In))
        ]
    );
    // Bar 10: a dive of a whole tone, and a tie.
    let dive = guitar(&score, 10)[0].marks.whammy.unwrap();
    assert_eq!(dive.middle1, (50.0, -2.0 * Bend::VALUE_PER_SEMITONE));
    assert_eq!(dive.destination, (100.0, 0.0));
    assert!(!note(&score, 10, 0).tied && note(&score, 10, 1).tied);
}

#[test]
fn chords_strums_and_lyrics() {
    let score = song("2.0");
    let staff = &score.tracks[0].staves[0];
    let beats = guitar(&score, 5);
    let shown = |beat: &Beat| {
        let chord = staff.chords.iter().find(|c| Some(c.id) == beat.chord);
        chord.map(|c| c.name.as_str())
    };
    assert_eq!(shown(&beats[0]), Some("Em"));
    assert_eq!(shown(&beats[1]), None);
    let c = &staff.chords[1];
    assert_eq!(c.name, "C");
    assert_eq!(c.diagram.first_fret, 1);
    assert_eq!(
        c.diagram.frets,
        [None, Some(3), Some(2), Some(0), Some(1), Some(0)]
    );
    let strokes: Vec<_> = beats
        .iter()
        .map(|b| b.stroke.map(|s| (s.direction, s.kind)))
        .collect();
    let brush = |per_whole| StrokeKind::Brush {
        length: Rational::new(1, per_whole),
        early: 0,
    };
    assert_eq!(
        strokes,
        [
            Some((StrokeDirection::Down, brush(16))),
            Some((StrokeDirection::Up, brush(32))),
            Some((StrokeDirection::Down, StrokeKind::Pick)),
        ]
    );
    let sung = |beat: &Beat| beat.lyrics.first().cloned().unwrap_or_default();
    let lyrics: Vec<_> = beats.iter().chain(guitar(&score, 6)).map(sung).collect();
    assert_eq!(lyrics, ["One", "two", "three", "four", "", ""]);
}

/// The second voice comes in on the third beat: a rest fills the bar before it.
#[test]
fn a_late_second_voice() {
    for version in ["2.0", "1.5", "1.3", "1.2", "1.1"] {
        let score = song(version);
        let voices = &score.tracks[0].staves[0].bars[6].voices;
        assert_eq!(voices.len(), 2, "{version}");
        assert_eq!(voices[1].slot, 1);
        let second: Vec<_> = voices[1]
            .beats
            .iter()
            .map(|b| (b.duration.value, b.notes.len()))
            .collect();
        assert_eq!(second, [(NoteValue::Half, 0), (NoteValue::Quarter, 1)]);
    }
    // One voice was all that version 1.0 had.
    assert_eq!(song("1.0").tracks[0].staves[0].bars[6].voices.len(), 1);
}

#[test]
fn a_groove() {
    let score = song("2.0");
    assert_eq!(drums(&score, 1, 0), ["Crash medium (hit)", "Kick (hit)"]);
    assert_eq!(drums(&score, 1, 1), ["Hi-Hat (closed)"]);
    assert_eq!(drums(&score, 1, 2), ["Hi-Hat (closed)", "Snare (hit)"]);
    assert_eq!(drums(&score, 1, 7), ["Hi-Hat (open)"]);
}

/// The older versions hold the same, except for what they can't.
#[test]
fn older_versions() {
    let newest = song("2.0");
    for version in ["1.5", "1.3", "1.2", "1.1", "1.0"] {
        let mut expected = newest.clone();
        // The tempo counts quarters, and there are no pick strokes.
        let tempo = &mut expected.tempo_changes[1];
        (tempo.beats_per_minute, tempo.beat_unit) = (120.0, Rational::new(1, 4));
        let bars = &mut expected.tracks[0].staves[0].bars;
        bars[4].voices[0].beats[2].stroke = None;
        if version < "1.2" {
            expected.meta.copyright.clear();
            expected.meta.notices.clear();
            for beat in &mut bars[2].voices[0].beats {
                beat.notes[0].effects.let_ring = false;
            }
        }
        if version < "1.1" {
            for bar in bars.iter_mut() {
                // The notes of both voices are one's.
                let second = bar.voices.drain(1..).flat_map(|voice| voice.beats);
                let second: Vec<_> = second.flat_map(|beat| beat.notes).collect();
                bar.voices[0].beats.last_mut().unwrap().notes.extend(second);
                for beat in &mut bar.voices[0].beats {
                    beat.stroke = None;
                }
            }
        }
        let mut score = song(version);
        for score in [&mut expected, &mut score] {
            number_ids(score);
        }
        assert_eq!(score, expected, "{version}");
    }
}

/// Gives everything in the song the ID it would have if IDs were given in this order.
fn number_ids(score: &mut Score) {
    let mut ids = model::IdGen::default();
    score
        .master_bars
        .iter_mut()
        .for_each(|b| b.id = ids.next_id());
    score.sections.iter_mut().for_each(|s| s.id = ids.next_id());
    score
        .tempo_changes
        .iter_mut()
        .for_each(|t| t.id = ids.next_id());
    for track in &mut score.tracks {
        track.id = ids.next_id();
        let staff = &mut track.staves[0];
        staff.id = ids.next_id();
        let names: Vec<_> = staff.chords.iter().map(|c| c.id).collect();
        staff.chords.iter_mut().for_each(|c| c.id = ids.next_id());
        let voices = staff.bars.iter_mut().flat_map(|bar| &mut bar.voices);
        for beat in voices.flat_map(|voice| &mut voice.beats) {
            beat.id = ids.next_id();
            let chord = names.iter().position(|id| Some(*id) == beat.chord);
            beat.chord = chord.map(|i| staff.chords[i].id);
            beat.notes.iter_mut().for_each(|n| n.id = ids.next_id());
        }
    }
}

#[test]
fn a_text_stands_on_its_beat() {
    for version in ["1.0", "1.2", "2.0"] {
        let score = song(version);
        let bars = score.tracks[0].staves[0].bars.iter().enumerate();
        let texts: Vec<_> = bars
            .flat_map(|(k, bar)| bar.beats().map(move |beat| (k + 1, beat.text.as_str())))
            .filter(|(_, text)| !text.is_empty())
            .collect();
        assert_eq!(texts, [(10, "the end")], "{version}");
    }
}

/// The binary formats keep mute and solo in the flags of a track (version 1.0: in a byte of
/// their own) and the effects behind the channel's balance. The example song has none of them,
/// so the guitar's bytes are changed here.
#[test]
fn mute_solo_and_effects_in_the_binary_formats() {
    let find = |file: &[u8], part: &[u8]| file.windows(part.len()).rposition(|w| w == part);
    let mut name = vec![6];
    name.extend("Guitar".encode_utf16().flat_map(u16::to_be_bytes));
    for version in ["1.0", "1.1", "1.2", "1.3", "1.5"] {
        let path = format!(
            "{}/tests/files/song-{version}.tg",
            env!("CARGO_MANIFEST_DIR")
        );
        let original = std::fs::read(path).unwrap();
        // Program, volume, balance, then no chorus, reverb, phaser or tremolo.
        let sound = find(&original, &[27, 110, 40, 0, 0, 0, 0]).unwrap();
        let track = find(&original, &name).unwrap() - 1;
        let flags = if version == "1.0" { sound - 3 } else { track };
        for (bits, mute, solo) in [(0x01, false, true), (0x02, true, false)] {
            let mut file = original.clone();
            file[flags] |= bits;
            let import = io_tuxguitar::import(&file).unwrap();
            assert!(import.report.is_empty());
            let score = &import.score;
            let [(Some(id), mix)] = score.mixer.channels[..] else {
                panic!("{version}: {:?}", score.mixer.channels);
            };
            assert_eq!(id, score.tracks[0].id);
            assert_eq!((mix.mute, mix.solo), (mute, solo), "{version}");
        }
        for effect in 3..7 {
            let mut file = original.clone();
            file[sound + effect] = 1;
            let report = io_tuxguitar::import(&file).unwrap().report;
            let found: Vec<_> = report.iter().collect();
            assert_eq!(found, [(ImportIssue::TrackEffects, 1)], "{version}");
        }
    }
}

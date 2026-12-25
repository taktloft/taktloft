// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The binary format of Guitar Pro 3, 4 and 5 (#158), written here byte by byte for every
//! version: each field that a version has or lacks is in the file, so a reader that takes one
//! too many or too few loses its place and everything after it is wrong.

use model::{
    Beat, Bend, Dynamic, Fade, Finger, Grace, Harmonic, KeySignature, NotePitch, NoteValue,
    Rasgueado, Score, Slap, StrokeDirection, StrokeKind, TripletFeel, Vibrato,
};
use timing::Rational;

const VERSIONS: [u32; 5] = [300, 400, 406, 500, 510];

struct Writer {
    version: u32,
    bytes: Vec<u8>,
}

impl Writer {
    fn new(version: u32) -> Writer {
        let mut w = Writer {
            version,
            bytes: Vec::new(),
        };
        let header = format!("FICHIER GUITAR PRO v{}.{:02}", version / 100, version % 100);
        w.field(&header, 30);
        w
    }

    fn u8(&mut self, value: u8) {
        self.bytes.push(value);
    }

    fn i8(&mut self, value: i8) {
        self.bytes.extend(value.to_le_bytes());
    }

    fn i32(&mut self, value: i32) {
        self.bytes.extend(value.to_le_bytes());
    }

    /// Bytes nothing reads: never zero, so a reader that takes them for something notices.
    fn junk(&mut self, count: usize) {
        self.bytes.resize(self.bytes.len() + count, 0x5A);
    }

    /// A length byte and the text in a field of fixed size.
    fn field(&mut self, text: &str, size: usize) {
        self.u8(text.len() as u8);
        self.bytes.extend(text.as_bytes());
        self.junk(size - text.len());
    }

    fn sized(&mut self, text: &str) {
        self.i32(text.len() as i32 + 1);
        self.u8(text.len() as u8);
        self.bytes.extend(text.as_bytes());
    }

    /// The song up to the bars; `key` is the song's key.
    fn header(&mut self, triplet: bool, key: i8, bars: i32, tracks: i32) {
        for text in ["Title", "Sub", "Artist", "Album", "Words"] {
            self.sized(text);
        }
        if self.version >= 500 {
            self.sized("Music");
        }
        for text in ["Copyright", "Tab", "How to"] {
            self.sized(text);
        }
        self.i32(2);
        self.sized("One");
        self.sized("Two");
        if self.version < 500 {
            self.u8(u8::from(triplet));
        }
        if self.version >= 400 {
            self.i32(1); // the lyrics' track
            for line in 0..5 {
                self.i32(2);
                let text = if line == 0 { "la li" } else { "" };
                self.i32(text.len() as i32);
                self.bytes.extend(text.as_bytes());
            }
        }
        if self.version >= 510 {
            self.junk(19);
        }
        if self.version >= 500 {
            self.junk(30);
            for _ in 0..10 {
                self.sized("template");
            }
            self.sized("Fast");
        }
        self.i32(140);
        if self.version >= 510 {
            self.u8(0);
        }
        self.i8(key);
        self.bytes.extend([0; 3]);
        if self.version >= 400 {
            self.junk(1);
        }
        for channel in 0..64 {
            self.i32(if channel == 1 { 29 } else { 0 });
            self.u8(if channel == 1 { 8 } else { 13 });
            self.u8(if channel == 1 { 12 } else { 8 });
            self.junk(6);
        }
        if self.version >= 500 {
            for mark in 0..19 {
                // The segno (the third mark) is in bar 2.
                let bar: i16 = if mark == 2 { 2 } else { -1 };
                self.bytes.extend(bar.to_le_bytes());
            }
            self.junk(4);
        }
        self.i32(bars);
        self.i32(tracks);
    }

    /// A master bar; `ending` as the version writes it (Guitar Pro 5: a mask in every bar).
    fn master_bar(&mut self, flags: u8, fields: &[u8], ending: u8, triplet: bool) {
        self.u8(flags);
        self.bytes.extend(fields);
        if self.version >= 500 {
            if flags & 0x03 != 0 {
                self.junk(4);
            }
            self.u8(ending);
            self.u8(u8::from(triplet));
            self.junk(1);
        }
    }

    fn track(&mut self, name: &str, drums: bool, strings: &[i32], channel: i32) {
        self.u8(u8::from(drums));
        self.field(name, 40);
        self.i32(strings.len() as i32);
        for i in 0..7 {
            self.i32(strings.get(i).copied().unwrap_or(99));
        }
        self.i32(1);
        self.i32(channel);
        self.junk(8);
        self.i32(3); // capo
        self.bytes.extend([10, 20, 30, 0x5A]);
        if self.version >= 500 {
            self.u8(if drums { 2 } else { 3 });
            self.junk(4);
            self.i32(0);
            self.junk(20);
            self.junk(16);
        }
        if self.version >= 510 {
            self.junk(4);
            self.sized("Preset");
            self.sized("Group");
        }
    }

    /// Before the beats of a bar of a track, whose first voice has `beats` beats.
    fn bar(&mut self, beats: i32) {
        if self.version >= 500 {
            self.junk(1);
        }
        self.i32(beats);
    }

    /// After the beats of the first voice: Guitar Pro 5's second voice, empty.
    fn end_bar(&mut self) {
        if self.version >= 500 {
            self.i32(1);
            self.bytes.extend([0x40, 0, 0, 0]);
            self.end_beat();
        }
    }

    fn end_beat(&mut self) {
        if self.version >= 500 {
            self.bytes.extend([0, 0]);
        }
    }

    /// A note's fields between its fret and its effects.
    fn after_fret(&mut self) {
        if self.version >= 500 {
            self.junk(1);
        }
    }

    /// A quarter note of `fret` on the highest string.
    fn plain_beat(&mut self, fret: i8) {
        self.bytes.extend([0, 0, 0x40]);
        self.bytes.extend([0x20, 1]);
        self.i8(fret);
        self.after_fret();
        self.end_beat();
    }

    /// Bend points: up a whole tone and down again.
    fn curve(&mut self, sign: i32) {
        self.junk(5);
        self.i32(3);
        for (at, value) in [(0, 0), (30, 100), (60, 0)] {
            self.i32(at);
            self.i32(value * sign);
            self.junk(1);
        }
    }
}

fn read(writer: &Writer) -> Score {
    io_gp::import(&writer.bytes)
        .unwrap_or_else(|e| panic!("{}: {e}", writer.version))
        .score
}

fn beats(score: &Score, track: usize, bar: usize) -> &[Beat] {
    &score.tracks[track].staves[0].bars[bar].voices[0].beats
}

const GUITAR: [i32; 7] = [64, 59, 55, 50, 45, 40, 35];

/// Two bars for a guitar and a kit, with one plain note each.
fn two_tracks(version: u32) -> Writer {
    let mut w = Writer::new(version);
    w.header(true, 2, 2, 2);
    w.master_bar(0x03, &[3, 4], 0, true);
    // A key of its own, with a double bar.
    w.master_bar(0xC0, &[0xFD, 1], 0, true);
    w.track("Lead", false, &GUITAR, 2);
    w.track("Kit", true, &GUITAR, 10);
    for bar in 0..2 {
        w.bar(1);
        w.plain_beat(5 + bar);
        w.end_bar();
        w.bar(1);
        w.plain_beat(38);
        w.end_bar();
    }
    w
}

#[test]
fn every_version_reads_header_bars_and_tracks() {
    for version in VERSIONS {
        let score = read(&two_tracks(version));
        let meta = &score.meta;
        assert_eq!(meta.title, "Title");
        assert_eq!((&*meta.subtitle, &*meta.artist), ("Sub", "Artist"));
        assert_eq!((&*meta.album, &*meta.words), ("Album", "Words"));
        // One author of words and music before Guitar Pro 5.
        let music = if version >= 500 { "Music" } else { "Words" };
        assert_eq!(meta.music, music, "{version}");
        assert_eq!((&*meta.copyright, &*meta.tabber), ("Copyright", "Tab"));
        assert_eq!(
            (&*meta.instructions, &*meta.notices),
            ("How to", "One\nTwo")
        );

        assert_eq!(score.tempo_changes.len(), 1);
        assert_eq!(score.tempo_changes[0].quarters_per_minute, 140.0);
        let name = if version >= 500 { "Fast" } else { "" };
        assert_eq!(score.tempo_changes[0].text, name);

        let [first, second] = &score.master_bars[..] else {
            panic!("{version}: {} bars", score.master_bars.len());
        };
        assert_eq!(first.time_signature.numerator, 3);
        assert_eq!(second.time_signature.numerator, 3);
        // The song's key holds until a bar has its own.
        let key = |accidentals, minor| KeySignature { accidentals, minor };
        assert_eq!(first.key_signature, key(2, false), "{version}");
        assert_eq!(second.key_signature, key(-3, true), "{version}");
        assert_eq!((first.double_bar, second.double_bar), (false, true));
        assert_eq!(first.triplet_feel, TripletFeel::Triplet8th);
        assert_eq!(second.triplet_feel, TripletFeel::Triplet8th);
        assert_eq!(second.targets.len(), usize::from(version >= 500));

        let [lead, kit] = &score.tracks[..] else {
            panic!("{version}: {} tracks", score.tracks.len());
        };
        assert_eq!((&*lead.name, lead.color), ("Lead", [10, 20, 30]));
        assert_eq!(lead.instrument.midi_program, 29);
        assert_eq!(lead.instrument.gp_sound.mixer_volume, Some(0.5));
        assert_eq!(lead.instrument.gp_sound.mixer_pan, Some(0.5));
        assert_eq!(lead.staves[0].tuning, [35, 40, 45, 50, 55, 59, 64]);
        assert_eq!(lead.staves[0].capo_fret, 3);
        assert_eq!((lead.notation.standard, lead.notation.tab), (true, true));
        assert_eq!((kit.notation.standard, kit.notation.tab), (true, false));
        assert_eq!(lead.staves[0].bars[0].clef, model::Clef::Treble);
        assert_eq!(kit.instrument.kind, model::InstrumentKind::Drums);

        for (bar, fret) in [(0, 5), (1, 6)] {
            let [beat] = beats(&score, 0, bar) else {
                panic!("{version}: not one beat");
            };
            assert_eq!(beat.notes[0].pitch, NotePitch::Fretted { string: 6, fret });
            assert_eq!(lead.staves[0].bars[bar].voices.len(), 1);
            let NotePitch::Drum { piece } = beats(&score, 1, bar)[0].notes[0].pitch else {
                panic!("{version}: no drum");
            };
            assert_eq!(kit.instrument.drum_pieces[usize::from(piece)].midi_note, 38);
        }
        // Lyrics from bar 2 on, from Guitar Pro 4.
        let words: &[&str] = if version >= 400 { &["la"] } else { &[] };
        assert_eq!(beats(&score, 0, 1)[0].lyrics, words, "{version}");
    }
}

#[test]
fn a_song_without_a_triplet_feel_has_none() {
    for version in [300, 406] {
        let mut w = Writer::new(version);
        w.header(false, 9, 1, 0);
        w.master_bar(0, &[], 0, false);
        let score = read(&w);
        assert_eq!(score.master_bars[0].triplet_feel, TripletFeel::None);
        // A key that doesn't exist is the nearest one that does.
        assert_eq!(score.master_bars[0].key_signature.accidentals, 7);
        assert_eq!(score.master_bars[0].time_signature.numerator, 4);
    }
}

/// Guitar Pro 5 has the triplet feel in every bar.
#[test]
fn triplet_feels() {
    for version in [500, 510] {
        let mut w = Writer::new(version);
        w.header(false, 0, 4, 0);
        for feel in 0..4 {
            // No flags, no ending.
            w.bytes.extend([0, 0, feel, 0]);
        }
        let score = read(&w);
        let feels: Vec<_> = score.master_bars.iter().map(|b| b.triplet_feel).collect();
        let (none, eighths) = (TripletFeel::None, TripletFeel::Triplet8th);
        assert_eq!(feels, [none, eighths, TripletFeel::Triplet16th, none]);
    }
}

/// A drum sound the kit doesn't know is on the piece "Other", and the import says so.
#[test]
fn drum_sounds_nobody_knows() {
    for version in VERSIONS {
        for (sound, name, guessed) in [(38, "Snare (hit)", 0), (100, "Other", 1)] {
            let mut w = Writer::new(version);
            w.header(false, 0, 1, 1);
            w.master_bar(0, &[], 0, false);
            w.track("Kit", true, &GUITAR, 10);
            w.bar(1);
            w.plain_beat(sound);
            w.end_bar();
            let import = io_gp::import(&w.bytes).unwrap();
            let NotePitch::Drum { piece } = beats(&import.score, 0, 0)[0].notes[0].pitch else {
                panic!("{version}: not a drum note");
            };
            let kit = &import.score.tracks[0].instrument.drum_pieces;
            assert_eq!(kit[usize::from(piece)].name, name);
            let report = import.info.report();
            assert_eq!(report.count(model::ImportIssue::DrumSounds), guessed);
        }
    }
}

/// Repeats and endings: `:|` with a count, and the endings' numbers, which Guitar Pro 3 and 4
/// write as "up to".
#[test]
fn repeats_and_endings() {
    let endings = |version: u32, bars: &[(u8, &[u8], u8)]| -> Vec<(Option<u32>, u32)> {
        let mut w = Writer::new(version);
        w.header(false, 0, bars.len() as i32, 0);
        for (flags, fields, mask) in bars {
            w.master_bar(*flags, fields, *mask, false);
        }
        let score = read(&w);
        let ends = score.master_bars.iter();
        ends.map(|b| (b.repeat_end, b.alternate_endings)).collect()
    };
    for version in [300, 400, 406] {
        // |: a | 1. b :| 2.-3. c :| 4. d |: e | 1. f :| 2. g | and a repeat without a start,
        // whose first ending the walk back finds taken; endings stop at the 8th.
        let song: [(u8, &[u8], u8); 10] = [
            (0x04, &[], 0),
            (0x18, &[1, 1], 0),
            (0x18, &[1, 3], 0),
            (0x10, &[4], 0),
            (0x04, &[], 0),
            (0x18, &[1, 1], 0),
            (0x10, &[2], 0),
            (0x10, &[1], 0),
            (0x10, &[200], 0),
            (0x10, &[0], 0),
        ];
        assert_eq!(
            endings(version, &song),
            [
                (None, 0),
                (Some(2), 0b1),
                (Some(2), 0b110),
                (None, 0b1000),
                (None, 0),
                (Some(2), 0b1),
                (None, 0b10),
                (None, 0b1),
                (None, 0b1111_1100),
                (None, 0),
            ]
        );
        // A bar that starts the repeat and has an ending itself.
        // The last one names an ending that was there: it is that one again.
        let song: [(u8, &[u8], u8); 4] = [
            (0x10, &[2], 0),
            (0x14, &[1], 0),
            (0x10, &[3], 0),
            (0x10, &[2], 0),
        ];
        assert_eq!(
            endings(version, &song),
            [(None, 0b11), (None, 0b1), (None, 0b110), (None, 0b10)]
        );
    }
    // Guitar Pro 5 counts how often it is played, and has a mask in every bar; its flag 0x10
    // says nothing about the bytes.
    let song: [(u8, &[u8], u8); 2] = [(0x18, &[2], 0b101), (0, &[], 0b10)];
    for version in [500, 510] {
        assert_eq!(
            endings(version, &song),
            [(Some(2), 0b101), (None, 0b10)],
            "{version}"
        );
    }
}

/// One bar for a guitar with the beats that `write` writes (`count` of them), and a plain beat
/// (fret 9) in the next bar, which only comes out right when all before was read right.
fn one_bar(version: u32, count: i32, write: impl Fn(&mut Writer)) -> (Score, io_gp::FileInfo) {
    let mut w = Writer::new(version);
    w.header(false, 0, 2, 1);
    w.master_bar(0, &[], 0, false);
    w.master_bar(0, &[], 0, false);
    w.track("Lead", false, &GUITAR, 2);
    w.bar(count);
    write(&mut w);
    w.end_bar();
    w.bar(1);
    w.plain_beat(9);
    w.end_bar();
    let import = io_gp::import(&w.bytes).unwrap_or_else(|e| panic!("{version}: {e}"));
    let after = &beats(&import.score, 0, 1)[0];
    let nine = NotePitch::Fretted { string: 6, fret: 9 };
    assert_eq!(after.notes[0].pitch, nine, "{version}");
    // One byte less, and the file ends too early: all of it was read.
    let error = io_gp::import(&w.bytes[..w.bytes.len() - 1]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "can't read this Guitar Pro 3–5 file: the file ends too early"
    );
    (import.score, import.info)
}

#[test]
fn beat_effects_of_every_version() {
    for version in VERSIONS {
        let (score, info) = one_bar(version, 3, |w| {
            // Fade in, slap (Guitar Pro 3: with a value nobody needs), a strum down of speed 5;
            // from Guitar Pro 4 a rasgueado, a whammy curve and a pick stroke, which the strum
            // hides.
            w.bytes.extend([0x08, 1, 0x70 | 0x02]);
            if version >= 400 {
                w.u8(0x07);
            }
            w.u8(2);
            if version < 400 {
                w.i32(77);
            } else {
                w.curve(-1);
            }
            w.bytes.extend(if version >= 500 { [0, 5] } else { [5, 0] });
            if version >= 400 {
                w.u8(1);
            }
            w.u8(0);
            w.end_beat();
            // A strum up of speed 6. Bit 0x01 of the first flags is a vibrato in Guitar Pro 3.
            w.bytes.extend([0x08, 1, 0x41]);
            if version >= 400 {
                w.u8(0);
            }
            w.bytes.extend(if version >= 500 { [6, 0] } else { [0, 6] });
            w.u8(0);
            w.end_beat();
            // A beat with nothing.
            w.bytes.extend([0, 1, 0]);
            w.end_beat();
        });
        let [first, second, third] = beats(&score, 0, 0) else {
            panic!("{version}");
        };
        assert_eq!(first.duration.value, NoteValue::Eighth);
        assert_eq!(first.marks.fade, Some(Fade::In));
        assert_eq!(first.marks.slap, Some(Slap::Slap));
        let dive = Bend {
            origin: (0.0, 0.0),
            middle1: (50.0, -100.0),
            middle2: (50.0, -100.0),
            destination: (100.0, 0.0),
        };
        assert_eq!(first.marks.whammy, (version >= 400).then_some(dive));
        let strum = |beat: &Beat| beat.stroke.map(|s| (s.direction, s.kind));
        let brush = |num, den| StrokeKind::Brush {
            length: Rational::new(num, den),
            early: 0,
        };
        let down = StrokeDirection::Down;
        assert_eq!(strum(first), Some((down, brush(1, 16))), "{version}");
        let up = StrokeDirection::Up;
        assert_eq!(strum(second), Some((up, brush(1, 8))), "{version}");
        assert_eq!(third.marks, model::BeatMarks::default());
        assert_eq!(third.stroke, None);
        let vibratos = [first, second].map(|beat| beat.marks.bar_vibrato.is_some());
        assert_eq!(vibratos, [true, version < 400], "{version}");
        let rasgueado = (version >= 400).then_some(Rasgueado::Ii);
        assert_eq!(first.marks.rasgueado, rasgueado, "{version}");
        assert_eq!(second.marks.rasgueado, None);
        assert!(info.report().is_empty(), "{version}");
    }
}

/// Texts are kept in one line, on rests too; a voice that is empty but for a text rests for the
/// whole bar.
#[test]
fn texts_of_every_version() {
    let text = |w: &mut Writer, text: &str| {
        w.i32(text.len() as i32 + 1);
        w.u8(text.len() as u8);
        w.bytes.extend(text.bytes());
    };
    for version in VERSIONS {
        let (score, info) = one_bar(version, 2, |w| {
            w.bytes.extend([0x04, 1]);
            text(w, " let\r\nring ");
            w.u8(0);
            w.end_beat();
            // A rest.
            w.bytes.extend([0x44, 2, 1]);
            text(w, "breathe");
            w.u8(0);
            w.end_beat();
        });
        let texts = |score: &Score| -> Vec<String> {
            let texts = beats(score, 0, 0).iter().map(|b| b.text.clone());
            texts.collect()
        };
        assert_eq!(texts(&score), ["let ring", "breathe"], "{version}");
        assert!(info.report().is_empty(), "{version}");
        let (score, _) = one_bar(version, 1, |w| {
            w.bytes.extend([0x44, 0, 0]);
            text(w, "Solo");
            w.u8(0);
            w.end_beat();
        });
        assert_eq!(texts(&score), ["Solo"], "{version}");
        let rest = &beats(&score, 0, 0)[0];
        assert_eq!(rest.duration.value, NoteValue::Whole);
        assert!(rest.notes.is_empty());

        // Five quarters need two rests: the text is on the first, and each is a beat of its own.
        let mut w = Writer::new(version);
        w.header(false, 0, 1, 1);
        w.master_bar(0x03, &[5, 4], 0, false);
        w.track("Lead", false, &GUITAR, 2);
        w.bar(1);
        w.bytes.extend([0x44, 0, 0]);
        text(&mut w, "Solo");
        w.u8(0);
        w.end_beat();
        w.end_bar();
        let score = io_gp::import(&w.bytes).unwrap().score;
        assert_eq!(texts(&score), ["Solo", ""], "{version}");
        let rests = beats(&score, 0, 0);
        assert_ne!(rests[0].id, rests[1].id);
    }
}

/// Guitar Pro 3 has its whammy dives where later versions have the slap, and harmonics for
/// whole beats.
#[test]
fn guitar_pro_3_dives_and_beat_harmonics() {
    let (score, info) = one_bar(300, 5, |w| {
        let note = |w: &mut Writer| w.bytes.extend([0x40, 0x20, 1, 7]);
        // A dive by a tone and a half.
        w.bytes.extend([0x08, 0, 0x20, 0]);
        w.i32(150);
        note(w);
        // Tapping, whose value is not a dive; then a dive by nothing.
        w.bytes.extend([0x08, 0, 0x20, 1]);
        w.i32(150);
        note(w);
        w.bytes.extend([0x08, 0, 0x20, 0]);
        w.i32(0);
        note(w);
        w.bytes.extend([0x08, 0, 0x04]);
        note(w);
        w.bytes.extend([0x08, 0, 0x08]);
        note(w);
    });
    assert!(info.not_imported.is_empty(), "{:?}", info.not_imported);
    let beats = beats(&score, 0, 0);
    let dive = beats[0].marks.whammy.unwrap();
    assert_eq!((dive.origin, dive.destination), ((0.0, 0.0), (100.0, 0.0)));
    assert_eq!(
        (dive.middle1, dive.middle2),
        ((50.0, -150.0), (50.0, -150.0))
    );
    assert_eq!(beats[0].marks.slap, None);
    assert_eq!(beats[1].marks.whammy, None);
    assert_eq!(beats[1].marks.slap, Some(Slap::Tap));
    assert_eq!(beats[2].marks.whammy, None);
    let harmonic = |beat: &Beat| beat.notes[0].effects.harmonic.clone();
    let of = |kind: &str, fret| {
        Some(Harmonic {
            kind: kind.to_string(),
            fret,
        })
    };
    assert_eq!(harmonic(&beats[2]), None);
    assert_eq!(harmonic(&beats[3]), of("Natural", 7.0));
    assert_eq!(harmonic(&beats[4]), of("Artificial", 12.0));
    // It ends with its beat.
    assert_eq!(harmonic(&self::beats(&score, 0, 1)[0]), None);

    // From Guitar Pro 4 on these bits mean nothing.
    let (score, _) = one_bar(400, 1, |w| {
        w.bytes.extend([0x08, 0, 0x04, 0, 0x40, 0x20, 1, 7]);
    });
    assert_eq!(harmonic(&self::beats(&score, 0, 0)[0]), None);
}

#[test]
fn mix_table_changes_of_every_version() {
    for version in VERSIONS {
        let (score, info) = one_bar(version, 2, |w| {
            w.plain_beat(1);
            w.bytes.extend([0x10, 0]);
            w.i8(-1);
            if version >= 500 {
                w.junk(16);
            }
            // The volume over two beats, reverb over one.
            for value in [16, -1, -1, 3, -1, -1] {
                w.i8(value);
            }
            if version >= 500 {
                w.sized("Slower");
            }
            w.i32(90);
            w.bytes.extend([2, 1]);
            w.junk(1); // the tempo's beats
            if version >= 510 {
                w.junk(1);
            }
            if version >= 400 {
                w.junk(1);
            }
            if version >= 500 {
                w.junk(1);
            }
            if version >= 510 {
                w.sized("Wah");
                w.sized("Pedals");
            }
            w.u8(0);
            w.end_beat();
        });
        let [start, change] = &score.tempo_changes[..] else {
            panic!("{version}: {:?}", score.tempo_changes);
        };
        assert_eq!(start.quarters_per_minute, 140.0);
        assert_eq!(change.quarters_per_minute, 90.0);
        assert_eq!((change.bar, change.offset), (0, Rational::new(1, 4)));
        assert_eq!(change.text, if version >= 500 { "Slower" } else { "" });
        assert_eq!(score.automation.len(), 1, "{version}");
        assert_eq!(info.not_imported.len(), 1);
    }
}

#[test]
fn note_effects_of_every_version() {
    let shift_or = |version, bits| if version < 400 { 0x01 } else { bits };
    // Guitar Pro 4 numbers the kinds of slide, Guitar Pro 5 has the bits.
    let slides: [(i8, u8); 7] = [
        (1, 0x01),
        (2, 0x02),
        (3, 0x04),
        (4, 0x08),
        (-1, 0x10),
        (-2, 0x20),
        (9, 0x00),
    ];
    for version in VERSIONS {
        for (kind, bits) in slides {
            let (score, _) = one_bar(version, 1, |w| {
                w.bytes.extend([0, 0, 0x40]);
                // Every field: type, a duration of its own, dynamic, fingering, effects.
                w.bytes.extend([0xBD, 1]);
                if version < 500 {
                    w.junk(2);
                }
                w.bytes.extend([7, 8, 2, 1]);
                if version >= 500 {
                    w.junk(8);
                }
                w.after_fret();
                // Bend, hammer-on, let ring, grace; then palm mute, tremolo picking, slide,
                // trill and vibrato. Bit 0x04 is Guitar Pro 3's slide.
                w.u8(if version < 400 { 0x1F } else { 0x1B });
                if version >= 400 {
                    w.u8(0x02 | 0x04 | 0x08 | 0x20 | 0x40);
                }
                w.curve(1);
                w.bytes.extend([6, 5, 3, 1]);
                if version >= 500 {
                    w.u8(0x02);
                }
                if version >= 400 {
                    w.u8(2);
                    if version >= 500 {
                        w.u8(bits);
                    } else {
                        w.i8(kind);
                    }
                    w.bytes.extend([10, 1]);
                }
                w.end_beat();
            });
            let [grace, beat] = beats(&score, 0, 0) else {
                panic!("{version}");
            };
            assert_eq!(
                grace.notes[0].pitch,
                NotePitch::Fretted { string: 6, fret: 6 }
            );
            assert!(grace.notes[0].effects.hammer_pull);
            assert!(!grace.notes[0].effects.dead);
            let on_beat = version >= 500;
            let kind = if on_beat {
                Grace::OnBeat
            } else {
                Grace::BeforeBeat
            };
            assert_eq!(grace.grace, Some(kind), "{version}");
            assert_eq!(beat.dynamic, Dynamic::FF);
            assert_eq!(
                beat.notes[0].pitch,
                NotePitch::Fretted { string: 6, fret: 8 }
            );
            let effects = &beat.notes[0].effects;
            assert_eq!(effects.slide_flags, shift_or(version, bits), "{version}");
            assert!(effects.ghost && effects.hammer_pull && effects.let_ring);
            let bend = effects.bend.unwrap();
            assert_eq!((bend.origin, bend.middle1), ((0.0, 0.0), (50.0, 100.0)));
            assert_eq!(effects.palm_mute, version >= 400);
            let vibrato = (version >= 400).then_some(Vibrato::Slight);
            assert_eq!(effects.vibrato, vibrato);
            assert_eq!(effects.trill, (version >= 400).then_some(10));
            let slashes = if version >= 400 { 2 } else { 0 };
            assert_eq!(beat.marks.tremolo_picking, slashes);
        }
    }
}

/// Without its slide flag, a Guitar Pro 3 note has no slide; in Guitar Pro 4 the flag means
/// nothing.
#[test]
fn the_old_slide_flag() {
    for (version, flags, slide) in [(300, 0x04, 0x01), (300, 0x02, 0), (400, 0x04, 0)] {
        let (score, _) = one_bar(version, 1, |w| {
            w.bytes.extend([0, 0, 0x40, 0x28, 1, 3, flags]);
            if version >= 400 {
                w.u8(0);
            }
        });
        let effects = &beats(&score, 0, 0)[0].notes[0].effects;
        assert_eq!(effects.slide_flags, slide, "{version} {flags}");
    }
}

#[test]
fn harmonics_of_guitar_pro_4_and_5() {
    let of = |version: u32, bytes: &[u8]| {
        let (score, _) = one_bar(version, 1, |w| {
            w.bytes.extend([0, 0, 0x40, 0x28, 1, 3]);
            w.after_fret();
            w.bytes.extend([0, 0x10]);
            w.bytes.extend(bytes);
            w.end_beat();
        });
        let harmonic = beats(&score, 0, 0)[0].notes[0].effects.harmonic.clone();
        harmonic.map(|h| (h.kind, h.fret))
    };
    let is = |kind: &str, fret: f32| Some((kind.to_string(), fret));
    for version in [400, 406] {
        assert_eq!(of(version, &[1]), is("Natural", 3.0));
        assert_eq!(of(version, &[2]), None);
        assert_eq!(of(version, &[3]), is("Tap", 12.0));
        assert_eq!(of(version, &[4]), is("Pinch", 12.0));
        assert_eq!(of(version, &[5]), is("Semi", 12.0));
        assert_eq!(of(version, &[15]), is("Artificial", 5.0));
        assert_eq!(of(version, &[17]), is("Artificial", 7.0));
        assert_eq!(of(version, &[22]), is("Artificial", 12.0));
    }
    for version in [500, 510] {
        assert_eq!(of(version, &[1]), is("Natural", 3.0));
        assert_eq!(of(version, &[2, 0, 0, 1]), is("Artificial", 12.0));
        assert_eq!(of(version, &[3, 9]), is("Tap", 9.0));
        assert_eq!(of(version, &[15]), None);
    }
}

#[test]
fn chords_of_every_version() {
    // The short layout of Guitar Pro 3 and 4: name and frets, 7 of them from 4.06.
    for version in [300, 400, 406] {
        let (score, _) = one_bar(version, 2, |w| {
            w.bytes.extend([0x02, 0, 0]);
            w.sized("Em");
            w.i32(1);
            for fret in [0, 0, 0, 2, 2, 0] {
                w.i32(fret);
            }
            if version >= 406 {
                w.i32(-1);
            }
            w.u8(0);
            // Without a first fret there are no frets.
            w.bytes.extend([0x02, 0, 0]);
            w.sized("N.C.");
            w.i32(0);
            w.u8(0);
        });
        let [em, name_only] = &score.tracks[0].staves[0].chords[..] else {
            panic!("{version}");
        };
        assert_eq!((&*em.name, em.show_diagram), ("Em", true));
        let open = [None, Some(0), Some(2), Some(2), Some(0), Some(0), Some(0)];
        assert_eq!(em.diagram.frets, open, "{version}");
        assert_eq!(em.diagram.first_fret, 1);
        assert_eq!(
            (&*name_only.name, name_only.show_diagram),
            ("N.C.", false),
            "{version}"
        );
        assert_eq!(beats(&score, 0, 0)[0].chord, Some(em.id));
    }
    // What the chord editor writes; from Guitar Pro 4 with barres and fingers.
    for version in VERSIONS {
        let (score, _) = one_bar(version, 1, |w| {
            // Guitar Pro 5 has only this layout, whatever the first byte.
            w.bytes.extend([0x02, 0, u8::from(version < 500)]);
            if version < 400 {
                w.junk(25);
                w.field("Fm", 34);
            } else {
                w.junk(16);
                w.field("Fm", 21);
                w.junk(4);
            }
            w.i32(1);
            for fret in [1, 1, 1, 3, 3, 1] {
                w.i32(fret);
            }
            if version < 400 {
                w.junk(36);
            } else {
                w.i32(-1);
                w.bytes.extend([1, 1, 9, 9, 9, 9]);
                w.junk(10 + 8);
                for finger in [1, 1, 1, 4, 3, 1, -1] {
                    w.i8(finger);
                }
                w.junk(1);
            }
            w.u8(0);
            w.end_beat();
        });
        let [chord] = &score.tracks[0].staves[0].chords[..] else {
            panic!("{version}");
        };
        assert_eq!(chord.name, "Fm", "{version}");
        let frets = [None, Some(1), Some(3), Some(3), Some(1), Some(1), Some(1)];
        assert_eq!(chord.diagram.frets, frets, "{version}");
        if version >= 400 {
            assert_eq!(chord.diagram.barres, [1]);
            let index = Some(Finger::Index);
            let ring = Some(Finger::Ring);
            let little = Some(Finger::Pinky);
            let fingers = [None, index, ring, little, index, index, index];
            assert_eq!(chord.diagram.fingers, fingers);
        } else {
            assert!(chord.diagram.barres.is_empty() && chord.diagram.fingers.is_empty());
        }
    }
}

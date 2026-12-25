// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The same song from MuseScore 3 and in the format of MuseScore 4 (`files/README.md`).

mod common;

use common::archive;
use io_mscz::{Error, Import, import, is_musescore};
use model::{
    Beat, Bend, Grace, KeySignature, NotePitch, NoteValue, Score, StrokeDirection, StrokeKind,
    slide,
};

const OLD: &[u8] = include_bytes!("files/musescore-3.mscz");
const NEW: &[u8] = include_bytes!("files/musescore-4.mscx");

/// The frets of the notes of a beat with their strings, 0 is the lowest.
fn frets(beat: &Beat) -> Vec<(u8, u8)> {
    let place = |pitch: &NotePitch| match pitch {
        NotePitch::Fretted { string, fret } => (*string, *fret),
        other => panic!("not on a string: {other:?}"),
    };
    beat.notes.iter().map(|n| place(&n.pitch)).collect()
}

fn check(import: &Import, name: &str) {
    assert!(import.report.is_empty(), "{name}: {:?}", import.report);
    let score: &Score = &import.score;
    assert_eq!(score.meta.title, "Harbour Lights", "{name}");
    assert_eq!(score.meta.music, "Taktloft", "{name}");
    assert_eq!(score.master_bars.len(), 5, "{name}");
    let key = KeySignature {
        accidentals: 1,
        minor: false,
    };
    assert_eq!(score.master_bars[0].key_signature, key);
    let repeats: Vec<_> = score
        .master_bars
        .iter()
        .map(|b| (b.repeat_start, b.repeat_end, b.alternate_endings))
        .collect();
    let expected = [
        (true, None, 0),
        (false, None, 0),
        (false, Some(2), 1),
        (false, None, 2),
        (false, None, 0),
    ];
    assert_eq!(repeats, expected, "{name}");

    // Notation and tab are one staff.
    assert_eq!(score.tracks.len(), 2);
    let [guitar, drums] = &score.tracks[..] else {
        unreachable!()
    };
    assert_eq!(
        (guitar.name.as_str(), drums.name.as_str()),
        ("Guitar", "Drums")
    );
    assert_eq!(guitar.staves.len(), 1);
    assert_eq!(guitar.staves[0].tuning, [40, 45, 50, 55, 59, 64]);
    let bar = |bar: usize| &guitar.staves[0].bars[bar].voices[0].beats;

    let muted: Vec<bool> = bar(0)
        .iter()
        .flat_map(|b| &b.notes)
        .map(|n| n.effects.palm_mute)
        .collect();
    assert_eq!(muted, [true, true, true, true, false, false]);
    assert_eq!(frets(&bar(0)[2]), [(0, 3)]);
    assert!(bar(0)[0].chord.is_some());

    let triplet = bar(1)[0].duration.tuplet.unwrap();
    assert_eq!((triplet.actual, triplet.normal), (3, 2));
    assert!(bar(1)[3].notes[0].effects.hammer_pull);
    assert!(!bar(1)[4].notes[0].effects.hammer_pull);
    assert!(bar(1)[6].notes[0].effects.let_ring);

    let bent = &bar(2)[0].notes[0];
    assert_eq!(frets(&bar(2)[0]), [(3, 7)]);
    assert!(
        bent.effects
            .bend
            .is_some_and(|b: Bend| b.destination.1 == 100.0)
    );
    let rest: Vec<&Beat> = bar(2).iter().rev().take(2).collect();
    assert_eq!(
        rest[0].notes[0].effects.harmonic.as_ref().unwrap().kind,
        "Natural"
    );
    assert!(rest[1].notes[0].effects.dead);

    let last = bar(3);
    assert_eq!(last[0].grace, Some(Grace::BeforeBeat));
    assert_eq!(
        last[1].notes[0].effects.vibrato,
        Some(model::Vibrato::Slight)
    );
    assert_eq!(last[2].marks.tremolo_picking, 2);
    let strum = last[3].stroke.unwrap();
    assert_eq!(strum.direction, StrokeDirection::Down);
    assert!(matches!(strum.kind, StrokeKind::Brush { .. }));
    assert_eq!(last[3].notes.len(), 6);
    // Nothing but a rest.
    assert!(guitar.staves[0].bars[4].voices.is_empty());

    let hits = &drums.staves[0].bars[1].voices[0].beats;
    let heard = |beat: &Beat| -> Vec<u8> {
        let mut heard: Vec<u8> = beat
            .notes
            .iter()
            .map(|n| match n.pitch {
                NotePitch::Drum { piece } => {
                    drums.instrument.drum_pieces[usize::from(piece)].midi_note
                }
                ref other => panic!("not a drum: {other:?}"),
            })
            .collect();
        heard.sort_unstable();
        heard
    };
    assert_eq!(heard(&hits[0]), [36, 42]);
    assert_eq!(heard(&hits[2]), [38, 42]);
}

#[test]
fn a_file_from_musescore_3() {
    let import = import(OLD).unwrap();
    check(&import, "3");
    let beats = &import.score.tracks[0].staves[0].bars[2].voices[0].beats;
    assert_eq!(beats[0].duration.value, NoteValue::Half);
    let slide_flags = import.score.tracks[0].staves[0].bars[1].voices[0].beats[5].notes[0]
        .effects
        .slide_flags;
    assert_eq!(slide_flags, slide::LEGATO);
}

/// There a bend leads to another note; here the note is bent and tied.
#[test]
fn a_file_of_musescore_4() {
    let song = import(NEW).unwrap();
    check(&song, "4");
    let staff = &song.score.tracks[0].staves[0];
    let beats = &staff.bars[2].voices[0].beats;
    assert_eq!(frets(&beats[1]), [(3, 7)]);
    assert!(beats[1].notes[0].tied);
    assert_eq!(beats[1].notes[0].effects.bend.unwrap().origin.1, 100.0);
    let slide_flags = staff.bars[1].voices[0].beats[5].notes[0]
        .effects
        .slide_flags;
    assert_eq!(slide_flags, slide::SHIFT);

    // Packed, with a part and the other files of a real one.
    let container = b"<container><rootfiles><rootfile full-path=\"score.mscx\"/>\
        <rootfile full-path=\"Pictures/a.png\"/></rootfiles></container>";
    let packed = |container: &[u8]| {
        archive(&[
            (
                "Excerpts/Drums/Drums.mscx",
                b"<museScore version=\"4.40\"/>",
            ),
            ("audiosettings.json", b"{}"),
            ("score.mscx", NEW),
            ("META-INF/container.xml", container),
        ])
    };
    for container in [&container[..], b"not XML", b"<container/>"] {
        let file = packed(container);
        assert!(is_musescore(&file));
        check(&import(&file).unwrap(), "packed");
    }
}

#[test]
fn what_is_not_from_musescore_3_or_4() {
    assert!(!is_musescore(b"<score-partwise/>"));
    assert!(matches!(
        import(b"<score-partwise/>"),
        Err(Error::NotMuseScore)
    ));
    let midi = archive(&[("song.mid", b"MThd")]);
    assert!(!is_musescore(&midi));
    assert!(matches!(import(&midi), Err(Error::NotMuseScore)));
    let old = b"<museScore version=\"2.06\"><Score/></museScore>";
    assert!(is_musescore(old));
    let message = import(old).unwrap_err().to_string();
    assert_eq!(
        message,
        "it is from MuseScore 2; open and save it in MuseScore 3 or 4 first"
    );
    for empty in [
        "<museScore version=\"3.01\"/>",
        "<museScore version=\"3.01\"><Score/></museScore>",
        "<museScore version=\"3.01\"><Score><Staff id=\"1\"/></Score></museScore>",
    ] {
        assert!(
            matches!(import(empty.as_bytes()), Err(Error::Damaged(_))),
            "{empty}"
        );
    }
}

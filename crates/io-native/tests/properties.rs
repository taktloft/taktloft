// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Property tests (#636): whatever the document holds survives saving and loading, for
//! generated scores and for songs imported from Guitar Pro (generated score XML and the
//! alphaTab test files of `crates/io-gp/tests/alphatab`).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use document::Document;
use io_native::{NativeOut, hash_blob, read, write};
use model::{BlobHash, Score};
use proptest::collection::{btree_map, vec};
use proptest::option;
use proptest::prelude::*;
use proptest::sample::select;

/// Saves `document` with `blobs`, loads the file and checks that the loaded document, the
/// title and the blobs are what was saved. Returns the loaded score.
fn save_and_load(document: &Document, title: &str, blobs: &[(BlobHash, Vec<u8>)]) -> Score {
    let snapshot = document.snapshot().unwrap();
    let bytes = write(&NativeOut {
        title,
        level: document::FORMAT_LEVEL,
        snapshot: &snapshot,
        blobs,
        ..NativeOut::default()
    })
    .unwrap();
    let file = read(&bytes).unwrap();
    assert_eq!(file.manifest.title, title);
    assert_eq!(file.blobs, blobs);
    assert!(file.updates.is_empty());
    let loaded = Document::open(&file.snapshot).unwrap();
    loaded.score().clone()
}

/// Imports `score` into a document, checks that the store holds what the read model shows,
/// and that saving and loading gives the same score.
fn round_trip(score: Score, title: &str, blobs: &[(BlobHash, Vec<u8>)]) {
    let document = Document::from_score(score).unwrap();
    assert_eq!(&document.read_from_store().unwrap(), document.score());
    assert_eq!(&save_and_load(&document, title, blobs), document.score());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// io-native: save then load gives the same document, for any generated document.
    #[test]
    fn a_saved_document_loads_unchanged(
        score in testgen::score(),
        title in testgen::text(),
        blobs in vec(vec(any::<u8>(), 0..32), 0..3),
    ) {
        let mut blobs: Vec<(BlobHash, Vec<u8>)> =
            blobs.into_iter().map(|b| (hash_blob(&b), b)).collect();
        blobs.sort();
        blobs.dedup_by_key(|(hash, _)| *hash);
        round_trip(score, &title, &blobs);
    }

    /// The mixer's inserts with their IDs and the routing, setting by setting (#922).
    #[test]
    fn a_saved_mixer_loads_unchanged(score in testgen::score(), mixer in mixer()) {
        let (chains, routing) = mixer;
        let mut score = score;
        let channels: Vec<_> = [None].into_iter().chain(score.tracks.iter().map(|t| Some(t.id))).collect();
        score.mixer.chains = channels.into_iter().zip(chains).collect();
        score.mixer.routing = routing.into_iter().collect();
        round_trip(score, "", &[]);
    }

    /// io-gp → io-native: a song imported from generated Guitar Pro score XML survives the
    /// round trip through the native format unchanged.
    #[test]
    fn an_imported_song_survives_the_native_format(xml in gpif()) {
        let import = io_gp::import_gpif(&xml).unwrap();
        round_trip(import.score, "", &[]);
    }
}

/// The chains of the first channels, and a routing.
fn mixer() -> impl Strategy<Value = (Vec<Vec<model::InsertSpec>>, BTreeMap<String, String>)> {
    let amp = (0u8..=100).prop_map(|gain| model::AmpSpec {
        preset: "clean".into(),
        gain: f32::from(gain) / 10.0,
        volume_db: -3.5,
        bass: 5.0,
        middle: 4.5,
        treble: 6.0,
    });
    let insert = (
        1u64..1 << 53,
        "[a-z]{1,4}:[a-z/#]{0,8}",
        testgen::text(),
        any::<bool>(),
        option::of(any::<[u8; 4]>()),
        option::of(amp),
    )
        .prop_map(
            |(id, plugin_key, name, bypass, state, amp)| model::InsertSpec {
                id,
                plugin_key,
                name,
                bypass,
                state: state.map(|s| hash_blob(&s)),
                amp,
            },
        );
    let key = "(bus|send|input|style|drum|lane)/[a-z]:[0-9]{1,2}/[a-z/:-]{1,9}";
    let value = prop_oneof![
        Just("true".to_string()),
        "-?[1-9][.][0-9]",
        "\"[a-zé ]{0,5}\""
    ];
    (vec(vec(insert, 0..4), 0..4), btree_map(key, value, 0..12))
}

/// The same for every alphaTab test file (every feature they show, in every format we read).
#[test]
fn every_alphatab_file_survives_the_native_format() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab");
    let mut count = 0;
    for format in ["gp", "gpx", "gp5", "gp4", "gp3"] {
        for entry in std::fs::read_dir(root.join(format)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != format) {
                continue;
            }
            let import = io_gp::import(&std::fs::read(&path).unwrap()).unwrap();
            let document = Document::from_score(import.score).unwrap();
            let loaded = save_and_load(&document, "", &[]);
            assert!(&loaded == document.score(), "{} changed", path.display());
            count += 1;
        }
    }
    assert!(count > 100, "only {count} alphaTab files");
}

// ---- Generated Guitar Pro score XML (GPIF) ----

/// One note: string, fret and its flags (tie, palm mute, let ring, vibrato).
type GpNote = (u8, u8, [bool; 4]);
/// One beat: rhythm (value, dots, triplet), dynamic and notes.
type GpBeat = ((&'static str, u8, bool), &'static str, Vec<GpNote>);
/// One bar of one track: clef and the beats of voices 1 and 2 (an empty voice is left out).
type GpBar = (&'static str, [Vec<GpBeat>; 2]);
/// One master bar: time signature, key, repeat start and end, section text.
type GpMasterBar = ((u8, u8), i8, bool, Option<u8>, Option<String>);

fn gp_beat() -> impl Strategy<Value = GpBeat> {
    let rhythm = (
        select(vec!["Whole", "Half", "Quarter", "Eighth", "16th", "32nd"]),
        0u8..=2,
        any::<bool>(),
    );
    let note = (0u8..6, 0u8..=24, any::<[bool; 4]>());
    (
        rhythm,
        select(vec!["PPP", "PP", "P", "MP", "MF", "F", "FF", "FFF"]),
        vec(note, 0..=3),
    )
}

fn gp_bar() -> impl Strategy<Value = GpBar> {
    (
        select(vec!["G2", "F4", "C3", "C4", "Neutral"]),
        [vec(gp_beat(), 0..=4), vec(gp_beat(), 0..=2)],
    )
}

fn gp_master_bar() -> impl Strategy<Value = GpMasterBar> {
    (
        (1u8..=12, select(vec![2u8, 4, 8, 16])),
        -7i8..=7,
        any::<bool>(),
        proptest::option::of(2u8..=4),
        proptest::option::weighted(0.3, "[A-Za-z ]{0,8}"),
    )
}

/// Score XML with one to three guitar tracks and one to four bars.
fn gpif() -> impl Strategy<Value = String> {
    (1usize..=3, vec(gp_master_bar(), 1..=4))
        .prop_flat_map(|(tracks, master_bars)| {
            let bars = master_bars.len() * tracks;
            (Just(tracks), Just(master_bars), vec(gp_bar(), bars))
        })
        .prop_map(|(tracks, master_bars, bars)| gpif_xml(tracks, &master_bars, &bars))
}

fn gpif_xml(tracks: usize, master_bars: &[GpMasterBar], bars: &[GpBar]) -> String {
    let mut x = String::from("<GPIF><GPVersion>8.0.0</GPVersion><Score><Title>T</Title></Score>");
    let ids: Vec<String> = (0..tracks).map(|t| t.to_string()).collect();
    write!(
        x,
        "<MasterTrack><Tracks>{}</Tracks></MasterTrack><Tracks>",
        ids.join(" ")
    )
    .unwrap();
    for t in 0..tracks {
        write!(
            x,
            "<Track id=\"{t}\"><Name>G{t}</Name><InstrumentSet><Type>electricGuitar</Type>\
             </InstrumentSet><Staves><Staff><Properties><Property name=\"Tuning\">\
             <Pitches>40 45 50 55 59 64</Pitches></Property></Properties></Staff></Staves>\
             </Track>"
        )
        .unwrap();
    }
    x.push_str("</Tracks><MasterBars>");
    for (m, ((num, den), key, start, end, section)) in master_bars.iter().enumerate() {
        let bar_ids: Vec<String> = (0..tracks).map(|t| (m * tracks + t).to_string()).collect();
        write!(
            x,
            "<MasterBar><Key><AccidentalCount>{key}</AccidentalCount><Mode>Major</Mode></Key>\
             <Time>{num}/{den}</Time>"
        )
        .unwrap();
        if let Some(text) = section {
            write!(
                x,
                "<Section><Letter>A</Letter><Text>{text}</Text></Section>"
            )
            .unwrap();
        }
        if *start || end.is_some() {
            write!(
                x,
                "<Repeat start=\"{start}\" end=\"{}\" count=\"{}\" />",
                end.is_some(),
                end.unwrap_or(0)
            )
            .unwrap();
        }
        write!(x, "<Bars>{}</Bars></MasterBar>", bar_ids.join(" ")).unwrap();
    }
    x.push_str("</MasterBars>");

    // Every voice, beat, note and rhythm is written once, in order.
    let (mut xbars, mut voices, mut beats, mut notes, mut rhythms) = (
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    );
    let (mut voice_id, mut beat_id, mut note_id) = (0, 0, 0);
    for (b, (clef, bar_voices)) in bars.iter().enumerate() {
        let mut refs = Vec::new();
        for voice in bar_voices {
            if voice.is_empty() {
                refs.push("-1".to_string());
                continue;
            }
            let mut beat_refs = Vec::new();
            for ((value, dots, triplet), dynamic, beat_notes) in voice {
                write!(
                    rhythms,
                    "<Rhythm id=\"{beat_id}\"><NoteValue>{value}</NoteValue>"
                )
                .unwrap();
                if *dots > 0 {
                    write!(rhythms, "<AugmentationDot count=\"{dots}\" />").unwrap();
                }
                if *triplet {
                    rhythms.push_str("<PrimaryTuplet num=\"3\" den=\"2\" />");
                }
                rhythms.push_str("</Rhythm>");
                let mut note_refs = Vec::new();
                let mut strings = Vec::new();
                for (string, fret, [tie, mute, ring, vibrato]) in beat_notes {
                    if strings.contains(string) {
                        continue;
                    }
                    strings.push(*string);
                    write!(notes, "<Note id=\"{note_id}\">").unwrap();
                    if *tie {
                        notes.push_str("<Tie origin=\"false\" destination=\"true\" />");
                    }
                    if *ring {
                        notes.push_str("<LetRing />");
                    }
                    if *vibrato {
                        notes.push_str("<Vibrato>Slight</Vibrato>");
                    }
                    write!(
                        notes,
                        "<Properties><Property name=\"Fret\"><Fret>{fret}</Fret></Property>\
                         <Property name=\"String\"><String>{string}</String></Property>"
                    )
                    .unwrap();
                    if *mute {
                        notes.push_str("<Property name=\"PalmMuted\"><Enable /></Property>");
                    }
                    notes.push_str("</Properties></Note>");
                    note_refs.push(note_id.to_string());
                    note_id += 1;
                }
                write!(beats, "<Beat id=\"{beat_id}\"><Dynamic>{dynamic}</Dynamic><Rhythm ref=\"{beat_id}\" />").unwrap();
                if !note_refs.is_empty() {
                    write!(beats, "<Notes>{}</Notes>", note_refs.join(" ")).unwrap();
                }
                beats.push_str("</Beat>");
                beat_refs.push(beat_id.to_string());
                beat_id += 1;
            }
            write!(
                voices,
                "<Voice id=\"{voice_id}\"><Beats>{}</Beats></Voice>",
                beat_refs.join(" ")
            )
            .unwrap();
            refs.push(voice_id.to_string());
            voice_id += 1;
        }
        write!(
            xbars,
            "<Bar id=\"{b}\"><Clef>{clef}</Clef><Voices>{} -1 -1</Voices></Bar>",
            refs.join(" ")
        )
        .unwrap();
    }
    write!(
        x,
        "<Bars>{xbars}</Bars><Voices>{voices}</Voices><Beats>{beats}</Beats>\
         <Notes>{notes}</Notes><Rhythms>{rhythms}</Rhythms></GPIF>"
    )
    .unwrap();
    x
}

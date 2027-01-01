// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use document::Document;
use model::{ChannelMix, InsertSpec, Mixer, Score};

use super::*;

fn document() -> Document {
    let mut score = Score::default();
    score.meta.title = "Title ä".into();
    Document::from_score(score).expect("an empty score is valid")
}

fn out<'a>(snapshot: &'a [u8], blobs: &'a [(BlobHash, Vec<u8>)]) -> NativeOut<'a> {
    NativeOut {
        title: "Title ä",
        level: document::FORMAT_LEVEL,
        snapshot,
        blobs,
        ..NativeOut::default()
    }
}

#[test]
fn a_file_round_trips_with_its_blobs() {
    let mut doc = document();
    let state = vec![1u8, 2, 3, 250];
    let hash = hash_blob(&state);
    doc.apply_untracked(document::Op::SetChain {
        track: None,
        inserts: vec![InsertSpec {
            id: 0,
            plugin_key: "clap:x".into(),
            name: "X".into(),
            bypass: false,
            state: Some(hash),
            amp: None,
        }],
    })
    .unwrap();
    doc.apply_untracked(document::Op::SetChannel {
        track: None,
        mix: ChannelMix {
            volume_db: -4.5,
            pan: 0.0,
            mute: false,
            solo: false,
        },
    })
    .unwrap();
    let snapshot = doc.snapshot().unwrap();
    let blobs = vec![(hash, state.clone())];
    let bytes = write(&out(&snapshot, &blobs)).unwrap();
    assert!(is_native(&bytes));

    let file = read(&bytes).unwrap();
    assert_eq!(file.manifest.title, "Title ä");
    assert_eq!(file.manifest.container, CONTAINER_VERSION);
    assert_eq!(file.manifest.level, document::FORMAT_LEVEL);
    assert_eq!(file.blobs, blobs);
    let reopened = Document::open(&file.snapshot).unwrap();
    assert_eq!(reopened.score(), doc.score());
    let mixer: &Mixer = &reopened.score().mixer;
    assert_eq!(mixer.chain(None)[0].state, Some(hash));
    assert_eq!(mixer.channel(None).unwrap().volume_db, -4.5);
}

#[test]
fn unknown_manifest_keys_and_entries_are_kept() {
    let doc = document();
    let snapshot = doc.snapshot().unwrap();
    let mut extra = serde_json::Map::new();
    extra.insert("future".into(), serde_json::json!({"a": [1, 2]}));
    let entries = vec![("extras/thumbnail.png".to_string(), vec![9u8, 9, 9])];
    let bytes = write(&NativeOut {
        extra_manifest: extra.clone(),
        extra_entries: &entries,
        ..out(&snapshot, &[])
    })
    .unwrap();
    let file = read(&bytes).unwrap();
    assert_eq!(file.extra_manifest, extra);
    assert_eq!(file.extra_entries, entries);
    // Saved again with what was read, they survive.
    let again = write(&NativeOut {
        extra_manifest: file.extra_manifest.clone(),
        extra_entries: &file.extra_entries,
        ..out(&file.snapshot, &[])
    })
    .unwrap();
    let file = read(&again).unwrap();
    assert_eq!(file.extra_manifest, extra);
    assert_eq!(file.extra_entries, entries);
}

/// Rewrites the manifest of a file (for tests of files from other versions).
fn with_manifest(bytes: &[u8], change: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let file = read(bytes).unwrap();
    let mut manifest = serde_json::to_value(&file.manifest).unwrap();
    change(&mut manifest);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file(MIMETYPE, stored).unwrap();
    zip.write_all(MIME.as_bytes()).unwrap();
    zip.start_file(MANIFEST, stored).unwrap();
    zip.write_all(&serde_json::to_vec(&manifest).unwrap())
        .unwrap();
    zip.start_file(SNAPSHOT, stored).unwrap();
    zip.write_all(&file.snapshot).unwrap();
    zip.finish().unwrap().into_inner()
}

#[test]
fn a_newer_container_or_level_is_refused() {
    let snapshot = document().snapshot().unwrap();
    let bytes = write(&out(&snapshot, &[])).unwrap();
    let newer = with_manifest(&bytes, |m| m["container"] = serde_json::json!(2));
    assert!(matches!(read(&newer), Err(Error::NewerContainer(2))));
    let level = document::FORMAT_LEVEL + 1;
    let newer = with_manifest(&bytes, |m| m["level"] = serde_json::json!(level));
    assert!(matches!(read(&newer), Err(Error::NewerFormat(l)) if l == level));
    // A document that was written to by a newer app, whatever its manifest says.
    let mut doc = document();
    doc.write_format_level_for_tests(level).unwrap();
    assert!(matches!(
        Document::open(&doc.snapshot().unwrap()),
        Err(document::Error::NewerFormat { .. })
    ));
    // Unknown keys alone are fine.
    let ok = with_manifest(&bytes, |m| m["unknown"] = serde_json::json!(true));
    assert!(read(&ok).is_ok());
}

#[test]
fn damaged_files_give_clean_errors() {
    let snapshot = document().snapshot().unwrap();
    let bytes = write(&out(&snapshot, &[])).unwrap();
    // Not ours at all.
    assert!(matches!(read(b"hello"), Err(Error::NotNative)));
    assert!(matches!(read(&[]), Err(Error::NotNative)));
    // A ZIP without our mimetype (a Guitar Pro 7 file looks like this).
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "Content/score.gpif",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(b"<GPIF/>").unwrap();
    let gp = zip.finish().unwrap().into_inner();
    assert!(!is_native(&gp));
    assert!(matches!(read(&gp), Err(Error::NotNative)));
    // Cut off at every length: an error, never a panic.
    for cut in (0..bytes.len()).step_by(7) {
        assert!(read(&bytes[..cut]).is_err(), "cut at {cut}");
    }
    // Flipped bytes: an error or a different but readable file, never a panic.
    for at in (0..bytes.len()).step_by(11) {
        let mut damaged = bytes.clone();
        damaged[at] ^= 0xFF;
        let _ = read(&damaged);
    }
    // A blob that doesn't match its hash.
    let blobs = vec![(hash_blob(b"abc"), b"abc".to_vec())];
    let bytes = write(&out(&snapshot, &blobs)).unwrap();
    let marker = b"abc";
    // The stored copy is deflated, so damage the hash in the manifest instead.
    let _ = marker;
    let bad = with_manifest_blobs(&bytes);
    assert!(matches!(read(&bad), Err(Error::Corrupt(_))));
}

fn with_manifest_blobs(bytes: &[u8]) -> Vec<u8> {
    let file = read(bytes).unwrap();
    let mut manifest = serde_json::to_value(&file.manifest).unwrap();
    let hash = hex(&hash_blob(b"abc"));
    manifest["blobs"][0]["hash"] = serde_json::json!(format!("sha256:{}", hex(&hash_blob(b"x"))));
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file(MIMETYPE, stored).unwrap();
    zip.write_all(MIME.as_bytes()).unwrap();
    zip.start_file(MANIFEST, stored).unwrap();
    zip.write_all(&serde_json::to_vec(&manifest).unwrap())
        .unwrap();
    zip.start_file(SNAPSHOT, stored).unwrap();
    zip.write_all(&file.snapshot).unwrap();
    zip.start_file(format!("blobs/{hash}"), stored).unwrap();
    zip.write_all(b"abc").unwrap();
    zip.finish().unwrap().into_inner()
}

#[test]
fn atomic_writes_replace_the_file() {
    let dir = std::env::temp_dir().join(format!("taktloft-io-native-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("song.{EXTENSION}"));
    write_atomic(&path, b"one").unwrap();
    write_atomic(&path, b"two").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"two");
    let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
    assert_eq!(leftovers.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hashes_and_dates() {
    let hash = hash_blob(b"abc");
    assert_eq!(parse_hex(&hex(&hash)), Some(hash));
    assert_eq!(parse_hex("zz"), None);
    assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
    assert_eq!(rfc3339(1_700_000_000), "2023-11-14T22:13:20Z");
    assert_eq!(rfc3339(951_782_400), "2000-02-29T00:00:00Z");
}

// ---- The journal ----------------------------------------------------------------------------

mod journal_tests {
    use super::*;
    use crate::journal::{self, Journal};

    fn dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("taktloft-journal-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 100 updates of a document, each a title change.
    fn history() -> (Vec<u8>, Vec<Vec<u8>>, Document) {
        let mut doc = document();
        let base = doc.snapshot().unwrap();
        // The base is what the document had when the journal began.
        let _ = doc.take_updates().unwrap();
        let mut updates = Vec::new();
        for i in 0..100 {
            doc.apply(document::Op::SetMeta {
                field: model::MetaField::Subtitle,
                text: format!("version {i}"),
            })
            .unwrap();
            updates.push(doc.take_updates().unwrap().expect("a change"));
        }
        (base, updates, doc)
    }

    fn replay(recovered: &journal::Recovered) -> Document {
        let mut doc = Document::open(&recovered.base).unwrap();
        for update in &recovered.updates {
            doc.apply_updates(update).unwrap();
        }
        doc
    }

    #[test]
    fn recovery_gives_the_state_of_the_last_complete_record() {
        let dir = dir("torn");
        let path = dir.join("journal.tkj");
        let (base, updates, last) = history();
        let mut journal = Journal::create(&path, &base, None).unwrap();
        for update in &updates {
            journal.append_updates(update).unwrap();
        }
        journal.sync().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let full = journal::recover_bytes(&bytes).unwrap();
        assert_eq!(full.updates.len(), 100);
        assert!(!full.clean);
        assert_eq!(replay(&full).score(), last.score());

        // Cut at 16 places (a simple generator: the same every run): the state is that of
        // a replica that applied the complete records before the cut.
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        for _ in 0..16 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let cut = 8 + (seed as usize) % (bytes.len() - 8);
            let recovered = match journal::recover_bytes(&bytes[..cut]) {
                Ok(r) => r,
                // Cut inside the base: no journal to speak of.
                Err(Error::Corrupt(_)) => continue,
                Err(other) => panic!("{other}"),
            };
            let mut replica = Document::open(&base).unwrap();
            for update in &updates[..recovered.updates.len()] {
                replica.apply_updates(update).unwrap();
            }
            assert_eq!(replay(&recovered).score(), replica.score(), "cut at {cut}");
            assert!(recovered.valid_len as usize <= cut);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_flipped_byte_ends_the_journal_there() {
        let dir = dir("crc");
        let path = dir.join("journal.tkj");
        let (base, updates, _) = history();
        let mut journal = Journal::create(&path, &base, None).unwrap();
        for update in &updates[..10] {
            journal.append_updates(update).unwrap();
        }
        let mut bytes = std::fs::read(&path).unwrap();
        let good = journal::recover_bytes(&bytes).unwrap();
        let at = bytes.len() - 3;
        bytes[at] ^= 0xFF;
        let damaged = journal::recover_bytes(&bytes).unwrap();
        assert_eq!(damaged.updates.len(), good.updates.len() - 1);
        assert!(matches!(
            journal::recover_bytes(b"nope"),
            Err(Error::Corrupt(_))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_blobs_and_compaction() {
        let dir = dir("compact");
        let path = dir.join("journal.tkj");
        let (base, updates, last) = history();
        let mut journal = Journal::create(&path, &base, Some("/songs/a.tlft")).unwrap();
        assert!(journal::recover(&path).unwrap().clean);
        let hash = hash_blob(b"state");
        journal.append_blob(&hash, b"state").unwrap();
        for update in &updates {
            journal.append_updates(update).unwrap();
        }
        let r = journal::recover(&path).unwrap();
        assert!(!r.clean, "an update after SAVED makes it dirty");
        assert_eq!(r.blobs, vec![(hash, b"state".to_vec())]);
        assert_eq!(r.saved.as_ref().unwrap().path, "/songs/a.tlft");

        let size = journal.size();
        journal
            .compact(&last.snapshot().unwrap(), &r.blobs, None)
            .unwrap();
        let r = journal::recover(&path).unwrap();
        assert!(r.updates.is_empty());
        assert_eq!(replay(&r).score(), last.score());
        assert_eq!(r.blobs.len(), 1);
        assert!(journal.size() > 0 && journal.size() != size);
        // Appending goes on after compaction.
        journal.append_updates(&updates[0]).unwrap();
        assert_eq!(journal::recover(&path).unwrap().updates.len(), 1);
        journal.append_saved("/songs/a.tlft").unwrap();
        assert!(journal::recover(&path).unwrap().clean);

        // Resuming cuts off a torn tail.
        let mut bytes = std::fs::read(&path).unwrap();
        bytes.extend_from_slice(&[7, 7, 7]);
        std::fs::write(&path, &bytes).unwrap();
        let r = journal::recover(&path).unwrap();
        let resumed = Journal::resume(&path, &r).unwrap();
        assert_eq!(resumed.size(), r.valid_len);
        assert_eq!(std::fs::metadata(&path).unwrap().len(), r.valid_len);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn chords_lyrics_and_the_beats_that_show_them_round_trip() {
    use document::{NewStaff, NewTrack, Op, VoiceRef};
    use model::{Chord, ChordDiagram, Clef, Duration, GpSound, Instrument, InstrumentKind};
    use model::{NoteValue, Pickup};
    use timing::TimeSignature;

    let mut doc = document();
    let track = doc
        .apply(Op::AddTrack {
            before: None,
            track: NewTrack {
                name: "Guitar".into(),
                short_name: "Gtr".into(),
                color: [1, 2, 3],
                instrument: Instrument {
                    kind: InstrumentKind::Fretted,
                    gp_type: String::new(),
                    midi_program: 25,
                    midi_bank: 0,
                    drum_pieces: Vec::new(),
                    pickup: None::<Pickup>,
                    gp_sound: GpSound::default(),
                },
                staves: vec![NewStaff {
                    tuning: vec![40, 45, 50, 55, 59, 64],
                    capo_fret: 0,
                    clef: Clef::Treble,
                }],
            },
        })
        .unwrap()
        .unwrap();
    let staff = doc.score().tracks[0].staves[0].id;
    assert_eq!(doc.score().tracks[0].id, track);
    let bar = doc
        .apply(Op::InsertMasterBar {
            before: None,
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
        })
        .unwrap()
        .unwrap();
    let voice = VoiceRef {
        staff,
        bar,
        voice: 0,
    };
    let beat = doc
        .apply(Op::InsertBeat {
            voice,
            before: None,
            duration: Duration {
                value: NoteValue::Quarter,
                dots: 0,
                tuplet: None,
            },
        })
        .unwrap()
        .unwrap();
    let chord = doc
        .apply(Op::AddChord {
            staff,
            chord: Chord {
                id: model::Id {
                    origin: 0,
                    counter: 0,
                },
                name: "Em7".into(),
                diagram: ChordDiagram {
                    first_fret: 1,
                    frets: vec![Some(0), Some(2), Some(0), Some(0), Some(0), Some(0)],
                    fingers: Vec::new(),
                    barres: Vec::new(),
                },
                show_diagram: true,
            },
        })
        .unwrap()
        .unwrap();
    let beat_ref = document::BeatRef { voice, beat };
    let mut properties = doc.score().tracks[0].staves[0].bars[0].voices[0].beats[0].properties();
    properties.chord = Some(chord);
    properties.lyrics = vec!["Hel-".into(), String::new(), "lö".into()];
    doc.apply(Op::SetBeatProperties {
        beat: beat_ref,
        properties,
    })
    .unwrap();

    let snapshot = doc.snapshot().unwrap();
    let bytes = write(&out(&snapshot, &[])).unwrap();
    let file = read(&bytes).unwrap();
    let reopened = Document::open(&file.snapshot).unwrap();
    assert_eq!(reopened.score(), doc.score());
    let staff = &reopened.score().tracks[0].staves[0];
    assert_eq!(staff.chords[0].name, "Em7");
    assert_eq!(staff.bars[0].voices[0].beats[0].chord, Some(chord));
    assert_eq!(staff.bars[0].voices[0].beats[0].lyrics, ["Hel-", "", "lö"]);
}

#[test]
fn a_sections_groove_round_trips() {
    use document::Op;
    use model::{Groove, GrooveTemplate, SwingGrid};
    use timing::{Rational, TimeSignature};

    let mut doc = document();
    let bar = doc
        .apply(Op::InsertMasterBar {
            before: None,
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
        })
        .unwrap()
        .unwrap();
    doc.apply(Op::SetSection {
        bar,
        section: Some(document::SectionText {
            letter: "A".into(),
            name: "Verse".into(),
        }),
    })
    .unwrap();
    let groove = Groove {
        grid: SwingGrid::Eighth,
        swing: Rational::new(2, 3),
        template: Some(GrooveTemplate::Shuffle),
        amount: 40,
    };
    doc.apply(Op::SetSectionGroove {
        bar,
        groove: Some(groove),
    })
    .unwrap();
    let snapshot = doc.snapshot().unwrap();
    let bytes = write(&out(&snapshot, &[])).unwrap();
    let file = read(&bytes).unwrap();
    // The groove needs no level of its own: a level-2 build refuses the bar as written by a
    // newer version instead of dropping the groove (the document's level is higher now for
    // the automation lanes, ADR 0008).
    assert_eq!(file.manifest.level, document::FORMAT_LEVEL);
    let reopened = Document::open(&file.snapshot).unwrap();
    assert_eq!(reopened.score().sections[0].groove, Some(groove));
}

#[test]
fn automation_lanes_round_trip_through_a_file() {
    use model::{
        AutomationLane, AutomationPoint, AutomationTarget, CurveShape, Id, KeySignature, MasterBar,
        TripletFeel,
    };
    let bar = |counter: u32| MasterBar {
        id: Id { origin: 0, counter },
        time_signature: timing::TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        key_signature: KeySignature {
            accidentals: 0,
            minor: false,
        },
        repeat_start: false,
        repeat_end: None,
        alternate_endings: 0,
        targets: Vec::new(),
        jumps: Vec::new(),
        triplet_feel: TripletFeel::None,
        double_bar: false,
        free_time: false,
        fermatas: Vec::new(),
        pickup: false,
    };
    let mut score = Score {
        master_bars: vec![bar(1), bar(2)],
        ..Score::default()
    };
    score.automation.push(AutomationLane {
        id: Id {
            origin: 0,
            counter: 10,
        },
        target: AutomationTarget::MasterVolume,
        points: vec![
            AutomationPoint {
                id: Id {
                    origin: 0,
                    counter: 11,
                },
                bar: 0,
                offset: timing::Rational::ZERO,
                value: 0.0,
                shape: CurveShape::Exponential,
            },
            AutomationPoint {
                id: Id {
                    origin: 0,
                    counter: 12,
                },
                bar: 1,
                offset: timing::Rational::new(1, 4),
                value: -9.5,
                shape: CurveShape::Step,
            },
        ],
    });
    let doc = Document::from_score(score).unwrap();
    let snapshot = doc.snapshot().unwrap();
    let bytes = write(&out(&snapshot, &[])).unwrap();
    let file = read(&bytes).unwrap();
    let reopened = Document::open(&file.snapshot).unwrap();
    assert_eq!(reopened.score().automation, doc.score().automation);
    assert_eq!(reopened.score().automation[0].points.len(), 2);
}

/// A track's SoundFont variation and a drum track's kit (#487) are saved and reopen as they
/// were: Mellow Grand Piano (bank 8, program 0) and the Jazz kit (128:32).
#[test]
fn a_tracks_soundfont_bank_and_drum_kit_round_trip() {
    use document::{NewStaff, NewTrack, Op};
    use model::{Clef, GpSound, Instrument, InstrumentKind};

    let mut doc = document();
    for (name, kind, program, bank, tuning) in [
        ("Piano", InstrumentKind::Pitched, 0, 8, vec![]),
        ("Drums", InstrumentKind::Drums, 0, 32, vec![]),
    ] {
        doc.apply(Op::AddTrack {
            before: None,
            track: NewTrack {
                name: name.into(),
                short_name: String::new(),
                color: [1, 2, 3],
                instrument: Instrument {
                    kind,
                    gp_type: String::new(),
                    midi_program: program,
                    midi_bank: bank,
                    drum_pieces: Vec::new(),
                    pickup: None,
                    gp_sound: GpSound::default(),
                },
                staves: vec![NewStaff {
                    tuning,
                    capo_fret: 0,
                    clef: Clef::Treble,
                }],
            },
        })
        .unwrap();
    }
    let snapshot = doc.snapshot().unwrap();
    let file = read(&write(&out(&snapshot, &[])).unwrap()).unwrap();
    // Older builds can't read the bank: they refuse the file instead of dropping it.
    assert_eq!(file.manifest.level, document::FORMAT_LEVEL);
    let reopened = Document::open(&file.snapshot).unwrap();
    let banks: Vec<(u8, u8)> = reopened
        .score()
        .tracks
        .iter()
        .map(|t| (t.instrument.midi_program, t.instrument.midi_bank))
        .collect();
    assert_eq!(banks, [(0, 8), (0, 32)]);
    assert_eq!(reopened.score(), doc.score());
}

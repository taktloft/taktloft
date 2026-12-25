// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Imports alphaTab's per-feature test files (`tests/alphatab/`, MPL-2.0, see the README
//! there): each shows one Guitar Pro feature, in every format we read.

use std::path::{Path, PathBuf};

fn files(format: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/alphatab")
        .join(format);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == format))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no .{format} files in {}", dir.display());
    files
}

fn import_all(format: &str) -> Vec<(String, io_gp::Import)> {
    let mut failures = Vec::new();
    let mut imports = Vec::new();
    for path in files(format) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        match io_gp::import(&std::fs::read(&path).unwrap()) {
            Ok(import) => imports.push((name, import)),
            Err(err) => failures.push(format!("{name}: {err}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    imports
}

#[test]
fn every_gp7_file_imports() {
    import_all("gp");
}

#[test]
fn every_gpx_file_imports() {
    for (name, import) in import_all("gpx") {
        let score = &import.score;
        assert!(!score.tracks.is_empty(), "{name}: no tracks");
        assert!(!score.master_bars.is_empty(), "{name}: no bars");
        assert!(
            import.info.gpif_revision.starts_with('1'),
            "{name}: {:?}",
            import.info
        );
    }
}

/// The music of a score without what may differ between Guitar Pro versions (effects, layout,
/// sound, and how rests are spelled): bars, tunings, and every note with its start in the bar,
/// duration, pitch and tie.
fn fingerprint(score: &model::Score) -> Vec<String> {
    let mut lines = Vec::new();
    for bar in &score.master_bars {
        lines.push(format!(
            "bar {:?} {:?} start {} end {:?} endings {} {:?} {:?}",
            bar.time_signature,
            bar.key_signature,
            bar.repeat_start,
            bar.repeat_end,
            bar.alternate_endings,
            bar.targets,
            bar.jumps
        ));
    }
    for track in &score.tracks {
        lines.push(format!("track {:?}", track.instrument.kind));
        for staff in &track.staves {
            lines.push(format!("staff {:?} capo {}", staff.tuning, staff.capo_fret));
            for (index, bar) in staff.bars.iter().enumerate() {
                for voice in &bar.voices {
                    let mut start = timing::Rational::ZERO;
                    for beat in &voice.beats {
                        if !beat.notes.is_empty() {
                            let notes: Vec<String> = beat
                                .notes
                                .iter()
                                .map(|n| format!("{:?}{}", n.pitch, if n.tied { "~" } else { "" }))
                                .collect();
                            lines.push(format!(
                                "bar {index} voice {} at {start:?} {:?} grace {:?} {}",
                                voice.slot,
                                beat.duration,
                                beat.grace,
                                notes.join(" ")
                            ));
                        }
                        if beat.grace.is_none() {
                            start += beat.duration.length();
                        }
                    }
                }
            }
        }
    }
    lines
}

#[test]
fn every_gp5_file_imports() {
    for (name, import) in import_all("gp5") {
        assert!(!import.score.tracks.is_empty(), "{name}: no tracks");
        assert!(
            import.info.gp_version.starts_with("5."),
            "{name}: {:?}",
            import.info
        );
    }
}

/// Compares the music of every feature that exists both as `older` and as `newer` file (at
/// least `at_least` of them); `exempt` lists features whose files differ (checked by hand).
fn agree(older: &str, newer: &str, at_least: usize, exempt: &[&str]) {
    let theirs: std::collections::HashMap<String, io_gp::Import> = import_all(newer)
        .into_iter()
        .map(|(name, import)| {
            (
                name.trim_end_matches(&format!(".{newer}")).to_string(),
                import,
            )
        })
        .collect();
    let mut compared = 0;
    let mut differences = Vec::new();
    for (name, import) in import_all(older) {
        let name = name.trim_end_matches(&format!(".{older}")).to_string();
        if exempt.contains(&name.as_str()) {
            continue;
        }
        let Some(newer) = theirs.get(&name) else {
            continue;
        };
        compared += 1;
        let (a, b) = (fingerprint(&import.score), fingerprint(&newer.score));
        if a != b {
            let first = a
                .iter()
                .zip(&b)
                .position(|(x, y)| x != y)
                .unwrap_or(a.len().min(b.len()));
            differences.push(format!(
                "{name}: .{older} {:?} vs newer {:?}",
                a.get(first),
                b.get(first)
            ));
        }
    }
    assert!(
        compared >= at_least,
        "only {compared} features in both formats"
    );
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

/// alphaTab's files of a feature in Guitar Pro 6 and 7 hold the same music, so both
/// importers must agree on it.
#[test]
fn gpx_and_gp7_versions_agree() {
    // These two were written separately for each version: their GP7 files have more bars
    // (checked in the XML, 2026-11-16).
    agree("gpx", "gp", 25, &["beaming-mode", "slash"]);
}

#[test]
fn gp5_and_gp7_versions_agree() {
    // Written separately for each version: the GP5 files have 2 bars, the GP7 files 5 and 14
    // (the bar count is stored in each file's header; checked 2026-11-16).
    agree("gp5", "gp", 25, &["chords", "ottavia"]);
}

/// Guitar Pro 3 and 4 files against the Guitar Pro 5 file of the same feature (#158).
#[test]
fn gp4_and_gp5_versions_agree() {
    // The GP4 file of the harmonic types shows other types (GP4 has three artificial ones), and
    // the score info's GP5 file has a second track (checked by hand, 2026-12-23).
    agree("gp4", "gp5", 20, &["harmonic-types", "score-info"]);
}

#[test]
fn gp3_and_gp5_versions_agree() {
    // The GP5 file has a second track.
    agree("gp3", "gp5", 16, &["score-info"]);
}

fn import(file: &str) -> model::Score {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/alphatab")
        .join(file);
    io_gp::import(&std::fs::read(path).unwrap()).unwrap().score
}

/// The track's Guitar Pro sound and the pickup it gives the guitar engine (step 5 of M1).
#[test]
fn sounds_and_pickups() {
    use model::Pickup;

    // Guitar Pro 7: an overdriven Strat on the bridge pickup (setting 4 of 5).
    let score = import("gp/beaming-mode.gp");
    let i = &score.tracks[0].instrument;
    assert_eq!(i.gp_sound.soundbank, "Strat-Guitar");
    assert_eq!(i.gp_sound.name, "Overdrive");
    assert_eq!(
        i.gp_sound.category,
        "Stringed/Electric Guitars/Overdrive Guitar"
    );
    assert_eq!(i.gp_sound.pickup_setting, Some(4));
    assert_eq!(
        i.gp_sound.effects,
        [
            "E03_OverdriveScreamer",
            "A05_StackBritishVintage",
            "E30_EqGEq"
        ]
    );
    assert_eq!(i.pickup, Some(Pickup::BridgeSingleCoil));

    // The same song as Guitar Pro 7 and 6 files: a steel-string guitar (no magnetic pickup)
    // and a clean Strat on the middle pickup.
    for file in ["gp/lyrics-template.gp", "gpx/lyrics-template.gpx"] {
        let score = import(file);
        let steel = &score.tracks[0].instrument;
        assert_eq!(steel.gp_sound.soundbank, "D-Steel", "{file}");
        assert_eq!(steel.pickup, None, "{file}");
        let strat = &score.tracks[1].instrument;
        assert_eq!(strat.gp_sound.soundbank, "Strat-Guitar", "{file}");
        assert_eq!(strat.gp_sound.pickup_setting, Some(2), "{file}");
        assert_eq!(strat.pickup, Some(Pickup::MiddleSingleCoil), "{file}");
        assert!(
            strat.gp_sound.effects.iter().any(|e| e == "A01_ComboTop30"),
            "{file}"
        );
    }

    // Guitar Pro 5: the effect preset, no pickup.
    let score = import("gp5/alternate-endings-section-error.gp5");
    let sound = &score.tracks[0].instrument.gp_sound;
    assert_eq!(sound.name, "British Vintage - Screamer Overdrive");
    assert_eq!(sound.category, "Amp Tones");
    assert_eq!(sound.pickup_setting, None);
    assert_eq!(score.tracks[0].instrument.pickup, None);
}

/// Mixer start values: Guitar Pro 7's channel strip (the bar 0 automation wins over the
/// parameter), Guitar Pro 5's channel table, and files without either.
#[test]
fn mixer_start_values() {
    for file in [
        "gp/lyrics-null.gp",
        "gp/layout-configuration-multi-track-all.gp",
    ] {
        for track in &import(file).tracks {
            assert_eq!(track.instrument.gp_sound.mixer_pan, Some(0.0), "{file}");
        }
    }
    let volume = |file| {
        import(file).tracks[0]
            .instrument
            .gp_sound
            .mixer_volume
            .unwrap()
    };
    // Parameter and automation agree (0.58); the automation (0.72) beats the parameter (0.795).
    assert!((volume("gp/lyrics-null.gp") - 0.58).abs() < 1e-6);
    assert!((volume("gp/chords.gp") - 0.72).abs() < 1e-6);
    for file in [
        "gp5/slides.gp5",
        "gp5/effects.gp5",
        "gp5/layout-configuration-multi-track-all.gp5",
    ] {
        for track in &import(file).tracks {
            // A new channel: volume 13 of 16, balance 8 (the middle).
            let sound = &track.instrument.gp_sound;
            assert_eq!(
                (sound.mixer_volume, sound.mixer_pan),
                (Some(0.8125), Some(0.0))
            );
        }
    }
}

/// The beat marks of every beat of the first staff, with the notes that have a trill.
fn marks_of(score: &model::Score) -> (Vec<model::BeatMarks>, Vec<(model::NotePitch, u8)>) {
    let staff = &score.tracks[0].staves[0];
    let beats = || staff.bars.iter().flat_map(|bar| bar.beats());
    let marks = beats().map(|b| b.marks.clone()).collect();
    let trills = beats()
        .flat_map(|b| &b.notes)
        .filter_map(|n| n.effects.trill.map(|trill| (n.pitch, trill)))
        .collect();
    (marks, trills)
}

/// Three files of the same song. Guitar Pro 5 stores the repeated note value and the fret a
/// trill goes to themselves, the others a fraction and a MIDI note (#743).
#[test]
fn tremolo_picking_and_trills_are_the_same_in_every_version() {
    for file in ["gp5/effects.gp5", "gpx/effects.gpx", "gp/effects.gp"] {
        let (marks, trills) = marks_of(&import(file));
        let slashes = marks.iter().map(|m| m.tremolo_picking);
        let slashes: Vec<u8> = slashes.filter(|&s| s > 0).collect();
        assert_eq!(slashes, [3, 2, 1], "{file}");
        let note = model::NotePitch::Fretted { string: 4, fret: 2 };
        assert_eq!(trills, [(note, 2)], "{file}");
    }
}

#[test]
fn fades_whammy_and_slaps_are_imported() {
    use model::{Fade, Slap};
    let (marks, _) = marks_of(&import("gp/effects.gp"));
    assert!(marks.iter().any(|m| m.fade == Some(Fade::In)));
    assert!(marks.iter().any(|m| m.slap == Some(Slap::Slap)));
    assert!(marks.iter().any(|m| m.slap == Some(Slap::Pop)));
    let dips = marks.iter().filter(|m| m.whammy.is_some()).count();
    assert!(dips >= 2, "{dips} whammy bar beats");
    let first = marks.iter().find_map(|m| m.whammy).unwrap();
    assert_eq!(first.middle1, (50.0, -100.0));

    // Guitar Pro 5 stores tremolo picking and trills with the notes; its "tremolo" file is
    // about the whammy bar.
    let (marks, trills) = marks_of(&import("gp5/trills.gp5"));
    assert!(marks.iter().any(|m| m.tremolo_picking > 0));
    assert_eq!(trills.len(), 1);
    let (marks, _) = marks_of(&import("gp5/tremolo.gp5"));
    assert!(marks.iter().any(|m| m.whammy.is_some()));
}

/// Guitar Pro 6 keeps the whammy bar as beat properties, one per point value and offset.
/// Missing points are read as alphaTab reads them: the origin at 0 %, the destination at
/// 100 %, and the middle only when it has a value (#164).
#[test]
fn guitar_pro_6_whammy_bars_are_imported() {
    use model::Bend;
    let whammies = |file: &str| -> Vec<Bend> {
        marks_of(&import(file))
            .0
            .iter()
            .filter_map(|m| m.whammy)
            .collect()
    };
    let gp6 = whammies("gpx/tremolo.gpx");
    // The same song saved by Guitar Pro 7 has the same dives.
    assert_eq!(gp6.len(), whammies("gp/tremolo.gp").len());
    // A dip: down a whole tone halfway, back up at the end.
    assert_eq!(
        gp6[0],
        Bend {
            origin: (0.0, 0.0),
            middle1: (50.0, -100.0),
            middle2: (50.0, -100.0),
            destination: (100.0, 0.0),
        }
    );
    assert_eq!(gp6[0].points(), [(0.0, 0.0), (50.0, -100.0), (100.0, 0.0)]);
    // Middle offsets without a middle value add no point.
    assert_eq!(gp6[1].points(), [(0.0, -100.0), (100.0, 0.0)]);
    for file in ["gpx/tremolo.gpx", "gpx/effects.gpx"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/alphatab")
            .join(file);
        let info = io_gp::import(&std::fs::read(path).unwrap()).unwrap().info;
        assert!(
            !info.not_imported.keys().any(|k| k.contains("WhammyBar")),
            "{file}: {:?}",
            info.not_imported
        );
    }
}

/// The chords of the first staff and the name each chord beat shows, in order.
fn chords_of(score: &model::Score) -> (Vec<model::Chord>, Vec<String>) {
    let staff = &score.tracks[0].staves[0];
    let names = staff
        .bars
        .iter()
        .flat_map(|bar| bar.voices.iter())
        .flat_map(|voice| voice.beats.iter())
        .filter_map(|beat| beat.chord)
        .map(|id| {
            let chord = staff.chords.iter().find(|c| c.id == id).unwrap();
            format!("{} {:?}", chord.name, chord.diagram.frets)
        })
        .collect();
    (staff.chords.clone(), names)
}

/// Chord diagrams: the Guitar Pro 5 file stores one per beat, the newer ones a collection of
/// the staff; all three files hold the same eight chords, the open C written first.
#[test]
fn chord_diagrams_are_imported_from_every_format() {
    let (gp7, gp7_beats) = chords_of(&import("gp/chords.gp"));
    let (gp5, gp5_beats) = chords_of(&import("gp5/chords.gp5"));
    let (gpx, gpx_beats) = chords_of(&import("gpx/chords.gpx"));
    assert_eq!(gp7.len(), 8);
    assert_eq!(gp7_beats.len(), 8);
    assert_eq!(gp7_beats, gp5_beats);
    assert_eq!(gp7_beats, gpx_beats);
    let strip = |chords: &[model::Chord]| -> Vec<_> {
        chords
            .iter()
            .map(|c| (c.name.clone(), c.diagram.clone(), c.show_diagram))
            .collect()
    };
    assert_eq!(strip(&gp7), strip(&gp5));
    assert_eq!(strip(&gp7), strip(&gpx));

    // Open C: x32010, the A string pressed at the third fret, with its fingering.
    let c = &gp7[0];
    assert_eq!(c.name, "C");
    assert!(c.show_diagram);
    assert_eq!(
        c.diagram.frets,
        [None, Some(3), Some(2), Some(0), Some(1), Some(0)]
    );
    assert_eq!(c.diagram.first_fret, 1);
    assert_eq!(c.diagram.fingers[1], Some(model::Finger::Ring));
    // The barre shape of C at the third fret, and D at the fifth with its window moved up.
    assert_eq!(gp7[2].diagram.barres, [3]);
    assert_eq!(gp7[6].diagram.first_fret, 5);
    assert_eq!(
        gp7[6].diagram.frets,
        [None, Some(5), Some(7), Some(7), Some(7), Some(5)]
    );
}

/// A chord that has a name but no diagram only shows its name.
#[test]
fn chord_without_a_diagram_is_a_name() {
    let score = import("gp/chord-no-diagram.gp");
    let (chords, beats) = chords_of(&score);
    assert_eq!(chords.len(), 1);
    assert_eq!(chords[0].name, "C");
    assert!(!chords[0].show_diagram);
    assert!(!chords[0].diagram.has_shape());
    assert_eq!(beats.len(), 1);
}

/// The lyrics of the first track: per beat, its non-empty lines as `line:syllable`; rests and
/// beats without lyrics are left out.
fn lyrics_of(score: &model::Score) -> Vec<String> {
    score.tracks[0].staves[0]
        .bars
        .iter()
        .flat_map(|bar| bar.voices.iter())
        .flat_map(|voice| voice.beats.iter())
        .filter(|beat| !beat.lyrics.is_empty())
        .map(|beat| {
            beat.lyrics
                .iter()
                .enumerate()
                .filter(|(_, text)| !text.is_empty())
                .map(|(line, text)| format!("{line}:{text}"))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

/// Lyrics in a Guitar Pro 5 file (a track's lines, spread over its beats), in a Guitar Pro 7
/// file whose beats carry them, and the files with empty or templated lyrics.
#[test]
fn lyrics_are_imported_from_every_format() {
    let gp7 = lyrics_of(&import("gp/beat-lyrics.gp"));
    assert_eq!(&gp7[..4], ["0:This", "0:is", "0:a", "0:test file"]);
    for file in [
        "gp/lyrics-null.gp",
        "gp/lyrics-template.gp",
        "gpx/lyrics-template.gpx",
    ] {
        assert!(lyrics_of(&import(file)).is_empty(), "{file}");
    }
}

/// Replaces the lyrics block of a Guitar Pro 5 file: the song's texts, the notice lines, then
/// the track number and five lines of start bar and text.
fn with_gp5_lyrics(file: &str, track: i32, lines: &[(i32, &str)]) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/alphatab")
        .join(file);
    let bytes = std::fs::read(path).unwrap();
    let int = |at: usize| i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    // The nine texts (a 4-byte size, a length byte, the text), then the notice lines.
    let mut at = 31;
    for _ in 0..9 {
        at += 5 + usize::from(bytes[at + 4]);
    }
    let notices = int(at);
    at += 4;
    for _ in 0..notices {
        at += 5 + usize::from(bytes[at + 4]);
    }
    let mut end = at + 4;
    for _ in 0..5 {
        end += 4;
        end += 4 + int(end);
    }
    let mut out = bytes[..at].to_vec();
    out.extend(track.to_le_bytes());
    for line in 0..5 {
        let (bar, text) = lines.get(line).copied().unwrap_or((1, ""));
        out.extend(bar.to_le_bytes());
        out.extend((text.len() as i32).to_le_bytes());
        out.extend(text.as_bytes());
    }
    out.extend(&bytes[end..]);
    out
}

/// Guitar Pro 5 keeps the lyrics of one track as five lines, each with its first bar.
#[test]
fn gp5_lyrics_are_spread_over_the_beats_of_the_track() {
    let file = with_gp5_lyrics("gp5/slides.gp5", 1, &[(1, "Hel-lo wor-ld"), (2, "x y z")]);
    let score = io_gp::import(&file).unwrap().score;
    let lyrics = lyrics_of(&score);
    assert!(lyrics.len() >= 4, "{lyrics:?}");
    assert_eq!(&lyrics[..4], ["0:Hel-", "0:lo", "0:wor-", "0:ld"]);
    // The second line starts at the second bar.
    let staff = &score.tracks[0].staves[0];
    let second_bar: Vec<_> = staff.bars[1]
        .voices
        .iter()
        .flat_map(|voice| voice.beats.iter())
        .filter(|beat| beat.lyrics.len() > 1)
        .map(|beat| beat.lyrics[1].as_str())
        .collect();
    assert_eq!(second_bar, ["x", "y", "z"]);

    // A track that doesn't exist is a warning, no crash.
    let file = with_gp5_lyrics("gp5/slides.gp5", 9, &[(1, "a b")]);
    let import = io_gp::import(&file).unwrap();
    assert!(lyrics_of(&import.score).is_empty());
    assert_eq!(import.info.warnings.len(), 1);
}

#[test]
fn a_mix_table_change_that_changes_nothing_makes_no_lane() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/alphatab/gp5/wah-wah.gp5");
    let score = io_gp::import(&std::fs::read(path).unwrap()).unwrap().score;
    // The file sets the volume again, to the value the channel has.
    assert!(score.automation.is_empty());
}

/// The tempo texts of a song: (bar, beats per minute, text).
fn tempo_texts(score: &model::Score) -> Vec<(usize, f64, String)> {
    score
        .tempo_changes
        .iter()
        .map(|c| (c.bar, c.beats_per_minute, c.text.clone()))
        .collect()
}

#[test]
fn tempo_texts_are_imported_from_every_format() {
    for file in [
        "gp/score-info.gp",
        "gpx/score-info.gpx",
        "gp5/score-info.gp5",
    ] {
        assert_eq!(
            tempo_texts(&import(file)),
            [(0, 120.0, "Moderate".to_string())],
            "{file}"
        );
    }
    // A mix table change (GP5) or tempo automation without text has none.
    for file in ["gp/effects.gp", "gpx/effects.gpx", "gp5/effects.gp5"] {
        assert_eq!(
            tempo_texts(&import(file)),
            [
                (0, 120.0, "Moderate".to_string()),
                (21, 120.0, String::new())
            ],
            "{file}"
        );
    }
    assert_eq!(
        tempo_texts(&import("gp/anacrusis.gp")),
        [(0, 120.0, String::new())]
    );
}

/// `notes.gp` with its `PartConfiguration` replaced by one that gives the track `flags`.
fn with_part_configuration(flags: u8) -> Vec<u8> {
    use std::io::{Read, Write};
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/alphatab/gp/notes.gp");
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry.name().unwrap().to_string();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name == "Content/PartConfiguration" {
            // One view of all tracks and one of the only track, then the active view.
            data = Vec::new();
            for _ in 0..2 {
                data.push(0);
                data.extend_from_slice(&1u32.to_be_bytes());
                data.push(flags);
            }
            data.splice(0..0, 2u32.to_be_bytes());
            data.extend_from_slice(&0u32.to_be_bytes());
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// Which notation each track shows (issue #141): from `PartConfiguration` in GP6–8 files,
/// from the track's staff flags in GP5.
#[test]
fn the_notation_of_each_track_is_imported() {
    use model::Notation;
    let notations = |score: &model::Score| -> Vec<Notation> {
        score.tracks.iter().map(|t| t.notation).collect()
    };
    // alphaTab's GP5 file with one track of each.
    assert_eq!(
        notations(&import("gp5/staves.gp5")),
        [
            Notation::default(),
            Notation::STANDARD_ONLY,
            Notation::TAB_ONLY
        ]
    );
    for (flags, notation) in [
        (2, Notation::TAB_ONLY),
        (1, Notation::STANDARD_ONLY),
        (3, Notation::default()),
    ] {
        let score = io_gp::import(&with_part_configuration(flags))
            .unwrap()
            .score;
        assert_eq!(notations(&score), [notation], "flags {flags}");
    }
    // Slash notation is not drawn yet (N9): it is reported, and the others stay.
    for file in ["gp/slash.gp", "gpx/slash.gpx"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/alphatab")
            .join(file);
        let import = io_gp::import(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(
            import
                .info
                .not_imported
                .get("PartConfiguration/slash notation"),
            Some(&1),
            "{file}"
        );
        assert_eq!(
            import.score.tracks[0].notation,
            Notation::default(),
            "{file}"
        );
    }
}

/// A pickup bar (#399) is as long as its beats, and what follows starts right after it.
#[test]
fn a_pickup_bar_is_imported() {
    let score = import("gp/anacrusis.gp");
    assert!(score.is_pickup(0));
    let time = score.master_bars[0].time_signature;
    assert_eq!((time.numerator, time.denominator), (4, 4));
    let length = score.bar_length(0);
    assert!(length < time.bar_length());
    assert_eq!(score.master_bar_starts()[1], length);
    assert!(score.master_bars.iter().skip(1).all(|b| !b.pickup));
    // Other files have none.
    assert!(!import("gp/notes.gp").is_pickup(0));
}

/// Fermatas (#175) are on the bar, at a place that the file gives in quarter notes.
#[test]
fn fermatas_are_imported() {
    use model::FermataKind::{Long, Medium, Short};
    let score = import("gp/fermata.gp");
    let sixteenths = |bar: usize| -> Vec<_> {
        let fermatas = score.master_bars[bar].fermatas.iter();
        fermatas
            .map(|f| {
                let place = f.offset * timing::Rational::integer(16);
                assert_eq!(place.den(), 1);
                (place.num(), f.kind, f.gp_length.unwrap())
            })
            .collect()
    };
    let same = |kind, lengths: [u8; 5]| -> Vec<_> {
        let places = [0, 2, 4, 8, 12].into_iter().zip(lengths);
        places.map(|(at, length)| (at, kind, length)).collect()
    };
    assert_eq!(sixteenths(0), same(Short, [0, 0, 26, 50, 100]));
    assert_eq!(sixteenths(1), same(Medium, [0, 50, 26, 50, 100]));
    assert_eq!(sixteenths(2), same(Long, [100, 100, 50, 21, 0]));
}

/// Simile signs (#179) in every format that has them.
#[test]
fn simile_signs_are_imported() {
    use model::Simile::{DoubleFirst, DoubleSecond, Single};
    let score = import("gp/simile-mark.gp");
    let staff = &score.tracks[0].staves[0];
    let bars = 0..score.master_bars.len();
    let signs: Vec<_> = bars
        .filter_map(|b| Some((b, score.simile(staff, b)?)))
        .collect();
    let double = |bar| [(bar, DoubleFirst), (bar + 1, DoubleSecond)];
    let single = |bar| [(bar, Single)].into_iter();
    let expected = single(1).chain(double(4)).chain(single(7)).chain(double(8));
    let expected: Vec<_> = expected.chain(single(11)).chain(double(15)).collect();
    assert_eq!(signs, expected);
}

/// Octave signs over beats (#178), and clefs with one (#177).
#[test]
fn octave_signs_are_read() {
    use model::OctaveSign::{self, Down8, Down15, Up8, Up15};

    let signs = |score: &model::Score| -> Vec<(Option<OctaveSign>, Vec<Option<OctaveSign>>)> {
        let bars = score.tracks[0].staves[0].bars.iter();
        let beats = |bar: &model::Bar| bar.beats().map(|beat| beat.marks.octave).collect();
        bars.map(|bar| (bar.clef_octave, beats(bar))).collect()
    };
    let all = vec![Some(Up8), Some(Down8), Some(Up15), Some(Down15)];
    let old = signs(&import("gp5/ottavia.gp5"));
    assert_eq!(old[0], (None, all.clone()));
    let new = signs(&import("gp/ottavia.gp"));
    for (bar, sign) in new.iter().zip(&all) {
        assert_eq!(*bar, (*sign, vec![None; 4]));
    }
    assert_eq!(new[4], (None, all));
    assert_eq!(new[5], (None, vec![Some(Up8); 4]));
    assert_eq!(new[6], (None, vec![None, Some(Up8), None, Some(Up8)]));
}

/// In a GP5 file the grace notes of a beat are written under its sign. No test file has both, so
/// this sets the sign's bit in one with grace notes: at the one place where it is a beat's flag.
#[test]
fn a_gp5_grace_note_is_under_the_sign_of_its_beat() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/alphatab/gp5/grace.gp5");
    let bytes = std::fs::read(path).unwrap();
    let under = Some(model::OctaveSign::Up8);
    let mut found = 0;
    for at in 0..bytes.len() {
        let mut changed = bytes.clone();
        changed[at] |= 0x10;
        let Ok(import) = io_gp::import(&changed) else {
            continue;
        };
        let staves = import.score.tracks.iter().flat_map(|t| &t.staves);
        let beats: Vec<_> = staves
            .flat_map(|s| &s.bars)
            .flat_map(|b| b.beats())
            .collect();
        for pair in beats.windows(2) {
            if pair[0].grace.is_some() && pair[1].marks.octave == under {
                assert_eq!(pair[0].marks.octave, under, "byte {at}");
                found += 1;
            }
        }
    }
    assert!(found > 0);
}

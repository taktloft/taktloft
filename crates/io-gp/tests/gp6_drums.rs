// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Guitar Pro 6's drums (#163): MuseScore's test file, which has every percussion instrument,
//! and notes of a small score written here.

use model::{InstrumentKind, NotePitch, Score, Track};

/// The names of the pieces a track plays, in order.
fn played(track: &Track) -> Vec<&str> {
    let kit = &track.instrument.drum_pieces;
    let voices = track.staves[0].bars.iter().flat_map(|bar| &bar.voices);
    let notes = voices.flat_map(|v| &v.beats).flat_map(|beat| &beat.notes);
    notes
        .map(|note| match note.pitch {
            NotePitch::Drum { piece } => kit[usize::from(piece)].name.as_str(),
            other => panic!("{other:?} on a drum track"),
        })
        .collect()
}

#[test]
fn a_file_with_every_percussion_instrument() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/musescore/all-percussion.gpx"
    );
    let import = io_gp::import(&std::fs::read(path).unwrap()).unwrap();
    assert!(import.info.warnings.is_empty(), "{:?}", import.info);
    let tracks = &import.score.tracks;
    assert_eq!(tracks.len(), 21);
    assert!(
        tracks
            .iter()
            .all(|t| t.instrument.kind == InstrumentKind::Drums)
    );
    let of = |name: &str| played(tracks.iter().find(|t| t.name == name).unwrap());
    assert_eq!(
        of("Drumkit"),
        [
            "Snare (side stick)",
            "Snare (side stick)",
            "Kick (hit)",
            "Kick (hit)",
            "Snare (side stick)",
            "Snare (hit)",
            "Snare (hit)",
            "Very Low Tom (hit)",
            "Hi-Hat (closed)",
            "Low Tom (hit)",
            "Pedal Hi-Hat (hit)",
            "Mid Tom (hit)",
            "Hi-Hat (open)",
            "High Tom (hit)",
            "High Floor Tom (hit)",
            "Crash medium (hit)",
            "High Floor Tom (hit)",
            "Ride (middle)",
            "China (hit)",
            "Ride (bell)",
            "Splash (hit)",
            "Cowbell low (hit)",
            "Crash high (hit)",
            "Ride (edge)",
        ]
    );
    assert_eq!(of("Triangle"), ["Triangle (mute)", "Triangle (hit)"]);
    assert_eq!(of("Claves"), ["Claves (hit)"]);
    assert_eq!(of("Jingle Bell"), ["Jingle Bell (hit)"]);
    assert_eq!(of("Guiro"), ["Guiro (hit)", "Guiro (scrap-return)"]);
    assert_eq!(of("Agogo"), ["Agogo high (hit)", "Agogo low (hit)"]);
}

fn score(track: &str, note: &str) -> (Score, io_gp::FileInfo) {
    let gpif = format!(
        r#"<GPIF><MasterTrack><Tracks>0</Tracks></MasterTrack>
<Tracks><Track id="0"><Name>Kit</Name>{track}</Track></Tracks>
<MasterBars><MasterBar><Time>4/4</Time><Bars>0</Bars></MasterBar></MasterBars>
<Bars><Bar id="0"><Voices>0 -1 -1 -1</Voices></Bar></Bars>
<Voices><Voice id="0"><Beats>0</Beats></Voice></Voices>
<Beats><Beat id="0"><Rhythm ref="0"/><Notes>0</Notes></Beat></Beats>
<Notes><Note id="0">{note}</Note></Notes>
<Rhythms><Rhythm id="0"><NoteValue>Quarter</NoteValue></Rhythm></Rhythms></GPIF>"#
    );
    let import = io_gp::import_gpif(&gpif).unwrap();
    (import.score, import.info)
}

const GP6_KIT: &str = r#"<Instrument ref="drmkt"/><GeneralMidi table="Percussion"/>"#;

fn gp6_note(element: u8, variation: u8) -> String {
    format!(
        r#"<Properties><Property name="Element"><Element>{element}</Element></Property>
<Property name="Variation"><Variation>{variation}</Variation></Property></Properties>"#
    )
}

#[test]
fn elements_and_variations_are_pieces() {
    let (rim_shot, info) = score(GP6_KIT, &gp6_note(1, 1));
    assert_eq!(played(&rim_shot.tracks[0]), ["Snare (rim shot)"]);
    assert!(info.warnings.is_empty() && info.not_imported.is_empty());

    let (unknown, info) = score(GP6_KIT, &gp6_note(40, 0));
    assert_eq!(played(&unknown.tracks[0]), ["Other"]);
    assert_eq!(
        info.warnings.into_iter().collect::<Vec<_>>(),
        [(
            "drum note with an unknown sound (put on the piece \"Other\")".to_string(),
            1
        )]
    );
}

/// Guitar Pro 7 writes articulation -1 for a drum it doesn't know: the note is left out, not
/// the whole file.
#[test]
fn a_drum_without_an_articulation_is_left_out() {
    let kit = r#"<InstrumentSet><Type>drumKit</Type><Elements><Element><Articulations>
<Articulation><Name>Hit</Name><StaffLine>3</StaffLine><OutputMidiNumber>38</OutputMidiNumber></Articulation>
</Articulations></Element></Elements></InstrumentSet>"#;
    let note = |n: i32| format!("<InstrumentArticulation>{n}</InstrumentArticulation>");
    let (hit, info) = score(kit, &note(0));
    assert_eq!(played(&hit.tracks[0]), ["Hit"]);
    assert!(info.warnings.is_empty());
    let (none, info) = score(kit, &note(-1));
    assert!(played(&none.tracks[0]).is_empty());
    let dropped = "drum note without a drum piece (dropped)";
    assert_eq!(info.warnings[dropped], 1);

    // Only Guitar Pro 6's percussion gets a kit of ours.
    let bare = "<InstrumentSet><Type>drumKit</Type></InstrumentSet>";
    let (bare, _) = score(bare, &note(0));
    assert!(bare.tracks[0].instrument.drum_pieces.is_empty());
}

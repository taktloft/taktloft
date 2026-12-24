// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the example song (`song.rs`) doesn't have, on small songs written here.

use std::io::{Cursor, Write};

use io_tuxguitar::{Error, Import, import, is_tuxguitar};
use model::{Clef, Dynamic, Grace, ImportIssue, NotePitch, NoteValue, TripletFeel, slide};

fn file(version: Option<&str>, content: &str) -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    if let Some(version) = version {
        archive.start_file("version.txt", options).unwrap();
        archive.write_all(version.as_bytes()).unwrap();
    }
    archive.start_file("content.xml", options).unwrap();
    archive.write_all(content.as_bytes()).unwrap();
    archive.finish().unwrap().into_inner()
}

fn song(content: &str) -> Import {
    let content = format!("<TuxGuitarFile><TGSong>{content}</TGSong></TuxGuitarFile>");
    import(&file(Some("TuxGuitar_file_format 2.0"), &content)).unwrap()
}

const STRINGS: &str = "<TGString>64</TGString><TGString>59</TGString>";

/// A track with one bar of these beats.
fn beats(beats: &str) -> Import {
    song(&format!(
        "<TGMeasureHeader/><TGTrack>{STRINGS}<TGMeasure>{beats}</TGMeasure></TGTrack>"
    ))
}

fn beat(start: i64, duration: &str, notes: &str) -> String {
    format!(
        "<TGBeat><preciseStart>{start}</preciseStart><voice><duration {duration}/>{notes}</voice></TGBeat>"
    )
}

const QUARTER: i64 = 2_882_880;
const NOTE: &str = r#"<note value="3" string="1"/>"#;

fn issues(import: &Import) -> Vec<(ImportIssue, usize)> {
    import.report.iter().collect()
}

fn durations(import: &Import) -> Vec<(NoteValue, u8, usize)> {
    let bar = &import.score.tracks[0].staves[0].bars[0];
    let beats = &bar.voices[0].beats;
    beats
        .iter()
        .map(|b| (b.duration.value, b.duration.dots, b.notes.len()))
        .collect()
}

#[test]
fn versions() {
    let content = "<TuxGuitarFile><TGSong/></TuxGuitarFile>";
    let open = |version| import(&file(version, content));
    assert!(open(Some("TuxGuitar_file_format 2.0")).is_ok());
    // A newer minor version only adds to the format.
    assert!(open(Some("TuxGuitar_file_format 2.1")).is_ok());
    let newer = file(Some("TuxGuitar_file_format 3.0"), content);
    assert!(is_tuxguitar(&newer));
    assert!(matches!(import(&newer), Err(Error::Version(v)) if v == "3.0"));
    assert!(matches!(open(None), Err(Error::NotTuxGuitar)));
    assert!(matches!(open(Some("Other 2.0")), Err(Error::NotTuxGuitar)));
    assert!(matches!(import(b""), Err(Error::NotTuxGuitar)));
    let no_song = file(Some("TuxGuitar_file_format 2.0"), "<TuxGuitarFile/>");
    assert!(matches!(import(&no_song), Err(Error::Damaged(_))));
}

#[test]
fn gaps_are_rests() {
    let late = beat(QUARTER * 5 / 2, r#"value="8""#, NOTE);
    let import = beats(&(late + &beat(QUARTER * 4, r#"value="4" dotted="dotted""#, NOTE)));
    assert_eq!(
        durations(&import),
        [
            (NoteValue::Quarter, 1, 0),
            (NoteValue::Eighth, 0, 1),
            (NoteValue::Quarter, 0, 0),
            (NoteValue::Quarter, 1, 1),
        ]
    );
    assert!(import.report.is_empty());
    // A gap of a triplet eighth.
    let import = beats(&beat(QUARTER * 4 / 3, r#"value="4""#, NOTE));
    assert_eq!(durations(&import)[0], (NoteValue::Eighth, 0, 0));
    // Beats that overlap follow each other.
    let first = beat(QUARTER, r#"value="2""#, NOTE);
    let import = beats(&(first + &beat(QUARTER * 2, r#"value="4""#, NOTE)));
    assert_eq!(durations(&import).len(), 2);
    assert_eq!(issues(&import), [(ImportIssue::Rhythm, 1)]);
}

#[test]
fn durations_nobody_knows() {
    let odd = r#"<TGBeat><voice><duration value="3"><divisionType enters="3" times="2"/></duration><note value="3" string="1"/></voice></TGBeat>
<TGBeat><voice><duration value="16" dotted="doubleDotted"><divisionType enters="4" times="3"/></duration><note value="3" string="1"/></voice></TGBeat>"#;
    let import = beats(odd);
    assert_eq!(
        durations(&import),
        [(NoteValue::Quarter, 0, 1), (NoteValue::Sixteenth, 2, 1)]
    );
    assert_eq!(issues(&import), [(ImportIssue::Rhythm, 2)]);
}

#[test]
fn notes_without_a_place_are_left_out() {
    let notes = r#"<note value="3" string="3"/><note value="3" string="0"/><note value="-1" string="1"/><note value="5" string="2"/>"#;
    let import = beats(&beat(QUARTER, r#"value="4""#, notes));
    let bar = &import.score.tracks[0].staves[0].bars[0];
    let pitches: Vec<_> = bar.voices[0].beats[0]
        .notes
        .iter()
        .map(|n| n.pitch)
        .collect();
    assert_eq!(pitches, [NotePitch::Fretted { string: 0, fret: 5 }]);
    assert_eq!(issues(&import), [(ImportIssue::Notes, 3)]);
}

#[test]
fn notes_with_a_dynamic_of_their_own() {
    let notes = r#"<note value="0" string="1" velocity="15"/><note value="0" string="2" velocity="127"/><note value="1" string="2"/>"#;
    let import = beats(&beat(QUARTER, r#"value="4""#, notes));
    let beat = &import.score.tracks[0].staves[0].bars[0].voices[0].beats[0];
    assert_eq!(beat.dynamic, Dynamic::PPP);
    let own: Vec<_> = beat.notes.iter().map(|n| n.effects.dynamic).collect();
    // The last one keeps the velocity of the one before.
    assert_eq!(own, [None, Some(Dynamic::FFF), Some(Dynamic::FFF)]);
}

#[test]
fn grace_notes() {
    let grace = |attributes: &str| {
        let note = format!(r#"<note value="3" string="1"><grace fret="1" {attributes}/></note>"#);
        beats(&beat(QUARTER, r#"value="4""#, &note))
    };
    let import = grace(r#"duration="16" transition="slide" onBeat="true" dead="true""#);
    let beat = &import.score.tracks[0].staves[0].bars[0].voices[0].beats[0];
    assert_eq!(beat.grace, Some(Grace::OnBeat));
    assert_eq!(beat.duration.value, NoteValue::Sixteenth);
    let effects = &beat.notes[0].effects;
    assert!(effects.dead && !effects.hammer_pull);
    assert_eq!(effects.slide_flags, slide::LEGATO);
    let import = grace(r#"duration="64" transition="bend""#);
    assert_eq!(issues(&import), [(ImportIssue::GraceBends, 1)]);
}

#[test]
fn harmonics() {
    let harmonic = |kind: &str, data: u8| {
        let note =
            format!(r#"<note value="7" string="1"><harmonic type="{kind}" data="{data}"/></note>"#);
        let import = beats(&beat(QUARTER, r#"value="4""#, &note));
        let beat = &import.score.tracks[0].staves[0].bars[0].voices[0].beats[0];
        let harmonic = beat.notes[0].effects.harmonic.clone();
        harmonic.map(|h| (h.kind, h.fret))
    };
    let is = |kind: &str, fret: f32| Some((kind.to_string(), fret));
    assert_eq!(harmonic("N.H", 0), is("Natural", 7.0));
    assert_eq!(harmonic("A.H", 2), is("Artificial", 5.0));
    assert_eq!(harmonic("T.H", 0), is("Tap", 12.0));
    assert_eq!(harmonic("P.H", 3), is("Pinch", 7.0));
    assert_eq!(harmonic("S.H", 9), is("Semi", 12.0));
    assert_eq!(harmonic("X", 0), None);
}

/// What a bar doesn't say stays as it was; repeats, endings and the triplet feel don't.
#[test]
fn bars_say_what_changes() {
    let import = song(&format!(
        r#"<TGMeasureHeader><timeSignature numerator="6" denominator="8"/><tempo base="4" dotted="true">60</tempo><repeatOpen/><tripletFeel>sixteenth</tripletFeel></TGMeasureHeader>
<TGMeasureHeader><repeatClose>3</repeatClose><repeatAlternative><alternative>1</alternative><alternative>3</alternative><alternative>9</alternative></repeatAlternative></TGMeasureHeader>
<TGMeasureHeader><timeSignature numerator="4" denominator="5"/></TGMeasureHeader>
<TGTrack>{STRINGS}<TGMeasure><clef>tenor</clef><keySignature>9</keySignature></TGMeasure><TGMeasure/></TGTrack>
<TGTrack>{STRINGS}<TGMeasure><clef>alto</clef></TGMeasure><TGMeasure><keySignature>9</keySignature></TGMeasure></TGTrack>"#
    ));
    let score = &import.score;
    let bars: Vec<_> = score
        .master_bars
        .iter()
        .map(|b| {
            (
                b.time_signature.to_string(),
                b.key_signature.accidentals,
                b.repeat_start,
                b.repeat_end,
                b.alternate_endings,
                b.triplet_feel,
            )
        })
        .collect();
    let feel = TripletFeel::Triplet16th;
    let none = TripletFeel::None;
    assert_eq!(
        bars,
        [
            ("6/8".to_string(), -2, true, None, 0, feel),
            ("6/8".to_string(), -2, false, Some(4), 0b101, none),
            // A fifth isn't a note value.
            ("4/4".to_string(), 0, false, None, 0, none),
        ]
    );
    let tempo = &score.tempo_changes;
    assert_eq!(tempo.len(), 1);
    assert_eq!(tempo[0].quarters_per_minute, 90.0);
    assert_eq!(tempo[0].beat_unit, timing::Rational::new(3, 8));
    let clefs = |track: usize| {
        let bars = &score.tracks[track].staves[0].bars;
        bars.iter().map(|b| b.clef).collect::<Vec<_>>()
    };
    // The third bar isn't in the file for these tracks.
    assert_eq!(clefs(0), [Clef::Tenor, Clef::Tenor, Clef::Treble]);
    assert_eq!(clefs(1), [Clef::Alto, Clef::Alto, Clef::Treble]);
    assert_eq!(
        issues(&import),
        [(ImportIssue::TrackKeys, 1), (ImportIssue::Rhythm, 1)]
    );
}

/// A track that sounds higher has a capo; one that sounds lower is tuned down.
#[test]
fn transposed_tracks() {
    let track = |offset: i32| {
        let import = song(&format!(
            "<TGMeasureHeader/><TGTrack><offset>{offset}</offset>{STRINGS}</TGTrack>"
        ));
        let staff = &import.score.tracks[0].staves[0];
        (staff.capo_fret, staff.tuning.clone())
    };
    assert_eq!(track(2), (2, vec![59, 64]));
    assert_eq!(track(-2), (0, vec![57, 62]));
}

#[test]
fn unknown_drums() {
    let import = song(
        r#"<TGChannel><id>7</id><bank>128</bank></TGChannel><TGMeasureHeader/>
<TGTrack><channelId>7</channelId><offset>-3</offset><TGString>0</TGString><TGString>10</TGString><TGMeasure>
<TGBeat><voice><duration value="4"/><note value="28" string="2"/><note value="100" string="1"/></voice></TGBeat>
</TGMeasure></TGTrack>"#,
    );
    let track = &import.score.tracks[0];
    let kit = &track.instrument.drum_pieces;
    let notes = &track.staves[0].bars[0].voices[0].beats[0].notes;
    let names: Vec<_> = notes
        .iter()
        .map(|n| match n.pitch {
            NotePitch::Drum { piece } => &*kit[usize::from(piece)].name,
            other => panic!("{other:?}"),
        })
        .collect();
    // The string's own number counts: 10 + 28 is the snare.
    assert_eq!(names, ["Snare (hit)", "Other"]);
    assert_eq!(track.staves[0].capo_fret, 0);
    assert_eq!(issues(&import), [(ImportIssue::DrumSounds, 1)]);
}

/// A small file whose elements would fill gigabytes of memory (#757): they are only counted up
/// to a limit.
#[test]
fn millions_of_empty_elements_are_refused() {
    let song = "<TuxGuitarFile><TGSong><TGMeasureHeader/></TGSong>";
    let many = |count: usize| {
        let content = format!("{song}{}</TuxGuitarFile>", "<b/>".repeat(count));
        import(&file(Some("TuxGuitar_file_format 2.0"), &content))
    };
    assert!(many(1_000).is_ok());
    assert!(matches!(many(4_100_000), Err(Error::Damaged(why)) if why.contains("limit")));
}

#[test]
fn mute_solo_and_effects_of_a_channel() {
    let track = |channel: u8, state: &str| {
        format!("<TGTrack><channelId>{channel}</channelId>{state}{STRINGS}<TGMeasure/></TGTrack>")
    };
    let channel = |id: u8, effects: &str| {
        format!(
            "<TGChannel><id>{id}</id><volume>127</volume><balance>1</balance>{effects}</TGChannel>"
        )
    };
    let none = "<chorus>0</chorus><reverb>0</reverb><phaser>0</phaser><tremolo>0</tremolo>";
    let import = song(&format!(
        "{}{}{}<TGMeasureHeader/>{}{}{}{}",
        channel(1, none),
        channel(2, "<reverb>40</reverb>"),
        channel(3, "<tremolo>1</tremolo>"),
        track(1, "<soloMute>mute</soloMute>"),
        track(2, ""),
        track(3, "<soloMute>solo</soloMute>"),
        track(1, ""),
    ));
    let score = &import.score;
    let mix = |k: usize| score.mixer.channel(Some(score.tracks[k].id));
    let (muted, solo) = (mix(0).unwrap(), mix(2).unwrap());
    assert_eq!((muted.mute, muted.solo), (true, false));
    assert_eq!((solo.mute, solo.solo), (false, true));
    // Volume and pan stay those of the file.
    assert_eq!(muted.volume_db, model::db_from_gp_fader(1.0));
    assert_eq!(muted.pan, -1.0);
    assert!(mix(1).is_none() && mix(3).is_none());
    // Two tracks, one message.
    assert_eq!(issues(&import), [(ImportIssue::TrackEffects, 2)]);
}

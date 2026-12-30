// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Import tests on a small hand-written GPIF score.
//!
//! The fixture is made up for these tests (no real song). It has three tracks listed in a
//! different order than they appear in the file: a guitar, a piano with two staves and a drum
//! kit. Beats and notes are shared the way Guitar Pro shares them.

use std::collections::HashSet;
use std::io::{Cursor, Write};

use io_gp::{Error, import, import_gpif};
use model::{
    Clef, DirectionJump, DirectionTarget, Grace, Hairpin, Id, InstrumentKind, NotePitch, Score,
    Stroke, StrokeDirection, StrokeKind, TripletFeel,
};
use timing::Rational;

const FIXTURE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<GPIF>
<GPVersion>8.0.0</GPVersion>
<GPRevision required="12024" recommended="13000">13001</GPRevision>
<Score>
<Title><![CDATA[Test Song]]></Title>
<Artist><![CDATA[]]></Artist>
<FirstPageHeader><![CDATA[<html>%TITLE%</html>]]></FirstPageHeader>
</Score>
<MasterTrack>
<Tracks>2 9 5</Tracks>
<Automations>
<Automation><Type>Tempo</Type><Linear>false</Linear><Bar>0</Bar><Position>0</Position><Visible>true</Visible><Value>120 2</Value></Automation>
<Automation><Type>Tempo</Type><Linear>true</Linear><Bar>2</Bar><Position>0.5</Position><Visible>true</Visible><Text><![CDATA[Half time feel]]></Text><Value>80 3</Value></Automation>
</Automations>
</MasterTrack>
<Tracks>
<Track id="5">
<Name><![CDATA[Drums]]></Name>
<InstrumentSet>
<Name>Drum Kit</Name>
<Type>drumKit</Type>
<Elements>
<Element><Name>Snare</Name><Type>snare</Type><Articulations>
<Articulation><Name>Snare (hit)</Name><StaffLine>3</StaffLine><OutputMidiNumber>38</OutputMidiNumber></Articulation>
<Articulation><Name>Snare (side stick)</Name><StaffLine>3</StaffLine><OutputMidiNumber>37</OutputMidiNumber></Articulation>
</Articulations></Element>
<Element><Name>Kick</Name><Type>kick</Type><Articulations>
<Articulation><Name>Kick (hit)</Name><StaffLine>8</StaffLine><OutputMidiNumber>36</OutputMidiNumber></Articulation>
</Articulations></Element>
</Elements>
</InstrumentSet>
<Staves><Staff><Properties>
<Property name="Tuning"><Pitches>0 0 0 0 0 0</Pitches><Flat /></Property>
</Properties></Staff></Staves>
</Track>
<Track id="2">
<Name><![CDATA[Guitar]]></Name>
<Color>255 0 0</Color>
<InstrumentSet><Type>electricGuitar</Type></InstrumentSet>
<Sounds><Sound><MIDI><LSB>0</LSB><MSB>0</MSB><Program>29</Program></MIDI></Sound></Sounds>
<Staves><Staff><Properties>
<Property name="Tuning"><Pitches>40 45 50 55 59 64</Pitches></Property>
<Property name="CapoFret"><Fret>2</Fret></Property>
<Name>Standard</Name>
</Properties></Staff></Staves>
</Track>
<Track id="9">
<Name><![CDATA[Piano]]></Name>
<InstrumentSet><Type>grandPiano</Type></InstrumentSet>
<Staves><Staff /><Staff /></Staves>
</Track>
</Tracks>
<MasterBars>
<MasterBar>
<Key><AccidentalCount>-2</AccidentalCount><Mode>Minor</Mode></Key>
<Time>4/4</Time>
<Section><Letter><![CDATA[A]]></Letter><Text><![CDATA[Intro]]></Text></Section>
<Repeat start="true" end="false" count="0" />
<Bars>0 1 2 3</Bars>
</MasterBar>
<MasterBar>
<Key><AccidentalCount>-2</AccidentalCount><Mode>Minor</Mode></Key>
<Time>3/4</Time>
<Repeat start="false" end="true" count="3" />
<AlternateEndings>1 2</AlternateEndings>
<Directions><Target>Segno</Target><Jump>DaSegnoAlCoda</Jump></Directions>
<Bars>4 -1 5 6</Bars>
</MasterBar>
<MasterBar>
<Key><AccidentalCount>0</AccidentalCount><Mode>Major</Mode></Key>
<Time>4/4</Time>
<Section><Letter><![CDATA[]]></Letter><Text><![CDATA[Verse]]></Text></Section>
<TripletFeel>Triplet8th</TripletFeel>
<DoubleBar />
<Bars>7 8 9 10</Bars>
</MasterBar>
</MasterBars>
<Bars>
<Bar id="0"><Clef>G2</Clef><Voices>0 -1 -1 -1</Voices></Bar>
<Bar id="1"><Clef>G2</Clef><Voices>1 -1 -1 -1</Voices></Bar>
<Bar id="2"><Clef>F4</Clef><Voices>-1 -1 -1 -1</Voices></Bar>
<Bar id="3"><Clef>Neutral</Clef><Voices>2 -1 -1 -1</Voices></Bar>
<Bar id="4"><Clef>G2</Clef><Voices>3 -1 -1 -1</Voices></Bar>
<Bar id="5"><Clef>F4</Clef><Voices>-1 4 -1 -1</Voices></Bar>
<Bar id="6"><Clef>Neutral</Clef><Voices>5 -1 -1 -1</Voices></Bar>
<Bar id="7"><Clef>G2</Clef><Voices>6 -1 -1 -1</Voices></Bar>
<Bar id="8"><Clef>G2</Clef><Voices>-1 -1 -1 -1</Voices></Bar>
<Bar id="9"><Clef>F4</Clef><Voices>1 -1 -1 -1</Voices></Bar>
<Bar id="10"><Clef>Neutral</Clef><Voices>-1 -1 -1 -1</Voices></Bar>
</Bars>
<Voices>
<Voice id="0"><Beats>0 0 1 1</Beats></Voice>
<Voice id="1"><Beats>7</Beats></Voice>
<Voice id="2"><Beats>9 9 9 9</Beats></Voice>
<Voice id="3"><Beats>2 3 3 3 4</Beats></Voice>
<Voice id="4"><Beats>8</Beats></Voice>
<Voice id="5"><Beats>10</Beats></Voice>
<Voice id="6"><Beats>5 6</Beats></Voice>
</Voices>
<Beats>
<Beat id="0"><Dynamic>F</Dynamic><Hairpin>Crescendo</Hairpin><Rhythm ref="0" /><Notes>0</Notes>
<TransposedPitchStemOrientation>Upward</TransposedPitchStemOrientation>
<Properties><Property name="PrimaryPickupVolume"><Float>0.5</Float></Property></Properties></Beat>
<Beat id="1"><Dynamic>F</Dynamic><Rhythm ref="0" /><Notes>0 1</Notes><Whammy originValue="0" /><Wah>Open</Wah>
<Properties><Property name="Brush"><Direction>Down</Direction></Property></Properties>
<XProperties><XProperty id="687935489"><Int>216</Int></XProperty><XProperty id="687935490"><Float>0.77</Float></XProperty></XProperties></Beat>
<Beat id="2"><Dynamic>MF</Dynamic><GraceNotes>BeforeBeat</GraceNotes><Rhythm ref="1" /><Notes>0</Notes></Beat>
<Beat id="3"><FreeText><![CDATA[ no
fills ]]></FreeText><Dynamic>MF</Dynamic><Rhythm ref="2" /><Notes>1</Notes><Properties><Property name="PickStroke"><Direction>Up</Direction></Property></Properties></Beat>
<Beat id="4"><Dynamic>MF</Dynamic><Rhythm ref="3" /></Beat>
<Beat id="5"><Dynamic>PP</Dynamic><Hairpin>Decrescendo</Hairpin><Rhythm ref="4" /><Notes>1</Notes></Beat>
<Beat id="6"><Dynamic>PP</Dynamic><Rhythm ref="0" /><Notes>2</Notes></Beat>
<Beat id="7"><Dynamic>MF</Dynamic><Arpeggio>Up</Arpeggio><Rhythm ref="5" /><Notes>3 4</Notes></Beat>
<Beat id="8"><Dynamic>MF</Dynamic><Rhythm ref="4" /></Beat>
<Beat id="9"><Dynamic>MF</Dynamic><Rhythm ref="0" /><Notes>5 6</Notes></Beat>
<Beat id="10"><Dynamic>MF</Dynamic><Rhythm ref="4" /><Notes>7</Notes></Beat>
</Beats>
<Notes>
<Note id="0"><LetRing /><InstrumentArticulation>0</InstrumentArticulation><Properties>
<Property name="Fret"><Fret>3</Fret></Property>
<Property name="Midi"><Number>43</Number></Property>
<Property name="String"><String>0</String></Property>
<Property name="PalmMuted"><Enable /></Property>
</Properties></Note>
<Note id="1"><Accent>4</Accent><AntiAccent>Normal</AntiAccent><Vibrato>Slight</Vibrato><InstrumentArticulation>0</InstrumentArticulation><Properties>
<Property name="Fret"><Fret>5</Fret></Property>
<Property name="Midi"><Number>50</Number></Property>
<Property name="String"><String>1</String></Property>
<Property name="HopoOrigin"><Enable /></Property>
<Property name="Slide"><Flags>2</Flags></Property>
<Property name="Harmonic"><Enable /></Property>
<Property name="HarmonicType"><HType>Natural</HType></Property>
<Property name="HarmonicFret"><HFret>12.000000</HFret></Property>
<Property name="Bended"><Enable /></Property>
<Property name="BendOriginValue"><Float>0.000000</Float></Property>
<Property name="BendDestinationOffset"><Float>60.000000</Float></Property>
<Property name="BendDestinationValue"><Float>100.000000</Float></Property>
</Properties><Trill>3</Trill></Note>
<Note id="2"><Tie origin="false" destination="true" /><InstrumentArticulation>0</InstrumentArticulation><Properties>
<Property name="Fret"><Fret>0</Fret></Property>
<Property name="String"><String>2</String></Property>
</Properties></Note>
<Note id="3"><InstrumentArticulation>0</InstrumentArticulation><Properties>
<Property name="Midi"><Number>60</Number></Property>
</Properties></Note>
<Note id="4"><InstrumentArticulation>0</InstrumentArticulation><Properties>
<Property name="ConcertPitch"><Pitch><Step>E</Step><Accidental>b</Accidental><Octave>4</Octave></Pitch></Property>
</Properties></Note>
<Note id="5"><InstrumentArticulation>0</InstrumentArticulation><Properties>
<Property name="Midi"><Number>38</Number></Property>
</Properties></Note>
<Note id="6"><InstrumentArticulation>2</InstrumentArticulation><Properties>
<Property name="Midi"><Number>36</Number></Property>
</Properties></Note>
<Note id="7"><InstrumentArticulation>1</InstrumentArticulation><Properties>
<Property name="Midi"><Number>37</Number></Property>
</Properties></Note>
</Notes>
<Rhythms>
<Rhythm id="0"><NoteValue>Quarter</NoteValue></Rhythm>
<Rhythm id="1"><NoteValue>16th</NoteValue></Rhythm>
<Rhythm id="2"><NoteValue>Eighth</NoteValue><PrimaryTuplet num="3" den="2" /></Rhythm>
<Rhythm id="3"><NoteValue>Half</NoteValue></Rhythm>
<Rhythm id="4"><NoteValue>Half</NoteValue><AugmentationDot count="1" /></Rhythm>
<Rhythm id="5"><NoteValue>Whole</NoteValue></Rhythm>
</Rhythms>
<ScoreViews><ScoreView id="1" /></ScoreViews>
</GPIF>
"#;

fn fixture() -> Score {
    let import = import_gpif(FIXTURE).expect("fixture imports");
    assert!(
        import.info.warnings.is_empty(),
        "unexpected warnings: {:?}",
        import.info.warnings
    );
    import.score
}

/// Wraps GPIF XML in a minimal `.gp` archive.
fn gp_file(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A second ratio is that of a tuplet inside the first one (#181).
#[test]
fn a_secondary_tuplet_is_inside_the_primary_one() {
    use model::{Ratio, Tuplet};
    let primary = r#"<PrimaryTuplet num="3" den="2" />"#;
    let read = |tuplets: &str| {
        let score = import_gpif(&FIXTURE.replace(primary, tuplets))
            .unwrap()
            .score;
        let staves = score.tracks.iter().flat_map(|t| &t.staves);
        let voices = staves.flat_map(|s| &s.bars).flat_map(|b| &b.voices);
        let mut beats = voices.flat_map(|v| &v.beats);
        beats.find_map(|b| b.duration.tuplet)
    };
    let second = r#"<SecondaryTuplet num="5" den="4" />"#;
    let (three, five) = (Tuplet::new(3, 2), Tuplet::new(5, 4));
    assert_eq!(read(primary), Some(three));
    let both = format!("{primary}{second}");
    assert_eq!(read(&both), Some(five.inside(Ratio::new(3, 2))));
    let both = format!("{second}{primary}");
    assert_eq!(read(&both), Some(five.inside(Ratio::new(3, 2))));
    // One alone is the tuplet, and 1:1 is none.
    assert_eq!(read(second), Some(five));
    let none = primary.replace('3', "2");
    assert_eq!(read(&format!("{none}{second}")), Some(five));
    assert_eq!(read(&none), None);
}

#[test]
fn reads_a_gp_archive() {
    let file = gp_file(&[("VERSION", "7.0"), ("Content/score.gpif", FIXTURE)]);
    let import = import(&file).unwrap();
    assert_eq!(import.score.meta.title, "Test Song");
    assert_eq!(import.info.gp_version, "8.0.0");
    assert_eq!(import.info.gpif_revision, "13001");
}

#[test]
fn archive_without_score_is_rejected() {
    let file = gp_file(&[("VERSION", "7.0")]);
    assert!(matches!(import(&file), Err(Error::NotGp7(_))));
}

#[test]
fn tracks_follow_the_master_track_order() {
    let score = fixture();
    let names: Vec<&str> = score.tracks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Guitar", "Piano", "Drums"]);
}

#[test]
fn instruments() {
    let score = fixture();
    let [guitar, piano, drums] = &score.tracks[..] else {
        panic!("three tracks expected");
    };

    assert_eq!(guitar.instrument.kind, InstrumentKind::Fretted);
    assert_eq!(guitar.instrument.midi_program, 29);
    // Imports play bank 0 and kit 0, as before #487.
    assert!(score.tracks.iter().all(|t| t.instrument.midi_bank == 0));
    assert_eq!(guitar.color, [255, 0, 0]);
    assert_eq!(guitar.staves.len(), 1);
    assert_eq!(guitar.staves[0].tuning, [40, 45, 50, 55, 59, 64]);
    assert_eq!(guitar.staves[0].capo_fret, 2);

    assert_eq!(piano.instrument.kind, InstrumentKind::Pitched);
    assert_eq!(piano.staves.len(), 2);

    assert_eq!(drums.instrument.kind, InstrumentKind::Drums);
    assert!(
        drums.staves[0].tuning.is_empty(),
        "drum dummy tuning dropped"
    );
    let pieces: Vec<(&str, u8)> = drums
        .instrument
        .drum_pieces
        .iter()
        .map(|p| (p.name.as_str(), p.midi_note))
        .collect();
    assert_eq!(
        pieces,
        [
            ("Snare (hit)", 38),
            ("Snare (side stick)", 37),
            ("Kick (hit)", 36)
        ]
    );
}

#[test]
fn every_staff_has_one_bar_per_master_bar() {
    let score = fixture();
    assert_eq!(score.master_bars.len(), 3);
    for track in &score.tracks {
        for staff in &track.staves {
            assert_eq!(staff.bars.len(), 3, "track {}", track.name);
        }
    }
    // The master bars list one bar per staff: guitar, piano upper, piano lower, drums.
    let piano = &score.tracks[1];
    assert_eq!(piano.staves[0].bars[0].clef, Clef::Treble);
    assert_eq!(piano.staves[1].bars[0].clef, Clef::Bass);
    assert_eq!(score.tracks[2].staves[0].bars[0].clef, Clef::Neutral);
    // "-1" in a master bar's list: an empty bar.
    assert!(piano.staves[0].bars[1].voices.is_empty());
    // A voice in the second slot keeps its slot number.
    assert_eq!(piano.staves[1].bars[1].voices[0].slot, 1);
    // The notes of the lower staff stay on it (issue #142): bar 3 of the left hand plays
    // the chord the right hand plays in bar 1, and the right hand rests.
    let lower: Vec<NotePitch> = piano.staves[1].bars[2].voices[0].beats[0]
        .notes
        .iter()
        .map(|n| n.pitch)
        .collect();
    assert_eq!(
        lower,
        [
            NotePitch::Pitched { midi: 60 },
            NotePitch::Pitched { midi: 51 }
        ]
    );
    assert!(piano.staves[0].bars[2].voices.is_empty());
}

#[test]
fn shared_beats_and_notes_become_separate_objects() {
    let score = fixture();
    let guitar_bar = &score.tracks[0].staves[0].bars[0];
    let beats: Vec<_> = guitar_bar.beats().collect();
    // Voice 0 lists beats "0 0 1 1".
    assert_eq!(beats.len(), 4);
    assert_ne!(beats[0].id, beats[1].id);
    assert_eq!(beats[0].notes[0].pitch, beats[1].notes[0].pitch);
    assert_ne!(beats[0].notes[0].id, beats[1].notes[0].id);
    assert_eq!(beats[2].notes.len(), 2);

    // No ID appears twice anywhere in the score.
    let mut ids: Vec<Id> = Vec::new();
    ids.extend(score.master_bars.iter().map(|b| b.id));
    ids.extend(score.sections.iter().map(|s| s.id));
    ids.extend(score.tempo_changes.iter().map(|t| t.id));
    for track in &score.tracks {
        ids.push(track.id);
        for staff in &track.staves {
            ids.push(staff.id);
            for bar in &staff.bars {
                for voice in &bar.voices {
                    for beat in &voice.beats {
                        ids.push(beat.id);
                        ids.extend(beat.notes.iter().map(|n| n.id));
                    }
                }
            }
        }
    }
    let unique: HashSet<Id> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len());
}

/// GP7/8 hairpins: `<Hairpin>Crescendo|Decrescendo</Hairpin>` on a beat (GP6 writes the same
/// GPIF; Guitar Pro 5 files have none).
#[test]
fn hairpins() {
    let score = fixture();
    let hairpins = |track: usize, bar: usize| -> Vec<Option<Hairpin>> {
        score.tracks[track].staves[0].bars[bar]
            .beats()
            .map(|b| b.marks.hairpin)
            .collect()
    };
    let cresc = Some(Hairpin::Crescendo);
    assert_eq!(hairpins(0, 0), vec![cresc, cresc, None, None]);
    assert_eq!(hairpins(0, 2), vec![Some(Hairpin::Decrescendo), None]);
}

#[test]
fn stroke_marks() {
    let score = fixture();
    let strokes = |track: usize, bar: usize| -> Vec<Option<Stroke>> {
        score.tracks[track].staves[0].bars[bar]
            .beats()
            .map(|b| b.stroke)
            .collect()
    };
    // Voice 0 lists beats "0 0 1 1"; beat 1 is a downwards brush of 216 ticks (960 per
    // quarter).
    let brush = Some(Stroke {
        direction: StrokeDirection::Down,
        kind: StrokeKind::Brush {
            length: Rational::new(216, 3840),
            // Its position is 0.77, and 1 is on the beat.
            early: 230,
        },
    });
    assert_eq!(strokes(0, 0), vec![None, None, brush, brush]);
    // Voice 3: beats "2 3 3 3 4", beat 3 picked upwards.
    let up = Some(Stroke {
        direction: StrokeDirection::Up,
        kind: StrokeKind::Pick,
    });
    assert_eq!(strokes(0, 1), vec![None, up, up, up, None]);
    // Beat 3 has a free text too, in two lines.
    let texts = score.tracks[0].staves[0].bars[1].beats().map(|b| &*b.text);
    let texts: Vec<_> = texts.collect();
    assert_eq!(texts, ["", "no fills", "no fills", "no fills", ""]);
    let arpeggio = score
        .bars()
        .flat_map(|b| b.beats())
        .filter_map(|b| b.stroke)
        .find(|s| s.kind == StrokeKind::Arpeggio);
    assert_eq!(
        arpeggio,
        Some(Stroke {
            direction: StrokeDirection::Up,
            kind: StrokeKind::Arpeggio,
        })
    );
}

#[test]
fn durations_fill_the_bars() {
    let score = fixture();
    for track in &score.tracks {
        for staff in &track.staves {
            for (bar, master) in staff.bars.iter().zip(&score.master_bars) {
                for voice in &bar.voices {
                    let filled: Rational = voice.beats.iter().map(|b| b.bar_fill()).sum();
                    assert_eq!(
                        filled,
                        master.time_signature.bar_length(),
                        "track {}",
                        track.name
                    );
                }
            }
        }
    }
    // The 3/4 guitar bar: a grace note, an eighth-note triplet and a half rest.
    let beats: Vec<_> = score.tracks[0].staves[0].bars[1].beats().collect();
    assert_eq!(beats[0].grace, Some(Grace::BeforeBeat));
    assert_eq!(beats[1].duration.length(), Rational::new(1, 12));
    assert!(beats[4].is_rest());
    assert_eq!(beats[4].duration.length(), Rational::new(1, 2));
}

#[test]
fn note_pitches_and_effects() {
    let score = fixture();
    let guitar_beats: Vec<_> = score.tracks[0].staves[0].bars[0].beats().collect();
    let first = &guitar_beats[0].notes[0];
    assert_eq!(first.pitch, NotePitch::Fretted { string: 0, fret: 3 });
    assert!(first.effects.palm_mute && first.effects.let_ring);

    let second = &guitar_beats[2].notes[1];
    assert_eq!(second.pitch, NotePitch::Fretted { string: 1, fret: 5 });
    let effects = &second.effects;
    assert!(effects.ghost && effects.vibrato.is_some() && effects.hammer_pull);
    assert_eq!(effects.accent_flags, 4);
    assert_eq!(effects.slide_flags, 2);
    let harmonic = effects.harmonic.as_ref().unwrap();
    assert_eq!((harmonic.kind.as_str(), harmonic.fret), ("Natural", 12.0));
    assert_eq!(effects.bend.unwrap().destination, (60.0, 100.0));

    let tied = &score.tracks[0].staves[0].bars[2].voices[0].beats[1].notes[0];
    assert!(tied.tied);
    assert!(!first.tied);

    // Piano: one note with <Midi>, one with only <ConcertPitch> (Eb4 in Guitar Pro's octave
    // numbering = MIDI 51).
    let piano_notes = &score.tracks[1].staves[0].bars[0].voices[0].beats[0].notes;
    let pitches: Vec<NotePitch> = piano_notes.iter().map(|n| n.pitch).collect();
    assert_eq!(
        pitches,
        [
            NotePitch::Pitched { midi: 60 },
            NotePitch::Pitched { midi: 51 }
        ]
    );

    // Drums: notes refer to drum pieces by index.
    let drum_beat = &score.tracks[2].staves[0].bars[0].voices[0].beats[0];
    let pitches: Vec<NotePitch> = drum_beat.notes.iter().map(|n| n.pitch).collect();
    assert_eq!(
        pitches,
        [NotePitch::Drum { piece: 0 }, NotePitch::Drum { piece: 2 }]
    );
}

#[test]
fn master_bar_properties() {
    let score = fixture();
    let [first, second, third] = &score.master_bars[..] else {
        panic!("three master bars expected");
    };
    assert!(first.repeat_start);
    assert_eq!(first.key_signature.accidentals, -2);
    assert!(first.key_signature.minor);
    assert_eq!(second.time_signature.to_string(), "3/4");
    assert_eq!(second.repeat_end, Some(3));
    assert_eq!(second.alternate_endings, 0b11);
    assert_eq!(second.targets, [DirectionTarget::Segno]);
    assert_eq!(second.jumps, [DirectionJump::DalSegnoAlCoda]);
    assert_eq!(third.triplet_feel, TripletFeel::Triplet8th);
    assert!(third.double_bar);

    let sections: Vec<(usize, &str, &str)> = score
        .sections
        .iter()
        .map(|s| (s.first_bar, s.letter.as_str(), s.name.as_str()))
        .collect();
    assert_eq!(sections, [(0, "A", "Intro"), (2, "", "Verse")]);
}

#[test]
fn tempo_changes() {
    let score = fixture();
    let [first, second] = &score.tempo_changes[..] else {
        panic!("two tempo changes expected");
    };
    assert_eq!((first.bar, first.offset), (0, Rational::ZERO));
    assert_eq!(first.quarters_per_minute, 120.0);
    assert!(!first.ramp_to_next);
    assert_eq!(first.text, "");
    assert_eq!(second.text, "Half time feel");
    // 80 dotted quarters per minute, halfway through a 4/4 bar.
    assert_eq!((second.bar, second.offset), (2, Rational::new(1, 2)));
    assert_eq!(second.beat_unit, Rational::new(3, 8));
    assert_eq!(second.quarters_per_minute, 120.0);
    assert!(second.ramp_to_next);
}

#[test]
fn file_info_counts_and_skipped_content() {
    let info = import_gpif(FIXTURE).unwrap().info;
    assert_eq!(info.stored.master_bars, 3);
    assert_eq!(info.stored.bars, 11);
    assert_eq!(info.stored.voices, 7);
    assert_eq!(info.stored.beats, 11);
    assert_eq!(info.stored.notes, 8);
    assert_eq!(info.stored.rhythms, 6);
    assert_eq!(info.not_imported.get("Beat/Wah"), Some(&1));
    // Whammy bars and trills are read now.
    assert!(!info.not_imported.contains_key("Beat/Whammy"));
    assert!(!info.not_imported.contains_key("Note/Trill"));
    // Layout-only content is ignored silently.
    assert!(
        !info
            .not_imported
            .keys()
            .any(|k| k.contains("StemOrientation"))
    );
    assert!(
        !info
            .not_imported
            .keys()
            .any(|k| k.contains("PrimaryPickup"))
    );
}

/// Only what is lost is reported: settings at their defaults, the sound a track starts with
/// and the guitar's octave (which the layout assumes) aren't (#164).
#[test]
fn only_lost_content_is_reported() {
    let settings = |automations: &str, transpose: i32, style: &str| {
        format!(
            "<Name><![CDATA[Guitar]]></Name><Automations>{automations}</Automations>\
             <Transpose><Chromatic>{transpose}</Chromatic><Octave>-1</Octave></Transpose>\
             <PartSounding><NominalKey>C</NominalKey><TranspositionPitch>-12</TranspositionPitch></PartSounding>\
             <PlayingStyle>{style}</PlayingStyle><PalmMute>0</PalmMute>\
             <MIDISettings><Port>0</Port></MIDISettings>"
        )
    };
    let sound = |bar: u32| {
        format!(
            "<Automation><Type>Sound</Type><Linear>false</Linear><Bar>{bar}</Bar>\
             <Position>0</Position><Value>Stringed/Electric Guitars/Clean Guitar;Clean;Factory</Value></Automation>"
        )
    };
    let not_imported = |track: &str, extra: &str| {
        let xml = FIXTURE
            .replace("<Name><![CDATA[Guitar]]></Name>", track)
            .replace(
                "<Tracks>\n<Track id=\"5\">",
                &format!("{extra}<Tracks>\n<Track id=\"5\">"),
            );
        import_gpif(&xml).unwrap().info.not_imported
    };

    let quiet = not_imported(
        &settings(&sound(0), 0, "Default"),
        "<AudioTracks>\n</AudioTracks>\n",
    );
    for key in quiet.keys() {
        assert!(
            ["Track/", "GPIF/"].iter().all(|p| !key.starts_with(p)),
            "{key} reported: {quiet:?}"
        );
    }

    let lost = not_imported(
        &settings(&format!("{}{}", sound(0), sound(2)), -3, "StringedFinger"),
        "<AudioTracks><AudioTrack /></AudioTracks>\n",
    );
    for key in [
        "Track/Sounds (sound changes)",
        "Track/Transpose (transposing instrument)",
        "Track/PlayingStyle",
        "GPIF/AudioTracks",
    ] {
        assert_eq!(lost.get(key), Some(&1), "{key}: {lost:?}");
    }
    assert!(!lost.contains_key("Track/PalmMute"));
}

#[test]
fn broken_references_are_errors() {
    let broken = FIXTURE.replace("<Bars>0 1 2 3</Bars>", "<Bars>0 1 2 99</Bars>");
    let err = import_gpif(&broken).unwrap_err();
    assert!(matches!(err, Error::Format(_)));
    assert!(err.to_string().contains("bar 99"), "{err}");

    let broken = FIXTURE.replace("<Rhythm ref=\"5\" />", "<Rhythm ref=\"42\" />");
    let err = import_gpif(&broken).unwrap_err();
    assert!(err.to_string().contains("rhythm 42"), "{err}");
}

#[test]
fn malformed_input_is_an_error_not_a_panic() {
    assert!(matches!(import_gpif("<GPIF><Bars>"), Err(Error::Xml(_))));
    assert!(matches!(import_gpif("<NotGpif/>"), Err(Error::Format(_))));
    let broken = FIXTURE.replace("<Time>3/4</Time>", "<Time>3/0</Time>");
    assert!(matches!(import_gpif(&broken), Err(Error::Format(_))));
    let broken = FIXTURE.replace("<Fret>3</Fret>", "<Fret>three</Fret>");
    assert!(matches!(import_gpif(&broken), Err(Error::Format(_))));
}

/// The syllables of the guitar's first voice, bar by bar, one string per lyric line used.
fn guitar_lyrics(score: &Score) -> Vec<Vec<Vec<String>>> {
    score.tracks[0].staves[0]
        .bars
        .iter()
        .map(|bar| {
            bar.voices
                .iter()
                .flat_map(|voice| voice.beats.iter())
                .map(|beat| beat.lyrics.clone())
                .collect()
        })
        .collect()
}

/// A track's lyric lines are spread over its sung beats from each line's first bar: rests,
/// grace beats and tied notes are skipped.
#[test]
fn track_lyrics_are_spread_over_the_sung_beats() {
    let lyrics = r#"<Lyrics dispatched="true">
<Line><Text><![CDATA[Hel-lo wor-ld [chorus]
a b+c]]></Text><Offset>0</Offset></Line>
<Line><Text><![CDATA[x y]]></Text><Offset>1</Offset></Line>
<Line><Text><![CDATA[]]></Text><Offset>0</Offset></Line>
</Lyrics>"#;
    let xml = FIXTURE.replace(
        "<Name><![CDATA[Guitar]]></Name>",
        &format!("<Name><![CDATA[Guitar]]></Name>{lyrics}"),
    );
    let import = import_gpif(&xml).unwrap();
    assert!(
        !import
            .info
            .not_imported
            .keys()
            .any(|k| k.contains("Lyrics"))
    );
    let bars = guitar_lyrics(&import.score);
    let texts = |bar: usize| -> Vec<Vec<&str>> {
        bars[bar]
            .iter()
            .map(|beat| beat.iter().map(String::as_str).collect())
            .collect()
    };
    assert_eq!(
        texts(0),
        [["Hel-"], ["lo"], ["wor-"], ["ld"]],
        "line 1 starts on the first beat"
    );
    // The grace beat has none; line 2 starts here.
    assert_eq!(
        texts(1),
        [vec![], vec!["a", "x"], vec!["b c", "y"], vec![], vec![]]
    );
}

/// Beats with lyrics of their own win over the track's text.
#[test]
fn beat_lyrics_win_over_the_track_text() {
    let xml = FIXTURE
        .replace(
            "<Name><![CDATA[Guitar]]></Name>",
            r#"<Name><![CDATA[Guitar]]></Name><Lyrics dispatched="true"><Line><Text>ignored</Text><Offset>0</Offset></Line></Lyrics>"#,
        )
        .replace(
            r#"<Beat id="3"><FreeText><![CDATA[ no
fills ]]></FreeText><Dynamic>MF</Dynamic>"#,
            r#"<Beat id="3"><FreeText><![CDATA[ no
fills ]]></FreeText><Dynamic>MF</Dynamic><Lyrics><Line><![CDATA[la-]]></Line><Line><![CDATA[]]></Line><Line><![CDATA[third]]></Line></Lyrics>"#,
        );
    let bars = guitar_lyrics(&import_gpif(&xml).unwrap().score);
    assert!(bars[0].iter().all(|beat| beat.is_empty()));
    // Beat 3 is shared by three beats of the bar, which each show it.
    assert_eq!(bars[1][1], ["la-", "", "third"]);
    assert_eq!(bars[1][0], Vec::<String>::new());
}

#[test]
fn later_volume_and_pan_automations_become_lanes_relative_to_the_start() {
    use model::{AutomationTarget, CurveShape};
    let strip = r#"<RSE><ChannelStrip><Parameters>0 0 0 0 0 0 0 0 0 0 0 0.5 0.8 0 0 0</Parameters><Automations>
<Automation><Type>DSPParam_12</Type><Linear>false</Linear><Bar>0</Bar><Position>0</Position><Visible>false</Visible><Value>0.4</Value></Automation>
<Automation><Type>DSPParam_12</Type><Linear>true</Linear><Bar>1</Bar><Position>0.5</Position><Visible>true</Visible><Value>0.4</Value></Automation>
<Automation><Type>DSPParam_12</Type><Linear>false</Linear><Bar>2</Bar><Position>0</Position><Visible>true</Visible><Value>0.8</Value></Automation>
<Automation><Type>DSPParam_12</Type><Linear>false</Linear><Bar>99</Bar><Position>0</Position><Visible>true</Visible><Value>0.8</Value></Automation>
<Automation><Type>DSPParam_11</Type><Linear>false</Linear><Bar>0</Bar><Position>0</Position><Visible>false</Visible><Value>0.5</Value></Automation>
<Automation><Type>DSPParam_11</Type><Linear>false</Linear><Bar>2</Bar><Position>0</Position><Visible>true</Visible><Value>1</Value></Automation>
</Automations></ChannelStrip></RSE>"#;
    let anchor = "<Sounds><Sound><MIDI><LSB>0</LSB><MSB>0</MSB><Program>29</Program></MIDI></Sound></Sounds>";
    assert!(FIXTURE.contains(anchor));
    let xml = FIXTURE.replace(anchor, &format!("{anchor}{strip}"));
    let score = import_gpif(&xml).unwrap().score;
    let guitar = score.tracks[0].id;
    assert_eq!(score.automation.len(), 2);
    let volume = &score.automation[0];
    assert_eq!(volume.target, AutomationTarget::TrackVolume(guitar));
    // The start (0.4 = -12 dB) is the fader; the lane starts at 0 dB, stays there half way
    // into bar 1 (a 3/4 bar: 3/8) and, linear, on to 0.8 (+12 dB) in bar 2.
    let points: Vec<_> = volume
        .points
        .iter()
        .map(|p| (p.bar, p.offset, p.value.round() as i32, p.shape))
        .collect();
    assert_eq!(
        points,
        [
            (0, Rational::ZERO, 0, CurveShape::Step),
            (1, Rational::new(3, 8), 0, CurveShape::Linear),
            (2, Rational::ZERO, 10, CurveShape::Step),
        ],
        "a +12 dB step is held to the 10 dB top; the point in bar 99 is dropped"
    );
    let pan = &score.automation[1];
    assert_eq!(pan.target, AutomationTarget::TrackPan(guitar));
    let pan_points: Vec<_> = pan.points.iter().map(|p| (p.bar, p.value)).collect();
    assert_eq!(pan_points, [(0, 0.0), (2, 1.0)]);
    // Tracks without later automations have no lanes.
    assert!(fixture().automation.is_empty());
}

/// Guitar Pro's bank select (`MIDI/MSB`, `LSB`) isn't read: an import keeps bank 0, so it
/// sounds as it did before the bank existed (#487). What the numbers mean for MuseScore
/// General's banks is unchecked.
#[test]
fn a_gp_bank_select_leaves_the_soundfont_bank_at_0() {
    let anchor = "<MIDI><LSB>0</LSB><MSB>0</MSB><Program>29</Program></MIDI>";
    assert!(FIXTURE.contains(anchor));
    let xml = FIXTURE.replace(
        anchor,
        "<MIDI><LSB>3</LSB><MSB>8</MSB><Program>29</Program></MIDI>",
    );
    let score = import_gpif(&xml).unwrap().score;
    assert_eq!(score.tracks[0].instrument.midi_program, 29);
    assert_eq!(score.tracks[0].instrument.midi_bank, 0);
}

/// Fermatas (#175) that can't be anywhere in the bar are left out, and the report says so.
#[test]
fn fermatas_outside_their_bar_are_left_out() {
    let fermata = |offset: &str| {
        format!(
            "<Fermata><Type>Short</Type><Offset>{offset}</Offset><Length>0.5</Length></Fermata>"
        )
    };
    let offsets = ["0/1", "7/2", "4/1", "-1/2", "1/0"].map(fermata).concat();
    let with = format!("<Time>4/4</Time><Fermatas>{offsets}</Fermatas>");
    let import = import_gpif(&FIXTURE.replacen("<Time>4/4</Time>", &with, 1)).unwrap();
    let fermatas = import.score.master_bars[0].fermatas.iter();
    let places: Vec<_> = fermatas.map(|f| f.offset).collect();
    assert_eq!(places, [Rational::ZERO, Rational::new(7, 8)]);
    assert_eq!(import.info.not_imported["MasterBar/Fermatas/Fermata"], 3);
}

/// A bar that says it has no simile sign (#179) isn't something left out; an unknown sign is.
#[test]
fn no_simile_sign_is_not_a_loss() {
    let read = |sign: &str| {
        let with = format!("<Clef>F4</Clef><SimileMark>{sign}</SimileMark>");
        let import = import_gpif(&FIXTURE.replacen("<Clef>F4</Clef>", &with, 1)).unwrap();
        let left_out = import.info.not_imported.into_iter();
        left_out.filter(|(what, _)| what.contains("Simile")).count()
    };
    assert_eq!(
        [read("None"), read(""), read("Simple"), read("Triple")],
        [0, 0, 0, 1]
    );
}

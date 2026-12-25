// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What other programs write, and what our own files say about songs that MusicXML can't hold
//! as they are.

use io_musicxml::{Staves, compress, import, import_text, issues};
use model::{
    Clef, DirectionTarget, ExportIssue, IdGen, InstrumentKind, LocalBar, MeterRegion, NotePitch,
    Score, Staff,
};
use timing::{Rational, TimeSignature};

fn note(pitch: &str, duration: u32, rest: &str) -> String {
    let (step, octave) = pitch.split_at(1);
    format!(
        "<note><pitch><step>{step}</step><octave>{octave}</octave></pitch>\
         <duration>{duration}</duration>{rest}</note>"
    )
}

fn part(id: &str, measures: &str) -> String {
    format!("<part id=\"{id}\">{measures}</part>")
}

fn song(parts: &[String]) -> String {
    let list: String = (1..=parts.len())
        .map(|k| format!("<score-part id=\"P{k}\"><part-name>Part {k}</part-name></score-part>"))
        .collect();
    format!(
        "<?xml version=\"1.0\"?><!DOCTYPE score-partwise PUBLIC \
         \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \
         \"http://www.musicxml.org/dtds/partwise.dtd\">\
         <score-partwise version=\"4.0\"><part-list>{list}</part-list>{}</score-partwise>",
        parts.concat()
    )
}

/// The attributes of a first measure: one quarter is 2 long.
fn attributes(more: &str) -> String {
    format!(
        "<attributes><divisions>2</divisions><key><fifths>0</fifths></key>\
         <time><beats>4</beats><beat-type>4</beat-type></time>{more}</attributes>"
    )
}

/// Per bar and voice: the beats as `pitches/length in quarters`, `~` for a tie.
fn beats(staff: &Staff) -> Vec<Vec<String>> {
    let sound = |pitch| fingering::midi_of(&staff.tuning, staff.capo_fret, pitch).unwrap();
    let bars = staff.bars.iter().map(|bar| {
        let voices = bar.voices.iter().map(|voice| {
            let beats = voice.beats.iter().map(|beat| {
                let notes = beat.notes.iter().map(|n| {
                    let tie = if n.tied { "~" } else { "" };
                    format!("{tie}{}", sound(n.pitch))
                });
                let notes: Vec<String> = notes.collect();
                format!(
                    "{}/{}",
                    notes.join("+"),
                    beat.bar_fill() * Rational::integer(4)
                )
            });
            beats.collect::<Vec<_>>().join(" ")
        });
        voices.collect()
    });
    bars.collect()
}

fn export(score: &Score) -> String {
    io_musicxml::export(score.clone(), None, Staves::Shown, &mut |_| true).unwrap()
}

/// A piano: two staves in one part, one after the other with `<backup>`, and a note of the left
/// hand's voice that is on the upper staff.
#[test]
fn every_note_keeps_its_staff() {
    let on = |staff: u8, voice: u8| format!("<voice>{voice}</voice><staff>{staff}</staff>");
    let clefs = "<staves>2</staves><clef number=\"1\"><sign>G</sign><line>2</line></clef>\
                 <clef number=\"2\"><sign>F</sign><line>4</line></clef>";
    let measure = [
        "<measure number=\"1\">".to_string(),
        attributes(clefs),
        note("C5", 4, &on(1, 1)),
        note("D5", 4, &on(1, 1)),
        "<backup><duration>8</duration></backup>".into(),
        note("C3", 4, &on(2, 5)),
        "<forward><duration>2</duration></forward>".into(),
        note("G3", 2, &on(2, 5)),
        "</measure>".into(),
    ];
    let text = song(&[part("P1", &measure.concat())]);
    let piano = import_text(&text).unwrap();
    assert!(piano.report.is_empty());
    let check = |score: &Score| {
        let [track] = &score.tracks[..] else {
            panic!("one track")
        };
        assert_eq!(track.instrument.kind, InstrumentKind::Pitched);
        let [upper, lower] = &track.staves[..] else {
            panic!("two staves")
        };
        assert_eq!(upper.bars[0].clef, Clef::Treble);
        assert_eq!(lower.bars[0].clef, Clef::Bass);
        assert_eq!(beats(upper), [["72/2 74/2"]]);
        assert_eq!(beats(lower), [["48/2 /1 55/1"]]);
    };
    check(&piano.score);
    let back = export(&piano.score);
    assert!(back.contains("<staves>2</staves>") && back.contains("<backup>"));
    check(&import_text(&back).unwrap().score);
    let packed = compress(&back).unwrap();
    check(&import(&packed).unwrap().score);
}

/// The same measures, sorted by time and not by part.
#[test]
fn timewise_files_are_read() {
    let first = |pitch| format!("{}{}", attributes(""), note(pitch, 8, ""));
    let text = song(&[]).replace("partwise", "timewise").replace(
        "</score-timewise>",
        &format!(
            "<measure number=\"1\">{}{}</measure><measure number=\"2\">{}{}</measure></score-timewise>",
            part("P1", &first("C4")),
            part("P2", &first("E4")),
            part("P1", &note("D4", 8, "")),
            part("P2", &note("F4", 8, "")),
        ),
    );
    let score = import_text(&text).unwrap().score;
    let all: Vec<_> = score.tracks.iter().map(|t| beats(&t.staves[0])).collect();
    assert_eq!(all, [[["60/4"], ["62/4"]], [["64/4"], ["65/4"]]]);
}

/// A pickup becomes a whole bar that begins with rests, repeats and endings stay.
/// A bar in which a voice is silent ends its ties: the next note isn't held from before it.
#[test]
fn a_tie_does_not_reach_over_a_silent_bar() {
    let attributes = attributes("");
    let stop = "<tie type=\"stop\"/>";
    let start = "<tie type=\"start\"/>";
    let silent = "<note><rest measure=\"yes\"/><duration>8</duration></note>";
    let bars = |middle: &str| {
        let (first, last) = (note("C4", 8, start), note("C4", 8, stop));
        song(&[part(
            "P1",
            &format!(
                "<measure number=\"1\">{attributes}{first}</measure>\
                 <measure number=\"2\">{middle}</measure><measure number=\"3\">{last}</measure>"
            ),
        )])
    };
    let tied = |xml: &str| {
        let score = import_text(xml).unwrap().score;
        let last = &score.tracks[0].staves[0].bars[2];
        last.voices[0].beats[0].notes[0].tied
    };
    assert!(!tied(&bars(silent)));
    assert!(tied(&bars(&note("C4", 8, &format!("{stop}{start}")))));
}

#[test]
fn a_pickup_and_repeats() {
    let barline =
        |side: &str, inside: &str| format!("<barline location=\"{side}\">{inside}</barline>");
    let ending =
        |number: &str, kind: &str| format!("<ending number=\"{number}\" type=\"{kind}\"/>");
    let repeat = |direction: &str| format!("<repeat direction=\"{direction}\"/>");
    let measures = [
        format!(
            "<measure number=\"0\" implicit=\"yes\">{}{}</measure>",
            attributes(""),
            note("G4", 2, "")
        ),
        format!(
            "<measure number=\"1\">{}{}</measure>",
            barline("left", &repeat("forward")),
            note("C4", 8, "")
        ),
        format!(
            "<measure number=\"2\">{}{}{}</measure>",
            barline("left", &ending("1, 2", "start")),
            note("D4", 8, ""),
            barline("right", &(ending("1, 2", "stop") + &repeat("backward"))),
        ),
        format!(
            "<measure number=\"3\">{}{}\
             <direction><direction-type><segno/></direction-type><sound segno=\"a\"/></direction></measure>",
            barline("left", &ending("3", "start")),
            note("E4", 8, ""),
        ),
    ];
    let import = import_text(&song(&[part("P1", &measures.concat())])).unwrap();
    let score = import.score;
    assert!(import.report.is_empty());
    // The first measure isn't counted: a pickup, as long as its note.
    assert_eq!(beats(&score.tracks[0].staves[0])[0], ["67/1"]);
    assert!(score.is_pickup(0));
    assert_eq!(score.bar_length(0), Rational::new(1, 4));
    assert_eq!((score.bar_number(0), score.bar_number(1)), (0, 1));
    let bars = &score.master_bars;
    let repeats: Vec<_> = bars
        .iter()
        .map(|b| (b.repeat_start, b.repeat_end.is_some()))
        .collect();
    assert_eq!(
        repeats,
        [(false, false), (true, false), (false, true), (false, false)]
    );
    let endings: Vec<_> = bars.iter().map(|b| b.alternate_endings).collect();
    assert_eq!(endings, [0, 0, 0b11, 0b100]);
    assert_eq!(bars[3].targets, [DirectionTarget::Segno]);
}

/// A guitar without a tab: the notes get strings that can play them.
#[test]
fn pitches_of_a_tab_give_the_tuning() {
    let place = |string: u8, fret: u8| {
        format!(
            "<notations><technical><string>{string}</string><fret>{fret}</fret></technical></notations>"
        )
    };
    let tab = "<clef><sign>TAB</sign></clef>";
    let notes = [
        note("E2", 2, &place(6, 0)),
        note("C3", 2, &place(5, 3)),
        note("G3", 2, &place(3, 0)),
        note("G4", 2, &place(1, 3)),
    ];
    let measure = format!("<measure>{}{}</measure>", attributes(tab), notes.concat());
    let score = import_text(&song(&[part("P1", &measure)])).unwrap().score;
    let staff = &score.tracks[0].staves[0];
    assert_eq!(staff.tuning, [40, 45, 50, 55, 59, 64]);
    let places: Vec<_> = staff.bars[0].voices[0]
        .beats
        .iter()
        .map(|b| b.notes[0].pitch)
        .collect();
    let fretted = |string, fret| NotePitch::Fretted { string, fret };
    assert_eq!(
        places,
        [fretted(0, 0), fretted(1, 3), fretted(3, 0), fretted(5, 3)]
    );
}

/// Bars of one track are written on the song's bars, with ties where a bar line cuts a note.
#[test]
fn meter_regions_are_cut_at_the_shared_bar_lines() {
    let bar = |time: (u8, u8), pitch: &str, length: u32| {
        let (beats, unit) = time;
        format!(
            "<measure><attributes><divisions>2</divisions><time><beats>{beats}</beats>\
             <beat-type>{unit}</beat-type></time></attributes>{}</measure>",
            note(pitch, length, "")
        )
    };
    let mut score = import_text(&song(&[part("P1", &bar((4, 4), "C4", 8).repeat(4))]))
        .unwrap()
        .score;
    // Three bars of 4/4 are four of 3/4.
    let local: String = ["C4", "D4", "E4", "F4"].map(|p| bar((3, 4), p, 6)).concat();
    let local = import_text(&song(&[part("P1", &local)])).unwrap().score;
    let mut ids = IdGen::default();
    let region_id = ids.next_id();
    let bars = local.tracks[0].staves[0].bars.iter().map(|bar| LocalBar {
        id: ids.next_id(),
        time_signature: TimeSignature {
            numerator: 3,
            denominator: 4,
        },
        bar: bar.clone(),
    });
    let region = MeterRegion {
        id: region_id,
        first_bar: score.master_bars[0].id,
        last_bar: score.master_bars[2].id,
        bars: bars.collect(),
    };
    assert!(issues(&score, None, Staves::Shown).is_empty());
    score.tracks[0].staves[0].regions.push(region);
    assert!(issues(&score, None, Staves::Shown).contains(&ExportIssue::MeterRegions));
    // Of a track that isn't exported, it doesn't matter.
    assert!(issues(&score, Some(&[]), Staves::Shown).is_empty());
    let back = import_text(&export(&score)).unwrap().score;
    assert_eq!(
        beats(&back.tracks[0].staves[0]),
        [["60/3 62/1"], ["~62/2 64/2"], ["~64/1 65/3"], ["60/4"]]
    );
}

/// A staff of tab alone has no octave signs, and the user hears of it before saving (#178).
#[test]
fn octave_signs_are_missing_where_only_tab_is_written() {
    let files = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/testing/m06/files");
    let file = std::fs::read(format!("{files}/guitar-marks.musicxml")).unwrap();
    let mut score = import(&file).unwrap().score;
    let is_guitar = |t: &&mut model::Track| {
        t.instrument.kind == InstrumentKind::Fretted && !t.staves[0].tuning.is_empty()
    };
    for track in &mut score.tracks {
        track.notation = model::Notation::default();
        let bars = track.staves.iter_mut().flat_map(|s| &mut s.bars);
        for beat in bars.flat_map(|b| &mut b.voices).flat_map(|v| &mut v.beats) {
            beat.marks.octave = None;
        }
    }
    let lost =
        |score: &Score, staves| issues(score, None, staves).contains(&ExportIssue::OctaveSigns);
    assert!(!lost(&score, Staves::Tab));
    let guitar = score.tracks.iter_mut().find(is_guitar).unwrap();
    guitar.staves[0].bars[0].voices[0].beats[0].marks.octave = Some(model::OctaveSign::Up8);
    assert!(lost(&score, Staves::Tab));
    assert!(!lost(&score, Staves::Standard));
    let mut shown = |standard, tab, slash| {
        let guitar = score.tracks.iter_mut().find(is_guitar).unwrap();
        guitar.notation = model::Notation {
            standard,
            tab,
            slash,
        };
        lost(&score, Staves::Shown)
    };
    assert!(shown(false, true, false));
    assert!(!shown(true, true, false));
    assert!(!shown(false, true, true));
}

/// The export stops when it is told to, and writes only the chosen tracks and staves.
#[test]
fn tracks_and_staves_can_be_chosen() {
    let measure = |pitch| {
        format!(
            "<measure>{}{}</measure>",
            attributes(""),
            note(pitch, 8, "")
        )
    };
    let parts = [part("P1", &measure("C4")), part("P2", &measure("E4"))];
    let score = import_text(&song(&parts)).unwrap().score;
    assert!(io_musicxml::export(score.clone(), None, Staves::Shown, &mut |_| false).is_none());
    let one = io_musicxml::export(score, Some(&[1]), Staves::Shown, &mut |_| true).unwrap();
    let one = import_text(&one).unwrap().score;
    let names: Vec<_> = one.tracks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Part 2"]);
}

/// A note that lasts to the end of the bar, for a time that no note values make: what stands for
/// it isn't longer, so that nothing changes when the song is written and read again (#770).
#[test]
fn a_length_without_note_values_stays_in_its_bar() {
    let tuplet = "<type>256th</type><dot/><time-modification><actual-notes>7</actual-notes>\
                  <normal-notes>4</normal-notes></time-modification>";
    // A quarter is 10752 long, the bar 26880.
    let measure = format!(
        "<measure number=\"1\"><attributes><divisions>10752</divisions><time><beats>5</beats>\
         <beat-type>8</beat-type></time></attributes>{}{}{}</measure>",
        note("C4", 144, tuplet),
        note("D4", 672, "<type>64th</type>"),
        note("E4", 26064, ""),
    );
    let once = import_text(&song(&[part("P1", &measure)])).unwrap().score;
    let durations = |score: &Score| -> Vec<_> {
        let voice = &score.tracks[0].staves[0].bars[0].voices[0];
        voice.beats.iter().map(|b| b.duration).collect()
    };
    let lengths = durations(&once).into_iter().map(|d| d.length());
    let total = lengths.fold(Rational::ZERO, |a, b| a + b);
    let bar = Rational::new(5, 8);
    assert!(
        total <= bar && bar - total < Rational::new(1, 64),
        "{total}"
    );
    let twice = import_text(&export(&once)).unwrap().score;
    assert_eq!(durations(&twice), durations(&once));
}

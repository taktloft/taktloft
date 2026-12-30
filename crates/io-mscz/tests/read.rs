// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the elements of a MuseScore file become.

mod common;

use common::{PIANO, beats, chord, end, file, first, guitar, issues, note, start};
use io_mscz::{Error, import};
use model::{
    Bend, DirectionJump, Fade, FermataKind, Grace, Hairpin, ImportIssue, NotePitch, Pedal, Slap,
    StrokeDirection, StrokeKind, slide,
};

use timing::Rational;

const WHOLE_REST: &str =
    "<Rest><durationType>measure</durationType><duration>4/4</duration></Rest>";

fn fretted(note: &model::Note) -> (u8, u8) {
    match note.pitch {
        NotePitch::Fretted { string, fret } => (string, fret),
        ref other => panic!("not on a string: {other:?}"),
    }
}

/// The points of a bend: time and hundredths of a whole tone, rounded.
fn points(bend: Option<Bend>) -> [(i32, i32); 2] {
    let bend = bend.unwrap();
    let round = |p: (f32, f32)| (p.0.round() as i32, p.1.round() as i32);
    [round(bend.origin), round(bend.destination)]
}

fn guitar_bend(kind: u8, fraction: &str, more: &str) -> String {
    let content = format!("<guitarBendType>{kind}</guitarBendType>{more}");
    start("GuitarBend", &content, 0, fraction)
}

#[test]
fn bends_to_other_notes_become_one_bent_note() {
    // Up a whole tone and back; the notes in between are written on other strings.
    let bar = [
        chord("quarter", &note(2, 7, &guitar_bend(0, "1/4", ""))),
        chord(
            "quarter",
            &note(
                1,
                5,
                &format!("{}{}", end("GuitarBend"), guitar_bend(0, "1/4", "")),
            ),
        ),
        chord(
            "half",
            &note(2, 7, &format!("{}<ghost>1</ghost>", end("GuitarBend"))),
        ),
    ]
    .concat();
    let song = guitar("4.40", &[&bar]);
    assert!(song.report.is_empty());
    let beats = beats(&song.score, 0);
    let notes: Vec<_> = beats.iter().map(|b| &b.notes[0]).collect();
    assert!(notes.iter().all(|n| fretted(n) == (3, 7)));
    assert_eq!(
        [notes[0].tied, notes[1].tied, notes[2].tied],
        [false, true, true]
    );
    assert_eq!(points(notes[0].effects.bend), [(0, 0), (100, 100)]);
    assert_eq!(points(notes[1].effects.bend), [(0, 100), (100, 0)]);
    assert_eq!(notes[2].effects.bend, None);
    // The brackets only say that it is not played again.
    assert!(!notes[2].effects.ghost);
}

#[test]
fn bends_before_the_beat() {
    let grace = |kind| {
        let bend = guitar_bend(kind, "0/1", "");
        format!(
            "<Chord><durationType>eighth</durationType><acciaccatura/>{}</Chord>",
            note(2, 7, &bend)
        )
    };
    let main = chord("whole", &note(2, 9, &end("GuitarBend")));
    let pre = guitar("4.40", &[&format!("{}{main}", grace(1))]);
    assert_eq!(beats(&pre.score, 0).len(), 1);
    let note = first(&pre);
    assert_eq!((fretted(note), note.tied), ((3, 7), false));
    assert_eq!(note.effects.bend.unwrap().origin.1, 100.0);

    let quick = guitar("4.40", &[&format!("{}{main}", grace(2))]);
    assert_eq!(beats(&quick.score, 0).len(), 1);
    assert_eq!(points(first(&quick).effects.bend), [(0, 0), (15, 100)]);
}

#[test]
fn slight_bends_and_times_of_bends() {
    let slight = guitar(
        "4.40",
        &[&chord("whole", &note(3, 5, &guitar_bend(3, "0/1", "")))],
    );
    assert_eq!(points(first(&slight).effects.bend), [(0, 0), (100, 25)]);

    let times = "<bendStartTimeFactor>0.25</bendStartTimeFactor>\
                 <bendEndTimeFactor>0.5</bendEndTimeFactor>";
    let bar = chord("half", &note(3, 5, &guitar_bend(0, "1/2", times)))
        + &chord("half", &note(3, 6, &end("GuitarBend")));
    let timed = guitar("4.40", &[&bar]);
    assert_eq!(points(first(&timed).effects.bend), [(25, 0), (50, 50)]);

    // Without its end it is no bend.
    let lost = guitar(
        "4.40",
        &[&chord("whole", &note(3, 5, &guitar_bend(0, "1/2", "")))],
    );
    assert_eq!(first(&lost).effects.bend, None);
}

#[test]
fn harmonics_are_one_note() {
    let two = |fret: i32, above: i32, line: &str| {
        let pitch = 50 + fret;
        let high = format!(
            "<Note><pitch>{}</pitch><head>diamond</head><fret>{fret}</fret><string>3</string></Note>",
            pitch + above
        );
        let line = match line {
            "" => String::new(),
            text => start(
                "HarmonicMark",
                &format!("<beginText>{text}</beginText>"),
                0,
                "1/1",
            ),
        };
        let song = guitar(
            "4.40",
            &[&(line + &chord("whole", &(note(3, fret, "<play>0</play>") + &high)))],
        );
        assert_eq!(beats(&song.score, 0)[0].notes.len(), 1);
        assert_eq!(fretted(first(&song)), (2, fret as u8));
        let harmonic = first(&song).effects.harmonic.clone().unwrap();
        (harmonic.kind, harmonic.fret)
    };
    let named = |kind: &str, fret| (kind.to_string(), fret);
    assert_eq!(two(2, 12, "AH"), named("Artificial", 12.0));
    assert_eq!(two(2, 24, ""), named("Artificial", 5.0));
    assert_eq!(two(2, 28, "PH"), named("Pinch", 4.0));
    assert_eq!(two(5, 19, "SH"), named("Semi", 7.0));
    assert_eq!(two(5, 19, ""), named("Natural", 5.0));
    assert_eq!(two(12, 12, "TH"), named("Tap", 12.0));

    // On its own: a natural one, whatever pitch the file says.
    let alone =
        "<Note><pitch>62</pitch><head>diamond_old</head><fret>7</fret><string>3</string></Note>";
    let song = guitar("4.40", &[&chord("whole", alone)]);
    assert_eq!(fretted(first(&song)), (2, 7));
    let harmonic = first(&song).effects.harmonic.clone().unwrap();
    assert_eq!((harmonic.kind.as_str(), harmonic.fret), ("Natural", 7.0));

    let line = start("HarmonicMark", "<beginText>P.H.</beginText>", 0, "1/1");
    let song = guitar("4.40", &[&(line + &chord("whole", &note(3, 5, "")))]);
    assert_eq!(
        first(&song).effects.harmonic.as_ref().unwrap().kind,
        "Pinch"
    );
}

#[test]
fn lines_change_the_notes_under_them() {
    // From the second beat to the first one of the next measure.
    let quarter = |fret| chord("quarter", &note(2, fret, ""));
    let one = [
        quarter(0),
        start("PalmMute", "", 1, "-1/4"),
        start("LetRing", "", 0, "1/4"),
        quarter(1),
        quarter(2),
        quarter(3),
    ]
    .concat();
    let two = [
        end("PalmMute"),
        quarter(4),
        quarter(5),
        quarter(6),
        quarter(7),
    ]
    .concat();
    let song = guitar("3.01", &[&one, &two]);
    let muted = |bar| -> Vec<bool> {
        let notes = beats(&song.score, bar)
            .iter()
            .map(|b| b.notes[0].effects.palm_mute);
        notes.collect()
    };
    assert_eq!(muted(0), [false, true, true, true]);
    assert_eq!(muted(1), [false; 4]);
    let rung: Vec<bool> = beats(&song.score, 0)
        .iter()
        .map(|b| b.notes[0].effects.let_ring)
        .collect();
    assert_eq!(rung, [false, true, false, false]);
}

#[test]
fn slurs_on_a_string_are_hammer_ons() {
    let slur = start("Slur", "", 0, "3/4");
    let bar = [
        format!(
            "<Chord>{slur}<durationType>quarter</durationType>{}</Chord>",
            note(2, 5, "")
        ),
        chord("quarter", &note(2, 7, "")),
        chord("quarter", &note(2, 5, "")),
        format!(
            "<Chord>{}<durationType>quarter</durationType>{}</Chord>",
            end("Slur"),
            note(2, 9, "")
        ),
    ]
    .concat();
    let song = guitar("4.40", &[&bar]);
    let joined: Vec<bool> = beats(&song.score, 0)
        .iter()
        .map(|b| b.notes[0].effects.hammer_pull)
        .collect();
    assert_eq!(joined, [true, true, true, false]);
    assert!(song.report.is_empty());
    // To another string there is none.
    let other = guitar(
        "4.40",
        &[&bar.replacen(&note(2, 7, ""), &note(1, 3, ""), 1)],
    );
    assert!(!beats(&other.score, 0)[0].notes[0].effects.hammer_pull);
    let legato: Vec<bool> = beats(&other.score, 0)
        .iter()
        .map(|b| b.marks.legato)
        .collect();
    assert_eq!(legato, [true, true, false, false]);
    assert!(other.report.is_empty());
}

#[test]
fn fermatas() {
    let sign = |name: &str| format!("<Fermata><subtype>{name}</subtype></Fermata>");
    let half = |fret| chord("half", &note(2, fret, ""));
    let rest = "<Rest><durationType>half</durationType></Rest>";
    let bar = sign("fermataShortAbove") + &half(5) + &sign("fermataLongBelow") + rest;
    // Before version 3, and one over the bar line at the end.
    let old = "<Articulation><subtype>ufermata</subtype></Articulation>";
    let second = chord("whole", &(old.to_string() + &note(2, 5, ""))) + &sign("fermataAbove");
    let song = guitar("4.40", &[&bar, &second]);
    let found: Vec<Vec<_>> = song
        .score
        .master_bars
        .iter()
        .map(|b| b.fermatas.iter().map(|f| (f.offset, f.kind)).collect())
        .collect();
    let half = Rational::new(1, 2);
    assert_eq!(
        found,
        [
            vec![
                (Rational::ZERO, FermataKind::Short),
                (half, FermataKind::Long)
            ],
            vec![(Rational::ZERO, FermataKind::Medium)],
        ]
    );
    assert_eq!(issues(&song), [(ImportIssue::Fermatas, 1)]);
}

#[test]
fn marks_of_chords() {
    let song = |content: &str| guitar("4.40", &[&chord("whole", content)]);
    let marked = |subtype: &str| {
        let mark = format!("<Articulation><subtype>{subtype}</subtype></Articulation>");
        song(&(mark + &note(2, 5, "")))
    };
    let beat = |subtype: &str| beats(&marked(subtype).score, 0)[0].clone();
    assert_eq!(beat("Slap").marks.slap, Some(Slap::Slap));
    assert_eq!(beat("Pop").marks.slap, Some(Slap::Pop));
    assert!(beat("Tap").notes[0].effects.tapped);
    assert_eq!(beat("guitarFadeIn").marks.fade, Some(Fade::In));
    assert_eq!(beat("fadeout").marks.fade, Some(Fade::Out));
    assert_eq!(beat("volumeswell").marks.fade, Some(Fade::VolumeSwell));
    let stroke = |subtype| beat(subtype).stroke.unwrap().direction;
    assert_eq!(stroke("stringsUpBow"), StrokeDirection::Up);
    assert_eq!(stroke("stringsDownBow"), StrokeDirection::Down);
    assert_eq!(
        issues(&marked("ornamentMordent")),
        [(ImportIssue::Ornaments, 1)]
    );
    assert!(beat("ornamentTrill").notes[0].effects.trill.is_some());

    let strummed = |subtype: u8| {
        let mark = format!("<Arpeggio><subtype>{subtype}</subtype></Arpeggio>");
        let song = song(&(note(3, 2, "") + &note(2, 0, "") + &mark));
        let stroke = beats(&song.score, 0)[0].stroke.unwrap();
        (
            stroke.direction,
            matches!(stroke.kind, StrokeKind::Brush { .. }),
        )
    };
    // Like the hand: a downstroke begins at the lowest string.
    let low_first = strummed(4).0;
    assert_ne!(strummed(5).0, low_first);
    assert!(strummed(4).1 && strummed(5).1);
    assert!(!strummed(0).1 && !strummed(2).1);

    let bar = "<TremoloBar><point time=\"0\" pitch=\"0\"/><point time=\"60\" pitch=\"-100\"/></TremoloBar>";
    let dive = guitar(
        "3.01",
        &[&(bar.to_string() + &chord("whole", &note(2, 5, "")))],
    );
    assert_eq!(
        points(beats(&dive.score, 0)[0].marks.whammy),
        [(0, 0), (100, -100)]
    );
    let line = start("WhammyBar", "", 0, "1/1");
    let line = guitar("4.40", &[&(line + &chord("whole", &note(2, 5, "")))]);
    assert_eq!(issues(&line), [(ImportIssue::TremoloBar, 1)]);
}

#[test]
fn marks_of_notes() {
    let with = |version: &str, more: &str| {
        first(&guitar(version, &[&chord("whole", &note(2, 5, more))]))
            .effects
            .clone()
    };
    // In 3.x a ghost note is a dead one; from 4.0 on it is one in brackets.
    assert!(with("3.02", "<ghost>1</ghost>").dead);
    assert!(with("4.40", "<ghost>1</ghost>").ghost);
    assert!(with("4.40", "<dead>1</dead>").dead);
    assert!(
        with(
            "3.02",
            "<Symbol><name>noteheadParenthesisLeft</name></Symbol>"
        )
        .ghost
    );
    let line = |subtype| {
        let line = format!("<ChordLine><subtype>{subtype}</subtype></ChordLine>");
        with("4.40", &line).slide_flags
    };
    assert_eq!(line("1"), slide::OUT_DOWN);
    assert_eq!(line("doit"), slide::OUT_UP);
    assert_eq!(line("3"), slide::IN_FROM_ABOVE);
    assert_eq!(line("scoop"), slide::IN_FROM_BELOW);
    let finger = guitar(
        "4.40",
        &[&chord(
            "whole",
            &note(2, 5, "<Fingering><text>1</text></Fingering>"),
        )],
    );
    assert_eq!(issues(&finger), [(ImportIssue::Fingering, 1)]);
}

#[test]
fn grace_notes_before_and_after() {
    let grace = |kind: &str, fret| {
        format!(
            "<Chord><durationType>16th</durationType><{kind}/>{}</Chord>",
            note(2, fret, "")
        )
    };
    // The ones after a note are written before it.
    let bar = [
        grace("acciaccatura", 1),
        grace("grace16after", 3),
        chord("half", &note(2, 2, "")),
        grace("appoggiatura", 4),
        chord("half", &note(2, 5, "")),
    ]
    .concat();
    let song = guitar("4.40", &[&bar]);
    let all: Vec<_> = beats(&song.score, 0)
        .iter()
        .map(|b| (fretted(&b.notes[0]).1, b.grace))
        .collect();
    let (short, long) = (Some(Grace::BeforeBeat), Some(Grace::OnBeat));
    assert_eq!(
        all,
        [(1, short), (2, None), (3, short), (4, long), (5, None)]
    );
}

/// The outermost tuplet and what is inside it (#181).
#[test]
fn tuplets_in_tuplets() {
    use model::{Ratio, Tuplet};
    let open = |actual: u8, normal: u8| {
        format!(
            "<Tuplet><normalNotes>{normal}</normalNotes><actualNotes>{actual}</actualNotes></Tuplet>"
        )
    };
    let end = "<endTuplet/>";
    let eighth = chord("eighth", &note(4, 1, ""));
    let small = |count| chord("16th", &note(4, 1, "")).repeat(count);
    let rest = "<Rest><durationType>16th</durationType></Rest>";
    let read = |bar: String| -> (bool, Vec<Option<Tuplet>>) {
        let song = guitar("4.40", &[&bar]);
        let tuplets = beats(&song.score, 0).iter().map(|b| b.duration.tuplet);
        (song.report.is_empty(), tuplets.collect())
    };
    let five = Tuplet::new(5, 4);
    let nested = Some(Tuplet::new(3, 2).inside(Ratio::new(5, 4)));
    let (clean, all) = read(format!(
        "{}{eighth}{}{}{rest}{end}{}{end}{}",
        open(5, 4),
        open(3, 2),
        small(2),
        eighth.repeat(3),
        chord("half", &note(4, 1, "")),
    ));
    let (outer, plain) = (Some(five), None);
    assert!(clean);
    assert_eq!(
        all,
        [outer, nested, nested, nested, outer, outer, outer, plain]
    );
    // One around it that changes nothing, and three in one another: the inner two are one.
    let (_, all) = read(format!(
        "{}{}{}{end}{end}",
        open(4, 4),
        open(5, 4),
        small(1)
    ));
    assert_eq!(all[0], Some(five));
    let (_, all) = read(format!(
        "{}{}{}{}{end}{end}{end}",
        open(3, 2),
        open(5, 4),
        open(3, 2),
        small(1)
    ));
    assert_eq!(all[0], Some(Tuplet::new(15, 8).inside(Ratio::new(3, 2))));
}

#[test]
fn voices_places_and_tuplets() {
    // The second voice begins on the third beat; a quintuplet in it.
    let five = "<Tuplet><normalNotes>4</normalNotes><actualNotes>5</actualNotes></Tuplet>";
    let two = format!(
        "<location><fractions>1/2</fractions></location>{five}{}<endTuplet/>{}",
        chord("eighth", &note(4, 1, "")).repeat(5),
        ""
    );
    let measure = format!("<Measure><voice>{WHOLE_REST}</voice><voice>{two}</voice></Measure>");
    let song = import(file("3.01", common::GUITAR, &measure).as_bytes()).unwrap();
    assert!(song.report.is_empty(), "{:?}", song.report);
    let bar = &song.score.tracks[0].staves[0].bars[0];
    let voice = bar
        .voices
        .iter()
        .find(|v| v.beats.iter().any(|b| !b.notes.is_empty()));
    let beats = &voice.unwrap().beats;
    let notes: Vec<_> = beats.iter().filter(|b| !b.notes.is_empty()).collect();
    assert_eq!(notes.len(), 5);
    let tuplet = notes[0].duration.tuplet.unwrap();
    assert_eq!((tuplet.actual, tuplet.normal), (5, 4));
    assert_eq!(beats.len(), 6);
}

#[test]
fn songs_with_jumps_tempo_and_texts() {
    let bar = |before: &str, inside: &str| {
        format!("<Measure>{before}<voice>{inside}{WHOLE_REST}</voice></Measure>")
    };
    let tempo =
        "<Tempo><tempo>1.5</tempo><text>Slow <sym>metNoteQuarterUp</sym> = 90</text></Tempo>";
    let staff = [
        bar("", &format!("<TimeSig><sigN>4</sigN><sigD>4</sigD></TimeSig>{tempo}<SystemText><swing unit=\"eighth\" ratio=\"66\"/><text>Swing</text></SystemText>")),
        bar("<Marker><text><sym>segno</sym></text><label>segno</label></Marker>", ""),
        bar("<Marker><text>To Coda</text><label>coda</label></Marker>", "<BarLine><subtype>double</subtype></BarLine>"),
        bar("<Jump><text>D.S. al Coda</text><jumpTo>segno</jumpTo><playUntil>coda</playUntil><continueAt>codab</continueAt></Jump>", ""),
        bar("<Marker><text>c</text><label>codab</label></Marker>", ""),
    ]
    .concat();
    let song = import(file("3.01", common::GUITAR, &staff).as_bytes()).unwrap();
    assert!(song.report.is_empty(), "{:?}", song.report);
    let bars = &song.score.master_bars;
    assert_eq!(bars[1].targets.len(), 1);
    assert_eq!(bars[2].jumps, [DirectionJump::DaCoda]);
    assert!(bars[2].double_bar);
    assert_eq!(bars[3].jumps, [DirectionJump::DalSegnoAlCoda]);
    assert_eq!(bars[4].targets.len(), 1);
    assert_ne!(bars[0].triplet_feel, model::TripletFeel::None);
    let tempo = &song.score.tempo_changes[0];
    assert_eq!(
        (tempo.quarters_per_minute, tempo.text.as_str()),
        (90.0, "Slow")
    );

    let odd = bar("<Jump><jumpTo>nowhere</jumpTo></Jump>", "");
    let odd = import(file("3.01", common::GUITAR, &odd).as_bytes()).unwrap();
    assert_eq!(issues(&odd), [(ImportIssue::NavigationMarks, 1)]);
}

/// The pedal lines of a piano (#238): one that begins where another ends is a change.
#[test]
fn a_pianos_pedal_and_fingers() {
    let key = |more: &str| chord("quarter", &format!("<Note>{more}<pitch>60</pitch></Note>"));
    let pedal = |measures, fraction| start("Pedal", "", measures, fraction);
    let first = [
        pedal(0, "1/2"),
        key("<Fingering><text>4</text></Fingering>"),
        key("<Fingering><text>x</text></Fingering>"),
        end("Pedal"),
        pedal(1, "-1/2"),
        key("").repeat(2),
    ];
    let second = [
        end("Pedal"),
        pedal(0, "1/4"),
        key(""),
        end("Pedal"),
        key("").repeat(3),
    ];
    let voice = |content: String| format!("<Measure><voice>{content}</voice></Measure>");
    let staff = voice(first.concat()) + &voice(second.concat());
    let song = import(file("4.40", PIANO, &staff).as_bytes()).unwrap();
    let pedals = |bar| -> Vec<_> {
        beats(&song.score, bar)
            .iter()
            .map(|b| b.marks.pedal)
            .collect()
    };
    let (down, change, up) = (Some(Pedal::Down), Some(Pedal::Change), Some(Pedal::Up));
    assert_eq!(pedals(0), [down, None, change, None]);
    assert_eq!(pedals(1), [change, up, None, None]);
    let fingers = beats(&song.score, 0)
        .iter()
        .map(|b| b.notes[0].effects.finger);
    assert_eq!(fingers.collect::<Vec<_>>(), [Some(4), None, None, None]);
    // Letters are for the right hand of a guitarist.
    assert_eq!(issues(&song), [(ImportIssue::Fingering, 1)]);
}

#[test]
fn hairpins_dynamics_and_chord_names() {
    let quarter = chord("quarter", &note(2, 0, ""));
    let bar = [
        "<Dynamic><subtype>p</subtype></Dynamic>".to_string(),
        start("HairPin", "<subtype>0</subtype>", 0, "1/2"),
        "<Harmony><root>13</root><name>maj7</name><base>17</base></Harmony>".to_string(),
        quarter.clone(),
        quarter.clone(),
        end("HairPin"),
        "<FretDiagram><strings>6</strings><fretDiagram><string no=\"0\"><marker>cross</marker>\
         </string><string no=\"1\"><marker>circle</marker></string><string no=\"2\">\
         <dot fret=\"2\">normal</dot></string><barre start=\"3\" end=\"-1\">1</barre></fretDiagram>\
         <Harmony><root>17</root><name>x</name></Harmony></FretDiagram>"
            .to_string(),
        quarter.repeat(2),
    ]
    .concat();
    let song = guitar("4.40", &[&bar]);
    let beats = beats(&song.score, 0);
    assert_eq!(beats[0].dynamic, model::Dynamic::P);
    let pins: Vec<_> = beats.iter().map(|b| b.marks.hairpin).collect();
    let louder = Some(Hairpin::Crescendo);
    assert_eq!(pins, [louder, louder, None, None]);
    let chords = &song.score.tracks[0].staves[0].chords;
    assert_eq!(chords[0].name, "Fmaj7/A");
    assert_eq!(chords[1].name, "Ax");
    let frets = [None, Some(0), Some(2), Some(1), Some(1), Some(1)];
    assert_eq!(chords[1].diagram.frets, frets);
}

#[test]
fn measures_that_repeat_others() {
    let same = |count: u8| format!("<MeasureRepeat><subtype>{count}</subtype></MeasureRepeat>");
    let one = chord("whole", &note(2, 1, ""));
    let two = chord("whole", &note(2, 2, ""));
    let song = guitar("4.40", &[&one, &same(1), &two, WHOLE_REST, &same(2)]);
    assert_eq!(issues(&song), []);
    let staff = &song.score.tracks[0].staves[0];
    let signs: Vec<_> = (0..5).map(|bar| song.score.simile(staff, bar)).collect();
    use model::Simile::{DoubleFirst, DoubleSecond, Single};
    // The sign stands in the second one of two measures.
    let double = [Some(DoubleFirst), Some(DoubleSecond)];
    assert_eq!(signs, [None, Some(Single), None, double[0], double[1]]);
    // One for more measures is written out.
    let four = [
        &one,
        &two,
        &one,
        &two,
        &same(4),
        WHOLE_REST,
        WHOLE_REST,
        WHOLE_REST,
    ];
    let song = guitar("4.40", &four);
    assert_eq!(issues(&song), [(ImportIssue::SimileMarks, 1)]);
    let frets = |bar| {
        beats(&song.score, bar)
            .iter()
            .flat_map(|b| &b.notes)
            .map(|n| fretted(n).1)
            .collect::<Vec<_>>()
    };
    assert_eq!((frets(4), frets(5)), (vec![1], vec![2]));
    assert_eq!((frets(6), frets(7)), (vec![1], vec![2]));
    let old = guitar(
        "3.01",
        &[
            &one,
            "<RepeatMeasure><durationType>measure</durationType><duration>4/4</duration></RepeatMeasure>",
        ],
    );
    let sign = old.score.simile(&old.score.tracks[0].staves[0], 1);
    assert_eq!(sign, Some(Single));
}

/// Guitar Pro files opened in MuseScore 4 have the strings an octave higher.
#[test]
fn strings_are_tuned_by_the_notes() {
    let text = file(
        "4.40",
        common::GUITAR,
        &format!(
            "<Measure><voice>{}</voice></Measure>",
            chord("whole", &note(2, 7, ""))
        ),
    );
    let mut higher = text.clone();
    for string in [64, 59, 55, 50, 45, 40] {
        higher = higher.replace(
            &format!("<string>{string}</string>"),
            &format!("<string>{}</string>", string + 12),
        );
    }
    assert_ne!(text, higher);
    let (a, b) = (
        import(text.as_bytes()).unwrap(),
        import(higher.as_bytes()).unwrap(),
    );
    assert_eq!(a.score, b.score);
    assert_eq!(b.score.tracks[0].staves[0].tuning, [40, 45, 50, 55, 59, 64]);
    // Without a note the written octave is the only sign of it.
    let empty = higher.replace(&note(2, 7, ""), "").replace(
        "<Instrument>",
        "<Instrument><transposeChromatic>-12</transposeChromatic>",
    );
    let empty = import(empty.as_bytes()).unwrap();
    assert_eq!(
        empty.score.tracks[0].staves[0].tuning,
        [40, 45, 50, 55, 59, 64]
    );
}

#[test]
fn other_instruments_keep_their_pitches() {
    let staff = format!(
        "<Measure len=\"1/4\"><voice><KeySig><accidental>2</accidental></KeySig>{}</voice></Measure>\
         <Measure><voice>{WHOLE_REST}</voice></Measure>",
        chord(
            "quarter",
            "<Note><pitch>61</pitch><tpc>21</tpc></Note><Lyrics><no>1</no><text>la</text></Lyrics>"
        )
    );
    let piano = import(file("3.01", PIANO, &staff).as_bytes()).unwrap();
    // The pickup bar is as long as its note.
    assert!(piano.score.is_pickup(0));
    assert_eq!(piano.score.bar_length(0).to_f64(), 0.25);
    let sung = beats(&piano.score, 0).last().unwrap();
    assert_eq!(sung.notes[0].pitch, NotePitch::Pitched { midi: 61 });
    assert_eq!(sung.lyrics, ["", "la"]);
    assert_eq!(piano.score.master_bars[0].key_signature.accidentals, 2);
    assert_eq!(issues(&piano), []);
    assert!(piano.score.tracks[0].staves[0].bars[1].voices.is_empty());

    // A trumpet in B flat: written in D, it sounds in C. MuseScore 4 says how it sounds.
    let trumpet = PIANO.replace(
        "</longName>",
        "</longName><transposeChromatic>-2</transposeChromatic>",
    );
    let key = |version, sign: &str| {
        let staff = staff.replace("<accidental>2</accidental>", sign);
        let song = import(file(version, &trumpet, &staff).as_bytes()).unwrap();
        assert!(issues(&song).contains(&(ImportIssue::Transposition, 1)));
        song.score.master_bars[0].key_signature.accidentals
    };
    assert_eq!(key("3.01", "<accidental>2</accidental>"), 0);
    assert_eq!(
        key("4.40", "<concertKey>0</concertKey><actualKey>2</actualKey>"),
        0
    );
}

#[test]
fn a_measure_that_is_far_too_long() {
    let long = "<location><fractions>60/1</fractions></location>".repeat(2);
    let text = file(
        "3.01",
        PIANO,
        &format!("<Measure><voice>{long}</voice></Measure>"),
    );
    assert!(matches!(import(text.as_bytes()), Err(Error::Damaged(_))));
}

/// Slurs between other notes, slashes, both vibratos, a rasgueado and a pick scrape (#176, #185).
#[test]
fn guitar_lines_and_slashes() {
    use model::{Rasgueado, Vibrato};
    let vibrato = |kind: &str| start("Vibrato", &format!("<subtype>{kind}</subtype>"), 0, "1/4");
    let bar = [
        vibrato("guitarVibratoWide"),
        chord("quarter", &note(2, 5, "")),
        end("Vibrato"),
        vibrato("vibratoSawtooth"),
        chord("quarter", &note(2, 5, "<head>slash</head>")),
        end("Vibrato"),
        start("Rasgueado", "", 0, "1/4"),
        chord("quarter", &note(2, 5, "")),
        end("Rasgueado"),
        start("PickScrape", "", 0, "1/4"),
        chord("quarter", &note(2, 5, "")),
        end("PickScrape"),
    ]
    .concat();
    let whole = chord("whole", &note(2, 5, ""));
    let slashes = format!("{whole}</voice><slashStyle>1</slashStyle><voice>");
    let song = guitar("4.40", &[&bar, &slashes]);
    assert!(song.report.is_empty(), "{:?}", issues(&song));
    let first = beats(&song.score, 0);
    let hand: Vec<_> = first.iter().map(|b| b.notes[0].effects.vibrato).collect();
    assert_eq!(hand, [Some(Vibrato::Wide), None, None, None]);
    let bar: Vec<_> = first.iter().map(|b| b.marks.bar_vibrato).collect();
    assert_eq!(bar, [None, Some(Vibrato::Slight), None, None]);
    let slashed: Vec<bool> = first.iter().map(|b| b.marks.slashed).collect();
    assert_eq!(slashed, [false, true, false, false]);
    assert_eq!(first[2].marks.rasgueado, Some(Rasgueado::ALL[0]));
    assert_eq!(first[2].marks.rasgueado.unwrap().name(), "ii_1");
    assert_eq!(first[3].notes[0].effects.slide_flags, slide::SCRAPE_DOWN);
    assert!(beats(&song.score, 1)[0].marks.slashed);
}

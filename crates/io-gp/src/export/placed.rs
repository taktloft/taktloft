// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of how bars of single tracks are cut at the song's bar lines, how notes without strings
//! are put on some, and what the song's head says.

use std::collections::BTreeSet;

use model::{
    Bar, Beat, Clef, Duration, ExportIssue, Grace, LocalBar, MeterRegion, NotePitch, NoteValue,
    Score, Staff, Voice, instruments,
};
use timing::{Rational, TimeSignature};

use super::details::{Song, techniques};
use super::fit::{Issues, fit};
use super::regions::{bars, values};
use super::strings::{onto_strings, tuning_for};

use NoteValue::{Eighth, Half, Quarter, Whole};

/// A beat with this pitch, or a rest.
fn beat(song: &mut Song, value: NoteValue, midi: Option<u8>) -> Beat {
    let note = |midi| song.note(NotePitch::Pitched { midi }, |_| ());
    let notes = midi.map(note).into_iter().collect();
    song.beat(value, notes)
}

fn bar(song: &mut Song, clef: Clef, voices: &[(u8, &[(NoteValue, u8)])]) -> Bar {
    let mut of = |&(value, midi): &(NoteValue, u8)| beat(song, value, (midi > 0).then_some(midi));
    let voices = voices.iter().map(|&(slot, beats)| Voice {
        slot,
        beats: beats.iter().map(&mut of).collect(),
    });
    let voices = voices.collect();
    Bar {
        simile: None,
        clef_octave: None,
        clef,
        voices,
    }
}

/// Lengths and pitches, `-` for a rest, `~` for a note that is held and `!` for a beat
/// that stops what rings.
fn text(bars: &[Bar]) -> Vec<String> {
    let of = |beat: &Beat| {
        let length = beat.bar_fill();
        let (n, d) = (length.num(), length.den());
        let note = beat.notes.first().map_or("-".to_string(), |note| {
            let NotePitch::Pitched { midi } = note.pitch else {
                panic!("{note:?}");
            };
            format!("{midi}{}", if note.tied { "~" } else { "" })
        });
        let end = if beat.marks.ring_break { "!" } else { "" };
        format!("{note}:{n}/{d}{end}")
    };
    let voice = |voice: &Voice| {
        let beats: Vec<String> = voice.beats.iter().map(of).collect();
        format!("{}[{}]", voice.slot, beats.join(" "))
    };
    let bar = |bar: &Bar| {
        let voices: Vec<String> = bar.voices.iter().map(voice).collect();
        format!("{:?} {}", bar.clef, voices.join(" "))
            .trim()
            .to_string()
    };
    bars.iter().map(bar).collect()
}

/// Four bars of 4/4 with a whole note each, of which the second and third have the bars that
/// `local` makes; answers with the staff's bars as they are written.
fn regions(
    (first, last): (usize, usize),
    local: impl FnOnce(&mut Song) -> Vec<(u8, Bar)>,
) -> (Vec<String>, BTreeSet<ExportIssue>) {
    let mut song = Song::default();
    let mut score = techniques();
    let mut fourth = score.master_bars[2].clone();
    fourth.id = beat(&mut song, Whole, None).id;
    fourth.id.origin = 99;
    score.master_bars.push(fourth);
    let four = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    for bar in &mut score.master_bars {
        bar.time_signature = four;
    }
    // The staff's own fourth bar is missing.
    let own = [50, 51, 52].map(|midi| bar(&mut song, Clef::Bass, &[(0, &[(Whole, midi)])]));
    let mut id = beat(&mut song, Whole, None).id;
    let mut next = || {
        id.counter += 1000;
        id
    };
    let region = MeterRegion {
        id: next(),
        first_bar: score.master_bars[first].id,
        last_bar: score.master_bars[last].id,
        bars: local(&mut song)
            .into_iter()
            .map(|(numerator, bar)| LocalBar {
                id: next(),
                time_signature: TimeSignature {
                    numerator,
                    denominator: 4,
                },
                bar,
            })
            .collect(),
    };
    let staff = &mut score.tracks[1].staves[0];
    staff.bars = own.into();
    staff.regions = vec![region];
    let staff: Staff = staff.clone();
    let mut issues = Issues::default();
    let out = bars(&score, &staff, &mut issues);
    (text(&out), issues.0)
}

#[test]
fn own_bars_are_cut_at_the_songs_bar_lines() {
    // 5/4 and 3/4 over two bars of 4/4.
    let (bars, issues) = regions((1, 2), |song| {
        let five = [(0, &[(Quarter, 60), (Half, 61), (Half, 62)][..])];
        let three = [
            (0, &[(Half, 63), (Quarter, 64)][..]),
            (2, &[(Quarter, 0), (Quarter, 65)][..]),
        ];
        let mut five = bar(song, Clef::Treble, &five);
        five.voices[0].beats[2].marks.ring_break = true;
        vec![(5, five), (3, bar(song, Clef::Alto, &three))]
    });
    assert_eq!(
        bars,
        [
            "Bass 0[50:1/1]",
            "Treble 0[60:1/4 61:1/2 62:1/4]",
            "Alto 0[62~:1/4! 63:1/2 64:1/4] 2[-:1/4 -:1/4 65:1/4]",
            "Bass"
        ]
    );
    assert_eq!(issues, BTreeSet::from([ExportIssue::MeterRegions]));
}

#[test]
fn notes_behind_the_end_of_their_own_bar_are_left_out() {
    let grace = |song: &mut Song, midi| Beat {
        grace: Some(Grace::BeforeBeat),
        ..beat(song, Eighth, Some(midi))
    };
    let of = |song: &mut Song, beats: &[(NoteValue, u8)], more: Option<u8>| {
        let mut bar = bar(song, Clef::Bass, &[(0, beats)]);
        let more = more.map(|midi| grace(song, midi));
        bar.voices[0].beats.extend(more);
        bar
    };
    let of = &of;
    let run = |first: &'static [(NoteValue, u8)], more: Option<u8>| {
        regions((1, 2), move |song| {
            let second = of(song, &[(Whole, 70)], None);
            vec![(4, of(song, first, more)), (4, second)]
        })
    };
    let lines = |bar: &str| {
        let second = "Bass 0[70:1/1]";
        ["Bass 0[50:1/1]", bar, second, "Bass"]
            .map(String::from)
            .to_vec()
    };
    let cut = |more: &[ExportIssue]| {
        let own = [ExportIssue::MeterRegions];
        own.iter().chain(more).copied().collect::<BTreeSet<_>>()
    };
    let over = &[ExportIssue::OverfullBars];
    let full = lines("Bass 0[60:1/1]");
    assert_eq!(run(&[(Whole, 60)], None), (full.clone(), cut(&[])));
    // A grace note at the end is of the next bar's beat, and counts for nothing.
    let graced = run(&[(Whole, 60)], Some(61));
    assert_eq!(graced.1, cut(&[]));
    assert_eq!(graced.0[2], "Bass 0[61:0/1 70:1/1]");
    // A note after the end, a rest, and a note that goes across it.
    assert_eq!(
        run(&[(Whole, 60), (Half, 61)], None),
        (full.clone(), cut(over))
    );
    assert_eq!(run(&[(Whole, 60), (Half, 0)], None), (full, cut(&[])));
    let across = lines("Bass 0[60:1/2 61:1/2]");
    assert_eq!(run(&[(Half, 60), (Whole, 61)], None), (across, cut(over)));
    let rest = lines("Bass 0[60:1/2 -:1/2]");
    assert_eq!(run(&[(Half, 60), (Whole, 0)], None), (rest, cut(&[])));
    // Several notes after the end, the grace note too.
    let more = run(&[(Whole, 60), (Half, 0), (Half, 61)], Some(62));
    assert_eq!(more, (lines("Bass 0[60:1/1]"), cut(over)));
}

#[test]
fn a_voice_that_starts_late_is_filled_with_rests() {
    let (bars, issues) = regions((1, 1), |song| {
        let first = [(0, &[(Half, 60)][..]), (1, &[(Quarter, 61)][..])];
        let second = [(0, &[(Half, 62)][..]), (1, &[(Eighth, 63)][..])];
        vec![
            (2, bar(song, Clef::Bass, &first)),
            (2, bar(song, Clef::Bass, &second)),
        ]
    });
    let second = "Bass 0[60:1/2 62:1/2] 1[61:1/4 -:1/4 63:1/8]";
    assert_eq!(bars[1], second);
    assert_eq!(issues, BTreeSet::from([ExportIssue::MeterRegions]));
}

#[test]
fn own_bars_that_are_longer_leave_the_next_bar_alone() {
    let (bars, issues) = regions((1, 1), |song| {
        let six = [(Half, 60), (Half, 61), (Half, 62)];
        vec![(6, bar(song, Clef::Bass, &[(0, &six)]))]
    });
    let second = "Bass 0[60:1/2 61:1/2]";
    assert_eq!(bars, ["Bass 0[50:1/1]", second, "Bass 0[52:1/1]", "Bass"]);
    let both = [ExportIssue::MeterRegions, ExportIssue::OverfullBars];
    assert_eq!(issues, BTreeSet::from(both));
}

#[test]
fn own_bars_may_go_on_behind_the_songs_end() {
    // The last bar has 6/4: what is behind the song's end is left out.
    let (bars, issues) = regions((3, 3), |song| {
        let six = [(Quarter, 60), (Quarter, 61), (Quarter, 62), (Whole, 63)];
        vec![(6, bar(song, Clef::Bass, &[(0, &six)]))]
    });
    assert_eq!(
        bars[..3],
        ["Bass 0[50:1/1]", "Bass 0[51:1/1]", "Bass 0[52:1/1]"]
    );
    assert_eq!(bars[3], "Bass 0[60:1/4 61:1/4 62:1/4 63:1/4]");
    let both = [ExportIssue::MeterRegions, ExportIssue::OverfullBars];
    assert_eq!(issues, BTreeSet::from(both));
    let (bars, issues) = regions((3, 3), |song| {
        let six = [60, 61, 62, 63, 64, 65].map(|midi| (Quarter, midi));
        vec![(6, bar(song, Clef::Bass, &[(0, &six)]))]
    });
    assert_eq!(bars[3], "Bass 0[60:1/4 61:1/4 62:1/4 63:1/4]");
    assert_eq!(issues, BTreeSet::from(both));
}

#[test]
fn a_length_in_note_values() {
    let lengths = |length, tuplet| -> Vec<Rational> {
        let of = |d: Duration| d.length();
        values(length, tuplet).into_iter().map(of).collect()
    };
    let r = Rational::new;
    let sum = |length| lengths(length, None).into_iter().sum::<Rational>();
    assert_eq!(sum(r(5, 16)), r(5, 16));
    // No sum of note values: the shorter one that is closest.
    assert_eq!(sum(r(1, 3)), r(85, 256));
    // The end of a triplet's beat.
    let triplet = Some(model::Tuplet::new(3, 2));
    assert_eq!(lengths(r(1, 6), triplet), [r(1, 6)]);
    // What a triplet can't be.
    assert_eq!(
        lengths(r(1, 4), triplet).into_iter().sum::<Rational>(),
        r(1, 4)
    );
}

#[test]
fn strings_that_reach_the_notes() {
    let guitar = instruments::GUITAR.to_vec();
    let (low, high) = (guitar[0], guitar[5] + 24);
    assert_eq!(tuning_for(low, high), guitar);
    assert_eq!(tuning_for(60, 60), guitar);
    // No notes.
    assert_eq!(tuning_for(127, 0), guitar);
    // One lower or higher: strings a fourth apart from the lowest note.
    let fourths = |low: u8| (0..7).map(|s| low + 5 * s).collect::<Vec<_>>();
    assert_eq!(tuning_for(low - 1, high), fourths(low - 1));
    assert_eq!(tuning_for(low, high + 1), fourths(low));
    // Further apart when that isn't enough: the highest string and 24 frets reach the note.
    let apart = |step: u8| (0..7).map(|s| 21 + step * s).collect::<Vec<_>>();
    assert_eq!(tuning_for(21, 111), apart(11));
    assert_eq!(tuning_for(21, 112), apart(12));
    assert_eq!(tuning_for(0, 127), [0, 18, 36, 54, 72, 90, 108]);
    assert_eq!(tuning_for(120, 127), [120, 125, 127, 127, 127, 127, 127]);
}

#[test]
fn too_many_notes_for_the_strings() {
    let mut song = Song::default();
    let mut score = techniques();
    let staff = &mut score.tracks[1].staves[0];
    let mut chord = |count: u8| {
        let mut chord = beat(&mut song, Whole, None);
        let notes = (0..count).map(|n| song.note(NotePitch::Pitched { midi: 50 + 3 * n }, |_| ()));
        chord.notes = notes.collect();
        let voices = vec![Voice {
            slot: 0,
            beats: vec![chord],
        }];
        staff.bars = vec![Bar {
            simile: None,
            clef_octave: None,
            clef: Clef::Bass,
            voices,
        }];
        onto_strings(staff).lost
    };
    assert!(!chord(4));
    assert!(chord(9));
}

#[test]
fn a_low_note_gets_strings_of_its_own() {
    let mut song = Song::default();
    let mut staff = techniques().tracks[1].staves[0].clone();
    staff.bars = vec![bar(&mut song, Clef::Bass, &[(0, &[(Whole, 20)])])];
    let stringed = onto_strings(&mut staff);
    assert_eq!(stringed.tuning, [20, 25, 30, 35, 40, 45, 50]);
    assert!(!stringed.lost);
}

#[test]
fn the_head_of_the_file() {
    let written = |change: &dyn Fn(&mut Score)| {
        let mut score = techniques();
        for bar in score.tracks.iter_mut().flat_map(|t| &mut t.staves) {
            bar.bars.iter_mut().for_each(|b| b.voices.truncate(1));
        }
        change(&mut score);
        super::song::write(&fit(score, None), &mut |_| true).unwrap()
    };
    let both = |words: &str, music: &str| {
        let xml = written(&|s| {
            s.meta.words = words.to_string();
            s.meta.music = music.to_string();
        });
        let start = xml.find("<WordsAndMusic>").unwrap();
        let end = xml.find("</WordsAndMusic>").unwrap();
        xml[start..end].contains("Somebody")
    };
    assert!(both("Somebody", "Somebody"));
    assert!(!both("Somebody", "Another"));
    assert!(!both("", "Somebody"));

    // One voice, or a second.
    let one = written(&|_| ());
    assert!(one.contains("<MultiVoice>0"));
    let two = written(&|s| {
        let voices = &mut s.tracks[0].staves[0].bars[0].voices;
        let mut second = voices[0].clone();
        second.slot = 1;
        voices.push(second);
    });
    assert!(two.contains("<MultiVoice>1"));

    let key = |accidentals| {
        let xml = written(&|s| {
            let keys = s.master_bars.iter_mut().map(|b| &mut b.key_signature);
            keys.for_each(|k| k.accidentals = accidentals);
        });
        let flats = xml.matches("<TransposeAs>Flats").count();
        (flats, xml.matches("<TransposeAs>Sharps").count())
    };
    assert_eq!(key(-1), (3, 0));
    assert_eq!(key(0), (0, 3));
    assert_eq!(key(1), (0, 3));
}

/// What is between two texts, at each place.
fn between<'a>(xml: &'a str, start: &str, end: &str) -> Vec<&'a str> {
    let parts = xml.split(start).skip(1);
    parts.map(|part| part.split(end).next().unwrap()).collect()
}

#[test]
fn midi_channels_and_solo() {
    let mut score = techniques();
    let first = score.tracks[0].clone();
    let drums = score.tracks.pop().unwrap();
    // Nine guitars, then the drums.
    score.tracks = (0..9).map(|_| first.clone()).chain([drums]).collect();
    for (track, counter) in score.tracks.iter_mut().zip(1..) {
        track.id = model::Id {
            origin: 77,
            counter,
        };
    }
    let channel = |mute, solo| model::ChannelMix {
        mute,
        solo,
        volume_db: 0.0,
        pan: 0.0,
    };
    score.mixer = Default::default();
    let of = [
        channel(true, false),
        channel(false, true),
        channel(false, false),
    ];
    for (track, channel) in score.tracks.iter().zip(of) {
        score.mixer.channels.push((Some(track.id), channel));
    }
    let file = super::export(score.clone(), None, &mut |_| true);
    let again = crate::import(&file.unwrap().unwrap()).unwrap().score;
    let read = |(_, c): &(_, model::ChannelMix)| (c.mute, c.solo);
    let read: Vec<_> = again.mixer.channels.iter().map(read).collect();
    assert_eq!(read, [(true, false), (false, true)]);
    let xml = super::song::write(&fit(score, None), &mut |_| true).unwrap();
    let primary = between(&xml, "<PrimaryChannel>", "<");
    assert_eq!(
        primary,
        ["0", "2", "4", "6", "10", "12", "14", "0", "2", "9"]
    );
    let secondary = between(&xml, "<SecondaryChannel>", "<");
    let expected = ["1", "3", "5", "7", "11", "13", "15", "1", "3", "9"];
    assert_eq!(secondary, expected);
    let ports = between(&xml, "<Port>", "<");
    assert_eq!(ports, ["0", "0", "0", "0", "0", "0", "0", "1", "1", "0"]);
    let states = between(&xml, "<PlaybackState>", "<");
    assert_eq!(states[..4], ["Mute", "Solo", "Default", "Default"]);
}

#[test]
fn what_an_instrument_with_these_strings_is_called() {
    let name = |kind, program, strings| {
        let mut instrument = techniques().tracks[0].instrument.clone();
        instrument.kind = kind;
        instrument.midi_program = program;
        super::track::tuning_name(&instrument, strings)
    };
    use model::InstrumentKind::{Fretted, Pitched};
    assert_eq!(name(Pitched, 0, 6), "Undefined");
    let of = |program| [3, 4, 5, 6].map(|strings| name(Fretted, program, strings));
    assert_eq!(of(33), ["Shamisen", "Bass", "Bass", "Guitar"]);
    assert_eq!(of(105), ["Shamisen", "Banjo", "Banjo", "Guitar"]);
}

#[test]
fn a_chord_shows_the_fingering_it_has() {
    let fingering = |shown: bool, fingers: bool| {
        let mut score = techniques();
        let chord = &mut score.tracks[0].staves[0].chords[0];
        chord.show_diagram = shown;
        chord.diagram.barres.clear();
        chord.diagram.fingers = match fingers {
            true => vec![None, Some(model::Finger::Ring)],
            false => Vec::new(),
        };
        let chord = chord.clone();
        score.tracks[0].staves[0].chords = vec![chord];
        let xml = super::song::write(&fit(score, None), &mut |_| true).unwrap();
        let start = "name=\"ShowFingering\" type=\"bool\" value=\"";
        between(&xml, start, "\"").contains(&"true")
    };
    assert!(fingering(true, true));
    assert!(!fingering(true, false));
    assert!(!fingering(false, true));
}

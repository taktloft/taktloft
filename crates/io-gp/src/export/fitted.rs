// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What songs look like once they fit a `.gp` file: exact cases for what the round trips only
//! see as "the same as before".

use std::collections::BTreeSet;

use model::{
    Beat, Bend, Chord, ChordDiagram, CurveShape, DrumPiece, ExportIssue, Finger, Groove,
    InsertSpec, InstrumentKind, Note, NotePitch, NoteValue, Score, SoundSpec, Staff, Stroke,
    StrokeDirection, StrokeKind, SwingGrid, TripletFeel, Tuplet, Voice, instruments, slide,
};
use timing::Rational;

use super::beats::one_middle;
use super::details::{Song, first, techniques};
use super::fit::{Fitted, fit};
use super::regions::cut;
use super::{drums, export, issues};
use model::db_from_gp_fader;

const NO_ISSUE: BTreeSet<ExportIssue> = BTreeSet::new();

/// The song after a change, fitted.
fn changed(change: impl FnOnce(&mut Score)) -> Fitted {
    let mut score = techniques();
    change(&mut score);
    fit(score, None)
}

fn staff(fitted: &Fitted) -> &Staff {
    &fitted.score.tracks[0].staves[0]
}

/// The first beat of the guitar once it fits.
fn beat(change: impl FnOnce(&mut Beat)) -> Beat {
    let fitted = changed(|s| change(first(s)));
    staff(&fitted).bars[0].voices[0].beats[0].clone()
}

#[test]
fn progress_goes_from_nothing_to_everything() {
    let mut shares = Vec::new();
    let file = export(techniques(), None, &mut |share| {
        shares.push((share * 1000.0).round());
        true
    });
    assert!(file.unwrap().is_some());
    assert_eq!(shares, [0.0, 200.0, 200.0, 433.0, 667.0, 1000.0]);
}

#[test]
fn only_the_wanted_tracks_are_written() {
    let score = techniques();
    let names = |tracks: &[usize]| -> Vec<String> {
        let fitted = fit(score.clone(), Some(tracks));
        fitted.score.tracks.into_iter().map(|t| t.name).collect()
    };
    let all: Vec<String> = score.tracks.iter().map(|t| t.name.clone()).collect();
    assert_eq!(names(&[0, 2]), [all[0].clone(), all[2].clone()]);
    assert_eq!(names(&[1]), [all[1].clone()]);
}

fn curve(points: [(f32, f32); 4]) -> Bend {
    let [origin, middle1, middle2, destination] = points;
    Bend {
        origin,
        middle1,
        middle2,
        destination,
    }
}

#[test]
fn curves_with_one_middle_value() {
    let exact = |points, expected| assert_eq!(one_middle(&curve(points)), (curve(expected), true));
    // Two points: the middle ones lie before the start.
    exact(
        [(10.0, 20.0), (0.0, 0.0), (5.0, 50.0), (90.0, 70.0)],
        [(10.0, 20.0), (10.0, 0.0), (10.0, 0.0), (90.0, 70.0)],
    );
    // Three.
    exact(
        [(0.0, 0.0), (25.0, 50.0), (10.0, 30.0), (100.0, 0.0)],
        [(0.0, 0.0), (25.0, 50.0), (25.0, 50.0), (100.0, 0.0)],
    );
    // Nothing happens before the second point, or after the third.
    exact(
        [(0.0, 0.0), (25.0, 0.0), (50.0, 100.0), (100.0, 50.0)],
        [(25.0, 0.0), (50.0, 100.0), (50.0, 100.0), (100.0, 50.0)],
    );
    exact(
        [(0.0, 0.0), (25.0, 50.0), (50.0, 100.0), (100.0, 100.0)],
        [(0.0, 0.0), (25.0, 50.0), (25.0, 50.0), (50.0, 100.0)],
    );

    let changed = |points: [(f32, f32); 4], value| {
        let [origin, middle1, middle2, destination] = points;
        let (middle1, middle2) = ((middle1.0, value), (middle2.0, value));
        let expected = curve([origin, middle1, middle2, destination]);
        assert_eq!(one_middle(&curve(points)), (expected, false));
    };
    // The value further from the start stays.
    changed(
        [(0.0, 0.0), (25.0, 100.0), (50.0, -20.0), (100.0, 30.0)],
        100.0,
    );
    changed(
        [(0.0, 50.0), (25.0, 60.0), (50.0, 30.0), (100.0, 0.0)],
        30.0,
    );
    changed(
        [(0.0, 50.0), (25.0, 80.0), (50.0, 40.0), (100.0, 0.0)],
        80.0,
    );
    // The middle is where the end is.
    changed([(0.0, 0.0), (0.0, 20.0), (0.0, 30.0), (50.0, 10.0)], 30.0);
}

#[test]
fn voices_that_a_bar_has() {
    let mut song = Song::default();
    let rest = song.beat(NoteValue::Whole, Vec::new());
    let voice = |slot, beats: &[Beat]| Voice {
        slot,
        beats: beats.to_vec(),
    };
    let fitted = changed(|s| {
        s.tracks[0].staves[0].bars[0].voices = vec![
            voice(4, std::slice::from_ref(&rest)),
            voice(3, std::slice::from_ref(&rest)),
            voice(1, &[]),
            voice(0, &[rest]),
        ];
    });
    let voices = &staff(&fitted).bars[0].voices;
    assert_eq!(voices.iter().map(|v| v.slot).collect::<Vec<_>>(), [0, 3]);
}

#[test]
fn tuplets_that_are_none() {
    let of = |actual, normal| beat(|b| b.duration.tuplet = Some(Tuplet::new(actual, normal)));
    for (actual, normal) in [(0, 2), (2, 0), (3, 3)] {
        assert_eq!(of(actual, normal).duration.tuplet, None);
    }
    assert!(of(3, 2).duration.tuplet.is_some());
}

#[test]
fn trills_go_to_notes_that_can_be_heard() {
    let trill = |note: NotePitch, open: u8, capo: u8, trill: u8| {
        let fitted = changed(|s| {
            s.tracks[0].staves[0].tuning[5] = open;
            s.tracks[0].staves[0].capo_fret = capo;
            let beat = first(s);
            beat.notes.truncate(1);
            beat.notes[0].pitch = note;
            beat.notes[0].effects.trill = Some(trill);
        });
        let note: Note = staff(&fitted).bars[0].voices[0].beats[0].notes[0].clone();
        (note.pitch, note.effects.trill)
    };
    let fifth = NotePitch::Fretted { string: 5, fret: 5 };
    assert_eq!(trill(fifth, 64, 3, 60), (fifth, Some(60)));
    assert_eq!(trill(fifth, 64, 3, 61), (fifth, None));
    // By its pitch: the fret is counted from the note's own.
    let pitched = NotePitch::Pitched { midi: 69 };
    assert_eq!(trill(pitched, 64, 0, 71), (fifth, Some(7)));
}

#[test]
fn a_pitch_that_midi_has_not() {
    let fitted = |midi| {
        changed(|s| {
            s.tracks[1].instrument.kind = InstrumentKind::Pitched;
            s.tracks[1].staves[0].tuning.clear();
            let beat = &mut s.tracks[1].staves[0].bars[0].voices[0].beats[0];
            beat.notes.truncate(1);
            beat.notes[0].pitch = NotePitch::Pitched { midi };
        })
    };
    let count = |fitted: &Fitted| {
        fitted.score.tracks[1].staves[0].bars[0].voices[0].beats[0]
            .notes
            .len()
    };
    let high = fitted(128);
    assert_eq!(count(&high), 0);
    assert_eq!(high.issues, BTreeSet::from([ExportIssue::UnplayableNotes]));
    assert_eq!(count(&fitted(60)), 1);
}

#[test]
fn drums_by_name_then_sound_then_line() {
    let find = |name: &str, midi_note, staff_line| {
        let (element, articulation) = drums::find(&DrumPiece {
            name: name.to_string(),
            staff_line,
            midi_note,
        });
        (element.name, articulation.0.0)
    };
    let all = |name: &str| drums::all().find(|(_, a)| a.0.0 == name).unwrap().1.0;
    let half = all("Hi-Hat (half)");
    let stick = all("Snare (side stick)");
    // The name counts more than the sound and the line together.
    assert_eq!(find(half.0, stick.7, stick.1), ("Charley", half.0));
    // The sound alone counts more than the line alone, and is enough.
    let bell = all("Tinkle Bell (hit)");
    let (_, by_sound) = find("?", bell.7, stick.1);
    assert_eq!(all(by_sound).7, bell.7);
    let (_, by_sound) = find("?", half.7, 100);
    assert_eq!(all(by_sound).7, half.7);
    // The line alone says nothing.
    assert_eq!(find("?", 0, half.1), ("Snare", "Snare (hit)"));
}

#[test]
fn grooves_that_are_a_triplet_feel() {
    let feel = |grid, swing| {
        let fitted = changed(|s| {
            s.sections[0].groove = Some(Groove {
                grid,
                swing,
                template: Some(model::GrooveTemplate::ALL[0]),
                amount: 0,
            });
        });
        assert_eq!(fitted.issues, NO_ISSUE);
        let feels: Vec<_> = fitted
            .score
            .master_bars
            .iter()
            .map(|b| b.triplet_feel)
            .collect();
        // The second section starts in the second bar.
        assert_eq!(feels[1..], [TripletFeel::None; 2]);
        feels[0]
    };
    let (eighth, sixteenth) = (SwingGrid::Eighth, SwingGrid::Sixteenth);
    assert_eq!(feel(eighth, Groove::straight()), TripletFeel::None);
    assert_eq!(feel(eighth, Groove::triplet()), TripletFeel::Triplet8th);
    assert_eq!(feel(eighth, Groove::dotted()), TripletFeel::Dotted8th);
    assert_eq!(feel(sixteenth, Groove::triplet()), TripletFeel::Triplet16th);
    assert_eq!(feel(sixteenth, Groove::dotted()), TripletFeel::Dotted16th);
}

#[test]
fn sections_and_tempos_behind_the_end_are_left_out() {
    let fitted = changed(|s| {
        s.sections[1].first_bar = s.master_bars.len();
        s.tempo_changes[2].bar = s.master_bars.len();
    });
    assert_eq!(fitted.score.sections.len(), 1);
    assert_eq!(fitted.score.tempo_changes.len(), 2);
    // A song without bars has none at its start either.
    assert!(fit(Score::default(), None).score.tempo_changes.is_empty());
}

#[test]
fn tempos_in_other_units_count_quarters() {
    let tempo = |unit| {
        let fitted = changed(|s| s.tempo_changes[1].beat_unit = unit);
        let tempo = &fitted.score.tempo_changes[1];
        (tempo.beats_per_minute, tempo.beat_unit)
    };
    let dotted = Rational::new(3, 8);
    assert_eq!(tempo(dotted), (40.0, dotted));
    assert_eq!(tempo(Rational::new(1, 16)), (60.0, Rational::new(1, 4)));
}

#[test]
fn guitars_without_a_tuning_and_with_a_pickup() {
    let fitted = changed(|s| s.tracks[0].staves[0].tuning = vec![0; 6]);
    assert_eq!(staff(&fitted).tuning, instruments::GUITAR);

    // A bass by its sound, or by its kind.
    let bass = |program, kind: &str| {
        let fitted = changed(|s| {
            let instrument = &mut s.tracks[0].instrument;
            instrument.midi_program = program;
            instrument.gp_type = kind.to_string();
            instrument.gp_sound.soundbank = "Jazz-Bass".to_string();
            instrument.gp_sound.category = "Stringed/Basses/Electric Bass".to_string();
            instrument.gp_sound.pickup_setting = Some(0);
        });
        fitted.score.tracks[0].instrument.pickup
    };
    let neck = Some(model::Pickup::NeckSingleCoil);
    assert_eq!(bass(33, "electricGuitar"), neck);
    assert_eq!(bass(28, "electricBass"), neck);
    assert_ne!(bass(28, "electricGuitar"), neck);
}

/// #835: an electric guitar names its pickup, or Guitar Pro chooses another; the rest is left
/// to its General MIDI program.
#[test]
fn an_electric_guitar_without_a_sound_gets_one() {
    let guitar = |change: &dyn Fn(&mut model::Instrument)| {
        let fitted = changed(|s| {
            let instrument = &mut s.tracks[0].instrument;
            instrument.midi_program = 27;
            instrument.gp_type = "electricGuitar".to_string();
            change(instrument);
        });
        assert!(!fitted.issues.contains(&ExportIssue::Sounds));
        let instrument = &fitted.score.tracks[0].instrument;
        (instrument.gp_sound.soundbank.clone(), instrument.pickup)
    };
    let (bridge, middle) = (
        model::Pickup::BridgeHumbucker,
        model::Pickup::MiddleSingleCoil,
    );
    let none = (String::new(), None);
    let classic = ("Classic-Guitar".to_string(), Some(bridge));
    let strat = ("Strat-Guitar".to_string(), Some(middle));
    assert_eq!(guitar(&|_| ()), classic);
    assert_eq!(guitar(&|i| i.pickup = Some(middle)), strat);
    assert_eq!(guitar(&|i| i.midi_program = 25), none);
    assert_eq!(guitar(&|i| i.midi_program = 33), none);
    assert_eq!(guitar(&|i| i.gp_type = "electricBass".to_string()), none);
    assert_eq!(guitar(&|i| i.gp_type = "nylonGuitar".to_string()), none);
    // Without a channel in the mixer, the file's fader and pan stay.
    let fitted = changed(|s| {
        s.mixer.channels.clear();
        s.automation.clear();
        let instrument = &mut s.tracks[0].instrument;
        instrument.midi_program = 27;
        instrument.gp_sound.mixer_volume = Some(0.5);
        instrument.gp_sound.mixer_pan = Some(-0.5);
    });
    let sound = &fitted.score.tracks[0].instrument.gp_sound;
    assert_eq!(sound.soundbank, "Classic-Guitar");
    let mix = (sound.mixer_volume, sound.mixer_pan);
    assert_eq!(mix, (Some(0.5), Some(-0.5)));
    // Only a General MIDI sound can have a bank.
    let fitted = changed(|s| {
        s.tracks[0].instrument.midi_program = 27;
        s.tracks[0].instrument.midi_bank = 1;
    });
    let instrument = &fitted.score.tracks[0].instrument;
    assert_eq!((instrument.midi_bank, instrument.pickup), (1, None));
}

#[test]
fn a_barre_is_a_finger_on_several_strings() {
    let diagram = |frets: [u8; 4], fingers: Vec<Option<Finger>>, barre| {
        let mut song = Song::default();
        let id = song.note(NotePitch::Pitched { midi: 60 }, |_| ()).id;
        let fitted = changed(|s| {
            s.tracks[0].staves[0].chords = vec![Chord {
                id,
                name: "X".to_string(),
                diagram: ChordDiagram {
                    first_fret: 1,
                    frets: frets.map(Some).to_vec(),
                    fingers,
                    barres: vec![barre],
                },
                show_diagram: true,
            }];
        });
        let diagram = staff(&fitted).chords[0].diagram.clone();
        let same = !fitted.issues.contains(&ExportIssue::ChordDiagrams);
        (diagram.fingers, diagram.barres, same)
    };
    let (none, index) = (None, Some(Finger::Index));
    let ring = Some(Finger::Ring);
    let barre = (vec![index, none, none, index], vec![1], true);
    assert_eq!(diagram([1, 3, 2, 1], vec![], 1), barre);
    let three = (vec![index, ring, index, index], vec![1], true);
    assert_eq!(diagram([1, 3, 1, 1], vec![none, ring], 1), three);
    // Another finger has it already: the other strings keep theirs open.
    let other = (vec![ring, ring, none, none], vec![1], true);
    assert_eq!(diagram([1, 1, 1, 1], vec![ring, ring], 1), other);
    // On one string, or on open ones, it is none.
    let lost = (vec![], vec![], false);
    assert_eq!(diagram([1, 3, 3, 2], vec![], 1), lost);
    assert_eq!(diagram([0, 3, 2, 0], vec![], 0), lost);
}

#[test]
fn sounds_count_only_if_the_track_is_written() {
    let insert = InsertSpec {
        id: 0,
        plugin_key: "x".to_string(),
        name: "x".to_string(),
        bypass: false,
        state: None,
        amp: None,
    };
    let with = |change: &dyn Fn(&mut Score), tracks: Option<&[usize]>| {
        let mut score = techniques();
        change(&mut score);
        issues(&score, tracks).contains(&ExportIssue::Sounds)
    };
    let empty = |s: &mut Score| s.mixer.chains.push((Some(s.tracks[1].id), Vec::new()));
    assert!(!with(&empty, None));
    let chain = |s: &mut Score| {
        let chain = vec![insert.clone()];
        s.mixer.chains.push((Some(s.tracks[1].id), chain));
    };
    let sound = |s: &mut Score| {
        let sound = SoundSpec {
            kind: "x".to_string(),
            plugin_key: String::new(),
            name: String::new(),
            state: None,
        };
        s.mixer.sounds.push((s.tracks[1].id, sound));
    };
    let route = |s: &mut Score| {
        let key = format!("send/t:{}/b:0/-/db", s.tracks[1].id);
        s.mixer.routing.push((key, "-6.0".to_string()));
    };
    for change in [&chain as &dyn Fn(&mut Score), &sound, &route] {
        assert!(with(change, None));
        assert!(with(change, Some(&[1])));
        assert!(!with(change, Some(&[0])));
        assert!(!with(change, Some(&[0, 2])));
    }
}

#[test]
fn mutes_solos_and_the_top_of_the_fader() {
    let channel = |mute, solo| {
        let fitted = changed(|s| {
            s.mixer.channels[0].1.mute = mute;
            s.mixer.channels[0].1.solo = solo;
        });
        let id = fitted.score.tracks[0].id;
        let channels = &fitted.score.mixer.channels;
        let found = channels.iter().find(|(track, _)| *track == Some(id));
        found.map(|(_, c)| (c.mute, c.solo))
    };
    assert_eq!(channel(false, false), None);
    assert_eq!(channel(true, false), Some((true, false)));
    assert_eq!(channel(false, true), Some((false, true)));
    assert_eq!(channel(true, true), Some((true, false)));

    let loud = |db| changed(|s| s.mixer.channels[0].1.volume_db = db).issues;
    let top = db_from_gp_fader(1.0) + 0.001;
    assert_eq!(loud(top), NO_ISSUE);
    assert_eq!(loud(top + 0.001), BTreeSet::from([ExportIssue::Volumes]));
}

#[test]
fn curves_of_volumes_become_lines() {
    let lane = |change: &dyn Fn(&mut Score)| {
        changed(|s| {
            s.automation[0].points[1].shape = CurveShape::SCurve;
            change(s);
        })
    };
    // From 0 dB at bar 2 to -12 dB at bar 3, in eighths of the way.
    let fitted = lane(&|_| ());
    assert_eq!(fitted.issues, BTreeSet::from([ExportIssue::Curves]));
    let points = &fitted.score.automation[0].points;
    let within: Vec<_> = points.iter().filter(|p| p.bar == 1).collect();
    assert_eq!(within.len(), 8);
    for (piece, point) in (0i64..).zip(&within) {
        assert!((point.offset.to_f64() - piece as f64 / 8.0).abs() < 1e-6);
        let value = CurveShape::SCurve.interpolate(0.0, -12.0, piece as f64 / 8.0);
        assert!(
            (point.value - value).abs() < 0.01,
            "{piece}: {}",
            point.value
        );
    }
    // A jump: both points are at one time, with nothing in between.
    let jump = lane(&|s| s.automation[0].points[2].bar = 1);
    assert_eq!(jump.issues, NO_ISSUE);
}

#[test]
fn ties_stay_in_their_voice() {
    let mut song = Song::default();
    let mut voice = |slot, tied: bool| {
        let mut note = song.note(NotePitch::Fretted { string: 0, fret: 3 }, |_| ());
        note.tied = tied;
        Voice {
            slot,
            beats: vec![song.beat(NoteValue::Whole, vec![note])],
        }
    };
    let voices = vec![voice(0, false), voice(1, true)];
    let fitted = changed(|s| s.tracks[0].staves[0].bars[0].voices = voices);
    let links = super::links::links(&staff(&fitted).bars[..1]);
    assert!(links.tied_on.is_empty());
}

#[test]
fn strums_say_how_long_and_how_early_they_are() {
    let text = |length, early| {
        let fitted = changed(|s| {
            for beat in s
                .tracks
                .iter_mut()
                .flat_map(|t| &mut t.staves)
                .flat_map(|s| {
                    let voices = s.bars.iter_mut().flat_map(|b| &mut b.voices);
                    voices.flat_map(|v| &mut v.beats)
                })
            {
                beat.stroke = None;
            }
            first(s).stroke = Some(Stroke {
                direction: StrokeDirection::Down,
                kind: StrokeKind::Brush { length, early },
            });
        });
        super::song::write(&fitted, &mut |_| true).unwrap()
    };
    let says = |text: &str| text.contains("687935489") && text.contains("687935490");
    assert!(!says(&text(Rational::ZERO, 0)));
    assert!(says(&text(Rational::ZERO, 1)));
    assert!(says(&text(Rational::new(1, 16), 0)));
    // Guitar Pro has 1 for a strum on the beat and 0 for one that ends there (#820).
    let position = |early| {
        let text = text(Rational::new(1, 16), early);
        let after = text.split("687935490").nth(1).unwrap().to_string();
        let float = after.split("<Float>").nth(1).unwrap().to_string();
        float.split('<').next().unwrap().parse::<f64>().unwrap()
    };
    assert_eq!([0, 250, 1000].map(position), [1.0, 0.75, 0.0]);
}

#[test]
fn a_kind_of_instrument_without_strings_has_none() {
    // As MusicXML files have them: a piano of pitches, here with a tuning all the same.
    let fitted = changed(|s| s.tracks[1].instrument.kind = InstrumentKind::Pitched);
    let strings = fitted.score.tracks.iter().map(|t| t.staves[0].tuning.len());
    assert_eq!(strings.collect::<Vec<_>>(), [6, 0, 0]);
}

#[test]
fn a_beat_cut_at_a_bar_line_is_held() {
    let bend = curve([(0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (100.0, 100.0)]);
    let mut beat = beat(|_| ());
    beat.notes.truncate(1);
    let effects = &mut beat.notes[0].effects;
    *effects = model::NoteEffects {
        accent_flags: 1,
        tapped: true,
        bend: Some(bend),
        slide_flags: slide::IN_FROM_BELOW | slide::LEGATO,
        palm_mute: true,
        hammer_pull: true,
        ..Default::default()
    };
    let whole = effects.clone();
    beat.stroke = Some(Stroke {
        direction: StrokeDirection::Down,
        kind: StrokeKind::Pick,
    });
    beat.text = "Text".to_string();
    beat.lyrics = vec!["La".to_string()];
    beat.marks.slap = Some(model::Slap::Pop);
    beat.marks.ring_break = true;
    let mut pieces = Vec::new();
    let half = Rational::new(1, 2);
    cut(&beat, half, (true, false), &mut pieces);
    cut(&beat, half, (false, true), &mut pieces);
    let [start, end] = &pieces[..] else {
        panic!("{} pieces", pieces.len());
    };
    let first = model::NoteEffects {
        slide_flags: slide::IN_FROM_BELOW,
        hammer_pull: false,
        ..whole.clone()
    };
    assert_eq!(start.notes[0].effects, first);
    assert!(!start.notes[0].tied);
    assert_eq!(start.id, beat.id);
    let says = |beat: &Beat| {
        let marks = &beat.marks;
        let texts = (beat.text.len(), beat.lyrics.len());
        (
            beat.stroke.is_some(),
            texts,
            marks.slap.is_some(),
            marks.ring_break,
        )
    };
    assert_eq!(says(start), (true, (4, 1), true, false));
    assert_eq!(says(end), (false, (0, 0), false, true));
    let last = model::NoteEffects {
        accent_flags: 0,
        tapped: false,
        bend: None,
        slide_flags: slide::LEGATO,
        ..whole
    };
    assert_eq!(end.notes[0].effects, last);
    assert!(end.notes[0].tied);
}

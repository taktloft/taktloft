// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Property tests (#636): any sequence of editing operations on any generated score leaves a
//! valid document after every step, an operation that fails changes nothing, and as many undos
//! as operations give the original document back (and as many redos the edited one).

use document::{
    BeatRef, Document, Error, NewStaff, NewTrack, NoteRef, Op, PointAt, SectionText, TrackProperty,
    VoiceRef, check_score,
};
use model::{
    AutomationTarget, BarClef, Beat, Clef, CurveShape, Duration, Id, InstrumentKind, MetaField,
    Note, NoteEffects, NotePitch, OctaveSign, RegionProblem, Score, Tempo,
};
use proptest::collection::vec;
use proptest::prelude::*;
use timing::{Rational, TimeSignature};

/// What one step of a generated edit is made of. `kind` picks the operation, `picks` the
/// objects it works on (by index, folded into what the score has), the rest its values.
#[derive(Clone, Debug)]
struct Step {
    kind: u8,
    picks: [u16; 4],
    duration: Duration,
    time_signature: TimeSignature,
    text: String,
    effects: NoteEffects,
    beats: Vec<Beat>,
}

const KINDS: u8 = 48;

fn step() -> impl Strategy<Value = Step> {
    (
        0..KINDS,
        any::<[u16; 4]>(),
        testgen::duration(),
        testgen::time_signature(),
        testgen::text(),
        testgen::note_effects(),
        vec(testgen::beat(), 1..=2),
    )
        .prop_map(
            |(kind, picks, duration, time_signature, text, effects, beats)| Step {
                kind,
                picks,
                duration,
                time_signature,
                text,
                effects,
                beats,
            },
        )
}

/// What a step can pick from in the score as it is.
struct Targets {
    bars: Vec<Id>,
    tracks: Vec<Id>,
    /// Every staff with its track's instrument kind, strings and drum pieces.
    staves: Vec<(Id, Id, InstrumentKind, usize, usize)>,
    voices: Vec<(VoiceRef, usize)>,
    beats: Vec<(BeatRef, usize)>,
    notes: Vec<(NoteRef, usize)>,
}

impl Targets {
    fn of(score: &Score) -> Targets {
        let mut t = Targets {
            bars: score.master_bars.iter().map(|b| b.id).collect(),
            tracks: score.tracks.iter().map(|t| t.id).collect(),
            staves: Vec::new(),
            voices: Vec::new(),
            beats: Vec::new(),
            notes: Vec::new(),
        };
        for track in &score.tracks {
            for staff in &track.staves {
                let s = t.staves.len();
                let instrument = &track.instrument;
                let info = (staff.tuning.len(), instrument.drum_pieces.len());
                t.staves
                    .push((track.id, staff.id, instrument.kind, info.0, info.1));
                let local = staff.regions.iter().flat_map(|r| &r.bars);
                let bars = score
                    .master_bars
                    .iter()
                    .zip(&staff.bars)
                    .map(|(m, bar)| (m.id, bar))
                    .chain(local.map(|l| (l.id, &l.bar)));
                for (bar_id, bar) in bars {
                    for slot in 0..4 {
                        let voice = VoiceRef {
                            staff: staff.id,
                            bar: bar_id,
                            voice: slot,
                        };
                        t.voices.push((voice, s));
                        let beats = bar.voices.iter().filter(|v| v.slot == slot);
                        for beat in beats.flat_map(|v| &v.beats) {
                            let beat_ref = BeatRef {
                                voice,
                                beat: beat.id,
                            };
                            t.beats.push((beat_ref, s));
                            for note in &beat.notes {
                                let note = NoteRef {
                                    beat: beat_ref,
                                    note: note.id,
                                };
                                t.notes.push((note, s));
                            }
                        }
                    }
                }
            }
        }
        t
    }

    /// A playable pitch for staff `s`, from two numbers.
    fn pitch(&self, s: usize, a: u16, b: u16) -> NotePitch {
        let (_, _, kind, strings, pieces) = self.staves[s];
        let mut notes = vec![Note {
            id: Id {
                origin: 0,
                counter: 0,
            },
            pitch: NotePitch::Fretted {
                string: a as u8,
                fret: (b % 25) as u8,
            },
            tied: false,
            effects: NoteEffects::default(),
        }];
        testgen::fit_notes(&mut notes, kind, strings, pieces);
        notes[0].pitch
    }
}

fn pick_ref<T>(list: &[T], index: u16) -> Option<&T> {
    (!list.is_empty()).then(|| &list[usize::from(index) % list.len()])
}

fn pick<T: Copy>(list: &[T], index: u16) -> Option<T> {
    pick_ref(list, index).copied()
}

/// The operation a step makes on `score`, or `None` if the score has nothing it could work
/// on.
fn operation(score: &Score, step: &Step) -> Option<Op> {
    let t = Targets::of(score);
    let [p, q, r, u] = step.picks;
    let bar = pick(&t.bars, p);
    let other_bar = pick(&t.bars, q);
    let track = pick(&t.tracks, p);
    let staff = pick(&t.staves, p);
    let voice = pick(&t.voices, p);
    let beat = pick(&t.beats, p);
    let note = pick(&t.notes, p);
    let target_beat = pick(&t.beats, q);
    let beats_for = |s: usize| -> Vec<Beat> {
        let (_, _, kind, strings, pieces) = t.staves[s];
        let mut beats = step.beats.clone();
        for beat in &mut beats {
            beat.chord = None;
            testgen::fit_notes(&mut beat.notes, kind, strings, pieces);
        }
        beats
    };
    let new_staff = NewStaff {
        tuning: vec![40, 45, 50, 55, 59, 64][..usize::from(r % 7)].to_vec(),
        capo_fret: (u % 12) as u8,
        clef: Clef::Bass,
    };
    let tempo = Tempo {
        quarters_per_minute: f64::from(30 + r % 250),
        beats_per_minute: f64::from(30 + r % 250),
        beat_unit: Rational::new(1, 4),
        ramp_to_next: u % 2 == 0,
        text: step.text.clone(),
    };
    Some(match step.kind {
        0 => {
            let (beat, s) = beat?;
            Op::AddNote {
                beat,
                pitch: t.pitch(s, q, r),
            }
        }
        1 => Op::RemoveNote { note: note?.0 },
        2 => {
            let (note, s) = note?;
            Op::SetPitch {
                note,
                pitch: t.pitch(s, q, r),
            }
        }
        3 => Op::SetDuration {
            beat: beat?.0,
            duration: step.duration,
        },
        4 => {
            let (voice, _) = voice?;
            let before = target_beat
                .filter(|(b, _)| b.voice == voice)
                .map(|(b, _)| b.beat);
            Op::InsertBeat {
                voice,
                before,
                duration: step.duration,
            }
        }
        5 => Op::DeleteBeat { beat: beat?.0 },
        6 => Op::SetNoteEffects {
            note: note?.0,
            effects: step.effects.clone(),
        },
        7 => Op::SetTie {
            note: note?.0,
            tied: q % 2 == 0,
        },
        8 => Op::ClearNotes { beat: beat?.0 },
        9 => {
            let (note, _) = note?;
            let (to, s) = target_beat?;
            Op::MoveNote {
                note,
                to,
                pitch: t.pitch(s, r, u),
            }
        }
        10 => Op::InsertMasterBar {
            before: other_bar.filter(|_| r % 3 != 0),
            time_signature: step.time_signature,
        },
        11 => Op::DeleteMasterBar { bar: bar? },
        12 => Op::MoveMasterBar {
            bar: bar?,
            before: other_bar.filter(|_| r % 3 != 0),
        },
        13 => Op::SetTimeSignature {
            bar: bar?,
            time_signature: step.time_signature,
        },
        14 => Op::SetSection {
            bar: bar?,
            section: (q % 3 != 0).then(|| SectionText {
                letter: "A".into(),
                name: step.text.clone(),
            }),
        },
        15 => Op::AddTempoChange {
            bar: bar?,
            offset: Rational::new(i64::from(q % 8), 8),
            tempo,
        },
        16 => Op::RemoveTempoChange {
            change: pick_ref(&score.tempo_changes, q)?.id,
        },
        17 => {
            let fields = [MetaField::Title, MetaField::Artist, MetaField::Notices];
            Op::SetMeta {
                field: pick(&fields, q)?,
                text: step.text.clone(),
            }
        }
        18 => {
            let instrument = score
                .tracks
                .get(usize::from(q) % score.tracks.len().max(1))?;
            Op::AddTrack {
                before: pick(&t.tracks, r).filter(|_| u % 3 != 0),
                track: NewTrack {
                    name: step.text.clone(),
                    short_name: String::new(),
                    color: [1, 2, 3],
                    instrument: instrument.instrument.clone(),
                    staves: vec![new_staff; 1 + usize::from(u % 2)],
                },
            }
        }
        19 => Op::RemoveTrack { track: track? },
        20 => Op::MoveTrack {
            track: track?,
            before: pick(&t.tracks, q).filter(|_| r % 3 != 0),
        },
        21 => Op::SetTrackProperty {
            track: track?,
            property: TrackProperty::Name(step.text.clone()),
        },
        22 => Op::AddStaff {
            track: track?,
            staff: new_staff,
        },
        23 => {
            let (track, staff, ..) = staff?;
            Op::RemoveStaff { track, staff }
        }
        24 => Op::SetTuning {
            staff: staff?.1,
            tuning: new_staff.tuning,
        },
        25 => Op::SetCapo {
            staff: staff?.1,
            fret: (q % 13) as u8,
        },
        26 => Op::AddChord {
            staff: staff?.1,
            chord: model::Chord {
                id: Id {
                    origin: 0,
                    counter: 0,
                },
                name: step.text.clone(),
                diagram: Default::default(),
                show_diagram: q % 2 == 0,
            },
        },
        27 => {
            let staff_id = staff?.1;
            let staff = score
                .tracks
                .iter()
                .flat_map(|t| &t.staves)
                .find(|s| s.id == staff_id)?;
            Op::RemoveChord {
                staff: staff_id,
                chord: pick_ref(&staff.chords, q)?.id,
            }
        }
        28 => Op::AddMeterRegion {
            staff: staff?.1,
            first_bar: bar?,
            last_bar: other_bar?,
            time_signatures: if r % 4 == 0 {
                vec![step.time_signature; 1 + usize::from(u % 3)]
            } else {
                // As long as the bars it covers.
                let at = |id| t.bars.iter().position(|b| *b == id);
                let range = at(bar?)?..=at(other_bar?)?;
                let bars = score.master_bars.get(range)?.iter();
                bars.map(|b| b.time_signature).collect()
            },
        },
        29 => {
            let staff_id = staff?.1;
            let staff = score
                .tracks
                .iter()
                .flat_map(|t| &t.staves)
                .find(|s| s.id == staff_id)?;
            Op::RemoveMeterRegion {
                staff: staff_id,
                region: pick_ref(&staff.regions, q)?.id,
            }
        }
        30 => {
            let (voice, s) = voice?;
            Op::SetVoice {
                voice,
                beats: beats_for(s),
            }
        }
        31 => {
            let (voice, s) = voice?;
            Op::InsertBeats {
                voice,
                before: None,
                beats: beats_for(s),
            }
        }
        32 => {
            let (beat, s) = beat?;
            let mut properties = beats_for(s)[0].properties();
            properties.lyrics.truncate(model::MAX_LYRIC_LINES);
            Op::SetBeatProperties { beat, properties }
        }
        33 => {
            let bar = bar?;
            let master = score.master_bars.iter().find(|m| m.id == bar)?;
            let mut properties = master.properties();
            properties.time_signature = step.time_signature;
            properties.repeat_start = !properties.repeat_start;
            Op::SetMasterBarProperties { bar, properties }
        }
        34 => Op::SetSimile {
            staff: staff?.1,
            bar: bar?,
            simile: [
                None,
                Some(model::Simile::Single),
                Some(model::Simile::DoubleFirst),
                Some(model::Simile::DoubleSecond),
            ][usize::from(u % 4)],
        },
        36 => {
            // A bar of the song, or one of the staff's own meter.
            let staff = staff?.1;
            let of = score.tracks.iter().flat_map(|t| &t.staves);
            let regions = of.filter(|s| s.id == staff).flat_map(|s| &s.regions);
            let own: Vec<Id> = regions.flat_map(|r| &r.bars).map(|b| b.id).collect();
            let clefs = [Clef::Treble, Clef::Bass, Clef::Alto, Clef::Tenor];
            Op::SetBarClef {
                staff,
                bar: pick(&own, q).filter(|_| r % 2 == 0).or(bar)?,
                clef: BarClef {
                    clef: clefs[usize::from(u % 4)],
                    octave: OctaveSign::ALL.get(usize::from(r % 5)).copied(),
                },
            }
        }
        35 => {
            let target = match pick(&t.tracks, q) {
                Some(track) if r % 3 != 0 => AutomationTarget::TrackPan(track),
                _ => AutomationTarget::MasterVolume,
            };
            Op::AddAutomationLane {
                target,
                points: vec![PointAt {
                    id: None,
                    bar: bar?,
                    offset: Rational::new(i64::from(u % 4), 4),
                    value: 0.5,
                    shape: CurveShape::Linear,
                }],
            }
        }
        38 => Op::SetClef {
            staff: staff?.1,
            clef: [Clef::Treble, Clef::Bass][usize::from(q % 2)],
        },
        39 => {
            let change = pick_ref(&score.tempo_changes, q)?;
            Op::SetTempoChange {
                change: change.id,
                bar: bar?,
                offset: change.offset,
                tempo,
            }
        }
        40 => Op::SetSectionGroove {
            bar: t.bars[pick_ref(&score.sections, q)?.first_bar],
            groove: (r % 3 != 0).then(|| model::Groove {
                swing: Rational::new(i64::from(50 + r % 25), 100),
                ..Default::default()
            }),
        },
        41 => {
            let staff = staff?.1;
            let staves = score.tracks.iter().flat_map(|t| &t.staves);
            let chords: Vec<_> = staves
                .filter(|s| s.id == staff)
                .flat_map(|s| &s.chords)
                .collect();
            let mut chord = (*pick_ref(&chords, q)?).clone();
            chord.name.clone_from(&step.text);
            Op::SetChord { staff, chord }
        }
        42 => Op::SetAutomationPoints {
            lane: pick_ref(&score.automation, q)?.id,
            points: vec![PointAt {
                id: None,
                bar: bar?,
                offset: Rational::new(i64::from(u % 4), 4),
                value: 0.0,
                shape: CurveShape::Linear,
            }],
        },
        43 => {
            let track = score
                .tracks
                .get(usize::from(p) % score.tracks.len().max(1))?;
            let mut instrument = track.instrument.clone();
            instrument.midi_program = (q % 128) as u8;
            Op::SetTrackProperty {
                track: track.id,
                property: TrackProperty::Instrument(instrument),
            }
        }
        // One setting among the others: independent of the rest.
        44 => {
            let of = score.tracks.iter().flat_map(|t| &t.staves);
            let bars = of.flat_map(|s| {
                s.bars
                    .iter()
                    .chain(s.regions.iter().flat_map(|r| &r.bars).map(|l| &l.bar))
            });
            let mut notes = bars
                .flat_map(|b| &b.voices)
                .flat_map(|v| &v.beats)
                .flat_map(|b| &b.notes);
            let (note, _) = note?;
            let mut effects = notes.find(|n| n.id == note.note)?.effects.clone();
            match q % 3 {
                0 => effects.palm_mute ^= true,
                1 => effects.ghost ^= true,
                _ => effects.accent_flags ^= 1,
            }
            Op::SetNoteEffects { note, effects }
        }
        45 => {
            let bar = bar?;
            let master = score.master_bars.iter().find(|m| m.id == bar)?;
            let mut properties = master.properties();
            match q % 3 {
                0 => properties.double_bar ^= true,
                1 => properties.free_time ^= true,
                _ => properties.alternate_endings = u32::from(r % 4),
            }
            Op::SetMasterBarProperties { bar, properties }
        }
        46 => Op::InsertMasterBars {
            before: bar.filter(|_| r % 3 != 0),
            bars: vec![score.master_bars.first()?.properties(); 1 + usize::from(q % 3)],
        },
        47 => Op::ClearNotes { beat: beat?.0 },
        _ => Op::RemoveAutomationLane {
            lane: pick_ref(&score.automation, q)?.id,
        },
    })
}

/// A valid document: the score passes the checks the store relies on (every staff has a bar
/// for every master bar, sections, tempo changes and automation lie on bars that exist,
/// automation lanes belong to tracks that exist), and the store holds what the read model
/// shows.
fn assert_valid(document: &Document, what: &dyn std::fmt::Debug) {
    if let Err(error) = check_score(document.score()) {
        panic!("after {what:?}: {error}");
    }
    let stored = document.read_from_store().unwrap();
    assert!(
        &stored == document.score(),
        "after {what:?} the store differs"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn edits_keep_the_document_valid_and_undo_takes_them_back(
        score in testgen::score(),
        steps in vec(step(), 1..=16),
    ) {
        let mut document = Document::from_score(score).unwrap();
        let original = document.score().clone();
        let mut applied = Vec::new();
        for step in &steps {
            let Some(op) = operation(document.score(), step) else { continue };
            let before = document.score().clone();
            match document.apply(op.clone()) {
                Ok(_) => {
                    assert_valid(&document, &op);
                    applied.push(op);
                }
                Err(
                    Error::NotFound(..)
                    | Error::AlreadyExists(..)
                    | Error::Occupied
                    | Error::LastStaff
                    | Error::InvalidScore(_)
                    | Error::InvalidVoice(_),
                ) => {
                    prop_assert_eq!(document.score(), &before, "{:?} failed but changed the score", op);
                }
                Err(error) => panic!("{op:?}: {error}"),
            }
        }
        let edited = document.score().clone();
        for op in applied.iter().rev() {
            prop_assert!(document.undo().unwrap(), "nothing to undo for {:?}", op);
            assert_valid(&document, &("undo", op));
        }
        prop_assert_eq!(document.score(), &original);
        for op in &applied {
            prop_assert!(document.redo().unwrap(), "nothing to redo for {:?}", op);
        }
        prop_assert_eq!(document.score(), &edited);
        assert_valid(&document, &"redo");
    }

    /// Faders let go among the edits (#863) are steps like the others: undo and redo go
    /// through them in order, each step keeps its number and kind, and a fader's step gives
    /// the values back and never the mute.
    #[test]
    fn fader_steps_undo_and_redo_among_the_edits(
        score in testgen::score(),
        steps in vec((step(), proptest::option::of((-60.0f32..10.0, -1.0f32..1.0))), 1..=12),
    ) {
        let mut document = Document::from_score(score).unwrap();
        // Mute isn't undone; the scores are compared without it.
        let state = |document: &Document| {
            let mut score = document.score().clone();
            for (_, channel) in &mut score.mixer.channels {
                channel.mute = false;
            }
            score
        };
        let master = model::ChannelMix { volume_db: 0.0, pan: 0.0, mute: false, solo: false };
        document.apply_untracked(Op::SetChannel { track: None, mix: master }).unwrap();
        let mut states = vec![(state(&document), 0)];
        for (step, fader) in &steps {
            let made = if let Some((volume_db, pan)) = *fader {
                let before = *document.score().mixer.channel(None).unwrap();
                let mix = model::ChannelMix { volume_db, pan, mute: !before.mute, solo: false };
                document.apply_untracked(Op::SetChannel { track: None, mix }).unwrap();
                document.record_levels(None, Some(before.volume_db), Some(before.pan))
            } else {
                let op = operation(document.score(), step);
                op.is_some_and(|op| document.apply(op).is_ok())
            };
            if made {
                prop_assert!(document.latest_step() > states.last().unwrap().1);
                states.push((state(&document), document.latest_step()));
            }
        }
        let mute = document.score().mixer.channel(None).unwrap().mute;
        let mut kinds = Vec::new();
        for pair in states.windows(2).rev() {
            prop_assert!(document.undo().unwrap());
            let replay = document.take_replay().unwrap();
            prop_assert_eq!((replay.step, replay.undone), (pair[1].1, true));
            prop_assert_eq!(&state(&document), &pair[0].0);
            prop_assert_eq!(document.latest_step(), pair[0].1);
            kinds.push(replay.kind);
        }
        for pair in states.windows(2) {
            prop_assert!(document.redo().unwrap());
            let replay = document.take_replay().unwrap();
            prop_assert_eq!((replay.step, replay.undone), (pair[1].1, false));
            prop_assert_eq!(Some(replay.kind), kinds.pop());
            prop_assert_eq!(&state(&document), &pair[1].0);
        }
        prop_assert_eq!(document.score().mixer.channel(None).unwrap().mute, mute);
    }

    #[test]
    fn a_group_or_nothing_that_fails_takes_its_edits_back(
        score in testgen::score(),
        steps in vec(step(), 1..=8),
    ) {
        let mut document = Document::from_score(score).unwrap();
        let original = document.score().clone();
        let failed: Result<(), Error> = document.group_or_nothing(|document| {
            for step in &steps {
                if let Some(op) = operation(document.score(), step) {
                    // An operation that fails changes nothing (above).
                    let _ = document.apply(op);
                }
            }
            Err(Error::Occupied)
        });
        prop_assert!(failed.is_err());
        prop_assert_eq!(document.score(), &original);
        prop_assert!(!document.can_undo());
        assert_valid(&document, &"a group that failed");
    }

    /// Steps taken back out of order (#865): what builds on a step goes with it and nothing
    /// else, the order doesn't matter, and all of them give the original song (and made again,
    /// in any order, the edited one).
    #[test]
    fn steps_undo_and_redo_in_any_order(
        score in testgen::score(),
        steps in vec(vec(step(), 1..=3), 1..=12),
        picks in vec(any::<u16>(), 48),
        stop in any::<u16>(),
    ) {
        let mut document = Document::from_score(score).unwrap();
        let original = sorted(document.score());
        for group in &steps {
            let _ = document.group(|document| {
                for step in group {
                    if let Some(op) = operation(document.score(), step) {
                        let _ = document.apply(op);
                    }
                }
                Ok(())
            });
            // The app makes no such song, and taking it apart again proves nothing.
            if !faults(document.score()).is_empty() {
                prop_assert!(document.undo().unwrap());
            }
        }
        prop_assert_eq!(faults(document.score()), Vec::<String>::new());
        // A last step, so that nothing is left to redo.
        let last = Op::SetMeta { field: MetaField::Artist, text: "Last".into() };
        document.apply(last).unwrap();
        let edited = sorted(document.score());
        let mut picks = picks.into_iter();
        let ids = |document: &Document, undo| -> Vec<u64> {
            document.steps(undo, usize::MAX).iter().map(|s| s.id).collect()
        };
        let all = ids(&document, true);

        // Some of them, in any order.
        let stay = usize::from(stop) % (all.len() + 1);
        while document.steps(true, usize::MAX).len() > stay {
            go(&mut document, true, picks.next().unwrap_or(0))?;
        }
        // The song without them is the same if they never were made again.
        let some = sorted(document.score());
        let left = ids(&document, true);
        while document.can_undo() {
            go(&mut document, true, picks.next().unwrap_or(0))?;
        }
        prop_assert_eq!(sorted(document.score()), original.clone());
        prop_assert_eq!(ids(&document, false).len(), all.len());
        for id in all.iter().rev().filter(|id| left.contains(id)) {
            prop_assert!(document.redo_step(*id).unwrap());
            prop_assert_eq!(document.take_replay().unwrap().also, 0);
        }
        prop_assert_eq!(sorted(document.score()), some);
        while document.can_redo() {
            go(&mut document, false, picks.next().unwrap_or(0))?;
        }
        prop_assert_eq!(sorted(document.score()), edited);
        while document.can_undo() {
            go(&mut document, true, picks.next().unwrap_or(0))?;
        }
        prop_assert_eq!(sorted(document.score()), original);
    }
}

/// How many bars `to` comes after `from`; 0 if it doesn't.
fn distance(score: &Score, from: Id, to: Id) -> usize {
    let at = |id| score.master_bar_index(id).unwrap_or(0);
    at(to).saturating_sub(at(from))
}

/// What is wrong with a song that the store doesn't mind: notes that don't fit the instrument
/// or the strings, chords that don't exist, meter regions of another length than their bars.
fn faults(score: &Score) -> Vec<String> {
    let mut faults = Vec::new();
    for track in &score.tracks {
        for staff in &track.staves {
            let local = staff.regions.iter().flat_map(|r| &r.bars).map(|l| &l.bar);
            let beats = staff.bars.iter().chain(local).flat_map(|b| &b.voices);
            for beat in beats.flat_map(|v| &v.beats) {
                let known = |id| staff.chords.iter().any(|c| c.id == id);
                if beat.chord.is_some_and(|id| !known(id)) {
                    faults.push(format!("the chord of {:?}", beat.id));
                }
                for note in &beat.notes {
                    let fits = match (track.instrument.kind, note.pitch) {
                        (InstrumentKind::Fretted, NotePitch::Fretted { string, .. }) => {
                            usize::from(string) < staff.tuning.len()
                        }
                        (InstrumentKind::Drums, NotePitch::Drum { piece }) => {
                            usize::from(piece) < track.instrument.drum_pieces.len()
                        }
                        (InstrumentKind::Pitched, NotePitch::Pitched { .. }) => true,
                        _ => false,
                    };
                    if !fits {
                        faults.push(format!("{:?} of {:?}", note.pitch, note.id));
                    }
                }
            }
            // By the time signatures: a pickup bar is as long as the notes in it, whatever
            // covers it.
            for region in &staff.regions {
                let bars = score.master_bars.iter();
                let covered: Rational = bars
                    .skip_while(|b| b.id != region.first_bar)
                    .take(1 + distance(score, region.first_bar, region.last_bar))
                    .map(|b| b.time_signature.bar_length())
                    .sum();
                let own: Rational = region
                    .bars
                    .iter()
                    .map(|b| b.time_signature.bar_length())
                    .sum();
                if covered != own {
                    faults.push(format!("{:?}: {covered:?} bars, {own:?}", region.id));
                }
            }
            let problems = score.region_problems(staff).into_iter();
            let placed = problems.filter(|(_, problem)| {
                matches!(
                    problem,
                    RegionProblem::BrokenRange | RegionProblem::Overlap { .. }
                )
            });
            faults.extend(placed.map(|problem| format!("{problem:?}")));
        }
    }
    faults
}

/// Undoes or redoes one of the steps there are, and checks that what goes with it is what the
/// list said.
fn go(document: &mut Document, undo: bool, pick: u16) -> Result<(), TestCaseError> {
    let steps = document.steps(undo, usize::MAX);
    let step = &steps[usize::from(pick) % steps.len()];
    let done = if undo {
        document.undo_step(step.id)
    } else {
        document.redo_step(step.id)
    };
    prop_assert!(done.unwrap());
    assert_valid(document, &(undo, step));
    prop_assert_eq!(
        faults(document.score()),
        Vec::<String>::new(),
        "{:?}",
        (undo, step)
    );
    let replay = document.take_replay().unwrap();
    prop_assert_eq!(
        (replay.step, replay.undone, replay.kind, replay.also),
        (step.id, undo, step.kind, step.also)
    );
    let left = document.steps(undo, usize::MAX);
    prop_assert_eq!(left.len(), steps.len() - 1 - step.also);
    prop_assert!(left.iter().all(|s| s.id != step.id));
    Ok(())
}

/// The score with the notes of each beat in the order of their IDs: which was typed first makes
/// no difference to the song.
fn sorted(score: &Score) -> Score {
    let mut score = score.clone();
    let staves = score.tracks.iter_mut().flat_map(|t| &mut t.staves);
    for staff in staves {
        let local = staff.regions.iter_mut().flat_map(|r| &mut r.bars);
        let bars = staff.bars.iter_mut().chain(local.map(|l| &mut l.bar));
        for beat in bars.flat_map(|b| &mut b.voices).flat_map(|v| &mut v.beats) {
            beat.notes.sort_by_key(|n| n.id);
        }
    }
    score
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Generated scores for property tests (#636): `proptest` strategies that make any score an
//! importer could hand to `document::Document::from_score`, small enough that a test can try
//! hundreds of them.
//!
//! Also a small SoundFont ([`sine_soundfont`]).
//!
//! Only tests use this crate (as a dev dependency). The strategies first make the parts with
//! placeholder IDs and references, then [`finish`] gives every object a fresh ID and makes the
//! references point at objects that exist: notes fit their track's instrument, sections,
//! tempo changes and automation points lie on existing bars, beats name chords of their staff.

mod soundfont;

use std::collections::BTreeSet;

use model::{
    AutomationLane, AutomationPoint, AutomationTarget, Bar, Beat, BeatMarks, Bend, ChannelMix,
    Chord, ChordDiagram, Clef, CurveShape, DirectionJump, DirectionTarget, DrumGroup, DrumLane,
    DrumLanes, DrumPiece, Duration, Dynamic, Fade, Fermata, FermataKind, Finger, Golpe, GpSound,
    Grace, Groove, GrooveTemplate, Hairpin, Harmonic, Humanize, Id, IdGen, Instrument,
    InstrumentKind, KeySignature, MAX_MARGIN_MM, MAX_STRUM_EARLY, MasterBar, MasterBarProperties,
    Meta, Notation, Note, NoteEffects, NotePitch, NoteValue, OctaveSign, Paper, Pedal, Pickup,
    Rasgueado, Ratio, STAFF_SIZE_MM, Score, Section, Simile, Slap, Staff, Stroke, StrokeDirection,
    StrokeKind, StyleField, StyleValue, Stylesheet, SwingGrid, TempoChange, Track, TripletFeel,
    Tuplet, Vibrato, Voice, set_fermata,
};
use proptest::collection::vec;
use proptest::option;
use proptest::prelude::*;
use proptest::sample::{select, subsequence};
use timing::{Rational, TimeSignature};

pub use soundfont::sine_soundfont;

/// The most master bars a generated score has.
pub const MAX_BARS: usize = 4;

/// The ID every object has until [`finish`] numbers them; a reference holds an index there.
const PLACEHOLDER: Id = Id {
    origin: 0,
    counter: 0,
};

fn placeholder(index: u32) -> Id {
    Id {
        origin: 0,
        counter: index,
    }
}

/// Short text: any characters but control characters.
pub fn text() -> impl Strategy<Value = String> {
    "\\PC{0,6}"
}

pub fn time_signature() -> impl Strategy<Value = TimeSignature> {
    (1u8..=15, select(vec![1u8, 2, 4, 8, 16, 32])).prop_map(|(numerator, denominator)| {
        TimeSignature {
            numerator,
            denominator,
        }
    })
}

const NOTE_VALUES: [NoteValue; 11] = [
    NoteValue::Long,
    NoteValue::DoubleWhole,
    NoteValue::Whole,
    NoteValue::Half,
    NoteValue::Quarter,
    NoteValue::Eighth,
    NoteValue::Sixteenth,
    NoteValue::ThirtySecond,
    NoteValue::SixtyFourth,
    NoteValue::OneHundredTwentyEighth,
    NoteValue::TwoHundredFiftySixth,
];

/// A tuplet, now and then inside another one.
pub fn tuplet() -> impl Strategy<Value = Tuplet> {
    let ratio = || (2u8..=9, 1u8..=8).prop_map(|(actual, normal)| Ratio::new(actual, normal));
    let outer = option::weighted(0.3, ratio());
    (ratio(), outer).prop_map(|(own, outer)| Tuplet {
        outer,
        ..Tuplet::new(own.actual, own.normal)
    })
}

pub fn duration() -> impl Strategy<Value = Duration> {
    (
        select(NOTE_VALUES.to_vec()),
        0u8..=2,
        option::weighted(0.3, tuplet()),
    )
        .prop_map(|(value, dots, tuplet)| Duration {
            value,
            dots,
            tuplet,
        })
}

pub fn dynamic() -> impl Strategy<Value = Dynamic> {
    use Dynamic::*;
    select(vec![PPP, PP, P, MP, MF, F, FF, FFF])
}

/// The properties of a master bar.
pub fn master_bar_properties() -> impl Strategy<Value = MasterBarProperties> {
    use DirectionJump::*;
    use DirectionTarget::*;
    use TripletFeel::*;
    let targets = vec![Coda, DoubleCoda, Segno, SegnoSegno, Fine];
    let jumps = vec![
        DaCapo,
        DaCapoAlFine,
        DalSegno,
        DalSegnoAlCoda,
        DaCoda,
        DaDoubleCoda,
    ];
    let feels = vec![
        None,
        Triplet8th,
        Triplet16th,
        Dotted8th,
        Dotted16th,
        Scottish8th,
        Scottish16th,
    ];
    (
        time_signature(),
        (-7i8..=7, any::<bool>()),
        any::<bool>(),
        option::of(1u32..=8),
        0u32..=255,
        subsequence(targets, 0..=2),
        subsequence(jumps, 0..=2),
        select(feels),
        any::<bool>(),
        (any::<bool>(), any::<bool>(), vec(fermata(), 0..=2)),
    )
        .prop_map(
            |(
                time_signature,
                (accidentals, minor),
                repeat_start,
                repeat_end,
                alternate_endings,
                targets,
                jumps,
                triplet_feel,
                double_bar,
                (free_time, pickup, marks),
            )| MasterBarProperties {
                time_signature,
                key_signature: KeySignature { accidentals, minor },
                repeat_start,
                repeat_end,
                alternate_endings,
                targets,
                jumps,
                triplet_feel,
                double_bar,
                free_time,
                pickup,
                fermatas: {
                    let mut fermatas = Vec::new();
                    for fermata in marks {
                        if fermata.offset < time_signature.bar_length() {
                            set_fermata(&mut fermatas, fermata);
                        }
                    }
                    fermatas
                },
            },
        )
}

/// A fermata at a sixteenth or a triplet eighth of a bar's first whole note.
fn fermata() -> impl Strategy<Value = Fermata> {
    let kinds = vec![FermataKind::Short, FermataKind::Medium, FermataKind::Long];
    let offset = prop_oneof![
        (0i64..16).prop_map(|k| Rational::new(k, 16)),
        (0i64..12).prop_map(|k| Rational::new(k, 12)),
    ];
    (offset, select(kinds), option::of(0u8..=100)).prop_map(|(offset, kind, gp_length)| Fermata {
        offset,
        kind,
        gp_length,
    })
}

pub fn groove() -> impl Strategy<Value = Groove> {
    use GrooveTemplate::*;
    let templates = vec![
        LaidBack,
        Pushed,
        Funk16ths,
        HipHop,
        Shuffle,
        BossaNova,
        ReggaeOneDrop,
        Backbeat,
    ];
    (
        select(vec![SwingGrid::Eighth, SwingGrid::Sixteenth]),
        // 1/2 (straight) to 3/4 (dotted), the triplet's 2/3 among them.
        prop_oneof![
            Just(Groove::triplet()),
            (0i64..=10).prop_map(|k| Rational::new(20 + k, 40))
        ],
        option::of(select(templates)),
        0u8..=100,
    )
        .prop_map(|(grid, swing, template, amount)| Groove {
            grid,
            swing,
            template,
            amount,
        })
}

/// A whole note split into eighths: an offset inside a bar of most time signatures.
fn offset() -> impl Strategy<Value = Rational> {
    (0i64..8).prop_map(|k| Rational::new(k, 8))
}

/// A tempo change; its bar is an index that [`finish`] folds into the score's bars.
fn tempo_change() -> impl Strategy<Value = TempoChange> {
    (
        0..MAX_BARS,
        offset(),
        200u32..=3000,
        select(vec![
            Rational::new(1, 4),
            Rational::new(1, 8),
            Rational::new(3, 8),
        ]),
        any::<bool>(),
        text(),
    )
        .prop_map(|(bar, offset, tenths, beat_unit, ramp_to_next, text)| {
            let quarters_per_minute = f64::from(tenths) / 10.0;
            TempoChange {
                id: PLACEHOLDER,
                bar,
                offset,
                quarters_per_minute,
                beats_per_minute: quarters_per_minute / (beat_unit.to_f64() * 4.0),
                beat_unit,
                ramp_to_next,
                text,
            }
        })
}

/// A bend or whammy curve: offsets 0–100, values in steps of a quarter tone.
fn bend() -> impl Strategy<Value = Bend> {
    let point = || (0u8..=100, -4i16..=12).prop_map(|(o, v)| (f32::from(o), f32::from(v) * 25.0));
    (point(), point(), point(), point()).prop_map(|(origin, middle1, middle2, destination)| Bend {
        origin,
        middle1,
        middle2,
        destination,
    })
}

pub fn note_effects() -> impl Strategy<Value = NoteEffects> {
    let harmonic = (
        select(vec![
            "Natural",
            "Artificial",
            "Pinch",
            "Tap",
            "Semi",
            "Feedback",
        ]),
        0u8..=96,
    )
        .prop_map(|(kind, quarter)| Harmonic {
            kind: kind.to_string(),
            fret: f32::from(quarter) / 4.0,
        });
    (
        any::<[bool; 8]>(),
        0u8..=0x1f,
        any::<u8>(),
        option::weighted(0.2, harmonic),
        option::weighted(0.2, bend()),
        option::weighted(0.2, 1u8..=24),
        option::weighted(0.2, dynamic()),
        option::weighted(0.2, 1u8..=5),
    )
        .prop_map(
            |(flags, accent_flags, slide_flags, harmonic, bend, trill, dynamic, finger)| {
                NoteEffects {
                    palm_mute: flags[0],
                    let_ring: flags[1],
                    dead: flags[2],
                    ghost: flags[3],
                    vibrato: match (flags[4], flags[7]) {
                        (false, _) => None,
                        (true, false) => Some(Vibrato::Slight),
                        (true, true) => Some(Vibrato::Wide),
                    },
                    hammer_pull: flags[5],
                    tapped: flags[6],
                    accent_flags,
                    slide_flags,
                    harmonic,
                    bend,
                    trill,
                    dynamic,
                    finger,
                }
            },
        )
}

/// A note; its pitch holds two numbers that [`finish`] turns into a pitch the track can play.
fn note() -> impl Strategy<Value = Note> {
    (any::<u8>(), 0u8..=24, any::<bool>(), note_effects()).prop_map(|(a, b, tied, effects)| Note {
        id: PLACEHOLDER,
        pitch: NotePitch::Fretted { string: a, fret: b },
        tied,
        effects,
    })
}

fn octave_sign() -> impl Strategy<Value = OctaveSign> {
    select(OctaveSign::ALL.to_vec())
}

fn beat_marks() -> impl Strategy<Value = BeatMarks> {
    (
        0u8..=3,
        option::of(select(vec![Fade::In, Fade::Out, Fade::VolumeSwell])),
        option::of(select(vec![Slap::Tap, Slap::Slap, Slap::Pop])),
        option::weighted(0.2, bend()),
        option::of(select(vec![Hairpin::Crescendo, Hairpin::Decrescendo])),
        any::<bool>(),
        option::weighted(0.3, octave_sign()),
        technique_marks(),
    )
        .prop_map(
            |(tremolo_picking, fade, slap, whammy, hairpin, ring_break, octave, more)| BeatMarks {
                tremolo_picking,
                fade,
                slap,
                whammy,
                hairpin,
                octave,
                ring_break,
                ..more
            },
        )
}

/// The techniques of a beat that came with #176, #185 and #238.
fn technique_marks() -> impl Strategy<Value = BeatMarks> {
    (
        any::<[bool; 3]>(),
        option::weighted(0.2, select(vec![Vibrato::Slight, Vibrato::Wide])),
        option::weighted(0.2, select(Rasgueado::ALL.to_vec())),
        option::weighted(0.2, select(vec![Golpe::Finger, Golpe::Thumb])),
        option::weighted(0.2, select(Pedal::ALL.to_vec())),
    )
        .prop_map(|(flags, bar_vibrato, rasgueado, golpe, pedal)| BeatMarks {
            slashed: flags[0],
            legato: flags[1],
            grace_by_value: flags[2],
            bar_vibrato,
            rasgueado,
            golpe,
            pedal,
            ..BeatMarks::default()
        })
}

fn stroke() -> impl Strategy<Value = Stroke> {
    let kind = prop_oneof![
        Just(StrokeKind::Pick),
        Just(StrokeKind::Arpeggio),
        (0i64..=960, 0..=MAX_STRUM_EARLY).prop_map(|(t, early)| StrokeKind::Brush {
            length: Rational::new(t, 3840),
            early,
        }),
    ];
    (
        select(vec![StrokeDirection::Down, StrokeDirection::Up]),
        kind,
    )
        .prop_map(|(direction, kind)| Stroke { direction, kind })
}

/// A beat; its chord, if any, is an index into its staff's chords.
pub fn beat() -> impl Strategy<Value = Beat> {
    (
        duration(),
        option::weighted(0.15, select(vec![Grace::BeforeBeat, Grace::OnBeat])),
        dynamic(),
        option::weighted(0.15, stroke()),
        beat_marks(),
        option::weighted(0.2, 0u32..4),
        vec(text(), 0..=2),
        option::weighted(0.2, text()),
        vec(note(), 0..=3),
    )
        .prop_map(
            |(duration, grace, dynamic, stroke, marks, chord, lyrics, text, notes)| Beat {
                id: PLACEHOLDER,
                duration,
                grace,
                dynamic,
                stroke,
                marks,
                chord: chord.map(placeholder),
                lyrics,
                text: text.unwrap_or_default(),
                notes,
            },
        )
}

const SIMILES: [Simile; 3] = [Simile::Single, Simile::DoubleFirst, Simile::DoubleSecond];

fn bar() -> impl Strategy<Value = Bar> {
    let clef = select(vec![
        Clef::Treble,
        Clef::Bass,
        Clef::Alto,
        Clef::Tenor,
        Clef::Neutral,
    ]);
    let voices = subsequence(vec![0u8, 1, 2, 3], 0..=2).prop_flat_map(|slots| {
        let count = slots.len();
        vec(vec(beat(), 1..=3), count).prop_map(move |beats| {
            slots
                .iter()
                .zip(beats)
                .map(|(&slot, beats)| Voice { slot, beats })
                .collect::<Vec<_>>()
        })
    });
    // A sign counts only in a bar without beats, but any bar can store one.
    let simile = option::weighted(0.3, select(SIMILES.to_vec()));
    let octave = option::weighted(0.3, octave_sign());
    (clef, octave, simile, voices).prop_map(|(clef, clef_octave, simile, voices)| Bar {
        simile,
        clef_octave,
        clef,
        voices,
    })
}

pub fn chord() -> impl Strategy<Value = Chord> {
    use Finger::*;
    let finger = select(vec![Thumb, Index, Middle, Ring, Pinky]);
    (
        text(),
        0u8..=24,
        vec(option::of(0u8..=24), 0..=7),
        vec(option::of(finger), 0..=7),
        vec(0u8..=24, 0..=2),
        any::<bool>(),
    )
        .prop_map(
            |(name, first_fret, frets, fingers, barres, show_diagram)| Chord {
                id: PLACEHOLDER,
                name,
                diagram: ChordDiagram {
                    first_fret,
                    frets,
                    fingers,
                    barres,
                },
                show_diagram,
            },
        )
}

/// A staff with [`MAX_BARS`] bars; [`finish`] keeps as many as the score has.
fn staff() -> impl Strategy<Value = Staff> {
    (
        vec(20u8..=90, 1..=7),
        0u8..=12,
        vec(bar(), MAX_BARS),
        option::weighted(0.2, 0..MAX_BARS - 1),
        vec(chord(), 0..=2),
    )
        .prop_map(|(tuning, capo_fret, mut bars, double, chords)| {
            // Two halves next to each other are too rare otherwise.
            if let Some(first) = double {
                for (bar, half) in bars[first..].iter_mut().zip(&SIMILES[1..]) {
                    bar.voices.clear();
                    bar.simile = Some(*half);
                }
            }
            Staff {
                id: PLACEHOLDER,
                tuning,
                capo_fret,
                bars,
                regions: Vec::new(),
                chords,
            }
        })
}

fn instrument() -> impl Strategy<Value = Instrument> {
    let kind = select(vec![
        InstrumentKind::Fretted,
        InstrumentKind::Drums,
        InstrumentKind::Pitched,
    ]);
    let piece =
        (text(), -10i8..=20, 27u8..=87).prop_map(|(name, staff_line, midi_note)| DrumPiece {
            name,
            staff_line,
            midi_note,
        });
    let gp_sound = (
        (text(), text(), text()),
        option::of(0u8..=4),
        vec(text(), 0..=2),
        option::of((0u8..=100).prop_map(|v| f32::from(v) / 100.0)),
        option::of((-100i8..=100).prop_map(|v| f32::from(v) / 100.0)),
    )
        .prop_map(
            |((soundbank, name, category), pickup_setting, effects, mixer_volume, mixer_pan)| {
                GpSound {
                    soundbank,
                    name,
                    category,
                    pickup_setting,
                    effects,
                    mixer_volume,
                    mixer_pan,
                }
            },
        );
    (
        kind,
        select(vec!["electricGuitar", "bass", "grandPiano", "drumKit", ""]),
        0u8..=127,
        0u8..=127,
        vec(piece, 1..=4),
        option::of(select(
            Pickup::ALL.iter().map(|&(_, p)| p).collect::<Vec<_>>(),
        )),
        gp_sound,
    )
        .prop_map(
            |(kind, gp_type, midi_program, midi_bank, drum_pieces, pickup, gp_sound)| Instrument {
                kind,
                gp_type: gp_type.to_string(),
                midi_program,
                midi_bank,
                drum_pieces: if kind == InstrumentKind::Drums {
                    drum_pieces
                } else {
                    Vec::new()
                },
                pickup,
                gp_sound,
            },
        )
}

fn drum_lanes() -> impl Strategy<Value = DrumLanes> {
    let lane = prop_oneof![
        (0u16..4).prop_map(DrumLane::Piece),
        (27u8..=87).prop_map(DrumLane::Sound)
    ];
    (
        vec(lane, 0..=4),
        subsequence(DrumGroup::ALL.to_vec(), 0..=2),
    )
        .prop_map(|(lanes, collapsed)| DrumLanes { lanes, collapsed })
}

pub fn track() -> impl Strategy<Value = Track> {
    (
        (text(), text(), any::<[u8; 3]>()),
        instrument(),
        vec(staff(), 1..=2),
        option::weighted(0.2, drum_lanes()),
        any::<[bool; 3]>(),
        (0u16..=Humanize::ADRIAN_MAX, any::<bool>()),
    )
        .prop_map(
            |(
                (name, short_name, color),
                instrument,
                staves,
                drum_lanes,
                [standard, tab, slash],
                (h, a),
            )| {
                Track {
                    id: PLACEHOLDER,
                    name,
                    short_name,
                    color,
                    instrument,
                    staves,
                    drum_lanes,
                    notation: Notation {
                        standard,
                        tab,
                        slash,
                    },
                    humanize: Humanize::DEFAULT.with_adrian(a).with_percent(h),
                }
            },
        )
}

fn meta() -> impl Strategy<Value = Meta> {
    (vec(text(), 10)).prop_map(|t| {
        let mut t = t.into_iter();
        let mut next = || t.next().unwrap_or_default();
        Meta {
            title: next(),
            subtitle: next(),
            artist: next(),
            album: next(),
            words: next(),
            music: next(),
            copyright: next(),
            tabber: next(),
            instructions: next(),
            notices: next(),
        }
    })
}

/// An automation lane: its target is the master (track `None`) or a track by index, its
/// points' bars are indices that [`finish`] folds into the score's bars, and their values a
/// share of the target's range.
type LanePlan = (Option<(u8, bool)>, Vec<(usize, Rational, u8, CurveShape)>);

fn lane_plan() -> impl Strategy<Value = LanePlan> {
    use CurveShape::*;
    let point = (
        0..MAX_BARS,
        offset(),
        0u8..=100,
        select(vec![Step, Linear, Exponential, SCurve]),
    );
    (option::of((any::<u8>(), any::<bool>())), vec(point, 0..=3))
}

/// A stylesheet with some of its settings changed.
pub fn stylesheet() -> impl Strategy<Value = Stylesheet> {
    let fields = StyleField::all();
    let change = (
        option::weighted(0.3, 0.0f32..=1.0),
        text(),
        any::<prop::sample::Index>(),
    );
    vec(change, fields.len()).prop_map(move |changes| {
        let mut style = Stylesheet::default();
        for (&field, (share, text, index)) in fields.iter().zip(changes) {
            let Some(share) = share else { continue };
            let within = |(low, high): (f32, f32)| StyleValue::Number(low + (high - low) * share);
            let value = match (field, style.get(field)) {
                (StyleField::Paper, _) => StyleValue::Text(index.get(&Paper::ALL).key().into()),
                (StyleField::Choice(c), _) => StyleValue::Text((*index.get(c.options())).into()),
                (StyleField::Amount(a), _) => within(a.range()),
                (StyleField::StaffSize, _) => within(STAFF_SIZE_MM),
                (_, StyleValue::Number(_)) => within((0.0, MAX_MARGIN_MM)),
                (_, StyleValue::Bool(on)) => StyleValue::Bool(!on),
                (_, StyleValue::Text(_)) => StyleValue::Text(text),
            };
            assert!(style.set(field, value), "{field:?}");
        }
        style
    })
}

/// A score that `document::Document::from_score` accepts.
pub fn score() -> impl Strategy<Value = Score> {
    (
        meta(),
        vec(master_bar_properties(), 1..=MAX_BARS),
        subsequence((0..MAX_BARS).collect::<Vec<_>>(), 0..=2),
        vec((text(), text(), option::weighted(0.3, groove())), 2),
        vec(tempo_change(), 0..=3),
        vec(track(), 1..=3),
        vec(lane_plan(), 0..=2),
        vec(option::of((-600i16..=60, -10i8..=10, any::<bool>())), 3),
        stylesheet(),
    )
        .prop_map(
            |(meta, bars, section_bars, section_texts, tempo, tracks, lanes, mixes, stylesheet)| {
                let mut score = Score {
                    meta,
                    stylesheet,
                    master_bars: bars
                        .into_iter()
                        .map(|p| MasterBar::with_properties(PLACEHOLDER, p))
                        .collect(),
                    tempo_changes: tempo,
                    tracks,
                    ..Score::default()
                };
                let bar_count = score.master_bars.len();
                score.sections = section_bars
                    .into_iter()
                    .filter(|&bar| bar < bar_count)
                    .zip(section_texts)
                    .map(|(first_bar, (letter, name, groove))| Section {
                        id: PLACEHOLDER,
                        first_bar,
                        letter,
                        name,
                        groove,
                    })
                    .collect();
                finish(&mut score, &lanes, &mixes);
                score
            },
        )
}

/// Makes the notes of a generated beat playable on a staff of an instrument of `kind` with
/// `strings` strings and `pieces` drum pieces: each note's two numbers become a string and
/// fret, a MIDI pitch or a drum piece, and of several notes on one string, pitch or piece
/// only the first stays.
pub fn fit_notes(notes: &mut Vec<Note>, kind: InstrumentKind, strings: usize, pieces: usize) {
    let mut seen = BTreeSet::new();
    notes.retain_mut(|note| {
        let (a, b) = match note.pitch {
            NotePitch::Fretted { string, fret } => (string, fret),
            NotePitch::Pitched { midi } => (midi, 0),
            NotePitch::Drum { piece } => (piece as u8, 0),
        };
        let (pitch, key) = match kind {
            InstrumentKind::Fretted => {
                let string = a % strings.max(1) as u8;
                (NotePitch::Fretted { string, fret: b }, u16::from(string))
            }
            InstrumentKind::Pitched => (NotePitch::Pitched { midi: a % 128 }, u16::from(a % 128)),
            InstrumentKind::Drums => {
                let piece = u16::from(a) % pieces.max(1) as u16;
                (NotePitch::Drum { piece }, piece)
            }
        };
        note.pitch = pitch;
        seen.insert(key)
    });
}

/// Numbers every object, cuts the staves to the score's bars and turns the placeholder
/// references into real ones (see the module documentation).
fn finish(score: &mut Score, lanes: &[LanePlan], mixes: &[Option<(i16, i8, bool)>]) {
    let mut ids = IdGen::default();
    let bar_count = score.master_bars.len();
    for bar in &mut score.master_bars {
        bar.id = ids.next_id();
    }
    for section in &mut score.sections {
        section.id = ids.next_id();
    }
    for change in &mut score.tempo_changes {
        change.id = ids.next_id();
        change.bar %= bar_count;
    }
    for track in &mut score.tracks {
        track.id = ids.next_id();
        let kind = track.instrument.kind;
        let pieces = track.instrument.drum_pieces.len();
        for staff in &mut track.staves {
            staff.id = ids.next_id();
            staff.bars.truncate(bar_count);
            for chord in &mut staff.chords {
                chord.id = ids.next_id();
            }
            let chords: Vec<Id> = staff.chords.iter().map(|c| c.id).collect();
            let strings = staff.tuning.len();
            for beat in staff
                .bars
                .iter_mut()
                .flat_map(|b| &mut b.voices)
                .flat_map(|v| &mut v.beats)
            {
                beat.id = ids.next_id();
                beat.chord = beat
                    .chord
                    .and_then(|index| chords.get(index.counter as usize % chords.len().max(1)))
                    .copied();
                fit_notes(&mut beat.notes, kind, strings, pieces);
                for note in &mut beat.notes {
                    note.id = ids.next_id();
                }
            }
        }
    }
    let track_ids: Vec<Id> = score.tracks.iter().map(|t| t.id).collect();
    for (target, points) in lanes {
        let target = match *target {
            None => AutomationTarget::MasterVolume,
            Some((index, volume)) => {
                let track = track_ids[usize::from(index) % track_ids.len()];
                if volume {
                    AutomationTarget::TrackVolume(track)
                } else {
                    AutomationTarget::TrackPan(track)
                }
            }
        };
        if score.automation.iter().any(|lane| lane.target == target) {
            continue;
        }
        let (low, high) = target.range();
        let mut lane = AutomationLane {
            id: ids.next_id(),
            target,
            points: points
                .iter()
                .map(|&(bar, offset, share, shape)| AutomationPoint {
                    id: ids.next_id(),
                    bar: bar % bar_count,
                    offset,
                    value: low + (high - low) * f32::from(share) / 100.0,
                    shape,
                })
                .collect(),
        };
        lane.sort();
        score.automation.push(lane);
    }
    for (&track, mix) in track_ids.iter().zip(mixes) {
        if let Some((tenth_db, pan, mute)) = *mix {
            let mix = ChannelMix {
                volume_db: f32::from(tenth_db) / 10.0,
                pan: f32::from(pan) / 10.0,
                mute,
                solo: false,
            };
            score.mixer.channels.push((Some(track), mix));
        }
    }
}

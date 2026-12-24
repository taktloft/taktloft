// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Score → notes in seconds, per track.

use std::collections::HashMap;

use model::{
    Bend, Dynamic, Fade, Grace, Id, InstrumentKind, NoteEffects, NotePitch, Score, Track, Voice,
    slide,
};
use timing::Rational;

use crate::automation::{self, AutomationCurve};
use crate::curve::{NoteCurve, Vibrato, combine, strictly_rising};
use crate::drums::drum_key;
use crate::groove::BarFeel;
use crate::hairpin::{self, Ramp};
use crate::staff::StaffBars;
use crate::tempo::{Held, TempoMap, TempoPoint};
use crate::unroll::{Occurrence, play_order};
use crate::{harmonic, repeat, strum};

/// A note as played: when, how long, which key, how hard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayedNote {
    /// The written note (the first of a tied chain).
    pub id: Id,
    /// Seconds from the start of the performance.
    pub start: f64,
    /// In a marked strum or arpeggio: how long after its beat the note is struck, in seconds
    /// (negative before it; `start` has it already).
    pub strum: Option<f64>,
    pub length: f64,
    /// MIDI key.
    pub key: u8,
    /// 0.0–1.0
    pub velocity: f32,
    /// String (0 = lowest) for fretted instruments.
    pub string: Option<u8>,
    /// For drum notes, the kit key ([`crate::drums::drum_key`]): Guitar Pro's articulation
    /// number, which tells a rim shot, a half-open hi-hat or a choke from a plain hit.
    /// `key` stays the General MIDI note.
    pub articulation: Option<u8>,
    /// Index into [`Part::curves`]: how the note bends, slides, vibrates or fades while it
    /// sounds.
    pub curve: Option<u32>,
}

impl PlayedNote {
    /// When the note's beat is, wherever in its strum the note is struck.
    pub fn beat(&self) -> f64 {
        self.start - self.strum.unwrap_or(0.0)
    }
}

/// The notes of one track.
#[derive(Clone, Debug)]
pub struct Part {
    /// Index into [`Score::tracks`].
    pub track: usize,
    pub program: u8,
    pub drums: bool,
    /// Sorted by start.
    pub notes: Vec<PlayedNote>,
    /// The curves of the notes that have one ([`PlayedNote::curve`]).
    pub curves: Vec<NoteCurve>,
}

/// A metronome click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    pub start: f64,
    /// The first beat of a bar.
    pub accent: bool,
}

/// A compiled score.
#[derive(Clone, Debug)]
pub struct Performance {
    /// The bars in the order they are played.
    pub bars: Vec<Occurrence>,
    /// Start of each occurrence in seconds, plus the end of the last.
    pub bar_seconds: Vec<f64>,
    pub tempo: TempoMap,
    pub parts: Vec<Part>,
    /// The volume and pan lanes of the score in seconds on the performance timeline, one
    /// curve per lane that has points ([`automation`]).
    pub automation: Vec<AutomationCurve>,
    /// Time signature beats of each master bar, for the metronome: (beats, beat length).
    beats: Vec<(u32, Rational)>,
    /// How much of its meter the first bar leaves out, as a pickup bar.
    pickup_gap: Rational,
}

/// Where the playhead is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cursor {
    /// Index into [`Performance::bars`].
    pub occurrence: usize,
    /// Index into [`Score::master_bars`].
    pub bar: usize,
    /// Whole notes from the start of the bar.
    pub offset: f64,
    /// Seconds from the start of the performance (the song's own time, whatever the speed).
    pub seconds: f64,
}

/// One written note's share of a span: the techniques that shape its sound.
#[derive(Clone, Debug)]
struct Seg {
    start: Rational,
    end: Rational,
    bend: Option<Bend>,
    /// The beat's whammy bar.
    whammy: Option<Bend>,
    fade: Option<Fade>,
    vibrato: bool,
    slide: u8,
    /// Its part of a hairpin that changes the loudness.
    hairpin: Option<Ramp>,
}

/// A note span in whole notes before it is converted to seconds.
#[derive(Clone, Debug)]
struct Span {
    id: Id,
    start: Rational,
    end: Rational,
    key: u8,
    articulation: Option<u8>,
    velocity: f32,
    string: Option<u8>,
    /// See [`PlayedNote::strum`].
    strum: Option<f64>,
    staff: usize,
    let_ring: bool,
    /// Where the written note starts and ends, before trills, tremolo picking, staccato and
    /// the like split or shorten it.
    origin: Rational,
    written_end: Rational,
    /// The written notes this span sounds (more than one with ties); empty for notes
    /// without techniques.
    segs: Vec<Seg>,
    /// Slides to the next note on the string: where the glide's note starts and ends, and how
    /// far the next note is above the last one in semitones.
    slide_to: Vec<(Rational, Rational, f64)>,
    /// Played as part of the span before it (a legato slide's destination).
    merged: bool,
}

/// How long a grace note lasts: a 32nd, or less if it is written shorter.
fn grace_length(written: Rational) -> Rational {
    written.min(Rational::new(1, 32))
}

/// When one beat of a voice sounds in one occurrence of its bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeatTime {
    /// Index into the voice's beats.
    pub beat: usize,
    /// Where the beat is written, from the bar start, in whole notes.
    pub offset: Rational,
    /// When it sounds, on the performance timeline (whole notes, as [`Occurrence::start`]):
    /// triplet feel applied, grace notes placed before or on the beat.
    pub start: Rational,
    pub end: Rational,
    /// The groove's velocity factor for this beat, in percent (100 when there is none).
    pub gain: u16,
}

/// When the beats of `voice` sound in `occurrence`: the timing every instrument shares (the
/// SoundFont's notes, the guitar engine's strokes). Beats that start after the bar line and
/// grace notes without room are left out. `out` is cleared first.
pub fn beat_times(feel: &BarFeel, occurrence: &Occurrence, voice: &Voice, out: &mut Vec<BeatTime>) {
    out.clear();
    let place = |offset: Rational| occurrence.start + feel.place(offset);
    let mut offset = Rational::ZERO;
    // On-beat grace notes delay the next beat by this much.
    let mut delay = Rational::ZERO;
    for (index, beat) in voice.beats.iter().enumerate() {
        // Guitar Pro lets a voice hold more than its bar; what starts after the bar line
        // isn't played.
        if offset >= occurrence.length {
            break;
        }
        let written = beat.duration.length();
        let (start, end) = match beat.grace {
            Some(Grace::BeforeBeat) => {
                let g = grace_length(written);
                (place(offset) - g, place(offset))
            }
            Some(Grace::OnBeat) => {
                let g = grace_length(written);
                let start = place(offset) + delay;
                delay += g;
                (start, start + g)
            }
            None => {
                let start = place(offset) + delay;
                delay = Rational::ZERO;
                (start, place(offset + written))
            }
        };
        let at = offset;
        if beat.grace.is_none() {
            offset += written;
        }
        if end > start {
            out.push(BeatTime {
                beat: index,
                offset: at,
                start,
                end,
                gain: feel.gain(at),
            });
        }
    }
}

pub fn velocity(dynamic: Dynamic) -> f32 {
    match dynamic {
        Dynamic::PPP => 0.25,
        Dynamic::PP => 0.35,
        Dynamic::P => 0.45,
        Dynamic::MP => 0.55,
        Dynamic::MF => 0.65,
        Dynamic::F => 0.75,
        Dynamic::FF => 0.88,
        Dynamic::FFF => 1.0,
    }
}

use model::articulation::{ACCENT, HEAVY_ACCENT, STACCATO};

/// How far past its written end a let-ring note may sound when no later note stops it.
fn let_ring_tail() -> Rational {
    Rational::integer(2)
}

/// When the bars play, without compiling any notes: the bars in the order they are played
/// (repeats and jumps unrolled), the tempo map and the start of each occurrence in seconds.
#[derive(Clone, Debug)]
pub struct BarTimes {
    /// The bars in the order they are played.
    pub bars: Vec<Occurrence>,
    pub tempo: TempoMap,
    /// Start of each occurrence in seconds, plus the end of the last.
    pub bar_seconds: Vec<f64>,
}

impl BarTimes {
    pub fn of(score: &Score) -> BarTimes {
        let bars = play_order(score);
        let mut points = Vec::new();
        for occurrence in &bars {
            for change in score
                .tempo_changes
                .iter()
                .filter(|c| c.bar == occurrence.bar)
            {
                points.push(TempoPoint {
                    position: occurrence.start + change.offset,
                    qpm: change.quarters_per_minute,
                    ramp: change.ramp_to_next,
                });
            }
        }
        let tempo = TempoMap::new(&points).held(&holds(score, &bars));
        let mut bar_seconds: Vec<f64> = bars.iter().map(|o| tempo.seconds(o.start)).collect();
        bar_seconds.push(tempo.seconds(bars.last().map_or(Rational::ZERO, |o| o.end())));
        BarTimes {
            bars,
            tempo,
            bar_seconds,
        }
    }

    /// The playing time of the whole song in seconds.
    pub fn seconds(&self) -> f64 {
        self.bar_seconds.last().copied().unwrap_or(0.0)
    }

    /// Seconds at `offset` whole notes into master bar `bar`, the first time it is played; `None`
    /// if the song never plays that bar.
    pub fn first_seconds_at(&self, bar: usize, offset: Rational) -> Option<f64> {
        let occurrence = self.bars.iter().find(|o| o.bar == bar)?;
        Some(
            self.tempo
                .seconds(occurrence.start + offset.min(occurrence.length)),
        )
    }
}

/// Where fermatas hold the music in bars as they are played: every time they are played.
pub(crate) fn holds(score: &Score, bars: &[Occurrence]) -> Vec<Held> {
    bars.iter()
        .flat_map(|occurrence| {
            let holds = score.holds(occurrence.bar).into_iter();
            holds.map(|hold| Held {
                start: occurrence.start + hold.start,
                end: occurrence.start + hold.end,
                stretch: hold.stretch.to_f64(),
            })
        })
        .collect()
}

impl Performance {
    pub fn compile(score: &Score) -> Performance {
        let BarTimes {
            bars,
            tempo,
            bar_seconds,
        } = BarTimes::of(score);
        let parts = score
            .tracks
            .iter()
            .enumerate()
            .map(|(i, track)| compile_track(score, i, track, &bars, &tempo))
            .collect();
        let automation = automation::compile(score, &bars, &tempo);
        let beats = score
            .master_bars
            .iter()
            .map(|bar| {
                let ts = bar.time_signature;
                // Compound meters (6/8, 9/8, 12/8) click dotted quarters.
                if ts.denominator >= 8 && ts.numerator > 3 && ts.numerator % 3 == 0 {
                    (
                        u32::from(ts.numerator / 3),
                        Rational::new(3, i64::from(ts.denominator)),
                    )
                } else {
                    (
                        u32::from(ts.numerator.max(1)),
                        Rational::new(1, i64::from(ts.denominator.max(1))),
                    )
                }
            })
            .collect();
        Performance {
            bars,
            bar_seconds,
            tempo,
            parts,
            automation,
            beats,
            pickup_gap: score.pickup_gap(0),
        }
    }

    /// Length of the performance in seconds.
    pub fn seconds(&self) -> f64 {
        self.bar_seconds.last().copied().unwrap_or(0.0)
    }

    /// Where the playhead is at `seconds`, or `None` before the start and after the end.
    pub fn locate(&self, seconds: f64) -> Option<Cursor> {
        if !(0.0..self.seconds()).contains(&seconds) {
            return None;
        }
        let i = self.bar_seconds.partition_point(|&s| s <= seconds) - 1;
        let occurrence = self.bars.get(i)?;
        let offset = self.tempo.position(seconds) - occurrence.start.to_f64();
        Some(Cursor {
            occurrence: i,
            bar: occurrence.bar,
            offset: offset.clamp(0.0, occurrence.length.to_f64()),
            seconds,
        })
    }

    /// The first occurrence of master bar `bar`, for starting playback there.
    pub fn first_occurrence(&self, bar: usize) -> Option<usize> {
        self.bars.iter().position(|o| o.bar == bar)
    }

    /// Where in its meter master bar `bar` starts: past 0 for a pickup bar.
    fn gap(&self, bar: usize) -> Rational {
        if bar == 0 {
            self.pickup_gap
        } else {
            Rational::ZERO
        }
    }

    /// The metronome clicks of occurrences `range`, in seconds. In a pickup bar they are those
    /// of the end of a whole bar.
    pub fn metronome(&self, range: std::ops::Range<usize>) -> Vec<Click> {
        let mut clicks = Vec::new();
        for occurrence in self.bars.get(range).unwrap_or_default() {
            let Some(&(count, unit)) = self.beats.get(occurrence.bar) else {
                continue;
            };
            let gap = self.gap(occurrence.bar);
            for k in 0..count {
                let beat = unit * Rational::integer(i64::from(k));
                if beat < gap {
                    continue;
                }
                let position = occurrence.start + beat - gap;
                if position >= occurrence.end() {
                    break;
                }
                clicks.push(Click {
                    start: self.tempo.seconds(position),
                    accent: k == 0,
                });
            }
        }
        clicks
    }

    /// The metronome's beats in the bar of occurrence `occurrence`, and how long one is.
    fn meter(&self, occurrence: usize) -> (u32, Rational) {
        self.bars
            .get(occurrence)
            .and_then(|o| self.beats.get(o.bar))
            .copied()
            .unwrap_or((4, Rational::new(1, 4)))
    }

    /// How many beats the metronome gives the bar of occurrence `occurrence`.
    pub fn beats_of(&self, occurrence: usize) -> u32 {
        self.meter(occurrence).0
    }

    /// The metronome's beat at `cursor`, from 1, and how many its bar has. A pickup bar has the
    /// last beats of a whole one.
    pub fn beat_at(&self, cursor: &Cursor) -> (u32, u32) {
        let (count, unit) = self.meter(cursor.occurrence);
        // A position from seconds may be a hair before its beat.
        let offset = cursor.offset + self.gap(cursor.bar).to_f64() + 1e-6;
        let beat = (offset / unit.to_f64()) as u32;
        (beat.min(count - 1) + 1, count)
    }

    /// A count-in of `bars` bars before occurrence `from`: the clicks (in seconds, starting at
    /// 0) and how long it lasts. It uses the time signature and tempo at `from` (a fermata there
    /// doesn't slow it down). Before a pickup bar it is longer by what the pickup leaves out of
    /// its bar, so the pickup comes on its beat: one quarter before 4/4 is counted in with
    /// "1 2 3 4 1 2 3".
    pub fn count_in(&self, from: usize, bars: u32) -> (Vec<Click>, f64) {
        let Some(occurrence) = self.bars.get(from) else {
            return (Vec::new(), 0.0);
        };
        let (count, unit) = self.meter(from);
        let beat = unit.to_f64() * 240.0 / self.tempo.written_qpm(occurrence.start);
        let gap = self.gap(occurrence.bar).to_f64() / unit.to_f64();
        let beats = f64::from(bars * count) + gap;
        let clicks = (0..(bars + 1) * count)
            .take_while(|&k| f64::from(k) < beats - 1e-9)
            .map(|k| Click {
                start: f64::from(k) * beat,
                accent: k % count == 0,
            })
            .collect();
        (clicks, beats * beat)
    }
}

/// The note a tie on one string or key continues, as far as the sound goes.
struct Carried {
    /// Where it ends: a tie must start there.
    end: Rational,
    tremolo: u8,
    effects: NoteEffects,
    /// Its loudness at its end, before the master gain (see `written`).
    velocity: f32,
}

/// The least a note of a strum sounds, in seconds.
const SHORTEST_STRUMMED: f64 = 0.02;

fn compile_track(
    score: &Score,
    index: usize,
    track: &Track,
    bars: &[Occurrence],
    tempo: &TempoMap,
) -> Part {
    let drums = track.instrument.kind == InstrumentKind::Drums;
    let mut spans: Vec<Span> = Vec::new();
    // The span a tie on (staff, key) would continue.
    let mut sounding: HashMap<(usize, u8), usize> = HashMap::new();
    // What a tie on (staff, key) continues: the note it follows (#704).
    let mut carried: HashMap<(usize, u8), Carried> = HashMap::new();
    // Where the staves have a ring break (#697): (staff, start), whatever the beat holds.
    let mut ring_breaks: Vec<(usize, Rational)> = Vec::new();
    let mut times = Vec::new();
    let staves: Vec<StaffBars> = track
        .staves
        .iter()
        .map(|staff| StaffBars::new(score, staff))
        .collect();
    let hairpins: Vec<HashMap<Id, Ramp>> = track
        .staves
        .iter()
        .map(|staff| hairpin::ramps(score, staff))
        .collect();
    for occurrence in bars {
        let feel = BarFeel::of(score, occurrence.bar, occurrence.length);
        for (s, (staff, placed)) in track.staves.iter().zip(&staves).enumerate() {
            for (placed, voice) in placed
                .in_master(occurrence.bar)
                .iter()
                .flat_map(|p| p.bar.voices.iter().map(move |v| (p, v)))
            {
                beat_times(&feel, &placed.within(occurrence), voice, &mut times);
                for &BeatTime {
                    beat,
                    start,
                    end,
                    gain,
                    ..
                } in &times
                {
                    let beat = &voice.beats[beat];
                    let ramp = hairpins[s].get(&beat.id).copied();
                    // How much louder or softer than at its start the beat ends.
                    let swell = ramp.map_or(1.0, |r| r.end / r.start);
                    if beat.marks.ring_break {
                        ring_breaks.push((s, start));
                    }
                    let strums = beat.stroke.and_then(|_| {
                        let from = tempo.seconds(start);
                        let hit = velocity(beat.dynamic) * f32::from(gain) / 100.0;
                        strum::offsets(beat, hit, from, |l| tempo.seconds(start + l) - from)
                    });
                    for (index, note) in beat.notes.iter().enumerate() {
                        let fx = &note.effects;
                        // The key, the key a trill alternates with, and the string.
                        let (key, trill_key, string, articulation) = match note.pitch {
                            NotePitch::Fretted { string, fret } => {
                                let open = staff
                                    .tuning
                                    .get(usize::from(string))
                                    .map(|&open| open + staff.capo_fret);
                                let fretted = open.map(|open| open + fret);
                                let key = match (&fx.harmonic, open, fretted) {
                                    (Some(h), Some(open), Some(fretted)) if fretted < 128 => {
                                        Some(harmonic::key(&h.kind, h.fret, open, fretted))
                                    }
                                    _ => fretted,
                                };
                                let trill =
                                    fx.trill.and_then(|t| open.map(|open| open + t.min(127)));
                                (key, trill, Some(string), None)
                            }
                            NotePitch::Pitched { midi } => (Some(midi), fx.trill, None, None),
                            NotePitch::Drum { piece } => {
                                let piece = track.instrument.drum_pieces.get(usize::from(piece));
                                (piece.map(|p| p.midi_note), None, None, piece.map(drum_key))
                            }
                        };
                        let Some(key) = key.filter(|&k| k < 128) else {
                            continue;
                        };
                        // A tied note continues the note it follows: what it doesn't set
                        // itself (tremolo picking, the hit's dynamic, vibrato, palm mute, let
                        // ring, dead, harmonic) comes from that note (#704).
                        let before = if note.tied {
                            carried.get(&(s, key)).filter(|c| c.end == start)
                        } else {
                            None
                        };
                        let inherited;
                        let fx = match before {
                            Some(c) => {
                                inherited = c.effects.continued_by(fx);
                                &inherited
                            }
                            None => fx,
                        };
                        let tremolo = match before {
                            Some(c) if beat.marks.tremolo_picking == 0 => c.tremolo,
                            _ => beat.marks.tremolo_picking,
                        };
                        let seg = Seg {
                            start,
                            end,
                            bend: fx.bend,
                            whammy: beat.marks.whammy,
                            fade: beat.marks.fade,
                            vibrato: fx.vibrato && !fx.dead,
                            slide: if fx.dead { 0 } else { fx.slide_flags },
                            hairpin: ramp.filter(|r| r.end != r.start && !fx.dead),
                        };
                        // Whether anything shapes the note while it sounds.
                        let shaped = !drums
                            && (seg.bend.is_some()
                                || seg.whammy.is_some()
                                || seg.fade.is_some()
                                || seg.vibrato
                                || seg.slide != 0
                                || seg.hairpin.is_some());
                        if note.tied
                            && (tremolo == 0 || drums || fx.dead)
                            && let Some(&i) = sounding.get(&(s, key))
                            && spans[i].end == start
                        {
                            let span = &mut spans[i];
                            span.end = end;
                            span.written_end = end;
                            if !span.segs.is_empty() || shaped {
                                if span.segs.is_empty() {
                                    // The first note had no technique: an empty part to
                                    // time the tied one from.
                                    span.segs.push(Seg {
                                        start: span.origin,
                                        end: span.origin,
                                        bend: None,
                                        whammy: None,
                                        fade: None,
                                        vibrato: false,
                                        slide: 0,
                                        hairpin: None,
                                    });
                                }
                                span.segs.push(seg);
                            }
                            if let Some(c) = carried.get_mut(&(s, key)) {
                                c.end = end;
                                c.effects = fx.clone();
                                c.velocity *= swell;
                            }
                            continue;
                        }
                        // A hit's own dynamic, else the hairpin's ramp, else the dynamic of
                        // the note a tie continues, else the beat's dynamic.
                        let written = match fx.dynamic {
                            Some(dynamic) => velocity(dynamic),
                            None => match (ramp, before) {
                                (Some(ramp), _) => ramp.start,
                                (None, Some(c)) => c.velocity,
                                (None, None) => velocity(beat.dynamic),
                            },
                        };
                        carried.insert(
                            (s, key),
                            Carried {
                                end,
                                tremolo,
                                effects: fx.clone(),
                                velocity: written * swell,
                            },
                        );
                        let mut velocity = written * f32::from(gain) / 100.0;
                        let mut end = end;
                        let length = end - start;
                        if fx.dead {
                            end = start + length.min(Rational::new(1, 32));
                            velocity = 0.4;
                        } else {
                            if fx.ghost {
                                velocity *= 0.6;
                            }
                            if fx.accent_flags & HEAVY_ACCENT != 0 {
                                velocity *= 1.3;
                            } else if fx.accent_flags & ACCENT != 0 {
                                velocity *= 1.15;
                            }
                            if fx.accent_flags & STACCATO != 0 {
                                end = start + length * Rational::new(1, 2);
                            }
                            if fx.palm_mute {
                                end = start
                                    + (length * Rational::new(1, 2)).min(Rational::new(1, 16));
                                velocity *= 0.85;
                            }
                        }
                        // A trill alternates with its fret, tremolo picking repeats the
                        // note; neither on a dead note or a drum.
                        let trill_key = trill_key.filter(|&k| k < 128 && k != key && !fx.dead);
                        let slices = if fx.dead || drums {
                            repeat::slices(end - start, false, 0)
                        } else {
                            repeat::slices(end - start, trill_key.is_some(), tremolo)
                        };
                        let whole = slices.len() == 1;
                        for (n, slice) in slices.iter().enumerate() {
                            let mut v = velocity;
                            if trill_key.is_some() && n > 0 {
                                v *= 0.8;
                            }
                            let key = match trill_key {
                                Some(alt) if slice.alternate => alt,
                                _ => key,
                            };
                            if whole {
                                sounding.insert((s, key), spans.len());
                            }
                            spans.push(Span {
                                id: note.id,
                                start: start + slice.start,
                                end: start + slice.end,
                                key,
                                articulation,
                                velocity: v.min(1.0),
                                string,
                                strum: strums.as_ref().filter(|_| n == 0).map(|s| s[index]),
                                staff: s,
                                let_ring: fx.let_ring && !fx.dead && !fx.palm_mute,
                                origin: start,
                                written_end: end,
                                segs: if shaped {
                                    vec![seg.clone()]
                                } else {
                                    Vec::new()
                                },
                                slide_to: Vec::new(),
                                merged: false,
                            });
                        }
                    }
                }
            }
        }
    }
    let_ring(&mut spans, &ring_breaks);
    link_slides(&mut spans);
    let mut curves: Vec<NoteCurve> = Vec::new();
    let mut notes: Vec<PlayedNote> = Vec::with_capacity(spans.len());
    for span in spans.iter().filter(|s| !s.merged) {
        let start = tempo.seconds(span.start) + span.strum.unwrap_or(0.0);
        let curve = note_curve(span, tempo).map(|c| {
            curves.push(c);
            (curves.len() - 1) as u32
        });
        notes.push(PlayedNote {
            id: span.id,
            start,
            strum: span.strum,
            // The last string of a long strum still sounds, however short the note.
            length: (tempo.seconds(span.end) - start).max(if span.strum.is_some() {
                SHORTEST_STRUMMED
            } else {
                0.0
            }),
            key: span.key,
            velocity: span.velocity,
            string: span.string,
            articulation: span.articulation,
            curve,
        });
    }
    notes.sort_by(|a, b| a.start.total_cmp(&b.start));
    Part {
        track: index,
        program: track.instrument.midi_program,
        drums,
        notes,
        curves,
    }
}

/// Joins a shift or legato slide to the next note on its string, if that one starts where
/// the slide's note is written to end. A legato destination is not struck again: the slide's
/// span goes on through it ([`Span::merged`]).
fn link_slides(spans: &mut [Span]) {
    let slides = slide::SHIFT | slide::LEGATO;
    if !spans
        .iter()
        .any(|s| s.segs.last().is_some_and(|g| g.slide & slides != 0))
    {
        return;
    }
    // Spans per (staff, string) by start.
    let mut lanes: HashMap<(usize, u8), Vec<usize>> = HashMap::new();
    for (i, s) in spans.iter().enumerate() {
        if let Some(string) = s.string {
            lanes.entry((s.staff, string)).or_default().push(i);
        }
    }
    for lane in lanes.values_mut() {
        lane.sort_by_key(|&i| spans[i].start);
    }
    for i in 0..spans.len() {
        if spans[i].merged {
            continue;
        }
        let mut last_key = spans[i].key;
        // A legato slide goes on into the next note, which may slide on again.
        while let Some(flags) = spans[i].segs.last().map(|g| g.slide) {
            let Some(string) = spans[i].string.filter(|_| flags & slides != 0) else {
                break;
            };
            let at = spans[i].written_end;
            let Some(&j) = lanes.get(&(spans[i].staff, string)).and_then(|lane| {
                lane.iter()
                    .find(|&&j| j != i && spans[j].start == at && !spans[j].merged)
            }) else {
                break;
            };
            let delta = f64::from(spans[j].key) - f64::from(last_key);
            last_key = spans[j].key;
            let glide_from = spans[i].segs.last().map_or(spans[i].start, |g| g.start);
            spans[i].slide_to.push((glide_from, at, delta));
            if flags & slide::LEGATO == 0 {
                break;
            }
            let next = spans[j].clone();
            spans[j].merged = true;
            let span = &mut spans[i];
            span.end = next.end;
            span.written_end = next.written_end;
            span.segs.extend(next.segs);
        }
    }
}

/// How the note of `span` moves in pitch and loudness, relative to its start; `None` if it
/// stays as it is. The curve is worked out for the whole written note and then moved to the
/// span's start (trills and tremolo picking split a note).
fn note_curve(span: &Span, tempo: &TempoMap) -> Option<NoteCurve> {
    if span.segs.is_empty() && span.slide_to.is_empty() {
        return None;
    }
    let zero = tempo.seconds(span.origin);
    let sec = |r: Rational| tempo.seconds(r) - zero;
    let mut pitch: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut volume: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut vibrato: Option<Vibrato> = None;
    // Hairpins: each tied note's goes on from where the one before it left the loudness.
    let mut swell: Vec<(f64, f64)> = Vec::new();
    let mut level = 1.0;
    // A part that is `rest` before `from`, then follows `points`, and holds its last value.
    let part = |from: f64, rest: f64, points: Vec<(f64, f64)>| {
        let mut out = Vec::with_capacity(points.len() + 1);
        if from > 1e-3 {
            out.push((from - 1e-3, rest));
        }
        out.extend(points);
        strictly_rising(&mut out);
        out
    };
    for (n, seg) in span.segs.iter().enumerate() {
        let (a, b) = (sec(seg.start), sec(seg.end));
        let len = (b - a).max(1e-3);
        for curve in [seg.bend, seg.whammy].into_iter().flatten() {
            let points = curve
                .semitone_points()
                .into_iter()
                .map(|(o, v)| (a + o * len, v))
                .collect();
            pitch.push(part(a, 0.0, points));
        }
        if let Some(fade) = seg.fade {
            let points = match fade {
                Fade::In => vec![(a, 0.0), (b, 1.0)],
                Fade::Out => vec![(a, 1.0), (b, 0.0)],
                Fade::VolumeSwell => vec![(a, 0.0), ((a + b) / 2.0, 1.0), (b, 0.0)],
            };
            volume.push(part(a, 1.0, points));
        }
        if seg.vibrato {
            vibrato.get_or_insert(Vibrato { start: a, until: b }).until = b;
        }
        if let Some(ramp) = seg.hairpin {
            if swell.last().is_none_or(|p| p.0 < a) {
                swell.push((a, level));
            }
            level *= f64::from(ramp.end) / f64::from(ramp.start);
            swell.push((b, level));
        }
        // A slide in starts below or above the note and reaches it within a sixteenth.
        if n == 0 && seg.slide & (slide::IN_FROM_BELOW | slide::IN_FROM_ABOVE) != 0 {
            let from = if seg.slide & slide::IN_FROM_BELOW != 0 {
                -3.0
            } else {
                3.0
            };
            let time = (sec(seg.start + Rational::new(1, 16)) - a).min(0.5 * len);
            pitch.push(vec![(a, from), (a + time, 0.0)]);
        }
        // A slide out leaves the note over its last part, fading away.
        if n + 1 == span.segs.len() && seg.slide & (slide::OUT_DOWN | slide::OUT_UP) != 0 {
            let time = (0.4 * len).min(0.25);
            let to = if seg.slide & slide::OUT_DOWN != 0 {
                -5.0
            } else {
                5.0
            };
            pitch.push(part(b - time, 0.0, vec![(b - time, 0.0), (b, to)]));
            volume.push(part(b - time, 1.0, vec![(b - time, 1.0), (b, 0.25)]));
        }
    }
    for &(from, to, delta) in &span.slide_to {
        let (a, b) = (sec(from), sec(to));
        let time = (0.5 * (b - a)).min(0.12);
        pitch.push(part(b - time, 0.0, vec![(b - time, 0.0), (b, delta)]));
    }
    let curve = NoteCurve {
        pitch: combine(&pitch, |x, y| x + y).unwrap_or_default(),
        volume: combine(&volume, |x, y| x * y).unwrap_or_default(),
        swell,
        vibrato,
    };
    if curve.is_empty() {
        return None;
    }
    Some(curve.shifted(tempo.seconds(span.start) - zero))
}

/// A let-ring note sounds until the next note on its string (or key, without strings) or
/// the next ring break of its staff, at most [`let_ring_tail`] past its written end.
fn let_ring(spans: &mut [Span], ring_breaks: &[(usize, Rational)]) {
    if !spans.iter().any(|s| s.let_ring) {
        return;
    }
    // Each staff's breaks in time order.
    let mut breaks: HashMap<usize, Vec<Rational>> = HashMap::new();
    for &(staff, at) in ring_breaks {
        breaks.entry(staff).or_default().push(at);
    }
    for times in breaks.values_mut() {
        times.sort();
    }
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by_key(|&i| spans[i].start);
    // The next start on the same (staff, string or key), scanning backwards.
    let mut next: HashMap<(usize, u16), Rational> = HashMap::new();
    for &i in order.iter().rev() {
        let span = &spans[i];
        let (start, end, ring) = (span.start, span.end, span.let_ring);
        let lane = (
            span.staff,
            span.string
                .map_or(u16::from(span.key), |s| 0x100 | u16::from(s)),
        );
        if ring {
            let limit = end + let_ring_tail();
            let mut stop = next.get(&lane).copied().unwrap_or(limit).min(limit);
            // The first break after the note's own beat stops it.
            if let Some(times) = breaks.get(&span.staff)
                && let Some(&at) = times.get(times.partition_point(|&t| t <= start))
            {
                stop = stop.min(at);
            }
            spans[i].end = end.max(stop);
        }
        next.insert(lane, start);
    }
}

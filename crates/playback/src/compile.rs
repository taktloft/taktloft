// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Score → notes in seconds, per track.

use std::collections::HashMap;

use model::{Dynamic, Grace, Id, InstrumentKind, NotePitch, Score, Track, TripletFeel, Voice};
use timing::Rational;

use crate::drums::drum_key;
use crate::staff::StaffBars;
use crate::swing;
use crate::tempo::{TempoMap, TempoPoint};
use crate::unroll::{Occurrence, unroll};

/// A note as played: when, how long, which key, how hard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayedNote {
    /// The written note (the first of a tied chain).
    pub id: Id,
    /// Seconds from the start of the performance.
    pub start: f64,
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
    /// Time signature beats of each master bar, for the metronome: (beats, beat length).
    beats: Vec<(u32, Rational)>,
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
}

/// A note span in whole notes before it is converted to seconds.
#[derive(Clone, Copy, Debug)]
struct Span {
    id: Id,
    start: Rational,
    end: Rational,
    key: u8,
    articulation: Option<u8>,
    velocity: f32,
    string: Option<u8>,
    staff: usize,
    let_ring: bool,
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
}

/// When the beats of `voice` sound in `occurrence`: the timing every instrument shares (the
/// SoundFont's notes, the guitar engine's strokes). Beats that start after the bar line and
/// grace notes without room are left out. `out` is cleared first.
pub fn beat_times(
    feel: TripletFeel,
    occurrence: &Occurrence,
    voice: &Voice,
    out: &mut Vec<BeatTime>,
) {
    out.clear();
    let place = |offset: Rational| occurrence.start + swing::apply(feel, offset);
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
            });
        }
    }
}

fn velocity(dynamic: Dynamic) -> f32 {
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

impl Performance {
    pub fn compile(score: &Score) -> Performance {
        let bars = unroll(&score.master_bars);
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
        let tempo = TempoMap::new(&points);
        let mut bar_seconds: Vec<f64> = bars.iter().map(|o| tempo.seconds(o.start)).collect();
        bar_seconds.push(tempo.seconds(bars.last().map_or(Rational::ZERO, |o| o.end())));
        let parts = score
            .tracks
            .iter()
            .enumerate()
            .map(|(i, track)| compile_track(score, i, track, &bars, &tempo))
            .collect();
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
            beats,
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
        })
    }

    /// The first occurrence of master bar `bar`, for starting playback there.
    pub fn first_occurrence(&self, bar: usize) -> Option<usize> {
        self.bars.iter().position(|o| o.bar == bar)
    }

    /// The metronome clicks of occurrences `range`, in seconds.
    pub fn metronome(&self, range: std::ops::Range<usize>) -> Vec<Click> {
        let mut clicks = Vec::new();
        for occurrence in self.bars.get(range).unwrap_or_default() {
            let Some(&(count, unit)) = self.beats.get(occurrence.bar) else {
                continue;
            };
            for k in 0..count {
                let position = occurrence.start + unit * Rational::integer(i64::from(k));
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

    /// A one-bar count-in before occurrence `from`: the clicks (in seconds, starting at 0) and
    /// how long it lasts. It uses the time signature and tempo at `from`.
    pub fn count_in(&self, from: usize) -> (Vec<Click>, f64) {
        let Some(occurrence) = self.bars.get(from) else {
            return (Vec::new(), 0.0);
        };
        let (count, unit) = self
            .beats
            .get(occurrence.bar)
            .copied()
            .unwrap_or((4, Rational::new(1, 4)));
        let beat = unit.to_f64() * 240.0 / self.tempo.qpm(occurrence.start);
        let clicks = (0..count)
            .map(|k| Click {
                start: f64::from(k) * beat,
                accent: k == 0,
            })
            .collect();
        (clicks, f64::from(count) * beat)
    }
}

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
    let mut times = Vec::new();
    let staves: Vec<StaffBars> = track
        .staves
        .iter()
        .map(|staff| StaffBars::new(score, staff))
        .collect();
    for occurrence in bars {
        let feel = score
            .master_bars
            .get(occurrence.bar)
            .map_or(TripletFeel::None, |b| b.triplet_feel);
        for (s, (staff, placed)) in track.staves.iter().zip(&staves).enumerate() {
            for (placed, voice) in placed
                .in_master(occurrence.bar)
                .iter()
                .flat_map(|p| p.bar.voices.iter().map(move |v| (p, v)))
            {
                beat_times(feel, &placed.within(occurrence), voice, &mut times);
                for &BeatTime {
                    beat, start, end, ..
                } in &times
                {
                    let beat = &voice.beats[beat];
                    for note in &beat.notes {
                        let (key, string, articulation) = match note.pitch {
                            NotePitch::Fretted { string, fret } => (
                                staff
                                    .tuning
                                    .get(usize::from(string))
                                    .map(|&open| open + fret + staff.capo_fret),
                                Some(string),
                                None,
                            ),
                            NotePitch::Pitched { midi } => (Some(midi), None, None),
                            NotePitch::Drum { piece } => {
                                let piece = track.instrument.drum_pieces.get(usize::from(piece));
                                (piece.map(|p| p.midi_note), None, piece.map(drum_key))
                            }
                        };
                        let Some(key) = key.filter(|&k| k < 128) else {
                            continue;
                        };
                        if note.tied
                            && let Some(&i) = sounding.get(&(s, key))
                            && spans[i].end == start
                        {
                            spans[i].end = end;
                            continue;
                        }
                        let fx = &note.effects;
                        let mut velocity = velocity(note.effects.dynamic.unwrap_or(beat.dynamic));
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
                        sounding.insert((s, key), spans.len());
                        spans.push(Span {
                            id: note.id,
                            start,
                            end,
                            key,
                            articulation,
                            velocity: velocity.min(1.0),
                            string,
                            staff: s,
                            let_ring: fx.let_ring && !fx.dead && !fx.palm_mute,
                        });
                    }
                }
            }
        }
    }
    let_ring(&mut spans);
    let mut notes: Vec<PlayedNote> = spans
        .into_iter()
        .map(|span| {
            let start = tempo.seconds(span.start);
            PlayedNote {
                id: span.id,
                start,
                length: tempo.seconds(span.end) - start,
                key: span.key,
                velocity: span.velocity,
                string: span.string,
                articulation: span.articulation,
            }
        })
        .collect();
    notes.sort_by(|a, b| a.start.total_cmp(&b.start));
    Part {
        track: index,
        program: track.instrument.midi_program,
        drums,
        notes,
    }
}

/// A let-ring note sounds until the next note on its string (or key, without strings), at
/// most [`let_ring_tail`] past its written end.
fn let_ring(spans: &mut [Span]) {
    if !spans.iter().any(|s| s.let_ring) {
        return;
    }
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by_key(|&i| spans[i].start);
    // The next start on the same (staff, string or key), scanning backwards.
    let mut next: HashMap<(usize, u16), Rational> = HashMap::new();
    for &i in order.iter().rev() {
        let span = spans[i];
        let lane = (
            span.staff,
            span.string
                .map_or(u16::from(span.key), |s| 0x100 | u16::from(s)),
        );
        if span.let_ring {
            let limit = span.end + let_ring_tail();
            let stop = next.get(&lane).copied().unwrap_or(limit).min(limit);
            spans[i].end = spans[i].end.max(stop);
        }
        next.insert(lane, span.start);
    }
}

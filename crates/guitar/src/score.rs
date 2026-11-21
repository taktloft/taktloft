// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A fretted score track turned into string events.
//!
//! The timing comes from the playback compiler (`crates/playback`, plan §12.2): the bars in
//! the order they are played (repeats, endings, jumps), the tempo map with its ramps, triplet
//! feel and grace notes, so the guitar plays every beat when the SoundFont tracks and the
//! metronome do. [`compile_occurrences`] takes those bars and a clock (whole notes → seconds,
//! which also carries the player's speed and count-in); [`compile`] plays a range of bars
//! once, for tools and tests. On top of that timing the guitar techniques are performed: ties, hammer-ons and pull-offs, slides (shift,
//! legato, in and out), bends with their curves, vibrato, palm mutes, dead and ghost notes,
//! accents and staccato, harmonics, tapping and let ring.
//!
//! The picking hand swings down on the bar's rhythm grid (eighths, or sixteenths and triplets
//! when the bar has them) and up between, which alternate-picks single notes; Guitar Pro's
//! pick-stroke marks override it. Chords are strummed: the pick crosses the strings one after
//! the other, its timing set by the distance between the strings (about 4.5 ms per string,
//! faster when harder), or as long as a marked brush says; arpeggio marks roll the chord.
//! A guitar part whose chords mostly skip strings, a nylon-string guitar or a bass is played
//! with fingers instead: the strings of a chord are plucked together, each finger a little
//! early or late. Every stroke is humanized ([`crate::hand`]): timing, strength, where and how
//! the pick meets the string, and the palm of a palm mute, drawn once per stroke, so all
//! strings of a strum share it.
//!
//! Units from the GPIF format (`knowledge/gp-file-format.md`): bend values are 25 per
//! quarter tone (100 = a whole tone), bend offsets are percent of the note's duration; slide
//! flags are 1 shift, 2 legato, 4 out down, 8 out up, 16 in from below, 32 in from above;
//! accent bit 0x01 staccato, 0x04 heavy accent, 0x08 accent.

use std::ops::Range;

use model::{Dynamic, InstrumentKind, NotePitch, Score, StrokeDirection, StrokeKind};
use playback::staff::StaffBars;
use playback::{BarFeel, Occurrence, TempoMap, TempoPoint, beat_times, harmonic, repeat};
use timing::Rational;

use crate::hand::Hand;
use crate::{Action, Attack, Event, Guitar, Kind, Mute, Setup, Touch};

#[derive(Debug)]
pub enum Error {
    NoTrack(usize),
    NotFretted(usize),
    NoBars,
}

impl std::error::Error for Error {}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoTrack(t) => write!(f, "the score has no track {}", t + 1),
            Error::NotFretted(t) => write!(f, "track {} is not a fretted instrument", t + 1),
            Error::NoBars => write!(f, "the bar range is empty"),
        }
    }
}

/// How to perform.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Random variation of timing (±1.5 ms) and velocity (±5 %).
    pub humanize: bool,
    pub seed: u32,
    /// Seconds of silence rendered after the last bar, so notes ring out.
    pub tail: f64,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            humanize: true,
            seed: 1,
            tail: 2.0,
        }
    }
}

/// The events of one track, ready to render.
pub struct Performance {
    pub setup: Setup,
    pub sample_rate: u32,
    /// (frame, string, action), sorted by frame.
    pub events: Vec<(u64, u8, Action)>,
    /// Frames to render, tail included.
    pub frames: u64,
    /// Start of each rendered bar (occurrence) in seconds, plus the end.
    pub bar_seconds: Vec<f64>,
    pub notes: usize,
}

impl Performance {
    /// Renders frames `start .. start + out.len()` of the performance (they must follow on
    /// from the previous call; `cursor` starts at 0). `scratch` must have room for the
    /// events of one block; it is cleared, never grown beyond its capacity.
    pub fn render_block(
        &self,
        guitar: &mut Guitar,
        cursor: &mut usize,
        start: u64,
        out: &mut [f32],
        scratch: &mut Vec<Event>,
    ) {
        scratch.clear();
        let end = start + out.len() as u64;
        while let Some(&(frame, string, action)) = self.events.get(*cursor) {
            if frame >= end {
                break;
            }
            if scratch.len() == scratch.capacity() {
                // A full block: apply the rest at the block's start rather than allocate.
                guitar.apply(&Event {
                    frame: 0,
                    string,
                    action,
                });
            } else {
                scratch.push(Event {
                    frame: frame.saturating_sub(start) as u32,
                    string,
                    action,
                });
            }
            *cursor += 1;
        }
        guitar.process(scratch, out);
    }
}

/// A note on one string in seconds, before it becomes events.
#[derive(Clone, Debug)]
struct Played {
    start: f64,
    end: f64,
    string: u8,
    pitch: f64,
    velocity: f32,
    upstroke: bool,
    attack: Attack,
    touch: Touch,
    /// Finger vibrato depth (semitones) and rate (Hz), if the note has vibrato.
    vibrato: (f32, f32),
    tied: bool,
    effects: model::NoteEffects,
    /// Natural harmonic: sounds over the open string.
    open_pitch: f64,
    /// Start and end of the written note in seconds, which bends and the whammy bar are
    /// timed on (a trill or tremolo picking splits the note into several of these).
    whole: (f64, f64),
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

/// How the notes of one beat are struck.
#[derive(Clone, Copy, Debug)]
enum Strike {
    /// One note, or notes struck at once (grace notes).
    Together,
    /// The pick (or a finger) crosses the strings: the first string at `lead` seconds from
    /// the beat, the last `spread` seconds later.
    Strum { spread: f64, lead: f64 },
    /// Each string plucked by its own finger, at nearly the same time.
    Fingers,
}

/// The rhythm the picking hand swings in, for one voice of a bar: eighths, or the shortest
/// note value of the bar if it is shorter (sixteenths, triplets). Down on its even steps.
fn picking_grid(voice: &model::Voice) -> Rational {
    voice
        .beats
        .iter()
        .filter(|b| b.grace.is_none())
        .map(|b| b.duration.length())
        .filter(|l| *l > Rational::ZERO)
        .min()
        .unwrap_or(Rational::new(1, 8))
        .min(Rational::new(1, 8))
}

/// `a / b` for a positive `b`.
fn ratio(a: Rational, b: Rational) -> Rational {
    a * Rational::new(b.den(), b.num())
}

/// Does the track's player use fingers rather than a pick? Basses and nylon-string guitars
/// do; so does a guitar part whose chords mostly skip strings (fingerstyle: a pick would hit
/// the strings in between). Octave shapes, which skip one string and are played with a pick
/// with the middle string muted, don't count.
fn plays_with_fingers(
    track: &model::Track,
    staff_bars: &StaffBars,
    bars: impl Iterator<Item = usize>,
) -> bool {
    let name = track.instrument.gp_type.to_lowercase();
    if is_bass(track)
        || track.instrument.midi_program == 24
        || name.contains("nylon")
        || name.contains("classical")
    {
        return true;
    }
    let (mut chords, mut skipping) = (0usize, 0usize);
    for bar in bars.flat_map(|i| staff_bars.in_master(i).iter().map(|p| p.bar)) {
        for beat in bar.beats() {
            let mut strings: Vec<u8> = beat
                .notes
                .iter()
                .filter(|n| !n.tied)
                .filter_map(|n| match n.pitch {
                    NotePitch::Fretted { string, .. } => Some(string),
                    _ => None,
                })
                .collect();
            strings.sort_unstable();
            strings.dedup();
            let (Some(&low), Some(&high)) = (strings.first(), strings.last()) else {
                continue;
            };
            if strings.len() < 2 {
                continue;
            }
            chords += 1;
            let span = usize::from(high - low) + 1;
            let gaps = span - strings.len();
            if (strings.len() >= 3 && gaps > 0) || gaps >= 2 {
                skipping += 1;
            }
        }
    }
    chords >= 4 && 2 * skipping > chords
}

/// The instrument that plays a fretted track: guitar or bass, its tuning with the capo, and
/// the pickup the file names (Guitar Pro's RSE sound) or the instrument's default. `None` for
/// tracks without strings.
pub fn setup(track: &model::Track) -> Option<Setup> {
    let staff = track.staves.first()?;
    if track.instrument.kind != InstrumentKind::Fretted || staff.tuning.is_empty() {
        return None;
    }
    let kind = if is_bass(track) {
        Kind::Bass
    } else {
        Kind::Guitar
    };
    let tuning = staff
        .tuning
        .iter()
        .map(|&p| p.saturating_add(staff.capo_fret))
        .collect();
    let mut setup = Setup::new(kind, tuning);
    if let Some(pickup) = track.instrument.pickup {
        setup.pickup = pickup;
    }
    Some(setup)
}

/// Is this track a bass? General MIDI programs 33–40, or Guitar Pro calls it one.
pub fn is_bass(track: &model::Track) -> bool {
    (32..=39).contains(&track.instrument.midi_program)
        || track.instrument.gp_type.to_lowercase().contains("bass")
}

pub use playback::harmonic::harmonic_number;

/// Compiles `bars` (master bar indices) of `score.tracks[track]` (first staff), played once
/// in order with the score's tempo, starting at 0 seconds.
pub fn compile(
    score: &Score,
    track: usize,
    bars: Range<usize>,
    sample_rate: u32,
    options: &Options,
) -> Result<Performance, Error> {
    let bars = bars.start..bars.end.min(score.master_bars.len());
    let mut occurrences = Vec::with_capacity(bars.len());
    let mut position = Rational::ZERO;
    for bar in bars.clone() {
        let length = score.master_bars[bar].time_signature.bar_length();
        occurrences.push(Occurrence {
            bar,
            pass: 1,
            start: position,
            length,
        });
        position += length;
    }
    // The tempo in force where the range starts, then the changes inside it.
    let mut points: Vec<TempoPoint> = score
        .tempo_changes
        .iter()
        .filter(|c| c.bar < bars.start)
        .max_by_key(|c| (c.bar, c.offset))
        .map(|c| TempoPoint {
            position: Rational::ZERO,
            qpm: c.quarters_per_minute,
            ramp: false,
        })
        .into_iter()
        .collect();
    for o in &occurrences {
        for change in score.tempo_changes.iter().filter(|c| c.bar == o.bar) {
            points.push(TempoPoint {
                position: o.start + change.offset,
                qpm: change.quarters_per_minute,
                ramp: change.ramp_to_next,
            });
        }
    }
    let tempo = TempoMap::new(&points);
    compile_occurrences(
        score,
        track,
        &occurrences,
        &|p| tempo.seconds(p),
        sample_rate,
        options,
    )
}

/// Compiles `score.tracks[track]` (first staff) as it plays `bars` (occurrences on the
/// performance timeline, e.g. a range of [`playback::Performance::bars`]). `seconds` turns a
/// performance position (whole notes) into the output's seconds, from which frames count:
/// the performance's tempo map, shifted and scaled for where and how fast the player plays.
pub fn compile_occurrences(
    score: &Score,
    track: usize,
    bars: &[Occurrence],
    seconds: &dyn Fn(Rational) -> f64,
    sample_rate: u32,
    options: &Options,
) -> Result<Performance, Error> {
    let t = score.tracks.get(track).ok_or(Error::NoTrack(track))?;
    let staff = t.staves.first().ok_or(Error::NotFretted(track))?;
    if t.instrument.kind != InstrumentKind::Fretted || staff.tuning.is_empty() {
        return Err(Error::NotFretted(track));
    }
    if bars.is_empty() {
        return Err(Error::NoBars);
    }
    let setup = setup(t).ok_or(Error::NotFretted(track))?;
    let tuning = setup.tuning.clone();

    let staff_bars = StaffBars::new(score, staff);
    let fingers = plays_with_fingers(t, &staff_bars, bars.iter().map(|o| o.bar));
    let mut hand = Hand::new(options.humanize, options.seed);

    let mut played: Vec<Played> = Vec::new();
    let mut times = Vec::new();
    for occurrence in bars {
        let feel = BarFeel::of(score, occurrence.bar, occurrence.length);
        // Inside a meter region, the region's local bars that start in this master bar.
        for (placed, voice) in staff_bars
            .in_master(occurrence.bar)
            .iter()
            .flat_map(|p| p.bar.voices.iter().map(move |v| (p, v)))
        {
            let beat_unit = Rational::new(1, i64::from(placed.time_signature.denominator.max(1)));
            let grid = picking_grid(voice);
            beat_times(&feel, &placed.within(occurrence), voice, &mut times);
            for time in &times {
                let beat = &voice.beats[time.beat];
                let length = beat.duration.length();
                let at = time.start;
                let in_bar = time.offset;
                let (start, end) = (seconds(time.start), seconds(time.end));
                let mut notes: Vec<(u8, u8, &model::Note)> = beat
                    .notes
                    .iter()
                    .filter_map(|n| match n.pitch {
                        NotePitch::Fretted { string, fret } => Some((string, fret, n)),
                        _ => None,
                    })
                    .filter(|(s, _, _)| usize::from(*s) < tuning.len())
                    .collect();
                if notes.is_empty() {
                    continue;
                }
                notes.sort_by_key(|(s, _, _)| *s);

                // The picking hand swings down on the grid and up between, whether it hits
                // the strings or not (alternate picking, strumming); a mark in the score
                // overrides that.
                let on_grid = ratio(in_bar, grid);
                let down = match beat.stroke {
                    Some(stroke) => stroke.direction == StrokeDirection::Down,
                    None => on_grid.den() == 1 && on_grid.num() % 2 == 0,
                };
                // Players lean on the bar's first beat and on the beats, lightly on what is
                // between.
                let accent = if !options.humanize {
                    1.0
                } else if in_bar == Rational::ZERO {
                    1.05
                } else if ratio(in_bar, beat_unit).den() == 1 {
                    1.02
                } else if down {
                    1.0
                } else {
                    0.96
                };
                let written = velocity(beat.dynamic) * accent * f32::from(time.gain) / 100.0;
                let mut stroke = hand.stroke(start, written);
                // Nothing can be played before the performance starts.
                stroke.timing = stroke.timing.max(-start);

                // Strings the hand strikes (a tie continues a note without striking it).
                let struck: Vec<u8> = notes
                    .iter()
                    .filter(|(_, _, n)| !n.tied)
                    .map(|(s, _, _)| *s)
                    .collect();
                let lowest = struck.iter().copied().min().unwrap_or(0);
                let highest = struck.iter().copied().max().unwrap_or(0);
                let crossed = f64::from(highest - lowest);
                let beat_seconds = |l: Rational| seconds(at + l) - seconds(at);
                let strike = if beat.grace.is_some() || struck.len() < 2 {
                    Strike::Together
                } else {
                    // A strum: the pick crosses the strings one after the other, about
                    // 4.5 ms per string (faster when harder), but never taking more than a
                    // third of the time until the next stroke of the grid.
                    let natural = || {
                        let per_string = 0.0045 / (0.6 + 0.6 * f64::from(written)) / stroke.speed;
                        (per_string * crossed).min(0.3 * beat_seconds(grid))
                    };
                    match beat.stroke.map(|s| s.kind) {
                        Some(StrokeKind::Brush { length }) if length > Rational::ZERO => {
                            Strike::Strum {
                                spread: beat_seconds(length),
                                lead: 0.0,
                            }
                        }
                        Some(StrokeKind::Arpeggio) => Strike::Strum {
                            spread: (0.04 * crossed).min(0.5 * beat_seconds(length)),
                            lead: 0.0,
                        },
                        Some(_) => Strike::Strum {
                            spread: natural(),
                            lead: 0.0,
                        },
                        // Unmarked: fingers pluck together, a pick strums, starting a little
                        // ahead so the strum's weight falls on the beat.
                        None if fingers => Strike::Fingers,
                        None => {
                            let spread = natural();
                            Strike::Strum {
                                spread,
                                lead: (-0.3 * spread).max(-(start + stroke.timing)),
                            }
                        }
                    }
                };

                for (string, fret, note) in &notes {
                    let open = f64::from(tuning[usize::from(*string)]);
                    let mut draw = stroke;
                    let mut offset = 0.0;
                    let mut v = written;
                    match strike {
                        Strike::Strum { spread, lead } if !note.tied => {
                            let distance = f64::from(if down {
                                string - lowest
                            } else {
                                highest - string
                            });
                            let along = if crossed > 0.0 {
                                distance / crossed
                            } else {
                                0.0
                            };
                            offset = lead + spread * along;
                            // The pick loses a little speed and grip on its way across, more
                            // on the way up.
                            v *= (1.0 - if down { 0.08 } else { 0.2 } * along) as f32;
                        }
                        Strike::Fingers => draw = hand.finger(&stroke),
                        _ => {}
                    }
                    v *= draw.velocity;
                    let mut end = end;
                    let fx = &note.effects;
                    if fx.ghost {
                        v *= 0.55;
                    }
                    if fx.accent_flags & 0x04 != 0 {
                        v *= 1.3;
                    } else if fx.accent_flags & 0x08 != 0 {
                        v *= 1.15;
                    }
                    if fx.accent_flags & 0x01 != 0 {
                        end = start + 0.5 * (end - start);
                    }
                    if fx.dead {
                        end = end.min(start + 0.06);
                    }
                    let pitch = open + f64::from(*fret);
                    // A trill alternates with its fret by hammering on and pulling off;
                    // tremolo picking strikes the note again and again. Neither on a tied or
                    // dead note.
                    let trill = fx
                        .trill
                        .map(|t| open + f64::from(t))
                        .filter(|&t| t != pitch && !note.tied && !fx.dead);
                    let slices = if note.tied || fx.dead {
                        repeat::slices(length, false, 0)
                    } else {
                        repeat::slices(length, trill.is_some(), beat.marks.tremolo_picking)
                    };
                    let split = slices.len() > 1;
                    for (n, slice) in slices.iter().enumerate() {
                        let last = n + 1 == slices.len();
                        let (s0, s1) = if split {
                            (seconds(at + slice.start), seconds(at + slice.end))
                        } else {
                            (start, end)
                        };
                        let mut effects = fx.clone();
                        // The beat's whammy bar bends all its notes like a bend of their own.
                        effects.bend = effects.bend.or(beat.marks.whammy);
                        if split {
                            // Techniques of the written note belong to its start or end.
                            if n > 0 {
                                effects.slide_flags &= !0x30;
                            }
                            if !last {
                                effects.slide_flags &= !0x0F;
                                effects.hammer_pull = trill.is_some();
                                effects.vibrato = false;
                            }
                        }
                        let note_start = s0 + draw.timing + if n == 0 { offset } else { 0.0 };
                        // The fretting hand lets go a little early or late.
                        let s1 = s1 + hand.jitter((0.1 * (s1 - s0)).min(0.008));
                        played.push(Played {
                            start: note_start.max(0.0),
                            end: s1.max(note_start + 0.005),
                            string: *string,
                            pitch: match trill {
                                Some(t) if slice.alternate => t,
                                _ => pitch,
                            },
                            velocity: (if trill.is_some() && n > 0 { 0.8 * v } else { v })
                                .clamp(0.05, 1.0),
                            upstroke: !fingers && !down,
                            attack: if fingers {
                                Attack::Finger
                            } else {
                                Attack::Pick
                            },
                            touch: draw.touch,
                            vibrato: ((0.3 * hand.vary(0.2)) as f32, (5.5 * hand.vary(0.1)) as f32),
                            tied: note.tied,
                            effects,
                            open_pitch: open,
                            whole: (start, end),
                        });
                    }
                }
            }
        }
    }
    let notes = played.len();
    let end = bars.last().map_or(Rational::ZERO, Occurrence::end);
    let total_seconds = seconds(end);
    let bar_seconds = bars
        .iter()
        .map(|o| seconds(o.start))
        .chain([total_seconds])
        .collect();

    let fs = f64::from(sample_rate);
    let frame = |s: f64| (s.max(0.0) * fs).round() as u64;
    let mut events: Vec<(u64, u8, u8, Action)> = Vec::new();
    let mut push = |s: f64, string: u8, action: Action| {
        let rank = match action {
            Action::Release => 0,
            Action::Pluck { .. } | Action::Legato { .. } => 1,
            Action::Glide { .. } | Action::Vibrato { .. } => 2,
        };
        events.push((frame(s), string, rank, action));
    };

    for string in 0..tuning.len() as u8 {
        let mut on_string: Vec<&Played> = played.iter().filter(|p| p.string == string).collect();
        on_string.sort_by(|a, b| a.start.total_cmp(&b.start));
        for (i, note) in on_string.iter().enumerate() {
            let prev = i.checked_sub(1).map(|j| on_string[j]);
            let next = on_string.get(i + 1).copied();
            let fx = &note.effects;
            let joined = |a: &Played, b: &Played| (b.start - a.end).abs() < 0.03;
            let pitch = note.pitch as f32;

            // How the note starts.
            let continues = note.tied && prev.is_some_and(|p| joined(p, note));
            let slid_into = prev.filter(|p| joined(p, note) && p.effects.slide_flags & 3 != 0);
            let hammered = prev.is_some_and(|p| p.effects.hammer_pull && joined(p, note));
            // Where the bend is when the note starts (a later note of a trill or tremolo is
            // picked while the bend is under way).
            let bend_points = fx.bend.map(|b| b.semitone_points());
            let whole_length = (note.whole.1 - note.whole.0).max(1e-3);
            let bend_start = bend_points.as_ref().map_or(0.0, |points| {
                let fraction = (note.start - note.whole.0) / whole_length;
                playback::curve::eval(points, fraction)
            });
            if continues {
                // A tie: nothing to play; a bend on the tied note goes on from where it is.
            } else if let Some(p) = slid_into {
                if p.effects.slide_flags & 2 != 0 {
                    push(
                        note.start,
                        string,
                        Action::Legato {
                            pitch,
                            velocity: note.velocity,
                            attack: Attack::Slide,
                        },
                    );
                } else {
                    push(
                        note.start,
                        string,
                        Action::Pluck {
                            pitch,
                            velocity: note.velocity * 0.7,
                            attack: note.attack,
                            mute: Mute::Open,
                            harmonic: 1,
                            upstroke: note.upstroke,
                            touch: note.touch,
                        },
                    );
                }
            } else if hammered {
                let up = prev.is_some_and(|p| note.pitch > p.pitch);
                push(
                    note.start,
                    string,
                    Action::Legato {
                        pitch,
                        velocity: note.velocity,
                        attack: if fx.tapped {
                            Attack::Tap
                        } else if up {
                            Attack::Hammer
                        } else {
                            Attack::Pull
                        },
                    },
                );
            } else {
                // A harmonic sounds its partial over the open string (natural) or over the
                // fretted note, see `playback::harmonic`.
                let (base, harmonic) = match &fx.harmonic {
                    Some(h) => {
                        match harmonic::partial(&h.kind, h.fret, note.pitch - note.open_pitch) {
                            Some(p) if p.over_open => (note.open_pitch, p.number),
                            Some(p) => (note.pitch, p.number),
                            None => (note.pitch, 1),
                        }
                    }
                    None => (note.pitch, 1),
                };
                let below = fx.slide_flags & 16 != 0;
                let above = fx.slide_flags & 32 != 0;
                let from = if below {
                    (base - 3.0).max(note.open_pitch)
                } else if above {
                    base + 3.0
                } else {
                    base
                };
                push(
                    note.start,
                    string,
                    Action::Pluck {
                        pitch: (from + bend_start) as f32,
                        velocity: note.velocity,
                        attack: if fx.tapped { Attack::Tap } else { note.attack },
                        mute: if fx.dead {
                            Mute::Dead
                        } else if fx.palm_mute {
                            Mute::Palm
                        } else {
                            Mute::Open
                        },
                        harmonic,
                        upstroke: note.upstroke,
                        touch: note.touch,
                    },
                );
                if from != base {
                    let time = (0.4 * (note.end - note.start)).min(0.08);
                    push(
                        note.start,
                        string,
                        Action::Glide {
                            to: base as f32,
                            frames: (time * fs) as u32,
                            stepped: true,
                        },
                    );
                }
            }

            // Bends and the whammy bar: straight lines between the curve's points, timed on
            // the whole written note.
            if let Some(points) = &bend_points {
                for w in points.windows(2) {
                    let ((f0, v0), (f1, v1)) = (w[0], w[1]);
                    let (t0, t1) = (
                        note.whole.0 + f0 * whole_length,
                        note.whole.0 + f1 * whole_length,
                    );
                    if v0 == v1 || t1 <= t0 || t1 <= note.start {
                        continue;
                    }
                    let from = t0.max(note.start);
                    push(
                        from,
                        string,
                        Action::Glide {
                            to: (note.pitch + v1) as f32,
                            frames: ((t1 - from) * fs) as u32,
                            stepped: false,
                        },
                    );
                }
            }
            if fx.vibrato {
                push(
                    note.start,
                    string,
                    Action::Vibrato {
                        depth: note.vibrato.0,
                        rate: note.vibrato.1,
                    },
                );
            }

            // How the note ends. Starts are humanized and strummed but ends are not, so the
            // next note on this string can start a little before this one's written end; the
            // release must come before that pluck, or it damps the new note instead.
            let length = note.end - note.start;
            let stop = next.map_or(note.end, |n| note.end.min(n.start));
            let flows_on = next.is_some_and(|n| {
                joined(note, n) && (n.tied || fx.hammer_pull || fx.slide_flags & 3 != 0)
            });
            if fx.slide_flags & 3 != 0
                && let Some(n) = next.filter(|n| joined(note, n))
            {
                let time = (0.5 * length).min(0.12);
                push(
                    note.end - time,
                    string,
                    Action::Glide {
                        to: n.pitch as f32,
                        frames: (time * fs) as u32,
                        stepped: true,
                    },
                );
            }
            if fx.slide_flags & 12 != 0 {
                let time = (0.5 * length).min(0.2);
                let to = if fx.slide_flags & 4 != 0 {
                    (note.pitch - 7.0).max(note.open_pitch)
                } else {
                    note.pitch + 7.0
                };
                push(
                    note.end - time,
                    string,
                    Action::Glide {
                        to: to as f32,
                        frames: (time * fs) as u32,
                        stepped: true,
                    },
                );
            }
            if fx.vibrato && !flows_on {
                push(
                    stop,
                    string,
                    Action::Vibrato {
                        depth: 0.0,
                        rate: 0.0,
                    },
                );
            }
            if !flows_on && !fx.let_ring {
                push(stop, string, Action::Release);
            }
        }
    }
    events.sort_by_key(|&(frame, _, rank, _)| (frame, rank));
    Ok(Performance {
        setup,
        sample_rate,
        events: events
            .into_iter()
            .map(|(frame, string, _, action)| (frame, string, action))
            .collect(),
        frames: frame(total_seconds + options.tail),
        bar_seconds,
        notes,
    })
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The timeline a play follows: what the sequences play and how their time maps back to the
//! score.

use std::ops::Range;

use audio::{
    Automation, Control, ControlKind, Knot as AutomationKnot, Lane as AutomationLane, Note, Param,
    Sequence,
};
use model::Score;
use playback::automation::{Target as AutomationTarget, window};
use playback::{Click, Cursor, Performance};
use timing::Rational;

use crate::trainer::Training;
use crate::{CONTROL_STEP, DRUM_CHANNEL, EFFECT_CHANNELS, EFFECT_RELEASE, Status};
use crate::{guitar, guitar_score, pedal};

/// Lets a note end before the next one on its key starts (a player who is late with one note
/// and early with the next would otherwise play the second into the first's release, which a
/// synth takes for the end of the second).
fn end_overlaps(notes: &mut [Placed]) {
    let mut order: Vec<usize> = (0..notes.len()).collect();
    order.sort_by(|&a, &b| notes[a].note.start.total_cmp(&notes[b].note.start));
    let mut last: [Option<usize>; 128] = [None; 128];
    for i in order {
        let key = usize::from(notes[i].note.key & 0x7F);
        let start = notes[i].note.start;
        if let Some(before) = last[key].replace(i) {
            let before = &mut notes[before].note;
            if before.start + before.length > start {
                before.length = (start - before.start - 0.0005).max(0.001);
            }
        }
    }
}

/// A note on the timeline with where it came from.
struct Placed {
    note: Note,
    source: playback::PlayedNote,
    /// The part of the note that plays, in seconds from its start (a note picked up while
    /// sounding starts later than it was written).
    window: (f64, f64),
}

/// Two notes of a chord may start this many seconds apart (a player's scatter, #606) and still
/// share an effect channel.
const CHORD_SCATTER: f64 = 0.03;

/// The notes of a chord on one effect channel: they move alike.
struct Shared {
    channel: u8,
    curve: u32,
    start: f64,
    window: (f64, f64),
    /// Bit `k` set: key `k` is taken (a note-off would end both of two equal keys).
    keys: u128,
}

/// What bends, fades and swells the notes of a sequence.
#[derive(Clone, Copy)]
pub(crate) struct Curves<'a> {
    /// [`playback::Part::curves`].
    pub(crate) curves: &'a [playback::NoteCurve],
    /// How the instrument turns a velocity into a gain: the velocity to this power.
    pub(crate) velocity_power: f64,
    /// [`playback::Part::knocks`], for an instrument with a drum kit on [`DRUM_CHANNEL`].
    pub(crate) knocks: &'a [playback::PlayedNote],
    /// [`playback::Part::pedal`].
    pub(crate) pedal: &'a [playback::PedalMove],
}

impl Curves<'_> {
    pub(crate) const NONE: Curves<'static> = Curves {
        curves: &[],
        velocity_power: 1.0,
        knocks: &[],
        pedal: &[],
    };
}

/// Metronome sounds: General MIDI hi and low wood block.
pub(crate) const CLICK_ACCENT: u8 = 76;
const CLICK: u8 = 77;

/// What the sequences play, and how their time maps back to the score.
#[derive(Clone, Debug)]
pub(crate) struct Timeline {
    pub(crate) performance: Performance,
    pub(crate) signatures: Vec<timing::TimeSignature>,
    /// The occurrences played: from the start occurrence to the end of the song or the loop.
    pub(crate) occurrences: Range<usize>,
    /// The occurrences of the looped bars.
    pub(crate) loop_occurrences: Option<Range<usize>>,
    /// Performance seconds where the music starts.
    pub(crate) from: f64,
    /// Seconds on the sequences' clock (the engine's position) where this timeline begins:
    /// 0 for a play, the frame a re-cue takes effect at for a re-cue.
    pub(crate) origin: f64,
    pub(crate) count_in: f64,
    /// The count-in's beats, all of them, and how many a bar has.
    pub(crate) count_in_beats: u32,
    pub(crate) bar_beats: u32,
    /// How long one of its beats lasts; the last one is shorter before some pickup bars.
    pub(crate) count_in_beat: f64,
    pub(crate) speed: f64,
    /// Looped range in performance seconds.
    pub(crate) looping: Option<(f64, f64)>,
    /// Performance seconds where the music stops when it doesn't play to the end of the song
    /// (an export of some bars; never with a loop).
    pub(crate) stop: Option<f64>,
    /// Seconds on the sequences' clock after which playback stops (without a loop).
    pub(crate) end: f64,
    /// Where the speed trainer is.
    pub(crate) training: Option<Training>,
    /// It goes on from a pass of the same loop, whose sequence has already played what an amp's
    /// latency asks for ahead of the first beat ([`guitar::sequence_events`]).
    pub(crate) seamless: bool,
}

/// How much of a note must be left at the play position for it to be picked up there.
const MIN_CHASE: f64 = 0.005;
/// How many bars before the play position the guitar engine looks for notes still ringing.
const CHASE_BARS: usize = 4;

impl Timeline {
    /// Performance seconds at clock seconds `t` (after the count-in).
    pub(crate) fn performance_seconds(&self, t: f64) -> f64 {
        let t = t - self.origin - self.count_in;
        match self.looping {
            // What is heard is a little behind the clock: still the pass before this timeline.
            Some((_, end)) if self.seamless && t < 0.0 => end + t * self.speed,
            Some((start, end)) => {
                let intro = (start - self.from) / self.speed;
                let section = (end - start) / self.speed;
                if t < intro || section <= 0.0 {
                    self.from + t * self.speed
                } else {
                    start + ((t - intro) % section) * self.speed
                }
            }
            None => self.from + t * self.speed,
        }
    }

    pub(crate) fn status(&self, t: f64) -> Status {
        let t_local = t - self.origin;
        if self.count_in > 0.0 && t_local < self.count_in {
            let beat = (t_local.max(0.0) / self.count_in_beat) as u32;
            let beat = beat.min(self.count_in_beats.saturating_sub(1));
            let beats = self.bar_beats.max(1);
            return Status::CountIn {
                beat: beat % beats + 1,
                beats,
                bar: beat / beats + 1,
                bars: self.count_in_beats.div_ceil(beats),
            };
        }
        let seconds = self.performance_seconds(t).max(0.0);
        match self.performance.locate(seconds) {
            Some(cursor) => Status::Playing(cursor),
            // During the tail after the last bar, the cursor stays at the end.
            None if self.looping.is_none() && t < self.end => {
                let last = self.performance.bars.len().saturating_sub(1);
                self.performance.bars.last().map_or(Status::Stopped, |o| {
                    Status::Playing(Cursor {
                        occurrence: last,
                        bar: o.bar,
                        offset: o.length.to_f64(),
                        seconds: self.performance.seconds(),
                    })
                })
            }
            None => Status::Stopped,
        }
    }

    /// Clock seconds of performance seconds `s` before any loop wraps.
    pub(crate) fn at(&self, s: f64) -> f64 {
        self.origin + self.count_in + (s - self.from) / self.speed
    }

    /// Whether playing starts inside the looped bars rather than at their start: the music
    /// then plays on to the loop's end once, and the whole section follows as its own copy
    /// in the sequence, which is what the loop repeats.
    pub(crate) fn starts_inside_loop(&self) -> bool {
        self.looping
            .is_some_and(|(start, _)| self.from > start + 1e-9)
    }

    /// The volume and pan curves of the song on the sequences' clock, cut and looped like the
    /// sequences are: from where the music starts (a curve holds its value there during the
    /// count-in), to the loop's end, and the loop's section once more when playing starts
    /// inside it. Cutting a straight-line curve keeps it exact (ADR 0008).
    pub(crate) fn automation(&self, sample_rate: f64) -> Automation {
        let mut lanes = Vec::new();
        for curve in &self.performance.automation {
            let (track, param) = match curve.target {
                AutomationTarget::MasterVolume => (audio::MASTER, Param::Volume),
                AutomationTarget::TrackVolume(track) => (track, Param::Volume),
                AutomationTarget::TrackPan(track) => (track, Param::Pan),
                AutomationTarget::DrumVolume(track, key) => (track, Param::DrumVolume(key)),
            };
            let end = self.looping.map(|(_, end)| end).or(self.stop);
            let place = |knots: Vec<playback::automation::Knot>, base: f64, lo: f64| {
                knots
                    .into_iter()
                    .map(move |k| AutomationKnot {
                        seconds: base + (k.seconds - lo) / self.speed,
                        value: k.value,
                    })
                    .collect::<Vec<_>>()
            };
            let base = self.at(self.from);
            let mut knots = place(window(&curve.knots, self.from, end), base, self.from);
            if let Some((start, end)) = self.looping
                && self.starts_inside_loop()
            {
                // The section as a copy of its own, which the loop repeats.
                let base_b = self.at(end);
                knots.extend(place(window(&curve.knots, start, Some(end)), base_b, start));
            }
            lanes.push(AutomationLane {
                track,
                param,
                knots,
            });
        }
        match (self.looping, self.starts_inside_loop()) {
            (Some((start, end)), true) => {
                let base_b = self.at(end);
                Automation::looped(
                    lanes,
                    base_b + (end - start) / self.speed,
                    base_b,
                    sample_rate,
                )
            }
            (Some((start, end)), false) => {
                Automation::looped(lanes, self.at(end), self.at(start), sample_rate)
            }
            (None, _) => Automation::once(lanes, sample_rate),
        }
        .with_clock(crate::transport::Clock::new(self, sample_rate))
    }

    /// The notes of a timeline on `channel` as they sound: those from the start position to
    /// the end of the loop, and the section after the loop's end if playback starts inside
    /// the loop. Also the loop (start, end) and where the section's repeat is (clock
    /// second, performance seconds it lasts).
    ///
    /// With `vary` (one [`playback::Variation`] for each of `notes`, the player's), each note
    /// sounds a little earlier or later, harder or softer, shorter or longer than written
    /// (#606). Which notes play is decided by the written times, so the variations don't
    /// depend on where playback starts; a note stays inside the section it is placed in, so
    /// a loop's first note is still in the loop.
    #[allow(clippy::type_complexity)]
    fn place_notes(
        &self,
        notes: &[playback::PlayedNote],
        channel: u8,
        clicks: bool,
        vary: Option<&[playback::Variation]>,
        moves: &[playback::PedalMove],
    ) -> (Vec<Placed>, Option<(f64, f64)>, Option<(f64, f64)>) {
        let lower = self.from
            - if clicks {
                self.count_in * self.speed
            } else {
                0.0
            }
            - 1e-9;
        let (upto, section) = match self.looping {
            Some((start, end)) => (end, Some((start, end))),
            None => (self.stop.unwrap_or(f64::INFINITY), None),
        };
        let lifts = |at: f64| {
            let near = |m: &&playback::PedalMove| (m.seconds - at).abs() < 1e-6;
            moves.iter().find(near).is_some_and(|m| !m.down)
        };
        // A note placed where performance second `lo` is at clock second `base`, cut at `hi`.
        let place = |(i, n): (usize, &playback::PlayedNote), lo: f64, hi: f64, base: f64| {
            let start_p = if clicks { n.start } else { n.start.max(lo) };
            let end_p = (n.start + n.length).min(hi);
            let mut start = base + (start_p - lo) / self.speed;
            let mut end = base + (end_p - lo) / self.speed;
            let mut velocity = n.velocity;
            // A note picked up while it sounds starts where playback does, as written.
            if let Some(v) = vary
                .and_then(|v| v.get(i))
                .filter(|_| n.beat() >= lo - 1e-9)
            {
                let last = base + (hi - lo) / self.speed;
                let latest = if last.is_finite() {
                    (last - 0.002).max(base)
                } else {
                    f64::INFINITY
                };
                let written = end - start;
                // Ends stay where the player lets go of the note: the start moves, not the end
                // (apart from the player's own scatter of the length).
                end = (end + written * (v.length - 1.0)).min(last);
                if lifts(end_p) {
                    end = end.min(base + (end_p - lo) / self.speed + pedal::HELD_AFTER_LIFT);
                }
                start = (start + v.shift).clamp(base, latest);
                velocity = (velocity * v.velocity).clamp(0.01, 1.0);
            }
            Placed {
                note: Note {
                    start,
                    length: (end - start).max(0.001),
                    channel,
                    key: n.key,
                    velocity,
                },
                source: *n,
                // The part of the note that sounds, in seconds from its start.
                window: (start_p - n.start, end_p - n.start),
            }
        };
        let base = self.at(self.from);
        // Before the start only the count-in sounds: not the metronome's clicks of the beats
        // before a start inside a bar (or inside a loop).
        let early = |n: &playback::PlayedNote| {
            n.beat() >= self.from - 1e-9 || (n.id == COUNT_IN_ID && n.start >= lower)
        };
        // A strum that begins before its beat belongs to where the beat is.
        let inside = |n: &playback::PlayedNote, end: f64| n.start < end && n.beat() < end - 1e-9;
        let held = pedal::held(notes, moves, self.from);
        let mut mapped: Vec<Placed> = notes
            .iter()
            .enumerate()
            .filter(|&(i, n)| {
                inside(n, upto) && (early(n) || (!clicks && chased(n, self.from)) || held[i])
            })
            .map(|n| place(n, self.from, upto, base))
            .collect();
        let mut section_end = None;
        if let Some((start, end)) = section
            && self.starts_inside_loop()
        {
            let base_b = self.at(end);
            let held = pedal::held(notes, moves, start);
            // Count-in clicks can't be in the section here: a loop starts at its first bar.
            mapped.extend(
                notes
                    .iter()
                    .enumerate()
                    .filter(|&(i, n)| {
                        inside(n, end)
                            && (n.beat() >= start - 1e-9
                                || (!clicks && chased(n, start))
                                || held[i])
                    })
                    .map(|n| place(n, start, end, base_b)),
            );
            section_end = Some((base_b, end - start));
        }
        if vary.is_some() || notes.iter().any(|n| n.strum.is_some()) {
            end_overlaps(&mut mapped);
        }
        (mapped, section, section_end)
    }

    /// The sequence of one part: its notes on the timeline, on `channel`. Notes before the
    /// start are left out, but those still sounding there start at it ([`chased`]); the
    /// clicks of the count-in lie before the start and stay (`clicks`).
    ///
    /// With `curves`, notes that bend, fade or swell
    /// get pitch-bend and expression events sampled from their curve. Those controls act on a
    /// whole MIDI channel, so such a note goes on a free effect channel of the track's
    /// instrument (one of [`EFFECT_CHANNELS`], with the same program, as Guitar Pro does)
    /// and only falls back to `channel` when all of them are busy.
    pub(crate) fn sequence(
        &self,
        notes: &[playback::PlayedNote],
        curves: Curves,
        channel: u8,
        clicks: bool,
        vary: Option<&[playback::Variation]>,
        sample_rate: f64,
    ) -> Sequence {
        let (mut mapped, section, section_end) =
            self.place_notes(notes, channel, clicks, vary, curves.pedal);
        let moves = self.pedal_moves(curves.pedal);
        let mut controls = pedal::controls(&moves, channel, !curves.curves.is_empty());
        if !curves.curves.is_empty() {
            self.control_curves(&mut mapped, curves, &moves, &mut controls);
        }
        mapped.extend(
            self.place_notes(curves.knocks, DRUM_CHANNEL, false, None, &[])
                .0,
        );
        let mut keys = None;
        let notes: Vec<Note> = mapped
            .iter()
            .map(|m| {
                let mut note = m.note;
                if let Some(lane) = m.source.drum_lane {
                    let map = keys.get_or_insert_with(|| std::array::from_fn(|i| i as u8));
                    map[usize::from(lane)] = note.key;
                    note.key = lane;
                }
                note
            })
            .collect();
        let mut sequence = match (section, section_end) {
            (Some(_), Some((base_b, span))) => {
                let length = base_b + span / self.speed;
                Sequence::looped_with(&notes, &controls, length, base_b, sample_rate)
            }
            (Some((start, end)), None) => {
                Sequence::looped_with(&notes, &controls, self.at(end), self.at(start), sample_rate)
            }
            (None, _) => Sequence::once_with(&notes, &controls, sample_rate),
        };
        sequence.drum_keys = keys.map(Box::new);
        sequence
    }

    /// The moves of the sustain pedal on the clock: from where playback starts, and the loop's
    /// section again when it starts inside the loop.
    fn pedal_moves(&self, moves: &[playback::PedalMove]) -> Vec<playback::PedalMove> {
        let upto = match self.looping {
            Some((_, end)) => end,
            None => self.stop.unwrap_or(f64::INFINITY),
        };
        let window = (self.from, upto);
        let mut placed = pedal::place(moves, window, self.at(self.from), self.speed);
        if let Some(section) = self.looping.filter(|_| self.starts_inside_loop()) {
            placed.extend(pedal::place(moves, section, self.at(section.1), self.speed));
        }
        placed
    }

    /// Gives the notes with a pitch or volume curve an effect channel and samples their
    /// curves into `controls`: a value every [`CONTROL_STEP`] seconds while it changes. The
    /// notes of a chord whose curves are the same share a channel.
    ///
    /// Expression only makes a note softer, so a note that swells under a crescendo is struck
    /// as hard as it gets and starts held back: its loudness starts at its written velocity's
    /// and ends at the next attack's (#390). Without a free channel it keeps its attack's
    /// loudness instead of moving the other notes of the track.
    fn control_curves(
        &self,
        mapped: &mut [Placed],
        with: Curves,
        moves: &[playback::PedalMove],
        controls: &mut Vec<Control>,
    ) {
        let curves = with.curves;
        let mut order: Vec<usize> = (0..mapped.len())
            .filter(|&i| {
                mapped[i]
                    .source
                    .curve
                    .and_then(|c| curves.get(c as usize))
                    .is_some_and(|c| !c.is_empty())
            })
            .collect();
        order.sort_by(|&a, &b| mapped[a].note.start.total_cmp(&mapped[b].note.start));
        // When each effect channel is free again.
        let mut free = [f64::NEG_INFINITY; 16];
        let mut chords: Vec<Shared> = Vec::new();
        for i in order {
            let placed = &mut mapped[i];
            let Some(index) = placed.source.curve else {
                continue;
            };
            let Some(curve) = curves.get(index as usize) else {
                continue;
            };
            let note = &mut placed.note;
            let (from, to) = placed.window;
            let ends = pedal::rings_until(moves, note.start + note.length) + EFFECT_RELEASE;
            let peak = curve.swell_peak(from, to).max(f64::MIN_POSITIVE);
            let struck = (f64::from(note.velocity) * peak).min(1.0) as f32;
            // In the steps of CC 11, whose square is the gain.
            let steps = |t: f64, alone: bool| {
                let swell = if alone {
                    (curve.swell_at(t) / peak).powf(with.velocity_power)
                } else {
                    1.0
                };
                ((curve.volume_at(t) * swell).sqrt() * 127.0).round() as i32
            };
            let cents = |t: f64| (curve.pitch_at(t) * 100.0).round() as i32;
            let bend_to = |cents: i32| ControlKind::PitchBend(cents as f32 / 100.0);
            let level_to = |steps: i32| ControlKind::Expression((steps as f32 / 127.0).powi(2));
            chords.retain(|c| note.start - c.start < CHORD_SCATTER);
            let key = 1u128 << (note.key & 127);
            if let Some(chord) = chords.iter_mut().find(|c| {
                c.window == placed.window
                    && c.keys & key == 0
                    && curves.get(c.curve as usize) == Some(curve)
            }) {
                chord.keys |= key;
                let free = &mut free[usize::from(chord.channel)];
                *free = free.max(ends);
                note.channel = chord.channel;
                note.velocity = struck;
                // A note without controls of its own puts its channel back to rest, and a
                // player's chord doesn't start on one frame: it would start with a burst.
                let t = (from + (note.start - chord.start) * self.speed).min(to);
                for kind in [bend_to(cents(t)), level_to(steps(t, true))] {
                    controls.push(Control {
                        time: note.start,
                        channel: note.channel,
                        kind,
                    });
                }
                continue;
            }
            let channel = EFFECT_CHANNELS
                .iter()
                .copied()
                .find(|&c| free[usize::from(c)] <= note.start);
            if let Some(channel) = channel {
                free[usize::from(channel)] = ends;
                note.channel = channel;
                note.velocity = struck;
                chords.push(Shared {
                    channel,
                    curve: index,
                    start: note.start,
                    window: placed.window,
                    keys: key,
                });
            } else if !curve.bends() && !curve.fades() {
                continue;
            }
            let step = CONTROL_STEP * self.speed;
            let at = |t: f64| note.start + (t - from) / self.speed;
            let (mut bend, mut level) = (None, None);
            let mut t = from;
            loop {
                let cents = cents(t);
                if bend != Some(cents) {
                    bend = Some(cents);
                    controls.push(Control {
                        time: at(t),
                        channel: note.channel,
                        kind: bend_to(cents),
                    });
                }
                let steps = steps(t, channel.is_some());
                if level != Some(steps) {
                    level = Some(steps);
                    controls.push(Control {
                        time: at(t),
                        channel: note.channel,
                        kind: level_to(steps),
                    });
                }
                if t >= to {
                    break;
                }
                t = (t + step).min(to);
            }
        }
    }

    /// The loudness of a guitar or bass track's fades (in, out, swell) as (frame, factor)
    /// changes on the timeline: each fading note's volume curve sampled every
    /// [`CONTROL_STEP`] seconds, and back to 1 where the note ends. The notes of a chord
    /// share their beat's fade, so equal neighbours are dropped.
    fn fade_levels(
        &self,
        notes: &[playback::PlayedNote],
        curves: &[playback::NoteCurve],
        sample_rate: f64,
    ) -> Vec<(u64, f32)> {
        if !curves.iter().any(playback::NoteCurve::fades) {
            return Vec::new();
        }
        let (mapped, _, _) = self.place_notes(notes, 0, false, None, &[]);
        let mut levels: Vec<(f64, f32)> = Vec::new();
        for placed in &mapped {
            let Some(curve) = placed
                .source
                .curve
                .and_then(|c| curves.get(c as usize))
                .filter(|c| c.fades())
            else {
                continue;
            };
            let start = placed.note.start;
            let (from, to) = placed.window;
            let step = CONTROL_STEP * self.speed;
            let mut t = from;
            loop {
                let at = start + (t - from) / self.speed;
                levels.push((at, (curve.volume_at(t) * 127.0).round() as f32 / 127.0));
                if t >= to {
                    break;
                }
                t = (t + step).min(to);
            }
            levels.push((start + placed.note.length, 1.0));
        }
        levels.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out: Vec<(u64, f32)> = Vec::with_capacity(levels.len());
        for (time, value) in levels {
            if out.last().is_none_or(|l| l.1 != value) {
                out.push(((time.max(0.0) * sample_rate).round() as u64, value));
            }
        }
        out
    }

    /// The events of a guitar or bass track for occurrences `occurrences`, played from
    /// performance second `at` (inside the first of them): the track compiled a few bars
    /// earlier, so that strings struck before `at` and still ringing are picked up there
    /// ([`guitar::resume`]). Frames count from `at`; also the frames the part lasts.
    fn guitar_part(
        &self,
        score: &Score,
        track: usize,
        sample_rate: f64,
        occurrences: Range<usize>,
        at: f64,
    ) -> Option<(guitar::StringEvents, u64)> {
        let p = &self.performance;
        let back = occurrences.start.saturating_sub(CHASE_BARS);
        let origin = *p.bar_seconds.get(back)?;
        let clock = |position: Rational| (p.tempo.seconds(position) - origin) / self.speed;
        let this = score.tracks.get(track)?;
        let options = ::guitar::score::Options {
            humanize: this.humanize.amount(),
            seed: ::guitar::score::seed(this),
            tail: 0.0,
        };
        let range = back..occurrences.end;
        p.bars.get(range.clone())?;
        let slots = guitar_score::bar_slots(score, track, &p.bars, range);
        let compiled = ::guitar::score::compile_slots(
            score,
            track,
            &slots,
            &clock,
            sample_rate as u32,
            &options,
        )
        .ok()?;
        let start = (((at - origin) / self.speed).max(0.0) * sample_rate).round() as u64;
        let events = guitar::resume(&compiled.events, start, sample_rate as u32);
        Some((events, compiled.frames.saturating_sub(start)))
    }

    /// The sequence of a guitar or bass track on the guitar engine: the track compiled on
    /// this timeline (same occurrences, tempo map and speed as every other track).
    pub(crate) fn guitar_sequence(
        &self,
        score: &Score,
        track: usize,
        part_notes: &[playback::PlayedNote],
        part_curves: &[playback::NoteCurve],
        sample_rate: f64,
        lead: usize,
    ) -> Sequence {
        let frame = |seconds: f64| (seconds.max(0.0) * sample_rate).round() as u64;
        let Some(strings) = score
            .tracks
            .get(track)
            .and_then(crate::sounds::guitar_setup)
            .map(|s| s.tuning.len() as u8)
        else {
            return Sequence::default();
        };
        let Some((part, part_frames)) = self.guitar_part(
            score,
            track,
            sample_rate,
            self.occurrences.clone(),
            self.from,
        ) else {
            return Sequence::default();
        };
        let base = frame(self.at(self.from));
        // What can't start early any more, because the music goes on from here, starts here.
        let earliest = if self.seamless || self.origin <= 0.0 {
            0
        } else {
            base
        };
        let levels = self.fade_levels(part_notes, part_curves, sample_rate);
        let mut events: guitar::StringEvents =
            part.iter().map(|&(f, s, a)| (f + base, s, a)).collect();
        let at = guitar::Ahead {
            lead: lead as u64,
            earliest,
        };
        let frames = base + part_frames;
        let Some(((start, end), (length, wrap))) = self.looping.zip(self.loop_frames(sample_rate))
        else {
            return guitar::sequence_events(strings, &events, &levels, frames, None, at);
        };
        if !self.starts_inside_loop() {
            let looping = Some((length, wrap));
            return guitar::sequence_events(strings, &events, &levels, frames, looping, at);
        }
        // The rest of the section, then the whole of it as its own copy, which is repeated.
        let Some(loop_bars) = self.loop_occurrences.clone() else {
            return Sequence::default();
        };
        debug_assert!(end > start);
        events.retain(|e| e.0 < wrap);
        if let Some((section, _)) = self.guitar_part(score, track, sample_rate, loop_bars, start) {
            events.extend(section.iter().map(|&(f, s, a)| (f + wrap, s, a)));
        }
        events.retain(|e| e.0 < length);
        let looping = Some((length, wrap));
        guitar::sequence_events(strings, &events, &levels, length, looping, at)
    }

    /// Count-in and metronome clicks as notes.
    pub(crate) fn clicks(
        &self,
        count_in: &[Click],
        metronome: &[Click],
    ) -> Vec<playback::PlayedNote> {
        let note = |start: f64, accent: bool| playback::PlayedNote {
            id: model::Id {
                origin: 0,
                counter: 0,
            },
            start,
            strum: None,
            length: 0.05,
            key: if accent { CLICK_ACCENT } else { CLICK },
            velocity: if accent { 0.9 } else { 0.7 },
            string: None,
            articulation: None,
            drum_lane: None,
            curve: None,
        };
        // The count-in comes before `from` in performance seconds.
        let mut notes: Vec<_> = count_in
            .iter()
            .map(|c| playback::PlayedNote {
                id: COUNT_IN_ID,
                ..note(self.from + (c.start - self.count_in) * self.speed, c.accent)
            })
            .collect();
        notes.extend(metronome.iter().map(|c| note(c.start, c.accent)));
        notes
    }
}

/// The id the count-in's clicks carry, to tell them from the metronome's.
const COUNT_IN_ID: model::Id = model::Id {
    origin: 0,
    counter: 1,
};

/// Whether `note` started before performance second `at` and still sounds there.
pub(crate) fn chased(note: &playback::PlayedNote, at: f64) -> bool {
    note.start < at - 1e-9 && note.start + note.length > at + MIN_CHASE
}

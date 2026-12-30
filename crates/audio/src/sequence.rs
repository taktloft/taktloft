// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Timed note events, the playback compiler's output turned into frames (plan §12.2): played
//! once, looped, or an intro followed by a looped section (a count-in before a loop).
//!
//! A sequence can also play an instrument's own events ([`EventKind::Action`]), with the
//! table they refer to: the guitar engine's string actions. The table travels with the
//! sequence, so a cue swaps both at once and the old table is freed on the main thread.

use std::sync::Arc;

use crate::processor::{Actions, Event, EventKind};

/// A note in seconds on the performance timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub start: f64,
    pub length: f64,
    pub channel: u8,
    pub key: u8,
    /// 0.0–1.0
    pub velocity: f32,
}

/// A change of a channel's pitch bend, expression or sustain pedal at a time on the timeline:
/// the continuous curves of bends, slides, vibrato and fades, sampled by the player, and the
/// moves of a pianist's foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
    pub time: f64,
    pub channel: u8,
    pub kind: ControlKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ControlKind {
    /// Semitones, see [`EventKind::PitchBend`].
    PitchBend(f32),
    /// 0.0–1.0, see [`EventKind::Expression`].
    Expression(f32),
    /// See [`EventKind::Sustain`].
    Sustain(bool),
}

/// Note events at absolute frame positions.
#[derive(Clone, Debug, Default)]
pub struct Sequence {
    /// Maps internal drum faders to the kit articulation or MIDI note at dispatch.
    pub drum_keys: Option<Box<[u8; 128]>>,
    /// Sorted by frame; at equal frames note-offs come first, so a repeated note restarts.
    events: Vec<(u64, EventKind)>,
    /// Length in frames (> 0 unless empty).
    length: u64,
    /// Where playback continues after `length`; `None` stops there.
    wrap_to: Option<u64>,
    /// Index of the next event to emit.
    next: usize,
    /// What [`EventKind::Action`] events refer to.
    actions: Option<Arc<Actions>>,
}

impl Sequence {
    /// Converts `notes` to frames at `sample_rate`. The sequence loops after `loop_seconds`;
    /// notes that start later are dropped and notes that end later are cut at the loop end.
    pub fn new(notes: &[Note], loop_seconds: f64, sample_rate: f64) -> Sequence {
        Sequence::looped(notes, loop_seconds, 0.0, sample_rate)
    }

    /// [`Sequence::looped`] with pitch-bend and expression `controls` between the notes.
    pub fn looped_with(
        notes: &[Note],
        controls: &[Control],
        length_seconds: f64,
        loop_from_seconds: f64,
        sample_rate: f64,
    ) -> Sequence {
        let length = ((length_seconds * sample_rate).round() as u64).max(1);
        let wrap_to = ((loop_from_seconds.max(0.0) * sample_rate).round() as u64).min(length - 1);
        let mut sequence = Sequence::build(notes, controls, sample_rate, Some(length));
        sequence.wrap_to = Some(wrap_to);
        sequence
    }

    /// [`Sequence::once`] with pitch-bend and expression `controls` between the notes.
    pub fn once_with(notes: &[Note], controls: &[Control], sample_rate: f64) -> Sequence {
        Sequence::build(notes, controls, sample_rate, None)
    }

    /// Like [`Sequence::new`], but after `length_seconds` playback goes back to
    /// `loop_from_seconds` rather than to the start: what comes before is an intro.
    pub fn looped(
        notes: &[Note],
        length_seconds: f64,
        loop_from_seconds: f64,
        sample_rate: f64,
    ) -> Sequence {
        let length = ((length_seconds * sample_rate).round() as u64).max(1);
        let wrap_to = ((loop_from_seconds.max(0.0) * sample_rate).round() as u64).min(length - 1);
        let mut sequence = Sequence::build(notes, &[], sample_rate, Some(length));
        sequence.wrap_to = Some(wrap_to);
        sequence
    }

    /// The notes played once: the sequence ends after the last note-off.
    pub fn once(notes: &[Note], sample_rate: f64) -> Sequence {
        Sequence::build(notes, &[], sample_rate, None)
    }

    /// Events of `notes` and `controls`, cut to `length` frames if given (else as long as
    /// they need).
    fn build(
        notes: &[Note],
        controls: &[Control],
        sample_rate: f64,
        length: Option<u64>,
    ) -> Sequence {
        let to_frame = |seconds: f64| (seconds.max(0.0) * sample_rate).round() as u64;
        let limit = length.unwrap_or(u64::MAX);
        let mut events = Vec::with_capacity(notes.len() * 2);
        for note in notes {
            let on = to_frame(note.start);
            // A note needs at least one frame before the end for its note-off.
            if on + 1 >= limit {
                continue;
            }
            let off = to_frame(note.start + note.length).clamp(on + 1, limit - 1);
            events.push((
                on,
                EventKind::NoteOn {
                    channel: note.channel,
                    key: note.key,
                    velocity: note.velocity,
                },
            ));
            events.push((
                off,
                EventKind::NoteOff {
                    channel: note.channel,
                    key: note.key,
                },
            ));
        }
        for control in controls {
            let mut at = to_frame(control.time);
            if control.kind == ControlKind::Sustain(false) {
                // At the end of a loop the pedal comes up with the notes' ends.
                at = at.min(limit - 1);
            } else if at + 1 >= limit {
                continue;
            }
            events.push((
                at,
                match control.kind {
                    ControlKind::PitchBend(semitones) => EventKind::PitchBend {
                        channel: control.channel,
                        semitones,
                    },
                    ControlKind::Expression(value) => EventKind::Expression {
                        channel: control.channel,
                        value,
                    },
                    ControlKind::Sustain(on) => EventKind::Sustain {
                        channel: control.channel,
                        on,
                    },
                },
            ));
        }
        let rank = |kind: &EventKind| match kind {
            EventKind::NoteOff { .. } | EventKind::AllNotesOff => 0,
            // Before the note-ons of the same frame: a bent note starts bent.
            EventKind::PitchBend { .. }
            | EventKind::Expression { .. }
            | EventKind::Sustain { .. } => 1,
            EventKind::NoteOn { .. } | EventKind::Action { .. } => 2,
            EventKind::Preset { .. } => 1,
        };
        events.sort_by_key(|(frame, kind)| (*frame, rank(kind)));
        let shapes = |c: &Control| !matches!(c.kind, ControlKind::Sustain(_));
        if controls.iter().any(shapes) {
            events = rest_before_notes(events);
        }
        let length = length.unwrap_or_else(|| events.last().map_or(0, |e| e.0 + 1));
        Sequence {
            events,
            length,
            wrap_to: None,
            next: 0,
            drum_keys: None,
            actions: None,
        }
    }

    /// An instrument's own events: `events` are (frame, index into `actions`), sorted by
    /// frame. The sequence is `length` frames long and then goes back to `wrap_to`, or ends
    /// there without one; events at or after `length` are dropped.
    pub fn with_actions(
        events: impl IntoIterator<Item = (u64, u32)>,
        actions: Arc<Actions>,
        length: u64,
        wrap_to: Option<u64>,
    ) -> Sequence {
        let length = length.max(1);
        let events: Vec<(u64, EventKind)> = events
            .into_iter()
            .filter(|&(frame, _)| frame < length)
            .map(|(frame, index)| (frame, EventKind::Action { index }))
            .collect();
        debug_assert!(events.is_sorted_by_key(|e| e.0));
        Sequence {
            events,
            length,
            wrap_to: wrap_to.map(|w| w.min(length - 1)),
            next: 0,
            drum_keys: None,
            actions: Some(actions),
        }
    }

    /// Adds [`EventKind::Expression`] events on channel 0 at `levels` (frame, value), for an
    /// instrument whose sequence is made of actions. Levels at or after the length are dropped.
    pub fn with_expression(mut self, levels: impl IntoIterator<Item = (u64, f32)>) -> Sequence {
        let length = self.length;
        self.events.extend(
            levels
                .into_iter()
                .filter(|&(frame, _)| frame < length)
                .map(|(frame, value)| (frame, EventKind::Expression { channel: 0, value })),
        );
        // Stable: at equal frames the actions stay ahead of the level.
        self.events.sort_by_key(|e| e.0);
        self
    }

    /// Adds `kind` at play position `position` (frames since the sequence started, as in
    /// [`Sequence::seek`]), ahead of the other events of its frame: a sound switched while the
    /// music plays ([`EventKind::Preset`]). Nothing is added where a sequence played once has
    /// already ended.
    pub fn with_event_at(mut self, position: u64, kind: EventKind) -> Sequence {
        if let Some(frame) = self.local(position) {
            let at = self.events.partition_point(|(f, _)| *f < frame);
            self.events.insert(at, (frame, kind));
        }
        self
    }

    /// The table [`EventKind::Action`] events refer to.
    pub fn actions(&self) -> Option<&Actions> {
        self.actions.as_deref()
    }

    /// Length in frames (up to the loop end, or the end of a sequence played once).
    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    /// The frame within the sequence at play position `position`, or `None` once a sequence
    /// played once has ended.
    fn local(&self, position: u64) -> Option<u64> {
        if position < self.length {
            return Some(position);
        }
        let wrap_to = self.wrap_to?;
        let section = self.length - wrap_to;
        Some(wrap_to + (position - self.length) % section)
    }

    /// Moves the play position to `position` (in frames since the sequence started).
    pub fn seek(&mut self, position: u64) {
        self.next = match self.local(position) {
            Some(frame) => self.events.partition_point(|(f, _)| *f < frame),
            None => self.events.len(),
        };
    }

    /// Appends the events in `[position, position + frames)` to `out`, with frames relative
    /// to `position`, wrapping at the loop end. `position` must be where the previous call
    /// ended (or where [`Sequence::seek`] put it). Returns the number of events that didn't
    /// fit into `out`'s capacity (they are dropped rather than allocating).
    pub fn collect(&mut self, position: u64, frames: u32, out: &mut Vec<Event>) -> usize {
        self.collect_mixed(position, frames, out, false, None)
    }
    /// Keep the lane identity until the last possible moment. The sampler
    /// receives lanes and renders separate audio; MIDI processors need notes.
    pub(crate) fn collect_mixed(
        &mut self,
        position: u64,
        frames: u32,
        out: &mut Vec<Event>,
        native: bool,
        gains: Option<&[f32; 128]>,
    ) -> usize {
        let mut dropped = 0;
        let mut pos = self.local(position);
        let mut done: u64 = 0;
        let frames = u64::from(frames);
        while done < frames {
            let Some(p) = pos else {
                break;
            };
            let end = (p + (frames - done)).min(self.length);
            while let Some(&(frame, kind)) = self.events.get(self.next) {
                if frame >= end {
                    break;
                }
                self.next += 1;
                let mut kind = kind;
                if !native && let Some(map) = self.drum_keys.as_deref() {
                    match &mut kind {
                        EventKind::NoteOn { key, velocity, .. } => {
                            let lane = usize::from(*key & 127);
                            *key = map[lane];
                            if let Some(g) = gains {
                                *velocity = (*velocity * g[lane]).clamp(0., 1.);
                                if *velocity == 0. {
                                    continue;
                                }
                            }
                        }
                        EventKind::NoteOff { key, .. } => *key = map[usize::from(*key & 127)],
                        _ => {}
                    }
                }
                if out.len() < out.capacity() {
                    out.push(Event {
                        frame: (done + frame - p) as u32,
                        kind,
                    });
                } else {
                    dropped += 1;
                }
            }
            done += end - p;
            pos = if end < self.length {
                Some(end)
            } else {
                self.wrap_to
            };
            if let Some(w) = pos.filter(|_| end == self.length) {
                self.next = self.events.partition_point(|(f, _)| *f < w);
            }
        }
        dropped
    }
}

/// Puts a channel back to no bend and full expression before a note starts on it, if the
/// last control it got left it bent or faded and the note brings none of its own at that
/// frame: a note without a curve must not be bent by the one before it.
fn rest_before_notes(events: Vec<(u64, EventKind)>) -> Vec<(u64, EventKind)> {
    // Per channel: (bent, faded, frame of the last control).
    const REST: (bool, bool, u64) = (false, false, u64::MAX);
    let mut state = [REST; 16];
    let mut out = Vec::with_capacity(events.len() + 8);
    for (frame, kind) in events {
        match kind {
            EventKind::PitchBend { channel, semitones } => {
                let s = &mut state[usize::from(channel & 15)];
                s.0 = semitones != 0.0;
                s.2 = frame;
            }
            EventKind::Expression { channel, value } => {
                let s = &mut state[usize::from(channel & 15)];
                s.1 = value < 1.0;
                s.2 = frame;
            }
            EventKind::NoteOn { channel, .. } => {
                let s = &mut state[usize::from(channel & 15)];
                if s.2 != frame && (s.0 || s.1) {
                    if s.0 {
                        out.push((
                            frame,
                            EventKind::PitchBend {
                                channel,
                                semitones: 0.0,
                            },
                        ));
                    }
                    if s.1 {
                        out.push((
                            frame,
                            EventKind::Expression {
                                channel,
                                value: 1.0,
                            },
                        ));
                    }
                    *s = (false, false, frame);
                }
            }
            EventKind::AllNotesOff => state = [REST; 16],
            _ => {}
        }
        out.push((frame, kind));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(start: f64, length: f64, key: u8) -> Note {
        Note {
            start,
            length,
            channel: 0,
            key,
            velocity: 1.0,
        }
    }

    #[test]
    fn events_land_on_their_frames_and_wrap() {
        // 10 frames per second, loop of 1 s = 10 frames. Events: on 60 @2, off 60 @5,
        // on 62 @7, off 62 cut from 12 to 9 (the last frame of the loop).
        let mut seq = Sequence::new(&[note(0.2, 0.3, 60), note(0.7, 0.5, 62)], 1.0, 10.0);
        assert_eq!(seq.length(), 10);
        let mut out = Vec::with_capacity(16);
        let frames = |out: &Vec<Event>| out.iter().map(|e| e.frame).collect::<Vec<u32>>();

        assert_eq!(seq.collect(0, 4, &mut out), 0);
        assert_eq!(frames(&out), vec![2]);
        out.clear();

        // [4, 12) wraps at 10: 5, 7 and 9 relative to 4; nothing in [0, 2) after the wrap.
        seq.collect(4, 8, &mut out);
        assert_eq!(frames(&out), vec![1, 3, 5]);
        assert!(matches!(out[2].kind, EventKind::NoteOff { key: 62, .. }));
        out.clear();

        // [12, 16) is [2, 6) of the second pass.
        seq.collect(12, 4, &mut out);
        assert_eq!(frames(&out), vec![0, 3]);
        assert!(matches!(out[0].kind, EventKind::NoteOn { key: 60, .. }));
    }

    #[test]
    fn a_pedal_comes_up_after_the_notes_and_before_a_loop_ends() {
        let pedal = |time: f64, on: bool| Control {
            time,
            channel: 0,
            kind: ControlKind::Sustain(on),
        };
        // 100 frames a second. At 0.5 s one note ends, the pedal is renewed and another starts;
        // it is lifted at the very end, and pressed again there for nothing.
        let notes = [note(0.0, 0.5, 60), note(0.5, 0.2, 62)];
        let moves = [
            pedal(0.0, true),
            pedal(0.5, false),
            pedal(0.55, true),
            pedal(1.0, false),
            pedal(1.0, true),
        ];
        let sustain = |on| EventKind::Sustain { channel: 0, on };
        let off = |key| EventKind::NoteOff { channel: 0, key };
        let on = |key| EventKind::NoteOn {
            channel: 0,
            key,
            velocity: 1.0,
        };
        let mut expected = vec![
            (0, sustain(true)),
            (0, on(60)),
            (50, off(60)),
            (50, sustain(false)),
            (50, on(62)),
            (55, sustain(true)),
            (70, off(62)),
            (99, sustain(false)),
        ];
        let events = |sequence: &Sequence| sequence.events.clone();
        let looped = Sequence::build(&notes, &moves, 100.0, Some(100));
        assert_eq!(events(&looped), expected);
        // Without a loop everything has its time, and no bend is put back.
        let once = Sequence::build(&notes, &moves, 100.0, None);
        expected.pop();
        expected.extend([(100, sustain(false)), (100, sustain(true))]);
        assert_eq!(events(&once), expected);
    }

    #[test]
    fn controls_come_before_the_note_they_shape_and_rest_before_a_plain_one() {
        let bend = |time: f64, channel: u8, semitones: f32| Control {
            time,
            channel,
            kind: ControlKind::PitchBend(semitones),
        };
        // A bent note on channel 0 at 0.1 s, a plain one after it on the same channel, and
        // a plain note on channel 1 that must be left alone.
        let notes = [
            note(0.1, 0.2, 60),
            note(0.5, 0.2, 62),
            Note {
                channel: 1,
                ..note(0.5, 0.2, 64)
            },
        ];
        let controls = [bend(0.1, 0, 2.0), bend(0.2, 0, 1.0)];
        let mut seq = Sequence::once_with(&notes, &controls, 100.0);
        let mut out = Vec::with_capacity(32);
        seq.collect(0, 100, &mut out);
        let kinds: Vec<(u32, EventKind)> = out.iter().map(|e| (e.frame, e.kind)).collect();
        // The bend precedes its note-on at the same frame.
        assert_eq!(
            kinds[0],
            (
                10,
                EventKind::PitchBend {
                    channel: 0,
                    semitones: 2.0
                }
            )
        );
        assert!(matches!(kinds[1].1, EventKind::NoteOn { key: 60, .. }));
        // Reset right before the plain note on the bent channel, none on channel 1.
        let resets: Vec<_> = kinds
            .iter()
            .filter(
                |(_, k)| matches!(k, EventKind::PitchBend { semitones, .. } if *semitones == 0.0),
            )
            .collect();
        assert_eq!(resets.len(), 1);
        assert_eq!(resets[0].0, 50);
        assert!(matches!(
            resets[0].1,
            EventKind::PitchBend { channel: 0, .. }
        ));
    }

    #[test]
    fn a_note_on_the_last_frame_is_dropped() {
        let seq = Sequence::new(&[note(0.9, 0.5, 60)], 1.0, 10.0);
        assert_eq!(seq.event_count(), 0);
    }

    #[test]
    fn full_capacity_drops_instead_of_allocating() {
        let notes: Vec<Note> = (0..10)
            .map(|i| note(f64::from(i) * 0.01, 0.005, 60))
            .collect();
        let mut seq = Sequence::new(&notes, 1.0, 1000.0);
        let mut out = Vec::with_capacity(4);
        let dropped = seq.collect(0, 1000, &mut out);
        assert_eq!(out.len(), 4);
        assert_eq!(dropped, 16);
        assert_eq!(out.capacity(), 4);
    }

    #[test]
    fn seek_skips_earlier_events() {
        let mut seq = Sequence::new(&[note(0.1, 0.1, 60), note(0.5, 0.1, 62)], 1.0, 100.0);
        seq.seek(30);
        let mut out = Vec::with_capacity(8);
        seq.collect(30, 30, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].frame, 20);
    }

    #[test]
    fn once_ends_after_the_last_note() {
        let mut seq = Sequence::once(&[note(0.1, 0.1, 60)], 100.0);
        assert_eq!(seq.length(), 21);
        let mut out = Vec::with_capacity(8);
        seq.collect(0, 100, &mut out);
        assert_eq!(out.len(), 2);
        out.clear();
        seq.collect(100, 100, &mut out);
        assert!(out.is_empty());
        seq.seek(150);
        seq.collect(150, 10, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn intro_plays_once_then_the_section_loops() {
        // 10 frames per second: intro note at 1, section [4, 10) with a note at 5.
        let mut seq = Sequence::looped(&[note(0.1, 0.1, 50), note(0.5, 0.2, 60)], 1.0, 0.4, 10.0);
        let mut out = Vec::with_capacity(16);
        seq.collect(0, 22, &mut out);
        let ons: Vec<u32> = out
            .iter()
            .filter(|e| matches!(e.kind, EventKind::NoteOn { .. }))
            .map(|e| e.frame)
            .collect();
        // Section is 6 frames long: the 60 comes at 5, 11, 17; the intro's 50 only at 1.
        assert_eq!(ons, vec![1, 5, 11, 17]);
        // Seeking into the third pass of the section finds its note.
        seq.seek(17);
        out.clear();
        seq.collect(17, 1, &mut out);
        assert_eq!(out.len(), 1);
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A looping list of timed note events: the spike's stand-in for the playback compiler's
//! output (plan §12.2).

use crate::processor::{Event, EventKind};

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

/// Note events at absolute frame positions, played in a loop.
#[derive(Clone, Debug)]
pub struct Sequence {
    /// Sorted by frame; at equal frames note-offs come first, so a repeated note restarts.
    events: Vec<(u64, EventKind)>,
    /// Loop length in frames (> 0).
    length: u64,
    /// Index of the next event to emit.
    next: usize,
}

impl Sequence {
    /// Converts `notes` to frames at `sample_rate`. The sequence loops after `loop_seconds`;
    /// notes that start later are dropped and notes that end later are cut at the loop end.
    pub fn new(notes: &[Note], loop_seconds: f64, sample_rate: f64) -> Sequence {
        let length = ((loop_seconds * sample_rate).round() as u64).max(1);
        let to_frame = |seconds: f64| (seconds.max(0.0) * sample_rate).round() as u64;
        let mut events = Vec::with_capacity(notes.len() * 2);
        for note in notes {
            let on = to_frame(note.start);
            // A note needs at least one frame before the loop end for its note-off.
            if on + 1 >= length {
                continue;
            }
            let off = to_frame(note.start + note.length).clamp(on + 1, length - 1);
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
        let rank = |kind: &EventKind| match kind {
            EventKind::NoteOff { .. } | EventKind::AllNotesOff => 0,
            EventKind::NoteOn { .. } => 1,
        };
        events.sort_by_key(|(frame, kind)| (*frame, rank(kind)));
        Sequence {
            events,
            length,
            next: 0,
        }
    }

    /// Loop length in frames.
    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    /// Moves the play position to `position` (in frames, within the loop).
    pub fn seek(&mut self, position: u64) {
        let position = position % self.length;
        self.next = self.events.partition_point(|(frame, _)| *frame < position);
    }

    /// Appends the events in `[position, position + frames)` to `out`, with frames relative
    /// to `position`, and wraps around the loop end. `position` must be where the previous
    /// call ended (or where [`Sequence::seek`] put it). Returns the number of events that
    /// didn't fit into `out`'s capacity (they are dropped rather than allocating).
    pub fn collect(&mut self, position: u64, frames: u32, out: &mut Vec<Event>) -> usize {
        let mut dropped = 0;
        let mut pos = position % self.length;
        let mut done: u64 = 0;
        let frames = u64::from(frames);
        while done < frames {
            let end = (pos + (frames - done)).min(self.length);
            while let Some(&(frame, kind)) = self.events.get(self.next) {
                if frame >= end {
                    break;
                }
                self.next += 1;
                if out.len() < out.capacity() {
                    out.push(Event {
                        frame: (done + frame - pos) as u32,
                        kind,
                    });
                } else {
                    dropped += 1;
                }
            }
            done += end - pos;
            pos = end;
            if pos == self.length {
                pos = 0;
                self.next = 0;
            }
        }
        dropped
    }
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
}

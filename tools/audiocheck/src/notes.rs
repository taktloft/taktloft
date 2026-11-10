// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Notes to play: a built-in test riff, or the notes of a score track.
//!
//! The score conversion is a deliberately naive stand-in for the playback compiler (plan
//! §12.2, M1): bars are played once in order (no repeats or jumps), tempo ramps are ignored,
//! grace notes are skipped and techniques other than ties and dead notes are not rendered.

use std::collections::HashMap;

use audio::Note;
use model::{Dynamic, InstrumentKind, NotePitch, Score};
use timing::Rational;

/// MIDI channel for drums (General MIDI channel 10).
pub const DRUM_CHANNEL: u8 = 9;

/// Notes plus the loop length in seconds.
pub struct Part {
    pub notes: Vec<Note>,
    pub seconds: f64,
    /// Channel and General MIDI program to select on a SoundFont.
    pub channel: u8,
    pub program: u8,
    pub is_drums: bool,
}

/// Four bars at 120 BPM: an arpeggio over Am–F–C–G on channel 0, a bass line on `bass_channel`
/// and, if `drums`, a rock beat on the drum channel.
pub fn riff(bass_channel: u8, drums: bool) -> Vec<Note> {
    const SIXTEENTH: f64 = 0.125;
    let chords: [[u8; 3]; 4] = [[57, 60, 64], [53, 57, 60], [60, 64, 67], [55, 59, 62]];
    let mut notes = Vec::new();
    let note = |start: f64, length: f64, channel: u8, key: u8, velocity: f32| Note {
        start,
        length,
        channel,
        key,
        velocity,
    };
    for (bar, chord) in chords.iter().enumerate() {
        let bar_start = bar as f64 * 16.0 * SIXTEENTH;
        let pattern = [0, 1, 2, 1, 0, 1, 2, 1, 0, 1, 2, 1, 0, 2, 1, 2];
        for (i, &idx) in pattern.iter().enumerate() {
            let octave = if i % 4 == 3 { 12 } else { 0 };
            let velocity = if i % 4 == 0 { 0.85 } else { 0.6 };
            notes.push(note(
                bar_start + i as f64 * SIXTEENTH,
                SIXTEENTH * 0.9,
                0,
                chord[idx] + octave,
                velocity,
            ));
        }
        for beat in 0..4 {
            notes.push(note(
                bar_start + beat as f64 * 4.0 * SIXTEENTH,
                3.5 * SIXTEENTH,
                bass_channel,
                chord[0] - 24,
                0.8,
            ));
        }
        if drums {
            for eighth in 0..8 {
                let t = bar_start + eighth as f64 * 2.0 * SIXTEENTH;
                notes.push(note(t, SIXTEENTH, DRUM_CHANNEL, 42, 0.6));
                match eighth {
                    0 | 4 => notes.push(note(t, SIXTEENTH, DRUM_CHANNEL, 36, 0.9)),
                    2 | 6 => notes.push(note(t, SIXTEENTH, DRUM_CHANNEL, 38, 0.9)),
                    _ => {}
                }
            }
        }
    }
    notes
}

/// Length of the riff in seconds.
pub const RIFF_SECONDS: f64 = 8.0;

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

/// Converts whole-note positions to seconds with a piecewise constant tempo.
struct TempoMap {
    /// (position in whole notes, seconds at that position, seconds per whole note)
    segments: Vec<(Rational, f64, f64)>,
}

impl TempoMap {
    fn new(score: &Score, bar_starts: &[Rational]) -> TempoMap {
        let mut changes: Vec<(Rational, f64)> = score
            .tempo_changes
            .iter()
            .filter_map(|t| {
                let start = *bar_starts.get(t.bar)?;
                Some((start + t.offset, t.quarters_per_minute))
            })
            .collect();
        changes.sort_by_key(|c| c.0);
        if changes.first().is_none_or(|c| c.0 > Rational::ZERO) {
            let first = changes.first().map_or(120.0, |c| c.1);
            changes.insert(0, (Rational::ZERO, first));
        }
        let mut segments = Vec::new();
        let mut seconds = 0.0;
        for (i, &(pos, qpm)) in changes.iter().enumerate() {
            let per_whole = 4.0 * 60.0 / qpm.max(1.0);
            if i > 0 {
                let (prev_pos, prev_s, prev_rate) = segments[i - 1];
                seconds = prev_s + (pos - prev_pos).to_f64() * prev_rate;
            }
            segments.push((pos, seconds, per_whole));
        }
        TempoMap { segments }
    }

    fn seconds(&self, pos: Rational) -> f64 {
        let i = self.segments.partition_point(|s| s.0 <= pos).max(1) - 1;
        let (start, seconds, rate) = self.segments[i];
        seconds + (pos - start).to_f64() * rate
    }
}

/// The notes of `score.tracks[track]` (first staff).
pub fn track_part(score: &Score, track: usize) -> Option<Part> {
    let t = score.tracks.get(track)?;
    let staff = t.staves.first()?;
    let mut bar_starts = Vec::with_capacity(score.master_bars.len() + 1);
    let mut pos = Rational::ZERO;
    for bar in &score.master_bars {
        bar_starts.push(pos);
        pos += bar.time_signature.bar_length();
    }
    bar_starts.push(pos);
    let tempo = TempoMap::new(score, &bar_starts);
    let is_drums = t.instrument.kind == InstrumentKind::Drums;
    let channel = if is_drums { DRUM_CHANNEL } else { 0 };

    // (start, end) in whole notes, plus key and velocity.
    let mut spans: Vec<(Rational, Rational, u8, f32)> = Vec::new();
    let mut sounding: HashMap<u8, usize> = HashMap::new();
    for (i, bar) in staff.bars.iter().enumerate().take(score.master_bars.len()) {
        for voice in &bar.voices {
            let mut onset = bar_starts[i];
            for beat in &voice.beats {
                if beat.grace.is_some() {
                    continue;
                }
                let length = beat.duration.length();
                for note in &beat.notes {
                    let key = match note.pitch {
                        NotePitch::Fretted { string, fret } => staff
                            .tuning
                            .get(usize::from(string))
                            .map(|&open| open + fret + staff.capo_fret),
                        NotePitch::Pitched { midi } => Some(midi),
                        NotePitch::Drum { piece } => t
                            .instrument
                            .drum_pieces
                            .get(usize::from(piece))
                            .map(|p| p.midi_note),
                    };
                    let Some(key) = key.filter(|&k| k < 128) else {
                        continue;
                    };
                    if note.tied
                        && let Some(&idx) = sounding.get(&key)
                        && spans[idx].1 == onset
                    {
                        spans[idx].1 = onset + length;
                        continue;
                    }
                    let (end, vel) = if note.effects.dead {
                        (onset + Rational::new(1, 32).min(length), 0.4)
                    } else if note.effects.ghost {
                        (onset + length, velocity(beat.dynamic) * 0.6)
                    } else {
                        (onset + length, velocity(beat.dynamic))
                    };
                    sounding.insert(key, spans.len());
                    spans.push((onset, end, key, vel));
                }
                onset += length;
            }
        }
    }
    let notes = spans
        .into_iter()
        .map(|(start, end, key, vel)| {
            let s = tempo.seconds(start);
            Note {
                start: s,
                length: tempo.seconds(end) - s,
                channel,
                key,
                velocity: vel,
            }
        })
        .collect();
    Some(Part {
        notes,
        seconds: tempo.seconds(*bar_starts.last().unwrap()),
        channel,
        program: t.instrument.midi_program,
        is_drums,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riff_fits_its_loop() {
        let notes = riff(1, true);
        assert!(notes.iter().all(|n| n.start + n.length <= RIFF_SECONDS));
        assert!(notes.iter().any(|n| n.channel == DRUM_CHANNEL));
        assert!(riff(0, false).iter().all(|n| n.channel == 0));
    }
}

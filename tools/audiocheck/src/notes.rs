// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Notes to play: a built-in test riff, or the notes of a score track.
//!
//! Score tracks come from the playback compiler (`crates/playback`, plan §12.2).

use audio::Note;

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

/// The notes of `score.tracks[track]`, from the playback compiler (repeats, jumps, tempo
/// ramps and techniques included).
pub fn track_part(performance: &playback::Performance, track: usize) -> Option<Part> {
    let part = performance.parts.get(track)?;
    let channel = if part.drums { DRUM_CHANNEL } else { 0 };
    let notes = part
        .notes
        .iter()
        // Grace notes of the first beat start before zero; the loop starts at zero.
        .filter(|n| n.start >= 0.0)
        .map(|n| Note {
            start: n.start,
            length: n.length,
            channel,
            key: n.key,
            velocity: n.velocity,
        })
        .collect();
    Some(Part {
        notes,
        seconds: performance.seconds(),
        channel,
        program: part.program,
        is_drums: part.drums,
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

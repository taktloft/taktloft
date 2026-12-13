// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading the score: the header, the master bars and the tempo.

use super::mix::mix_lanes;
use super::{Channel, DIRECTIONS, Direction, Gp5, MAX_BARS, MAX_TRACKS, Result, gp5_error};
use model::{KeySignature, MasterBar, Meta, Score, Section, TempoChange, TripletFeel};
use timing::{Rational, TimeSignature};

impl Gp5<'_> {
    pub(super) fn read_score(&mut self) -> Result<Score> {
        let d = &mut self.data;
        let meta = Meta {
            title: d.string_sized()?,
            subtitle: d.string_sized()?,
            artist: d.string_sized()?,
            album: d.string_sized()?,
            words: d.string_sized()?,
            music: d.string_sized()?,
            copyright: d.string_sized()?,
            tabber: d.string_sized()?,
            instructions: d.string_sized()?,
            notices: {
                let lines = d.count(1_000, "notice line count")?;
                let mut notices = Vec::with_capacity(lines);
                for _ in 0..lines {
                    notices.push(d.string_sized()?);
                }
                notices.join("\n")
            },
            humanize: Default::default(),
        };

        // Lyrics: the track they belong to (1-based), then five lines with their first bar
        // (1-based) and text.
        let lyrics_track = d.i32()?;
        let mut lyric_lines = Vec::new();
        for line in 0..model::MAX_LYRIC_LINES {
            let start_bar = d.i32()?;
            let text = d.string_int()?;
            if !text.trim().is_empty() {
                lyric_lines.push((line, start_bar, text));
            }
        }
        let d = &mut self.data;
        if self.version >= 510 {
            d.skip(19)?; // RSE master effect
        }
        // Page setup: sizes and margins, which header fields show, and their templates.
        d.skip(28)?;
        d.skip(2)?;
        for _ in 0..10 {
            d.string_int_byte()?;
        }

        let tempo_name = d.string_int_byte()?;
        let tempo = d.i32()?;
        if self.version >= 510 {
            d.skip(1)?; // hide tempo
        }
        d.skip(4)?; // key signature of the song (each bar has its own)
        d.skip(1)?; // octave

        // 4 ports × 16 channels: program, volume, balance, chorus, reverb, phaser, tremolo.
        let mut programs = [[Channel::default(); 16]; 4];
        for port in &mut programs {
            for channel in port.iter_mut() {
                channel.program = u8::try_from(d.i32()?).unwrap_or(0);
                // 0–16 in both, 13 and 8 for a new channel.
                channel.volume = d.u8()?;
                channel.balance = d.u8()?;
                d.skip(4 + 2)?;
            }
        }

        // The bar of each navigation mark (1-based, -1 for none).
        let mut direction_bars = Vec::new();
        for direction in &DIRECTIONS {
            let bar = d.i16()?;
            if bar > 0 {
                direction_bars.push((usize::try_from(bar - 1).unwrap(), direction));
            }
        }
        d.skip(4)?;

        let bar_count = d.count(MAX_BARS, "bar count")?;
        let track_count = d.count(MAX_TRACKS, "track count")?;

        let mut score = Score {
            stylesheet: Default::default(),
            mixer: Default::default(),
            automation: Vec::new(),
            meta,
            master_bars: Vec::with_capacity(bar_count),
            sections: Vec::new(),
            tempo_changes: Vec::new(),
            tracks: Vec::with_capacity(track_count),
        };
        for index in 0..bar_count {
            self.read_master_bar(&mut score, index)?;
        }
        self.stored.master_bars = bar_count;
        for (bar, direction) in direction_bars {
            match score.master_bars.get_mut(bar) {
                Some(master_bar) => match direction {
                    Direction::Target(target) => master_bar.targets.push(*target),
                    Direction::Jump(jump) => master_bar.jumps.push(*jump),
                },
                None => self.warn("navigation mark after the last bar (dropped)"),
            }
        }
        if tempo > 0 && bar_count > 0 {
            score
                .tempo_changes
                .push(self.tempo_change(0, Rational::ZERO, tempo, tempo_name));
        }

        let mut states = Vec::with_capacity(track_count);
        for _ in 0..track_count {
            let (track, state) = self.read_track(&programs)?;
            score.tracks.push(track);
            states.push(state);
        }

        for bar_index in 0..bar_count {
            for (track, state) in score.tracks.iter_mut().zip(&mut states) {
                self.data.skip(1)?; // separator
                let bar = self.read_bar(state, bar_index, &mut score.tempo_changes)?;
                track.staves[0].bars.push(bar);
            }
        }
        for (track, state) in score.tracks.iter_mut().zip(states) {
            track.staves[0].chords = state.chords;
            let sound = &track.instrument.gp_sound;
            let lanes = mix_lanes(
                &mut self.ids,
                track.id,
                (sound.mixer_volume, sound.mixer_pan),
                &state.volume_changes,
                &state.balance_changes,
                &score.master_bars,
            );
            score.automation.extend(lanes);
        }
        if !lyric_lines.is_empty() {
            let track = usize::try_from(lyrics_track - 1)
                .ok()
                .and_then(|track| score.tracks.get_mut(track));
            match track {
                Some(track) => {
                    for (line, start_bar, text) in lyric_lines {
                        let start = usize::try_from(start_bar - 1).unwrap_or(0);
                        model::apply_lyrics_text(&mut track.staves[0], line, start, &text);
                    }
                }
                None => self.warn("lyrics of a track that doesn't exist (dropped)"),
            }
        }
        self.stored.bars = bar_count * track_count;
        score.tempo_changes.sort_by_key(|c| (c.bar, c.offset));
        // The song's tempo and a mix table change at its first beat often say the same; the
        // one kept takes the other's name if it has none.
        score.tempo_changes.dedup_by(|a, b| {
            let same = a.bar == b.bar
                && a.offset == b.offset
                && a.quarters_per_minute == b.quarters_per_minute;
            if same && b.text.is_empty() {
                b.text = std::mem::take(&mut a.text);
            }
            same
        });
        Ok(score)
    }

    pub(super) fn tempo_change(
        &mut self,
        bar: usize,
        offset: Rational,
        tempo: i32,
        name: String,
    ) -> TempoChange {
        let tempo = f64::from(tempo);
        TempoChange {
            id: self.ids.next_id(),
            bar,
            offset,
            quarters_per_minute: tempo,
            beats_per_minute: tempo,
            beat_unit: Rational::new(1, 4),
            ramp_to_next: false,
            text: name.trim().to_string(),
        }
    }

    fn read_master_bar(&mut self, score: &mut Score, index: usize) -> Result<()> {
        let previous = score.master_bars.last();
        let mut time_signature = previous.map_or(
            TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            |p| p.time_signature,
        );
        let mut key_signature = previous.map_or(
            KeySignature {
                accidentals: 0,
                minor: false,
            },
            |p| p.key_signature,
        );
        let d = &mut self.data;
        let flags = d.u8()?;
        if flags & 0x01 != 0 {
            time_signature.numerator = d.u8()?;
        }
        if flags & 0x02 != 0 {
            time_signature.denominator = d.u8()?;
        }
        if time_signature.numerator == 0 || time_signature.denominator == 0 {
            return Err(gp5_error("a bar has an invalid time signature"));
        }
        let repeat_start = flags & 0x04 != 0;
        let repeat_end = if flags & 0x08 != 0 {
            Some(u32::from(d.u8()?))
        } else {
            None
        };
        if flags & 0x20 != 0 {
            let name = d.string_int_byte()?;
            d.skip(4)?; // colour
            score.sections.push(Section {
                id: self.ids.next_id(),
                first_bar: index,
                letter: String::new(),
                name,
                groove: None,
            });
        }
        let d = &mut self.data;
        if flags & 0x40 != 0 {
            key_signature = KeySignature {
                accidentals: d.i8()?,
                minor: d.u8()? == 1,
            };
        }
        if flags & 0x03 != 0 {
            d.skip(4)?; // beam grouping
        }
        let alternate_endings = u32::from(d.u8()?);
        let triplet_feel = match d.u8()? {
            1 => TripletFeel::Triplet8th,
            2 => TripletFeel::Triplet16th,
            _ => TripletFeel::None,
        };
        d.skip(1)?;
        score.master_bars.push(MasterBar {
            id: self.ids.next_id(),
            time_signature,
            key_signature,
            repeat_start,
            repeat_end,
            alternate_endings,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel,
            double_bar: flags & 0x80 != 0,
            free_time: false,
        });
        Ok(())
    }
}

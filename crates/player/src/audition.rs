// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An edit, heard once (#768): a copy of the song that holds only what starts at the edited
//! place, played on its track with everything that track plays on. It is no play: nothing
//! follows it, and no status tells of it.

use std::time::Duration;

use model::{Bar, BeatPlace, Humanize, MasterBar, Score, Staff, TempoChange, Track, Voice};
use timing::Rational;

use crate::{Error, MixState, PlayFrom, Player, Settings};

/// A beat is heard for as long as it is written, within these.
const SHORTEST: f64 = 0.25;
const LONGEST: f64 = 2.0;
/// How long the sound may ring after that before the device's stream is paused.
const RING: Duration = Duration::from_millis(1500);
/// The tempo of a song that names none.
const DEFAULT_QPM: f64 = 120.0;

/// What one edit is heard by: the copy of the song to play and which track of it.
pub struct Audition {
    pub(crate) score: Score,
    pub(crate) track: usize,
    length: Duration,
}

impl Audition {
    /// What starts at `place` in `score`; `None` if nothing does.
    pub fn of(score: &Score, place: &BeatPlace) -> Option<Audition> {
        let (track, staff) = score.tracks.iter().enumerate().find_map(|(i, t)| {
            let staff = t.staves.iter().find(|s| s.id == place.staff)?;
            Some((i, staff))
        })?;
        // A bar of the song, or a bar of the staff's own inside a meter region.
        let (index, time_signature) = match score.master_bar_index(place.bar) {
            Some(index) => (index, score.master_bars.get(index)?.time_signature),
            None => staff.regions.iter().find_map(|region| {
                let local = region.bars.iter().find(|b| b.id == place.bar)?;
                let index = score.master_bar_index(region.first_bar)?;
                Some((index, local.time_signature))
            })?,
        };
        let local = score.master_bar_index(place.bar).is_none();
        let mut longest = None;
        let mut tracks = Vec::with_capacity(score.tracks.len());
        for (i, t) in score.tracks.iter().enumerate() {
            let staves = t.staves.iter().map(|s| {
                let bar = if !local {
                    s.bars.get(index)
                } else if s.id == place.staff {
                    let bars = s.regions.iter().flat_map(|r| &r.bars);
                    bars.filter(|b| b.id == place.bar).map(|b| &b.bar).next()
                } else {
                    None
                };
                let mut voices = Vec::new();
                for voice in bar.filter(|_| i == track).map_or(&[][..], |b| &b.voices) {
                    let (beats, length) = starting(voice, place.offset);
                    if !beats.is_empty() {
                        longest = longest.max(Some(length));
                        voices.push(Voice {
                            slot: voice.slot,
                            beats,
                        });
                    }
                }
                Staff {
                    id: s.id,
                    tuning: s.tuning.clone(),
                    capo_fret: s.capo_fret,
                    bars: vec![Bar {
                        clef: bar.map(|b| b.clef).unwrap_or_default(),
                        clef_octave: bar.and_then(|b| b.clef_octave),
                        simile: None,
                        voices,
                    }],
                    regions: Vec::new(),
                    chords: s.chords.clone(),
                }
            });
            tracks.push(Track {
                id: t.id,
                name: t.name.clone(),
                short_name: t.short_name.clone(),
                color: t.color,
                instrument: t.instrument.clone(),
                staves: staves.collect(),
                drum_lanes: t.drum_lanes.clone(),
                notation: t.notation,
                // Heard at once, as written.
                humanize: Humanize::NONE,
            });
        }
        // Grace notes alone have no length of their own.
        let whole = longest?.max(Rational::new(1, 16));
        let master = score.master_bars.get(index)?;
        let written = score
            .tempo_changes
            .iter()
            .filter(|c| (c.bar, c.offset) <= (index, place.offset))
            .max_by_key(|c| (c.bar, c.offset));
        let qpm = written.map_or(DEFAULT_QPM, |c| c.quarters_per_minute);
        let quarters = whole.to_f64() * 4.0;
        let seconds = (quarters * 60.0 / qpm).clamp(SHORTEST, LONGEST);
        // A beat outside the limits is played at the tempo that brings it inside them, so that
        // its bends and strums keep their shape.
        let qpm = quarters * 60.0 / seconds;
        let tempo = written.cloned().map(|change| TempoChange {
            bar: 0,
            offset: Rational::ZERO,
            quarters_per_minute: qpm,
            ramp_to_next: false,
            ..change
        });
        let tempo = tempo.unwrap_or_else(|| TempoChange {
            id: master.id,
            bar: 0,
            offset: Rational::ZERO,
            quarters_per_minute: qpm,
            beats_per_minute: qpm,
            beat_unit: Rational::new(1, 4),
            ramp_to_next: false,
            text: String::new(),
        });
        let score = Score {
            meta: score.meta.clone(),
            master_bars: vec![MasterBar {
                time_signature,
                repeat_start: false,
                repeat_end: None,
                alternate_endings: 0,
                targets: Vec::new(),
                jumps: Vec::new(),
                pickup: false,
                fermatas: Vec::new(),
                ..master.clone()
            }],
            sections: Vec::new(),
            tempo_changes: vec![tempo],
            automation: Vec::new(),
            tracks,
            mixer: score.mixer.clone(),
            stylesheet: score.stylesheet.clone(),
        };
        Some(Audition {
            score,
            track,
            length: Duration::from_secs_f64(seconds),
        })
    }

    /// How long until the sound is over.
    pub fn duration(&self) -> Duration {
        self.length + RING
    }
}

/// The beats of `voice` with notes that start at `offset` (grace beats with their main beat),
/// every note struck (also one tied from before), and the length of the longest.
fn starting(voice: &Voice, offset: Rational) -> (Vec<model::Beat>, Rational) {
    let mut at = Rational::ZERO;
    let (mut found, mut length) = (Vec::new(), Rational::ZERO);
    for beat in &voice.beats {
        if at == offset && !beat.notes.is_empty() {
            let mut beat = beat.clone();
            for note in &mut beat.notes {
                note.tied = false;
            }
            length = length.max(beat.bar_fill());
            found.push(beat);
        }
        at += beat.bar_fill();
    }
    (found, length)
}

/// `mix` with `track` heard, whatever is muted or soloed.
pub(crate) fn hearing(mix: &MixState, track: usize) -> MixState {
    let mut mix = mix.clone();
    let solo = mix.tracks.iter().any(|t| t.solo);
    if let Some(heard) = mix.tracks.get_mut(track) {
        heard.mute = false;
        heard.solo |= solo;
    }
    mix
}

impl Player {
    /// Plays `audition` once with `settings`, unless music plays. The number names it for
    /// [`Player::end_audition`]; a later one takes its place.
    pub fn audition(
        &mut self,
        audition: &Audition,
        settings: &Settings,
    ) -> Result<Option<u64>, Error> {
        if self.timeline.is_some() {
            return Ok(None);
        }
        self.heard = Some(audition.track);
        let played = self.play_from(&audition.score, PlayFrom::bar(0), settings);
        self.heard = None;
        played?;
        (self.timeline, self.next, self.active, self.song) = (None, None, None, None);
        self.auditions += 1;
        Ok(Some(self.auditions))
    }

    /// The sound of audition `number` is over: the stream pauses and the mixer is as the song
    /// has it again. Nothing happens if music plays or another one has started since.
    pub fn end_audition(&mut self, number: u64) {
        if number == self.auditions && self.timeline.is_none() {
            self.restore_mix();
        }
    }
}

#[cfg(test)]
mod tests;

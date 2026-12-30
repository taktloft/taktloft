// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A plan: what one play needs (the timeline, the instruments and the clicks), and the graph
//! tracks built from it.

use std::sync::Arc;

use audio::{Automation, Mixer, Processor, Sequence, Track};
use model::Score;
use playback::{Click, Performance};
use synth::{ChannelProgram, SoundFont, SoundFontInstrument};
use timing::Rational;

use crate::guitar::{GUITAR_GAIN, GuitarInstrument};
use crate::sounds::{Available, resolve};
use crate::timeline::{Curves, Timeline};
use crate::trainer::Training;
use crate::{
    DRUM_CHANNEL, EFFECT_CHANNELS, Error, KIT_GAIN, MixState, PLUGIN_VELOCITY_POWER, PlayFrom,
    SOUNDFONT_VELOCITY_POWER, Settings, Sound,
};

/// Seconds the player keeps going after the last bar, so the last notes ring out.
const TAIL: f64 = 2.0;

/// The audio mixer for `tracks` score tracks plus the metronome, set to `mix`. The metronome
/// is not affected by solo.
pub(crate) fn mixer_for(mix: &MixState, tracks: usize) -> Arc<Mixer> {
    let mixer = Arc::new(Mixer::new(tracks + 1));
    mixer.set_solo_exempt(tracks, true);
    mix.apply_to(&mixer);
    mixer
}

/// The graph's tracks: one per score track, then the metronome; and each track's latency in
/// frames.
pub(crate) fn tracks(
    font: &Arc<SoundFont>,
    kit: Option<&Arc<sampler::Kit>>,
    instruments: &[Sound],
    sample_rate: u32,
    mut plugin: impl FnMut(usize) -> Option<Box<dyn Processor>>,
) -> Result<(Vec<Track>, Vec<usize>), Error> {
    let mut latencies = Vec::with_capacity(instruments.len());
    let mut tracks = Vec::with_capacity(instruments.len() + 1);
    for (i, sound) in instruments.iter().enumerate() {
        let name = format!("track {}", i + 1);
        let (t, latency) = build_track(font, kit, name, sound, sample_rate, &mut plugin)?;
        tracks.push(t);
        latencies.push(latency);
    }
    let metronome = Sound::SoundFont {
        program: 0,
        bank: 0,
        drums: true,
    };
    let none = |_| None;
    tracks.push(build_track(font, kit, "metronome".into(), &metronome, sample_rate, none)?.0);
    Ok((tracks, latencies))
}

/// The graph track that plays `sound` (with no sequence yet), and its latency in frames.
/// `plugin` hands over the processor of a track's instrument plugin.
pub(crate) fn build_track(
    font: &Arc<SoundFont>,
    kit: Option<&Arc<sampler::Kit>>,
    name: String,
    sound: &Sound,
    sample_rate: u32,
    mut plugin: impl FnMut(usize) -> Option<Box<dyn Processor>>,
) -> Result<(Track, usize), Error> {
    {
        let latency = 0;
        let (instrument, gain): (Box<dyn Processor>, f32) = match sound {
            Sound::Guitar(setup) => (
                Box::new(GuitarInstrument::new(setup, sample_rate)),
                GUITAR_GAIN,
            ),
            &Sound::SoundFont {
                program,
                bank,
                drums,
            } => {
                // Melodic tracks get their program on the effect channels too, which notes
                // with bends play on.
                let (bank, program) = preset(bank, program, drums);
                let programs: Vec<ChannelProgram> = if drums {
                    vec![ChannelProgram {
                        channel: DRUM_CHANNEL,
                        bank,
                        program,
                    }]
                } else {
                    std::iter::once(0)
                        .chain(EFFECT_CHANNELS)
                        .map(|channel| ChannelProgram {
                            channel,
                            bank,
                            program,
                        })
                        .collect()
                };
                let instrument = SoundFontInstrument::new(&name, font, sample_rate, &programs)?;
                (Box::new(instrument), 1.0)
            }
            Sound::Kit => match kit {
                Some(kit) => (
                    Box::new(sampler::KitInstrument::new(kit, sample_rate)),
                    KIT_GAIN,
                ),
                // A plan only picks the kit when there is one.
                None => (Box::new(audio::Silence), 1.0),
            },
            &Sound::Plugin { track } => match plugin(track) {
                Some(processor) => (processor, 1.0),
                None => {
                    eprintln!("the instrument plugin of track {} isn't loaded", track + 1);
                    (Box::new(audio::Silence), 1.0)
                }
            },
        };
        let track = Track {
            name,
            instrument,
            inserts: Vec::new(),
            sequence: Sequence::default(),
            gain,
        };
        Ok((track, latency))
    }
}

/// What one play needs: the timeline, the instruments and the clicks.
pub(crate) struct Plan {
    pub(crate) timeline: Timeline,
    /// What plays each track.
    pub(crate) instruments: Vec<Sound>,
    /// Count-in and metronome, in performance seconds.
    clicks: Vec<playback::PlayedNote>,
}

/// The SoundFont preset (bank, program) of a track's [`Sound::SoundFont`]: on a drum track
/// the kit `bank` in bank 128.
pub(crate) fn preset(bank: u8, program: u8, drums: bool) -> (u8, u8) {
    if drums { (128, bank) } else { (bank, program) }
}

/// The tracks whose sound goes from `old` to `new` only by another SoundFont preset (a
/// variation or a kit, #487), with the preset each switches to; `None` if any other sound
/// changes. The running instrument switches ([`audio::EventKind::Preset`]) instead of being
/// swapped, so the notes that sound end as they would and nothing clicks.
pub(crate) fn preset_switches(old: &[Sound], new: &[Sound]) -> Option<Vec<(usize, u8, u8)>> {
    if old.len() != new.len() {
        return None;
    }
    let mut switches = Vec::new();
    for (track, (o, n)) in old.iter().zip(new).enumerate() {
        match (o, n) {
            _ if o == n => {}
            (
                Sound::SoundFont { drums: a, .. },
                &Sound::SoundFont {
                    program,
                    bank,
                    drums,
                },
            ) if *a == drums => {
                let (bank, program) = preset(bank, program, drums);
                switches.push((track, bank, program));
            }
            _ => return None,
        }
    }
    Some(switches)
}

/// Whether a running graph can go from instruments `old` to `new` by swapping instruments:
/// the same tracks, and no instrument plugin among those that change (a plugin's processor
/// belongs to its host, which a graph is built with).
pub(crate) fn swappable(old: &[Sound], new: &[Sound]) -> bool {
    let plugin = |s: &Sound| matches!(s, Sound::Plugin { .. });
    old.len() == new.len()
        && old
            .iter()
            .zip(new)
            .all(|(o, n)| o == n || !plugin(o) && !plugin(n))
}

/// What [`Player::cue_again`] did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Recued {
    Yes,
    /// Nothing plays, or the music can't be cued again without building the graph anew.
    No,
    /// The count-in is still on: the caller starts again.
    CountingIn,
}

/// Where a plan starts playing.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Origin {
    /// A play: from a beat (or the start) of a bar, after the count-in if there is one.
    Start(PlayFrom),
    /// Where the playhead was: occurrence `occurrence` of master bar `bar`, `offset` whole
    /// notes into it. The music goes on at once (no count-in), on the engine's clock from
    /// `clock` seconds.
    Resume {
        occurrence: usize,
        bar: usize,
        offset: f64,
        clock: f64,
    },
}

impl Plan {
    /// A plan with no kit and no instrument plugins to choose from.
    #[cfg(test)]
    pub(crate) fn new(score: &Score, from_bar: usize, settings: &Settings) -> Result<Plan, Error> {
        Plan::with(score, from_bar, settings, &Available::default())
    }

    pub(crate) fn with(
        score: &Score,
        from_bar: usize,
        settings: &Settings,
        available: &Available,
    ) -> Result<Plan, Error> {
        Plan::build(
            score,
            Origin::Start(PlayFrom::bar(from_bar)),
            settings,
            available,
        )
    }

    pub(crate) fn build(
        score: &Score,
        origin: Origin,
        settings: &Settings,
        available: &Available,
    ) -> Result<Plan, Error> {
        Plan::build_until(score, origin, settings, available, None)
    }

    /// Like [`Plan::build`], stopping before master bar `until` (an index; `None`: at the end
    /// of the song) unless a loop is on: the bars from the start to `until`, once, as an
    /// export plays them. Without repeats in between, the first time `until - 1` is played
    /// is the last bar.
    pub(crate) fn build_until(
        score: &Score,
        origin: Origin,
        settings: &Settings,
        available: &Available,
        until: Option<usize>,
    ) -> Result<Plan, Error> {
        let performance = Performance::compile(score);
        let (from_occurrence, start_offset, resumed) = match origin {
            Origin::Start(PlayFrom {
                bar,
                offset,
                occurrence,
            }) => {
                // The pass asked for, if it is one of that bar; else the first.
                let occurrence = occurrence
                    .filter(|&o| performance.bars.get(o).is_some_and(|b| b.bar == bar))
                    .or_else(|| performance.first_occurrence(bar))
                    .ok_or(Error::NoBar(bar))?;
                (occurrence, offset, None)
            }
            Origin::Resume {
                occurrence,
                bar,
                offset,
                clock,
            } => {
                // The edit may have moved the bar: look for it if it isn't where it was.
                let occurrence = if performance
                    .bars
                    .get(occurrence)
                    .is_some_and(|o| o.bar == bar)
                {
                    occurrence
                } else {
                    performance.first_occurrence(bar).ok_or(Error::NoBar(bar))?
                };
                (occurrence, offset, Some(clock))
            }
        };
        let speed = settings.speed_now();
        // The trainer needs passes to count: without a loop the whole song repeats.
        let whole_song = settings.trainer.map(|_| 0..score.master_bars.len());
        let looping = settings
            .looping
            .as_ref()
            .or(whole_song.as_ref())
            .and_then(|range| {
                let first = performance.first_occurrence(range.start)?;
                let last = (first..performance.bars.len())
                    .find(|&i| performance.bars[i].bar + 1 >= range.end)
                    .unwrap_or(performance.bars.len() - 1);
                Some(first..last + 1)
            });
        // Where the loop starts and ends in performance seconds: whole bars unless the
        // settings name places inside its first and last bar (#614).
        let loop_seconds = looping.as_ref().map(|r| {
            let at = |occurrence: usize, offset: f64| {
                let bar = &performance.bars[occurrence];
                let offset = Rational::new(
                    (offset.clamp(0.0, bar.length.to_f64()) * 7680.0).round() as i64,
                    7680,
                );
                performance.tempo.seconds(bar.start + offset)
            };
            let start = at(r.start, settings.loop_start);
            let end = settings
                .loop_end
                .map_or(performance.bar_seconds[r.end], |offset| {
                    at(r.end - 1, offset)
                });
            // A loop that would be empty plays to the end of its last bar.
            if end > start + 1e-6 {
                (start, end)
            } else {
                (start, performance.bar_seconds[r.end])
            }
        });
        // The occurrence the music stops at (exclusive), when it stops before the end.
        let stop = until.filter(|_| looping.is_none()).map(|end| {
            (from_occurrence..performance.bars.len())
                .find(|&i| performance.bars[i].bar + 1 >= end)
                .map_or(performance.bars.len(), |last| last + 1)
        });
        let mut from = performance.bar_seconds[from_occurrence];
        if start_offset > 0.0 {
            let occurrence = &performance.bars[from_occurrence];
            let offset = Rational::new(
                (start_offset.clamp(0.0, occurrence.length.to_f64()) * 7680.0).round() as i64,
                7680,
            );
            from = performance.tempo.seconds(occurrence.start + offset);
        }
        // Playing from before the loop plays on to it, and the loop starts when the music gets
        // there; playing from after its end is no loop at all: the music plays to the end
        // of the song (#614).
        let (looping, loop_seconds) = match (looping, loop_seconds) {
            (Some(_), Some((_, end))) if from >= end - 1e-9 => (None, None),
            other => other,
        };
        let (mut count_in, count_in_length) = if settings.count_in > 0 && resumed.is_none() {
            let (clicks, length) = performance.count_in(from_occurrence, settings.count_in);
            let clicks: Vec<Click> = clicks
                .into_iter()
                .map(|c| Click {
                    start: c.start / speed,
                    accent: c.accent,
                })
                .collect();
            (clicks, length / speed)
        } else {
            (Vec::new(), 0.0)
        };
        let count_in_beats = count_in.len() as u32;
        let count_in_beat = count_in
            .get(1)
            .map_or(count_in_length, |second| second.start);
        if settings.silent_count_in {
            count_in.clear();
        }
        let metronome = if settings.metronome {
            let end = looping
                .as_ref()
                .map_or(stop.unwrap_or(performance.bars.len()), |r| r.end);
            // A loop's whole section, for the copy of it that follows a start inside it.
            let first = looping
                .as_ref()
                .map_or(from_occurrence, |r| r.start.min(from_occurrence));
            performance.metronome(first..end)
        } else {
            Vec::new()
        };
        let instruments = performance
            .parts
            .iter()
            .map(|p| resolve(score, p.track, settings, available))
            .collect();
        let occurrences = from_occurrence
            ..looping
                .as_ref()
                .map_or(stop.unwrap_or(performance.bars.len()), |range| range.end);
        let stop = stop.map(|o| performance.bar_seconds[o]);
        let origin = resumed.unwrap_or(0.0);
        let loop_occurrences = looping.clone();
        let timeline = Timeline {
            signatures: performance
                .bars
                .iter()
                .map(|o| score.master_bars[o.bar].time_signature)
                .collect(),
            occurrences,
            loop_occurrences,
            origin,
            count_in_beats,
            count_in_beat,
            bar_beats: performance.beats_of(from_occurrence),
            training: settings
                .trainer
                .filter(|_| looping.is_some())
                .map(|trainer| Training {
                    trainer,
                    step: trainer.at.unwrap_or(0).min(trainer.steps() - 1),
                    passes: 0,
                }),
            seamless: false,
            looping: loop_seconds,
            end: origin
                + count_in_length
                + (stop.unwrap_or(performance.seconds()) - from) / speed
                + TAIL,
            stop,
            from,
            count_in: count_in_length,
            speed,
            performance,
        };
        let clicks = timeline.clicks(&count_in, &metronome);
        Ok(Plan {
            timeline,
            instruments,
            clicks,
        })
    }

    /// The volume and pan curves that go with [`Plan::sequences`].
    pub(crate) fn automation(&self, sample_rate: f64) -> Automation {
        self.timeline.automation(sample_rate)
    }

    /// One sequence per track, then the clicks.
    pub(crate) fn sequences(
        &self,
        score: &Score,
        sample_rate: f64,
        latencies: &[usize],
    ) -> Vec<Sequence> {
        let t = &self.timeline;
        let mut sequences: Vec<Sequence> = t
            .performance
            .parts
            .iter()
            .zip(&self.instruments)
            .enumerate()
            .map(|(i, (p, sound))| {
                // How the track's player varies what is written (#606); the guitar engine
                // has its own.
                let humanizer = score.tracks.get(p.track).and_then(playback::Humanizer::new);
                match sound {
                    Sound::Guitar(..) => {
                        let lead = latencies.get(i).copied().unwrap_or(0);
                        t.guitar_sequence(score, p.track, &p.notes, &p.curves, sample_rate, lead)
                    }
                    // General MIDI keys: the SoundFont and plugins know no chokes.
                    Sound::SoundFont { .. } | Sound::Plugin { .. } => {
                        let channel = if p.drums { DRUM_CHANNEL } else { 0 };
                        if p.drums {
                            let notes: Vec<playback::PlayedNote> = p
                                .notes
                                .iter()
                                .filter(|n| !n.articulation.is_some_and(playback::drums::is_choke))
                                .copied()
                                .collect();
                            let vary = humanizer.map(|h| h.variations(&notes));
                            t.sequence(
                                &notes,
                                Curves::NONE,
                                channel,
                                false,
                                vary.as_deref(),
                                sample_rate,
                            )
                        } else {
                            // The SoundFont and instrument plugins get the bends, fades and swells as
                            // pitch-bend and expression events (a plugin applies them if it takes
                            // MIDI, or maps them as VST3 parameters).
                            // A knock on the guitar's top is the SoundFont's drum kit; a plugin
                            // has no sound for it.
                            let (velocity_power, knocks): (_, &[_]) = match sound {
                                Sound::Plugin { .. } => (PLUGIN_VELOCITY_POWER, &[]),
                                _ => (SOUNDFONT_VELOCITY_POWER, &p.knocks),
                            };
                            let curves = Curves {
                                curves: &p.curves,
                                velocity_power,
                                knocks,
                                pedal: &p.pedal,
                            };
                            let vary = humanizer.map(|h| h.variations(&p.notes));
                            t.sequence(
                                &p.notes,
                                curves,
                                channel,
                                false,
                                vary.as_deref(),
                                sample_rate,
                            )
                        }
                    }
                    // Kit keys: the articulations, chokes included.
                    Sound::Kit => {
                        let notes: Vec<playback::PlayedNote> = p
                            .notes
                            .iter()
                            .map(|n| playback::PlayedNote {
                                key: n.articulation.unwrap_or(n.key),
                                ..*n
                            })
                            .collect();
                        let vary = humanizer.map(|h| h.variations(&p.notes));
                        t.sequence(
                            &notes,
                            Curves::NONE,
                            DRUM_CHANNEL,
                            false,
                            vary.as_deref(),
                            sample_rate,
                        )
                    }
                }
            })
            .collect();
        sequences.push(t.sequence(
            &self.clicks,
            Curves::NONE,
            DRUM_CHANNEL,
            true,
            None,
            sample_rate,
        ));
        sequences
    }
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! From TuxGuitar's song to the [`model`] types.

use model::{
    Bar, ChannelMix, GpSound, IdGen, ImportIssue, ImportReport, Instrument, InstrumentKind,
    KeySignature, MasterBar, Meta, Notation, Score, Section, Staff, TempoChange, TripletFeel,
    apply_lyrics_text, db_from_gp_fader,
};
use timing::{Rational, TimeSignature};

use crate::Import;
use crate::beats::BeatConverter;
use crate::song::{Clef, Feel, Header, PERCUSSION_BANK, Song, Tempo, Track};

/// What the converters share: IDs, and what couldn't be taken over.
#[derive(Default)]
pub(crate) struct Converter {
    pub(crate) ids: IdGen,
    pub(crate) report: ImportReport,
}

pub(crate) fn convert(song: Song) -> Import {
    let mut converter = Converter::default();
    let score = converter.score(&song);
    Import {
        score,
        report: converter.report,
    }
}

fn key_signature(key: i32) -> KeySignature {
    let accidentals = match key {
        0..=7 => key,
        8..=14 => 7 - key,
        _ => 0,
    };
    KeySignature {
        accidentals: accidentals as i8,
        minor: false,
    }
}

fn meta(song: &Song) -> Meta {
    let join = |parts: [&str; 2], between: &str| {
        let parts: Vec<&str> = parts.into_iter().filter(|p| !p.trim().is_empty()).collect();
        parts.join(between)
    };
    Meta {
        title: song.name.clone(),
        subtitle: String::new(),
        artist: song.artist.clone(),
        album: song.album.clone(),
        // One author of both.
        words: song.author.clone(),
        music: song.author.clone(),
        copyright: song.copyright.clone(),
        tabber: join([&song.writer, &song.transcriber], ", "),
        instructions: String::new(),
        notices: join([&song.comments, &song.date], "\n"),
    }
}

impl Converter {
    fn score(&mut self, song: &Song) -> Score {
        let mut score = Score {
            stylesheet: Default::default(),
            mixer: Default::default(),
            automation: Vec::new(),
            meta: meta(song),
            master_bars: Vec::with_capacity(song.headers.len()),
            sections: Vec::new(),
            tempo_changes: Vec::new(),
            tracks: Vec::new(),
        };
        let mut tempo = None;
        for (index, header) in song.headers.iter().enumerate() {
            let key = self.key(song, index);
            score.master_bars.push(self.master_bar(header, key));
            if tempo != Some(header.tempo) {
                tempo = Some(header.tempo);
                score.tempo_changes.push(self.tempo(index, header.tempo));
            }
            if let Some(name) = &header.marker {
                score.sections.push(Section {
                    id: self.ids.next_id(),
                    first_bar: index,
                    letter: String::new(),
                    name: name.clone(),
                    groove: None,
                });
            }
        }
        for track in &song.tracks {
            let converted = self.track(song, track, &score.master_bars);
            if track.mute || track.solo {
                let sound = &converted.instrument.gp_sound;
                let mix = ChannelMix {
                    volume_db: sound.mixer_volume.map_or(0.0, db_from_gp_fader),
                    pan: sound.mixer_pan.unwrap_or(0.0),
                    mute: track.mute,
                    solo: track.solo,
                };
                score.mixer.channels.push((Some(converted.id), mix));
            }
            score.tracks.push(converted);
        }
        score
    }

    /// Every track has its own key signatures in TuxGuitar; ours has one for all, the first
    /// track's that isn't percussion.
    fn key(&mut self, song: &Song, bar: usize) -> i32 {
        let mut keys = song
            .tracks
            .iter()
            .filter(|track| !is_percussion(song, track))
            .filter_map(|track| track.measures.get(bar))
            .map(|measure| measure.key);
        let key = keys.next().unwrap_or(0);
        if keys.any(|other| other != key) {
            self.report.add(ImportIssue::TrackKeys);
        }
        key
    }

    fn master_bar(&mut self, header: &Header, key: i32) -> MasterBar {
        let denominator = match header.denominator {
            value @ (1 | 2 | 4 | 8 | 16 | 32 | 64) => value as u8,
            _ => {
                self.report.add(ImportIssue::Rhythm);
                4
            }
        };
        MasterBar {
            id: self.ids.next_id(),
            time_signature: TimeSignature {
                numerator: header.numerator.clamp(1, 99) as u8,
                denominator,
            },
            key_signature: key_signature(key),
            repeat_start: header.repeat_open,
            repeat_end: u32::try_from(header.repeat_close)
                .ok()
                .filter(|&repeats| repeats > 0)
                .map(|repeats| repeats + 1),
            alternate_endings: header.endings,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel: match header.feel {
                Feel::None => TripletFeel::None,
                Feel::Eighth => TripletFeel::Triplet8th,
                Feel::Sixteenth => TripletFeel::Triplet16th,
            },
            double_bar: false,
            free_time: false,
            fermatas: Vec::new(),
            pickup: false,
        }
    }

    fn tempo(&mut self, bar: usize, tempo: Tempo) -> TempoChange {
        let base = if tempo.base > 0 { tempo.base } else { 4 };
        let mut beat_unit = Rational::new(1, i64::from(base));
        if tempo.dotted {
            beat_unit = beat_unit * Rational::new(3, 2);
        }
        let beats = f64::from(tempo.value.max(1));
        let dotted = if tempo.dotted { 1.5 } else { 1.0 };
        TempoChange {
            id: self.ids.next_id(),
            bar,
            offset: Rational::ZERO,
            quarters_per_minute: beats * 4.0 / f64::from(base) * dotted,
            beats_per_minute: beats,
            beat_unit,
            ramp_to_next: false,
            text: String::new(),
        }
    }

    fn track(&mut self, song: &Song, track: &Track, bars: &[MasterBar]) -> model::Track {
        let channel = song.channels.iter().find(|c| c.id == track.channel);
        if channel.is_some_and(|c| c.effects) {
            self.report.add(ImportIssue::TrackEffects);
        }
        let drums = is_percussion(song, track);
        // Notes sound `offset` semitones higher. Up is a capo; down can only be a tuning.
        let lower = if drums { 0 } else { track.offset.min(0) };
        let tuning: Vec<u8> = track
            .strings
            .iter()
            .rev()
            .map(|pitch| pitch.saturating_add(lower).clamp(0, 127) as u8)
            .collect();
        let kind = if drums {
            InstrumentKind::Drums
        } else if tuning.is_empty() {
            InstrumentKind::Pitched
        } else {
            InstrumentKind::Fretted
        };
        let mut beats = BeatConverter::new(self, track, drums);
        let mut start = Rational::ZERO;
        let mut converted = Vec::with_capacity(bars.len());
        for (index, bar) in bars.iter().enumerate() {
            let measure = track.measures.get(index);
            converted.push(Bar {
                simile: None,
                clef_octave: None,
                clef: match measure.map(|m| m.clef) {
                    _ if drums => model::Clef::Neutral,
                    Some(Clef::Bass) => model::Clef::Bass,
                    Some(Clef::Tenor) => model::Clef::Tenor,
                    Some(Clef::Alto) => model::Clef::Alto,
                    _ => model::Clef::Treble,
                },
                voices: measure.map_or_else(Vec::new, |m| beats.voices(m, start)),
            });
            start += bar.time_signature.bar_length();
        }
        let chords = beats.chords;
        let mut staff = Staff {
            id: self.ids.next_id(),
            tuning: if drums { Vec::new() } else { tuning },
            capo_fret: if drums {
                0
            } else {
                track.offset.clamp(0, 24) as u8
            },
            bars: converted,
            regions: Vec::new(),
            chords,
        };
        if let Some((from, text)) = &track.lyrics {
            let bar = usize::try_from(*from).map_or(0, |from| from.saturating_sub(1));
            apply_lyrics_text(&mut staff, 0, bar, text);
        }
        model::Track {
            drum_lanes: None,
            humanize: Default::default(),
            notation: Notation {
                slash: false,
                standard: true,
                tab: !drums,
            },
            id: self.ids.next_id(),
            name: track.name.clone(),
            short_name: String::new(),
            color: track.color,
            instrument: Instrument {
                kind,
                gp_type: if drums {
                    "drumKit".to_string()
                } else {
                    String::new()
                },
                midi_program: channel.map_or(25, |c| c.program.clamp(0, 127) as u8),
                midi_bank: 0,
                drum_pieces: if drums {
                    model::drums::import_kit()
                } else {
                    Vec::new()
                },
                pickup: None,
                gp_sound: GpSound {
                    mixer_volume: channel.map(|c| c.volume.clamp(0, 127) as f32 / 127.0),
                    mixer_pan: channel.map(|c| (c.balance.clamp(1, 127) - 64) as f32 / 63.0),
                    ..GpSound::default()
                },
            },
            staves: vec![staff],
        }
    }
}

fn is_percussion(song: &Song, track: &Track) -> bool {
    let channel = song.channels.iter().find(|c| c.id == track.channel);
    channel.is_some_and(|c| c.bank == PERCUSSION_BANK)
}

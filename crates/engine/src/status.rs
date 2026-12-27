// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the status bar's overview shows (issue #723): where the cursor is, or what is
//! selected. It is asked for after every cursor move, so it reads only what it shows (the
//! inspector's answer carries the whole song's settings too).

use std::collections::BTreeSet;

use layout::notation::spell;
use model::{Beat, Grace, InstrumentKind, KeySignature, Note, NotePitch, Score, Staff, Track};
use serde::Serialize;
use timing::Rational;
use ts_rs::TS;

use crate::api::{DurationJson, Target, duration_json, parse};
use crate::edit::{self, CursorRef, Selection};
use crate::{Engine, Error, to_json};

/// What the status bar shows for the cursor or the selection.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StatusInfo {
    /// The cursor's track; null if its staff is gone.
    pub track: Option<StatusTrack>,
    /// The master bar of the cursor (0-based).
    pub bar: usize,
    /// How many master bars the song has.
    pub bars: usize,
    /// Set without a selection.
    pub cursor: Option<StatusCursor>,
    pub selection: Option<StatusSelection>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StatusTrack {
    pub index: usize,
    /// Empty if the track has no name.
    pub name: String,
    #[ts(type = "\"fretted\" | \"drums\" | \"pitched\"")]
    pub kind: &'static str,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StatusCursor {
    /// 0 to 3.
    pub voice: u8,
    /// The beat in its voice and bar, counted from 1; null at the end slot. Grace beats don't
    /// count: the beat one belongs to, which is `beats + 1` before the bar line.
    pub beat: Option<usize>,
    /// How many beats the voice has in this bar.
    pub beats: usize,
    /// When a grace beat plays; null for others.
    #[ts(type = "\"before\" | \"on\" | null")]
    pub grace: Option<&'static str>,
    /// The beat's note value; at the end slot, the one the next typed beat gets.
    pub duration: DurationJson,
    pub rest: bool,
    /// Fretted tracks: the cursor's string, 1 being the highest.
    pub string: Option<u8>,
    /// The note under the cursor.
    pub note: Option<StatusNote>,
    /// How much of the bar the voice fills, as `[count, unit]` of a whole note.
    pub filled: [u32; 2],
    /// The bar's time signature on this staff.
    pub signature: [u8; 2],
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StatusNote {
    pub fret: Option<u8>,
    /// The sounding pitch, such as `F#4`; null for drums and dead notes.
    pub pitch: Option<String>,
    /// The drum piece's name.
    pub piece: Option<String>,
    pub dead: bool,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StatusSelection {
    /// The first and last master bar it touches (0-based).
    pub first_bar: usize,
    pub last_bar: usize,
    pub beats: usize,
    pub notes: usize,
    pub tracks: usize,
    /// The lowest and highest sounding pitch; null without a pitched note.
    pub lowest: Option<String>,
    pub highest: Option<String>,
    /// How long the selected music lasts, each bar once.
    pub seconds: f64,
}

impl Engine {
    /// What the status bar shows for a target (`{"cursor": …}` or `{"selection": …}`).
    pub fn status(&self, request: &str) -> Result<String, Error> {
        let target: Target = parse(request)?;
        let (cursor, selection) = target.resolve()?;
        let score = self.document.score();
        let bar = edit::master_index(score, cursor.bar).unwrap_or(0);
        let info = StatusInfo {
            track: track_of(score, &cursor).map(|(index, track, _)| StatusTrack {
                index,
                name: track.name.clone(),
                kind: match track.instrument.kind {
                    InstrumentKind::Fretted => "fretted",
                    InstrumentKind::Drums => "drums",
                    InstrumentKind::Pitched => "pitched",
                },
            }),
            bar,
            bars: score.master_bars.len(),
            cursor: match selection {
                Some(_) => None,
                None => self.status_cursor(&cursor, bar),
            },
            selection: selection
                .as_ref()
                .and_then(|s| status_selection(score, &cursor, s)),
        };
        Ok(to_json(&info))
    }

    fn status_cursor(&self, cursor: &CursorRef, bar: usize) -> Option<StatusCursor> {
        let score = self.document.score();
        let (_, track, staff) = track_of(score, cursor)?;
        let entry = score
            .staff_timeline(staff)
            .into_iter()
            .find(|b| b.id == cursor.bar)?;
        let beats: &[Beat] = entry
            .bar
            .voices
            .iter()
            .find(|v| v.slot == cursor.voice)
            .map_or(&[], |v| &v.beats);
        let at = cursor
            .beat
            .and_then(|id| beats.iter().position(|b| b.id == id));
        let beat = at.and_then(|k| beats.get(k));
        let filled = beats
            .iter()
            .fold(Rational::ZERO, |sum, b| sum + b.bar_fill());
        let key = score
            .master_bars
            .get(bar)
            .map(|b| b.key_signature)
            .unwrap_or_default();
        let note = beat.and_then(|b| edit::note_at(track, b, cursor.string));
        Some(StatusCursor {
            voice: cursor.voice,
            beat: at.map(|k| counted(&mut beats.iter().take(k)) + 1),
            beats: counted(&mut beats.iter()),
            grace: beat.and_then(|b| b.grace).map(|g| match g {
                Grace::BeforeBeat => "before",
                Grace::OnBeat => "on",
            }),
            duration: duration_json(beat.map_or_else(
                || edit::entry_duration_at(score, &self.entry, cursor),
                |b| b.duration,
            )),
            rest: beat.is_some_and(Beat::is_rest),
            string: match track.instrument.kind {
                InstrumentKind::Fretted => u8::try_from(staff.tuning.len())
                    .ok()
                    .and_then(|strings| strings.checked_sub(cursor.string))
                    .filter(|&s| s > 0),
                _ => None,
            },
            note: note.map(|n| status_note(track, staff, n, key)),
            filled: fraction(filled),
            signature: [
                entry.time_signature.numerator,
                entry.time_signature.denominator,
            ],
        })
    }
}

/// How many of the beats count: all but grace beats.
fn counted(beats: &mut dyn Iterator<Item = &Beat>) -> usize {
    beats.filter(|b| b.grace.is_none()).count()
}

fn track_of<'a>(score: &'a Score, cursor: &CursorRef) -> Option<(usize, &'a Track, &'a Staff)> {
    score.tracks.iter().enumerate().find_map(|(index, track)| {
        let staff = track.staves.iter().find(|s| s.id == cursor.staff)?;
        Some((index, track, staff))
    })
}

fn fraction(value: Rational) -> [u32; 2] {
    [
        u32::try_from(value.num()).unwrap_or(0),
        u32::try_from(value.den()).unwrap_or(1),
    ]
}

/// The pitch a note sounds, as a MIDI number; none for drums and dead notes.
fn sounding(staff: &Staff, note: &Note) -> Option<u8> {
    if note.effects.dead {
        return None;
    }
    let midi = fingering::midi_of(&staff.tuning, staff.capo_fret, note.pitch)?;
    u8::try_from(midi).ok()
}

/// A pitch by name in scientific notation (middle C is C4), spelled as the key has it.
fn pitch_name(midi: u8, key: KeySignature) -> String {
    let spelled = spell(midi, key);
    let step = usize::try_from(spelled.diatonic.rem_euclid(7)).unwrap_or(0);
    let letter = ["C", "D", "E", "F", "G", "A", "B"]
        .get(step)
        .unwrap_or(&"C");
    let sign = match spelled.alter {
        a if a > 0 => "#",
        a if a < 0 => "b",
        _ => "",
    };
    format!("{letter}{sign}{}", spelled.diatonic.div_euclid(7))
}

fn status_note(track: &Track, staff: &Staff, note: &Note, key: KeySignature) -> StatusNote {
    StatusNote {
        fret: match note.pitch {
            NotePitch::Fretted { fret, .. } => Some(fret),
            _ => None,
        },
        pitch: sounding(staff, note).map(|midi| pitch_name(midi, key)),
        piece: match note.pitch {
            NotePitch::Drum { piece } => track
                .instrument
                .drum_pieces
                .get(usize::from(piece))
                .map(|p| p.name.clone()),
            _ => None,
        },
        dead: note.effects.dead,
    }
}

fn status_selection(
    score: &Score,
    cursor: &CursorRef,
    selection: &Selection,
) -> Option<StatusSelection> {
    let resolved = edit::resolve_selection(score, selection)?;
    let range = edit::master_range(score, selection)?;
    let beats = edit::beats_in(score, &resolved).len();
    let notes = edit::target_notes(score, cursor, Some(selection));
    let tracks: BTreeSet<usize> = selection
        .staves
        .iter()
        .filter_map(|&id| {
            score
                .tracks
                .iter()
                .position(|t| t.staves.iter().any(|s| s.id == id))
        })
        .collect();
    // Lowest and highest, each spelled as its own bar's key has it.
    let mut lowest: Option<(u8, KeySignature)> = None;
    let mut highest: Option<(u8, KeySignature)> = None;
    for (at, note) in &notes {
        let staff = score
            .tracks
            .iter()
            .flat_map(|t| &t.staves)
            .find(|s| s.id == at.beat.voice.staff);
        let Some(midi) = staff.and_then(|s| sounding(s, note)) else {
            continue;
        };
        let key = edit::master_index(score, at.beat.voice.bar)
            .and_then(|i| score.master_bars.get(i))
            .map(|b| b.key_signature)
            .unwrap_or_default();
        if lowest.is_none_or(|(l, _)| midi < l) {
            lowest = Some((midi, key));
        }
        if highest.is_none_or(|(h, _)| midi > h) {
            highest = Some((midi, key));
        }
    }
    Some(StatusSelection {
        first_bar: range.start,
        last_bar: range.end.saturating_sub(1),
        beats,
        notes: notes.len(),
        tracks: tracks.len(),
        lowest: lowest.map(|(midi, key)| pitch_name(midi, key)),
        highest: highest.map(|(midi, key)| pitch_name(midi, key)),
        seconds: written_seconds(score, resolved.start, resolved.end),
    })
}

/// The playing time of the written window `start..end` (whole notes), every bar once, at
/// the tempo it has the first time it is played. A bar the song never plays adds nothing.
fn written_seconds(score: &Score, start: Rational, end: Rational) -> f64 {
    let times = playback::BarTimes::of(score);
    let starts = score.master_bar_starts();
    let mut counted = vec![false; score.master_bars.len()];
    let mut seconds = 0.0;
    for occurrence in &times.bars {
        let Some(done) = counted.get_mut(occurrence.bar) else {
            continue;
        };
        if std::mem::replace(done, true) {
            continue;
        }
        let Some(&bar_start) = starts.get(occurrence.bar) else {
            continue;
        };
        let from = (start - bar_start).max(Rational::ZERO);
        let to = (end - bar_start).min(occurrence.length);
        if to > from {
            seconds += times.tempo.seconds(occurrence.start + to)
                - times.tempo.seconds(occurrence.start + from);
        }
    }
    (seconds * 1e3).round() / 1e3
}

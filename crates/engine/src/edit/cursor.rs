// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding things by ID: the bar of a cursor, its voices and beats, and the duration a new
//! beat gets.

use document::{BeatRef, VoiceRef};
use model::{Bar, Beat, Duration, Id, NoteValue, Score, Staff, Track};
use timing::Rational;

use super::{CursorRef, EntryState};

/// A bar of a staff as the cursor addresses it: a master bar or a local bar.
pub(crate) struct Located<'a> {
    pub track: &'a Track,
    pub staff: &'a Staff,
    pub bar: &'a Bar,
    /// Where it starts, in whole notes from the start of the song.
    pub start: Rational,
    /// Index of the master bar, or `None` for a local bar.
    pub master: Option<usize>,
    /// Position in the staff's timeline.
    pub index: usize,
}

impl Located<'_> {
    /// The beats of a voice (none if the voice has no content).
    pub fn beats(&self, voice: u8) -> &[Beat] {
        self.bar
            .voices
            .iter()
            .find(|v| v.slot == voice)
            .map_or(&[][..], |v| &v.beats)
    }

    pub fn fill(&self, voice: u8) -> Rational {
        self.beats(voice).iter().map(Beat::bar_fill).sum()
    }

    pub fn index_of(&self, voice: u8, beat: Id) -> Option<usize> {
        self.beats(voice).iter().position(|b| b.id == beat)
    }

    /// Onset of every beat of a voice, from the start of the bar.
    pub fn onsets(&self, voice: u8) -> Vec<Rational> {
        let mut at = Rational::ZERO;
        self.beats(voice)
            .iter()
            .map(|beat| {
                let onset = at;
                at += beat.bar_fill();
                onset
            })
            .collect()
    }
}

pub(crate) fn staff_of(score: &Score, staff: Id) -> Option<(&Track, &Staff)> {
    score
        .tracks
        .iter()
        .flat_map(|track| track.staves.iter().map(move |s| (track, s)))
        .find(|(_, s)| s.id == staff)
}

pub(crate) fn locate(score: &Score, staff: Id, bar: Id) -> Option<Located<'_>> {
    let (track, staff) = staff_of(score, staff)?;
    let timeline = score.staff_timeline(staff);
    let index = timeline.iter().position(|b| b.id == bar)?;
    let entry = &timeline[index];
    Some(Located {
        track,
        staff,
        bar: entry.bar,
        start: entry.start,
        master: score.master_bar_index(bar),
        index,
    })
}

pub(crate) fn voice_ref(cursor: &CursorRef) -> VoiceRef {
    VoiceRef {
        staff: cursor.staff,
        bar: cursor.bar,
        voice: cursor.voice,
    }
}

pub(crate) fn beat_ref(cursor: &CursorRef, beat: Id) -> BeatRef {
    BeatRef {
        voice: voice_ref(cursor),
        beat,
    }
}

pub(crate) fn quarter() -> Duration {
    Duration {
        value: NoteValue::Quarter,
        dots: 0,
        tuplet: None,
    }
}

/// The duration a beat typed at the cursor gets: the note value chosen for it, else the
/// duration of the voice's last beat in this bar, else of its last beat in the bar before,
/// else a quarter.
pub(crate) fn entry_duration(score: &Score, entry: &EntryState, cursor: &CursorRef) -> Duration {
    if let Some((staff, bar, voice, duration)) = entry.pending
        && (staff, bar, voice) == (cursor.staff, cursor.bar, cursor.voice)
    {
        return duration;
    }
    let Some(here) = locate(score, cursor.staff, cursor.bar) else {
        return quarter();
    };
    let last = |bar: &Bar| {
        bar.voices
            .iter()
            .find(|v| v.slot == cursor.voice)
            .and_then(|v| v.beats.iter().rev().find(|b| b.grace.is_none()))
            .map(|b| b.duration)
    };
    if let Some(duration) = last(here.bar) {
        return duration;
    }
    if here.index > 0 {
        let timeline = score.staff_timeline(here.staff);
        if let Some(duration) = last(timeline[here.index - 1].bar) {
            return duration;
        }
    }
    quarter()
}

/// The note on `string` of the beat before the cursor in the same voice (or, at the start of
/// the bar, the last beat of the bar before), for a tie.
pub(crate) fn previous_note_on_string(
    score: &Score,
    cursor: &CursorRef,
    string: u8,
) -> Option<model::Note> {
    let here = locate(score, cursor.staff, cursor.bar)?;
    let beats = here.beats(cursor.voice);
    let index = match cursor.beat {
        Some(beat) => here.index_of(cursor.voice, beat)?,
        None => beats.len(),
    };
    let previous = match index.checked_sub(1) {
        Some(i) => beats.get(i)?.clone(),
        None => {
            let timeline = score.staff_timeline(here.staff);
            let before = timeline.get(here.index.checked_sub(1)?)?;
            before
                .bar
                .voices
                .iter()
                .find(|v| v.slot == cursor.voice)?
                .beats
                .last()?
                .clone()
        }
    };
    previous
        .notes
        .into_iter()
        .find(|n| matches!(n.pitch, model::NotePitch::Fretted { string: s, .. } if s == string))
}

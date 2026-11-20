// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lyrics: typing a syllable on the beat at the cursor and moving on to the next sung beat
//! (`SetLyric`), and spreading a pasted text over the sung beats that follow (`PasteLyrics`).
//! A beat is sung when it has a struck note ([`model::Beat::is_sung`]); rests, grace beats
//! and tied notes carry no syllable. Both start at the cursor's beat, or at the first sung
//! beat after it, in the cursor's voice, and go on through the following bars.

use document::{BeatRef, Document, Error, Op, VoiceRef};
use model::{Id, MAX_LYRIC_LINES, Score, set_lyric_line, split_lyrics};

use super::{CursorRef, EditCommand, Outcome, Problem};

/// Syllables stop here.
const MAX_SYLLABLE: usize = 64;

/// `SetLyric`'s `b`: where the cursor goes afterwards (0: stays).
pub const NEXT: u8 = 1;
pub const PREVIOUS: u8 = 2;

/// A beat of the cursor's voice, found by walking the bars of its staff.
#[derive(Clone, Copy)]
struct Position {
    bar: Id,
    beat: Id,
    sung: bool,
}

/// All beats of the cursor's voice from the cursor's bar on, and the index of the cursor's
/// own (or of the first beat of its bar when the cursor is on the end slot).
fn beats_from(score: &Score, cursor: &CursorRef) -> (Vec<Position>, usize) {
    let Some((_, staff)) = super::cursor::staff_of(score, cursor.staff) else {
        return (Vec::new(), 0);
    };
    let mut found = Vec::new();
    let mut at = None;
    let mut seen = false;
    for bar in score.staff_timeline(staff) {
        seen |= bar.id == cursor.bar;
        if !seen {
            continue;
        }
        let beats = bar
            .bar
            .voices
            .iter()
            .find(|v| v.slot == cursor.voice)
            .map_or(&[][..], |v| &v.beats);
        for beat in beats {
            if bar.id == cursor.bar && Some(beat.id) == cursor.beat {
                at = Some(found.len());
            }
            found.push(Position {
                bar: bar.id,
                beat: beat.id,
                sung: beat.is_sung(),
            });
        }
    }
    // The end slot: after all the beats of the cursor's bar.
    let at = at.unwrap_or_else(|| {
        found
            .iter()
            .position(|p| p.bar != cursor.bar)
            .unwrap_or(found.len())
    });
    (found, at)
}

fn beat_ref(cursor: &CursorRef, position: &Position) -> BeatRef {
    BeatRef {
        voice: VoiceRef {
            staff: cursor.staff,
            bar: position.bar,
            voice: cursor.voice,
        },
        beat: position.beat,
    }
}

fn cursor_at(cursor: &CursorRef, position: &Position) -> CursorRef {
    CursorRef {
        bar: position.bar,
        beat: Some(position.beat),
        ..*cursor
    }
}

fn syllable_of(command: &EditCommand) -> String {
    command
        .text
        .as_deref()
        .unwrap_or("")
        .replace(['\n', '\r', '\t'], " ")
        .trim()
        .chars()
        .take(MAX_SYLLABLE)
        .collect()
}

/// Writes `syllable` to lyric line `line` of a beat, if it isn't there already.
fn put(
    doc: &mut Document,
    cursor: &CursorRef,
    position: &Position,
    line: usize,
    syllable: &str,
) -> Result<(), Error> {
    let target = beat_ref(cursor, position);
    let Some(beat) = super::entry::find_beat(doc.score(), target) else {
        return Ok(());
    };
    let mut properties = beat.properties();
    set_lyric_line(&mut properties.lyrics, line, syllable);
    if properties != beat.properties() {
        doc.apply(Op::SetBeatProperties {
            beat: target,
            properties,
        })?;
    }
    Ok(())
}

fn line_of(command: &EditCommand) -> usize {
    usize::from(command.a).min(MAX_LYRIC_LINES - 1)
}

/// Sets the syllable (the command's text; without text nothing is written) of lyric line
/// `a` on the cursor's beat, then moves the cursor as `b` says.
pub(super) fn set_lyric(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = &command.cursor;
    let (beats, at) = beats_from(doc.score(), cursor);
    let Some(here) = (at..beats.len()).find(|&k| beats[k].sung) else {
        // A move backwards from the end of the song still has somewhere to go.
        if command.b == PREVIOUS
            && let Some(k) = (0..at).rev().find(|&k| beats[k].sung)
        {
            return Ok(Outcome::at(cursor_at(cursor, &beats[k])));
        }
        return Ok(Outcome::stopped(Problem::NotSung, "", *cursor));
    };
    if command.text.is_some() {
        put(
            doc,
            cursor,
            &beats[here],
            line_of(command),
            &syllable_of(command),
        )?;
    }
    let target = match command.b {
        NEXT => (here + 1..beats.len()).find(|&k| beats[k].sung),
        PREVIOUS => (0..here).rev().find(|&k| beats[k].sung),
        _ => None,
    };
    Ok(Outcome::at(cursor_at(
        cursor,
        &beats[target.unwrap_or(here)],
    )))
}

/// Spreads the command's text over the sung beats from the cursor on, on lyric line `a`
/// (the rules of the import: spaces and line breaks cut syllables, a dash ends one and stays
/// on it, `+` is a space inside one). The cursor ends on the last beat that got a syllable.
pub(super) fn paste_lyrics(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = &command.cursor;
    let chunks = split_lyrics(command.text.as_deref().unwrap_or(""));
    if chunks.is_empty() {
        return Ok(Outcome::stopped(Problem::NoLyrics, "", *cursor));
    }
    let (beats, at) = beats_from(doc.score(), cursor);
    let sung: Vec<&Position> = beats[at.min(beats.len())..]
        .iter()
        .filter(|p| p.sung)
        .collect();
    if sung.is_empty() {
        return Ok(Outcome::stopped(Problem::NotSung, "", *cursor));
    }
    let line = line_of(command);
    let mut last = sung[0];
    for (position, chunk) in sung.iter().zip(&chunks) {
        put(doc, cursor, position, line, chunk)?;
        last = position;
    }
    let mut outcome = Outcome::at(cursor_at(cursor, last));
    if chunks.len() > sung.len() {
        // The rest didn't fit before the end of the song.
        outcome
            .problems
            .push((Problem::LyricsCut, (chunks.len() - sung.len()).to_string()));
    }
    Ok(outcome)
}

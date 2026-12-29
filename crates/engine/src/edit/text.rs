// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Free text on beats (`SetText`): typed on the score, one beat after the other. Every beat
//! can carry a text, rests too; only grace beats are passed over.

use document::{BeatRef, Document, Error, Op, VoiceRef};
use model::{Beat, Id, Score, one_line};

use super::lyrics::{NEXT, PREVIOUS};
use super::{CursorRef, EditCommand, Outcome, Problem};

/// Texts stop here.
pub(crate) const MAX_TEXT: usize = 200;

/// What a beat's text becomes when `text` is typed.
pub(crate) fn typed(text: &str) -> String {
    let text: String = one_line(text).chars().take(MAX_TEXT).collect();
    text.trim_end().to_string()
}

/// The beats of the cursor's voice in the whole song, grace beats left out: bar and beat.
fn beats_of_voice(score: &Score, cursor: &CursorRef) -> Vec<(Id, Id)> {
    let Some((_, staff)) = super::cursor::staff_of(score, cursor.staff) else {
        return Vec::new();
    };
    score
        .staff_timeline(staff)
        .iter()
        .flat_map(|bar| {
            bar.bar
                .voices
                .iter()
                .filter(|v| v.slot == cursor.voice)
                .flat_map(|v| &v.beats)
                .filter(|beat| beat.grace.is_none())
                .map(|beat| (bar.id, beat.id))
        })
        .collect()
}

/// The first beat of a bar as the Bar tab means it: of voice `voice` if it has beats in
/// `bar`, else of the first voice that has some. With the slot of the voice.
pub(crate) fn first_beat(bar: &model::Bar, voice: u8) -> Option<(u8, &Beat)> {
    let first = |v: &'_ model::Voice| v.beats.iter().position(|b| b.grace.is_none());
    bar.voices
        .iter()
        .filter(|v| v.slot == voice)
        .chain(&bar.voices)
        .find_map(|v| Some((v.slot, &v.beats[first(v)?])))
}

/// Writes the command's text (without one, nothing) on the cursor's beat, then moves the
/// cursor as `b` says: 0 stays, 1 to the next beat of the voice, 2 to the one before.
pub(super) fn set_text(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = &command.cursor;
    let beats = beats_of_voice(doc.score(), cursor);
    let here = beats.iter().position(|&(_, b)| Some(b) == cursor.beat);
    let Some(here) = here else {
        // A move from the end of a bar without a beat under the cursor goes to the bar's last.
        let last = beats.iter().rposition(|&(bar, _)| bar == cursor.bar);
        return Ok(match last {
            Some(k) if command.b == PREVIOUS => Outcome::at(at(cursor, beats[k])),
            _ => Outcome::stopped(Problem::NoBeat, "", *cursor),
        });
    };
    if let Some(text) = &command.text {
        let target = BeatRef {
            voice: VoiceRef {
                staff: cursor.staff,
                bar: beats[here].0,
                voice: cursor.voice,
            },
            beat: beats[here].1,
        };
        let text = typed(text);
        if let Some(beat) = super::entry::find_beat(doc.score(), target).filter(|b| b.text != text)
        {
            let mut properties = beat.properties();
            properties.text = text;
            doc.apply(Op::SetBeatProperties {
                beat: target,
                properties,
            })?;
        }
    }
    let to = match command.b {
        NEXT => here + 1,
        PREVIOUS => here.saturating_sub(1),
        _ => here,
    };
    Ok(Outcome::at(at(
        cursor,
        *beats.get(to).unwrap_or(&beats[here]),
    )))
}

fn at(cursor: &CursorRef, (bar, beat): (Id, Id)) -> CursorRef {
    CursorRef {
        bar,
        beat: Some(beat),
        ..*cursor
    }
}

// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What happens to the beats of the first bar when it becomes a pickup bar, or a whole bar again
//! (#399). A pickup is as long as its beats, so the rests that only fill the bar up have to go.

use document::{BeatRef, Op, VoiceRef};
use model::{Beat, BeatMarks, Duration, Score, Voice};
use timing::Rational;

use crate::drums::fill::{pulse_of, rests_between};
use crate::edit::new_beat;

/// A rest that nobody would miss: it carries nothing.
fn plain_rest(beat: &Beat) -> bool {
    beat.is_rest()
        && beat.grace.is_none()
        && beat.chord.is_none()
        && beat.text.is_empty()
        && beat.lyrics.iter().all(String::is_empty)
        && beat.marks == BeatMarks::default()
}

/// Where the voice's first and last beat that is more than a rest start and end.
fn content(voice: &Voice) -> Option<(Rational, Rational)> {
    let mut at = Rational::ZERO;
    let mut found = None;
    for beat in &voice.beats {
        let end = at + beat.bar_fill();
        if !plain_rest(beat) {
            found = Some((found.map_or(at, |(from, _)| from), end));
        }
        at = end;
    }
    found
}

/// The voices of the song's first bar, in every staff.
fn first_bar(score: &Score) -> impl Iterator<Item = (VoiceRef, &Voice)> {
    let bar = score.master_bars.first().map(|b| b.id);
    let staves = score.tracks.iter().flat_map(|t| &t.staves);
    staves
        .filter_map(move |s| Some((s.id, bar?, s.bars.first()?)))
        .flat_map(|(staff, bar, content)| {
            content.voices.iter().map(move |v| {
                let voice = v.slot;
                (VoiceRef { staff, bar, voice }, v)
            })
        })
}

fn rests(durations: Vec<Duration>) -> Vec<Beat> {
    let rests = durations.into_iter().map(|d| new_beat(d, Vec::new()));
    rests.collect()
}

/// Takes away the rests before the first note and after the last one, as far as every voice has
/// them. A bar that isn't full already was written as a pickup, so its rests stay. With it, how
/// far that moves the notes.
pub(super) fn without_filler(score: &Score) -> (Vec<Op>, Rational) {
    let stays = (Vec::new(), Rational::ZERO);
    let Some(full) = score.master_bars.first() else {
        return stays;
    };
    let full = full.time_signature.bar_length();
    let voices: Vec<_> = first_bar(score)
        .filter_map(|(voice, v)| Some((voice, v, content(v)?)))
        .collect();
    let from = voices.iter().map(|(_, _, (from, _))| *from).min();
    let to = voices.iter().map(|(_, _, (_, to))| *to).max();
    let (Some(from), Some(to)) = (from, to) else {
        return stays;
    };
    if voices.iter().all(|(_, v, _)| v.length() < full) {
        return stays;
    }
    let mut ops = Vec::new();
    for (voice, v, _) in voices {
        let mut at = Rational::ZERO;
        for (k, beat) in v.beats.iter().enumerate() {
            let end = at + beat.bar_fill();
            let kept = (at.max(from), end.min(to));
            if plain_rest(beat) && kept != (at, end) {
                let length = kept.1 - kept.0;
                let shorter = Duration::decompose(length, beat.duration.tuplet);
                if let Some(shorter) = shorter {
                    ops.push(Op::InsertBeats {
                        voice,
                        before: v.beats.get(k + 1).map(|b| b.id),
                        beats: rests(shorter),
                    });
                }
                ops.push(Op::DeleteBeat {
                    beat: BeatRef {
                        voice,
                        beat: beat.id,
                    },
                });
            }
            at = end;
        }
    }
    let by = Rational::ZERO - from;
    ops.extend(tempo_moved(score, by));
    (ops, by)
}

/// The tempo changes inside the first bar, moved by `by` like the notes; one at the bar's start
/// stays there.
fn tempo_moved(score: &Score, by: Rational) -> impl Iterator<Item = Op> {
    let changes = score.tempo_changes.iter();
    changes
        .filter(|c| c.bar == 0 && !c.offset.is_zero())
        .zip(score.master_bars.first().into_iter().cycle())
        .map(move |(change, bar)| Op::SetTempoChange {
            change: change.id,
            bar: bar.id,
            offset: (change.offset + by).max(Rational::ZERO),
            tempo: change.tempo(),
        })
}

/// Puts rests in front of the pickup, so that its notes stay before the next bar line. With it,
/// how far that moves the notes.
pub(super) fn filled_up(score: &Score) -> (Vec<Op>, Rational) {
    let stays = (Vec::new(), Rational::ZERO);
    let Some(master) = score.master_bars.first() else {
        return stays;
    };
    let time = master.time_signature;
    let gap = score.pickup_gap(0);
    let filler = rests_between(Rational::ZERO, gap, pulse_of(&time))
        .or_else(|| Duration::decompose(gap, None));
    let Some(filler) = filler.filter(|_| !gap.is_zero()) else {
        return stays;
    };
    let ops = first_bar(score)
        // A voice that rests for the whole bar does so already.
        .filter(|(_, v)| v.length() < time.bar_length())
        .map(|(voice, v)| Op::InsertBeats {
            voice,
            before: v.beats.first().map(|b| b.id),
            beats: rests(filler.clone()),
        });
    (ops.chain(tempo_moved(score, gap)).collect(), gap)
}

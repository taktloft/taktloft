// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pasting by merging: the clip's notes are added to the notes the target has, voice by voice.

use document::{Document, Error, Op, VoiceRef};
use model::{Beat, Duration, Id, InstrumentKind, Note, NotePitch};
use timing::Rational;

use crate::edit::EditCommand;
use crate::edit::cursor::staff_of;

use super::write::{Placed, place, plain, rests, same_place, target_voice};
use super::{Clip, NONE_ID};

/// Drum pieces that a merge removes from the target between two onsets of the bar.
#[derive(Clone, Copy)]
struct Clear<'a> {
    pieces: &'a [u16],
    from: Rational,
    to: Rational,
}

impl Clear<'_> {
    fn removes(&self, note: &Note, at: Rational) -> bool {
        at >= self.from
            && at < self.to
            && matches!(note.pitch, NotePitch::Drum { piece } if self.pieces.contains(&piece))
    }
}

/// Merges two voices of one bar: the union of their onsets cuts the bar into segments, and
/// each segment gets the notes of both. `None` if a segment can't be written as durations.
fn merge_voice(
    target: Vec<Placed>,
    graces: Vec<(Rational, Beat)>,
    clip: Vec<Placed>,
    ties: bool,
    clear: Option<Clear>,
) -> Option<Vec<Beat>> {
    let mut cuts: Vec<Rational> = Vec::new();
    for p in target.iter().chain(&clip) {
        cuts.push(p.on);
        cuts.push(p.end);
    }
    cuts.sort();
    cuts.dedup();
    let mut out: Vec<Beat> = Vec::new();
    for window in cuts.windows(2) {
        let (s, e) = (window[0], window[1]);
        let t = target.iter().find(|p| p.on == s);
        let c = clip.iter().find(|p| p.on == s);
        let sounding = |list: &'_ [Placed]| -> Vec<Note> {
            if !ties {
                return Vec::new();
            }
            list.iter()
                .filter(|p| p.on < s && p.end > s)
                .flat_map(|p| p.beat.notes.iter())
                .map(|n| Note {
                    id: NONE_ID,
                    pitch: n.pitch,
                    tied: true,
                    effects: Default::default(),
                })
                .collect()
        };
        let mut notes: Vec<Note> = Vec::new();
        let add = |note: &Note, notes: &mut Vec<Note>| {
            if !notes.iter().any(|n| same_place(n.pitch, note.pitch)) {
                notes.push(note.clone());
            }
        };
        if let Some(t) = t {
            t.beat
                .notes
                .iter()
                .filter(|n| !clear.is_some_and(|c| c.removes(n, s)))
                .for_each(|n| add(n, &mut notes));
        }
        if let Some(c) = c {
            c.beat.notes.iter().for_each(|n| add(n, &mut notes));
        }
        for n in sounding(&target).iter().chain(&sounding(&clip)) {
            add(n, &mut notes);
        }
        let mut properties = match (t, c) {
            (Some(p), _) | (None, Some(p)) => p.beat.properties(),
            (None, None) => target
                .iter()
                .chain(&clip)
                .find(|p| p.on < s && p.end > s)
                .map_or_else(|| plain().properties(), |p| p.beat.properties()),
        };
        match (t, c) {
            // The syllables of both beats stay: the target's, and the clip's on lines the
            // target has none on.
            (Some(_), Some(c)) => {
                for (line, syllable) in c.beat.lyrics.iter().enumerate() {
                    if model::lyric_line(&properties.lyrics, line).is_empty() {
                        model::set_lyric_line(&mut properties.lyrics, line, syllable);
                    }
                }
                // So does the clip's text where the target has none.
                if properties.text.is_empty() {
                    properties.text.clone_from(&c.beat.text);
                }
            }
            // The rest of a beat that goes on under the other one is not sung again.
            (None, None) => {
                properties.lyrics.clear();
                properties.text.clear();
            }
            _ => {}
        }
        let parts = Duration::decompose(e - s, properties.duration.tuplet)?;
        // Graces of the target stay in front of their beat.
        for (on, grace) in &graces {
            if *on == s && (t.is_some() || c.is_some() || out.is_empty()) {
                out.push(grace.clone());
            }
        }
        for (i, duration) in parts.into_iter().enumerate() {
            let mut properties = properties.clone();
            properties.duration = duration;
            if i > 0 {
                properties.grace = None;
                properties.lyrics.clear();
                properties.text.clear();
            }
            let part_notes = if i == 0 {
                notes.clone()
            } else if ties {
                notes
                    .iter()
                    .map(|n| Note {
                        tied: true,
                        ..n.clone()
                    })
                    .collect()
            } else {
                Vec::new()
            };
            out.push(Beat {
                notes: part_notes,
                ..Beat::rest(NONE_ID, properties)
            });
        }
    }
    // Those behind the last beat are before the bar line.
    let end = cuts.last().copied().unwrap_or(Rational::ZERO);
    let behind = graces.iter().filter(|(on, _)| *on >= end);
    out.extend(behind.map(|(_, grace)| grace.clone()));
    Some(out)
}

pub(super) fn merge(
    doc: &mut Document,
    source: &Clip,
    pairs: &[(usize, Id)],
    t0: Rational,
    command: &EditCommand,
    layered: &mut bool,
    clear: Option<&[u16]>,
) -> Result<(Rational, Rational), Error> {
    let cursor = command.cursor;
    let score = doc.score();
    let (ws, we) = (t0, t0 + source.length);
    let mut writes: Vec<(VoiceRef, Vec<Beat>)> = Vec::new();
    for &(k, staff_id) in pairs {
        let clip_staff = &source.staves[k];
        let Some((track, staff)) = staff_of(score, staff_id) else {
            continue;
        };
        let ties = track.instrument.kind != InstrumentKind::Drums;
        let drums = !ties;
        for bar in score.staff_timeline(staff) {
            let length = bar.length;
            let bar_end = bar.start + length;
            if !source.reaches(t0, bar.start, bar_end) {
                continue;
            }
            let mut used: Vec<u8> = bar.bar.voices.iter().map(|v| v.slot).collect();
            for (v, list) in clip_staff.voices.iter().enumerate() {
                if list.is_empty() {
                    continue;
                }
                let in_bar: Vec<(Rational, Beat)> = list
                    .iter()
                    .filter(|(on, beat)| {
                        let at = t0 + *on;
                        let last = at == we && at <= bar_end && source.ends_with_grace(*on, beat);
                        at >= bar.start.max(ws) && (at < bar_end.min(we) || last)
                    })
                    .map(|(on, beat)| (t0 + *on - bar.start, beat.clone()))
                    .collect();
                // Clearing pieces works where the clip has no hit as well.
                let clearing = clear.filter(|_| drums);
                if in_bar.is_empty() && clearing.is_none() {
                    continue;
                }
                let voice = target_voice(clip_staff, v, cursor.voice);
                let current: Vec<(Rational, Beat)> = {
                    let mut at = Rational::ZERO;
                    bar.bar
                        .voices
                        .iter()
                        .find(|x| x.slot == voice)
                        .map_or(&[][..], |x| &x.beats)
                        .iter()
                        .map(|b| {
                            let on = at;
                            at += b.bar_fill();
                            (on, b.clone())
                        })
                        .collect()
                };
                if in_bar.is_empty() && current.is_empty() {
                    continue;
                }
                let (target, mut graces) = place(current.iter().cloned());
                let (clipped, more) = place(in_bar.iter().cloned());
                // The clip's grace beats go where the target has none.
                let own: Vec<Rational> = graces.iter().map(|&(on, _)| on).collect();
                graces.extend(more.into_iter().filter(|(on, _)| !own.contains(on)));
                // Clip beats before the first one start after a gap: the target's rests or
                // nothing; the union of onsets handles both.
                let clearing = clearing.map(|pieces| Clear {
                    pieces,
                    from: ws.max(bar.start) - bar.start,
                    to: we.min(bar_end) - bar.start,
                });
                let merged = merge_voice(target, graces, clipped, ties, clearing);
                match merged {
                    Some(beats) => writes.push((
                        VoiceRef {
                            staff: staff_id,
                            bar: bar.id,
                            voice,
                        },
                        beats,
                    )),
                    None => {
                        // Layering: the clip's own beats in the lowest empty voice.
                        if in_bar.is_empty() {
                            continue;
                        }
                        *layered = true;
                        let Some(free) = (0..4u8).find(|s| !used.contains(s)) else {
                            continue;
                        };
                        used.push(free);
                        let mut beats = Vec::new();
                        let first = in_bar[0].0;
                        if first > Rational::ZERO {
                            beats.extend(rests(first, &plain()));
                        }
                        beats.extend(in_bar.into_iter().map(|(_, b)| b));
                        writes.push((
                            VoiceRef {
                                staff: staff_id,
                                bar: bar.id,
                                voice: free,
                            },
                            beats,
                        ));
                    }
                }
            }
        }
    }
    for (voice, beats) in writes {
        doc.apply(Op::SetVoice { voice, beats })?;
    }
    Ok((ws, we))
}

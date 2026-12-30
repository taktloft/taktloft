// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pasting a clip: overwrite, insert and automation, onto the bars the selection or the cursor
//! names.

use std::collections::HashMap;

use document::{Document, Error, Op, VoiceRef};
use model::{
    AutomationTarget, Beat, Duration, Id, InstrumentKind, MasterBarProperties, NotePitch, Score,
};
use timing::Rational;

use crate::edit::automation;
use crate::edit::cursor::{locate, staff_of};
use crate::edit::paste::{self, PasteWhat};
use crate::edit::selection::master_of;
use crate::edit::{CursorRef, EditCommand, Outcome, Problem, Selection};

use super::merge::merge;
use super::{Clip, ClipStaff, ClipTarget, INSERT, MERGE, NONE_ID, musicxml, same_text};

mod grow;

pub(crate) fn paste(
    doc: &mut Document,
    clip: &mut Option<Clip>,
    staff_order: &[Id],
    command: &EditCommand,
) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    // Which clip: ours, or one another window or a notation program wrote as text.
    let foreign;
    let mut kits = None;
    let source: &Clip = match &command.text {
        Some(text) if clip.as_ref().is_none_or(|own| !same_text(&own.text, text)) => {
            let own = Clip::from_text(text).map(|clip| (clip, Vec::new()));
            foreign = own.or_else(|| musicxml::read(text));
            match &foreign {
                Some((clip, found)) => {
                    kits = Some(found).filter(|kits| !kits.is_empty());
                    clip
                }
                None => {
                    return Ok(Outcome::stopped(Problem::ClipboardEmpty, "", cursor));
                }
            }
        }
        _ => match clip {
            Some(own) => own,
            None => return Ok(Outcome::stopped(Problem::ClipboardEmpty, "", cursor)),
        },
    };
    let mode = command.a;
    let options = command.paste.clone().unwrap_or_default();
    let mut outcome = Outcome::default();
    // A clip of whole tracks goes onto the score's staves in their order, the hidden tracks'
    // too; any other onto the staves the UI shows.
    let every_staff: Vec<Id>;
    let staff_order = if source.whole_tracks {
        every_staff = doc
            .score()
            .tracks
            .iter()
            .flat_map(|track| track.staves.iter().map(|staff| staff.id))
            .collect();
        &every_staff[..]
    } else {
        staff_order
    };
    // The staves the clip's staves go to: the chosen ones (the clip's only staff into each;
    // with several, the n-th into the n-th), else from the cursor's staff on.
    let first = staff_order
        .iter()
        .position(|&s| s == cursor.staff)
        .unwrap_or(0);
    let fan_out = !options.staves.is_empty();
    let targets: Vec<Id> = if fan_out {
        let mut chosen: Vec<Id> = Vec::new();
        for &staff in &options.staves {
            if staff_of(doc.score(), staff).is_some() && !chosen.contains(&staff) {
                chosen.push(staff);
            }
        }
        chosen
    } else if staff_order.contains(&cursor.staff) {
        staff_order[first..].to_vec()
    } else {
        vec![cursor.staff]
    };
    let mut pairs: Vec<(usize, Id)> = Vec::new();
    let wanted: Vec<usize> = if fan_out {
        (0..targets.len()).collect()
    } else {
        (0..source.staves.len()).collect()
    };
    for j in wanted {
        let Some(&target) = targets.get(j) else { break };
        let k = match (fan_out, source.staves.len()) {
            (true, 1) => 0,
            (true, n) if j >= n => break,
            _ => j,
        };
        let staff = &source.staves[k];
        let kind = staff_of(doc.score(), target).map(|(t, _)| t.instrument.kind);
        // Drums and melodic instruments don't exchange notes; fretted and pitched convert.
        let fits = kind.is_some_and(|kind| {
            (kind == InstrumentKind::Drums) == (staff.kind == InstrumentKind::Drums)
        });
        if !fits {
            outcome
                .problems
                .push((Problem::Incompatible, k.to_string()));
            continue;
        }
        pairs.push((k, target));
    }
    if pairs.is_empty() {
        outcome.cursor = Some(cursor);
        if outcome.problems.is_empty() {
            outcome
                .problems
                .push((Problem::ClipboardEmpty, String::new()));
        }
        return Ok(outcome);
    }
    let fitted;
    let source = match kits {
        Some(kits) => {
            let dropped;
            (fitted, dropped) = musicxml::fit_drums(source, kits, doc.score(), &pairs);
            if dropped > 0 {
                let problem = (Problem::DrumsDropped, dropped.to_string());
                outcome.problems.push(problem);
            }
            &fitted
        }
        None => source,
    };
    let here =
        locate(doc.score(), cursor.staff, cursor.bar).ok_or(Error::NotFound("bar", cursor.bar))?;
    let t0 = here.start
        + match cursor.beat {
            Some(beat) => {
                let index = here
                    .index_of(cursor.voice, beat)
                    .ok_or(Error::NotFound("beat", beat))?;
                here.onsets(cursor.voice)[index]
            }
            None => here.fill(cursor.voice),
        };
    let (here_index, cursor_start) = (here.index, here.start);
    // Whole bars go bar to bar; only a merge starts them at the cursor's beat. Paste special
    // and a drum paste that clears only some pieces work on the bars as well.
    let in_place = options.what != PasteWhat::All;
    let prepared = paste::prepare(
        doc.score(),
        source,
        &pairs,
        &options,
        mode,
        &cursor,
        if source.whole_bars && (in_place || !options.pieces.is_empty()) {
            cursor_start
        } else {
            t0
        },
    )?;
    let whole_bars = source.whole_bars;
    let t0 = if source.whole_bars && (in_place || prepared.clear.is_some()) {
        cursor_start
    } else {
        t0
    };
    let mut layered = false;
    let span = doc.group(|doc| {
        // Beats that show a chord bring it along: the new staff gets the chord unless it has
        // it (the same one, or an equal one), and the beats refer to that one.
        let adopted;
        let clip = &prepared.clip;
        let source = if !in_place && clip.staves.iter().any(|s| !s.chords.is_empty()) {
            adopted = adopt_chords(doc, clip, &prepared.pairs)?;
            &adopted
        } else {
            clip
        };
        let pairs = &prepared.pairs;
        // Bars the clip runs past the end of the song are appended first (#469). Insert of
        // whole bars makes its own bars, and inserted beats push the bar's rest along.
        let bar_to_bar = !in_place && mode != INSERT && mode != MERGE && prepared.clear.is_none();
        let reach = if bar_to_bar && clip.whole_bars {
            Some(grow::Reach::Bars { first: here_index })
        } else if in_place || mode != INSERT {
            Some(grow::Reach::Time { t0 })
        } else {
            None
        };
        if let Some(reach) = reach {
            let staves: Vec<Id> = pairs.iter().map(|p| p.1).collect();
            grow::append_missing_bars(doc, clip, &staves, reach)?;
        }
        if in_place {
            return overwrite(doc, source, pairs, t0, here_index, command);
        }
        match mode {
            INSERT => insert(doc, source, pairs, command, cursor_start),
            MERGE => merge(doc, source, pairs, t0, command, &mut layered, None),
            _ => match &prepared.clear {
                Some(pieces) => merge(doc, source, pairs, t0, command, &mut layered, Some(pieces)),
                None => overwrite(doc, source, pairs, t0, here_index, command),
            },
        }
        .and_then(|span| {
            paste_automation(doc, clip, pairs, here_index, mode)?;
            Ok(span)
        })
    })?;
    if layered {
        outcome.problems.push((Problem::Layered, String::new()));
    }
    outcome.problems.extend(prepared.problems.iter().cloned());
    // Where the cursor goes, and what is selected: what was pasted.
    let (start, end) = span;
    let score = doc.score();
    let staves: Vec<Id> = prepared.pairs.iter().map(|p| p.1).collect();
    let mut voices = 0u8;
    for staff in &prepared.clip.staves {
        for (v, list) in staff.voices.iter().enumerate() {
            if !list.is_empty() {
                voices |= 1 << v;
            }
        }
    }
    let voice = cursor.voice;
    // What a clip of whole tracks pasted is whole tracks again: copying it takes them all.
    outcome.selection = selection_for(score, &staves, voice, voices.max(1), start, end, whole_bars)
        .map(|selection| Selection {
            whole_tracks: source.whole_tracks,
            ..selection
        });
    outcome.cursor = outcome
        .selection
        .as_ref()
        .map(|s| CursorRef {
            staff: cursor.staff,
            bar: s.start_bar,
            voice,
            beat: s.start_beat,
            string: cursor.string,
        })
        .or(Some(cursor));
    Ok(outcome)
}

/// A copy of `source` whose beats refer to chords of the staves they are pasted into: a
/// chord the staff has (same ID, else the same name and diagram) is used, any other is added
/// to the staff. A reference to a chord the clip doesn't carry is dropped.
fn adopt_chords(doc: &mut Document, source: &Clip, pairs: &[(usize, Id)]) -> Result<Clip, Error> {
    let mut clip = source.clone();
    for &(k, target) in pairs {
        let mut map: HashMap<Id, Id> = HashMap::new();
        for chord in &source.staves[k].chords {
            let known = staff_of(doc.score(), target).and_then(|(_, staff)| {
                staff
                    .chords
                    .iter()
                    .find(|c| c.id == chord.id)
                    .or_else(|| {
                        staff
                            .chords
                            .iter()
                            .find(|c| c.name == chord.name && c.diagram == chord.diagram)
                    })
                    .map(|c| c.id)
            });
            let id = match known {
                Some(id) => id,
                None => doc
                    .apply(Op::AddChord {
                        staff: target,
                        chord: chord.clone(),
                    })?
                    .ok_or(Error::NotFound("chord", chord.id))?,
            };
            map.insert(chord.id, id);
        }
        for (_, beat) in clip.staves[k].voices.iter_mut().flatten() {
            beat.chord = beat.chord.and_then(|chord| map.get(&chord).copied());
        }
    }
    Ok(clip)
}

/// The selection that covers `start..end` on the staves: from the beat at `start` in `voice`
/// of the first staff to the last beat before `end`.
fn selection_for(
    score: &Score,
    staves: &[Id],
    voice: u8,
    voices: u8,
    start: Rational,
    end: Rational,
    whole_bars: bool,
) -> Option<Selection> {
    let (_, staff) = staff_of(score, *staves.first()?)?;
    let timeline = score.staff_timeline(staff);
    let first = timeline
        .iter()
        .find(|b| b.start <= start && start < b.start + b.length)?;
    let last = timeline
        .iter()
        .rev()
        .find(|b| b.start < end || b.start <= start)?;
    let beat_at = |bar: &model::TimelineBar, wanted: &dyn Fn(Rational) -> bool| {
        let beats = &bar.bar.voices.iter().find(|v| v.slot == voice)?.beats;
        let mut at = bar.start;
        let mut found = None;
        for beat in beats {
            if wanted(at) {
                found = Some(beat.id);
                if at >= end {
                    break;
                }
            }
            at += beat.bar_fill();
        }
        found
    };
    let start_beat = if whole_bars {
        None
    } else {
        beat_at(first, &|at| at == start)
    };
    let last_end = last.start + last.length;
    let end_beat = if whole_bars || end >= last_end {
        None
    } else {
        beat_at(last, &|at| at < end)
    };
    Some(Selection {
        start_bar: first.id,
        start_beat,
        end_bar: last.id,
        end_beat,
        staves: staves.to_vec(),
        voices,
        pieces: None,
        notes: None,
        whole_bars,
        whole_tracks: false,
    })
}

/// The voice of the target a clip voice goes to: a clip with one voice goes into the cursor's
/// voice, otherwise voices keep their numbers.
pub(in crate::edit) fn target_voice(source: &ClipStaff, v: usize, cursor_voice: u8) -> u8 {
    if let Some(targets) = source.targets {
        return targets[v];
    }
    let used = source.voices.iter().filter(|l| !l.is_empty()).count();
    if used == 1 { cursor_voice } else { v as u8 }
}

pub(super) fn rests(length: Rational, template: &Beat) -> Vec<Beat> {
    let Some(parts) = Duration::decompose(length, None) else {
        return Vec::new();
    };
    parts
        .into_iter()
        .map(|duration| Beat {
            duration,
            ..Beat::rest(NONE_ID, template.properties())
        })
        .collect()
}

/// A rest to start from: the default beat.
pub(super) fn plain() -> Beat {
    Beat::rest(
        NONE_ID,
        Beat {
            id: NONE_ID,
            duration: crate::edit::cursor::quarter(),
            grace: None,
            dynamic: model::Dynamic::default(),
            stroke: None,
            marks: Default::default(),
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
            notes: Vec::new(),
        }
        .properties(),
    )
}

/// The clip's beats of one clip bar (whole bars): those with onsets in
/// `[from, from + length)`. The last bar has the grace beats before the clip's last bar line too.
fn bar_beats(
    source: &Clip,
    list: &[(Rational, Beat)],
    from: Rational,
    length: Rational,
) -> Vec<Beat> {
    let to = from + length;
    list.iter()
        .filter(|(on, beat)| {
            *on >= from && (*on < to || source.ends_with_grace(*on, beat) && *on == to)
        })
        .map(|(_, beat)| beat.clone())
        .collect()
}

fn overwrite(
    doc: &mut Document,
    source: &Clip,
    pairs: &[(usize, Id)],
    t0: Rational,
    here_index: usize,
    command: &EditCommand,
) -> Result<(Rational, Rational), Error> {
    let cursor = command.cursor;
    let mut writes: Vec<(VoiceRef, Vec<Beat>)> = Vec::new();
    let score = doc.score();
    let (ws, we) = (t0, t0 + source.length);
    for &(k, staff_id) in pairs {
        let clip_staff = &source.staves[k];
        let Some((_, staff)) = staff_of(score, staff_id) else {
            continue;
        };
        let timeline = score.staff_timeline(staff);
        if source.whole_bars {
            for (i, &(from, length)) in source.bar_spans().iter().enumerate() {
                let Some(bar) = timeline.get(here_index + i) else {
                    break;
                };
                for v in 0..4u8 {
                    let list = &clip_staff.voices[usize::from(v)];
                    let beats = bar_beats(source, list, from, length);
                    let has_target = bar.bar.voices.iter().any(|x| x.slot == v);
                    if !beats.is_empty() || has_target {
                        writes.push((
                            VoiceRef {
                                staff: staff_id,
                                bar: bar.id,
                                voice: v,
                            },
                            beats,
                        ));
                    }
                }
            }
            continue;
        }
        for bar in &timeline {
            let length = bar.length;
            let bar_end = bar.start + length;
            if !source.reaches(t0, bar.start, bar_end) {
                continue;
            }
            let ws_rel = ws.max(bar.start) - bar.start;
            let we_rel = we.min(bar_end) - bar.start;
            for (v, list) in clip_staff.voices.iter().enumerate() {
                if list.is_empty() {
                    continue;
                }
                let voice = target_voice(clip_staff, v, cursor.voice);
                let current: &[Beat] = bar
                    .bar
                    .voices
                    .iter()
                    .find(|x| x.slot == voice)
                    .map_or(&[], |x| &x.beats);
                let mut out: Vec<Beat> = Vec::new();
                let mut at = Rational::ZERO;
                let mut tail = Vec::new();
                for beat in current {
                    if at < ws_rel {
                        out.push(beat.clone());
                    } else if at >= we_rel && we_rel < length {
                        tail.push((at, beat.clone()));
                    }
                    at += beat.bar_fill();
                }
                let filled: Rational = out.iter().map(Beat::bar_fill).sum();
                if filled < ws_rel {
                    out.extend(rests(ws_rel - filled, &plain()));
                }
                for (onset, beat) in list {
                    let abs = t0 + *onset;
                    let last = abs == bar.start + we_rel && source.ends_with_grace(*onset, beat);
                    if abs >= bar.start + ws_rel && (abs < bar.start + we_rel || last) {
                        out.push(beat.clone());
                    }
                }
                if let Some((first_tail, _)) = tail.first() {
                    let filled: Rational = out.iter().map(Beat::bar_fill).sum();
                    if filled < *first_tail {
                        out.extend(rests(*first_tail - filled, &plain()));
                    }
                }
                out.extend(tail.into_iter().map(|(_, beat)| beat));
                writes.push((
                    VoiceRef {
                        staff: staff_id,
                        bar: bar.id,
                        voice,
                    },
                    out,
                ));
            }
        }
    }
    for (voice, beats) in writes {
        doc.apply(Op::SetVoice { voice, beats })?;
    }
    Ok((ws, we))
}

/// The bar of a staff that holds `time` and the first beat of `voice` at or after it (`None`:
/// the end slot).
fn position_at(score: &Score, staff: Id, voice: u8, time: Rational) -> Option<(Id, Option<Id>)> {
    let (_, staff) = staff_of(score, staff)?;
    let bar = score
        .staff_timeline(staff)
        .into_iter()
        .find(|b| b.start <= time && time < b.start + b.length)?;
    let mut at = bar.start;
    let mut found = None;
    for beat in bar
        .bar
        .voices
        .iter()
        .find(|v| v.slot == voice)
        .map_or(&[][..], |v| &v.beats)
    {
        if at >= time && found.is_none() {
            found = Some(beat.id);
        }
        at += beat.bar_fill();
    }
    Some((bar.id, found))
}

/// The clip's bars as they are inserted in front of master bar `index`: only the first bar of
/// the song can be a pickup bar.
fn inserted(master: &[MasterBarProperties], index: usize) -> Vec<MasterBarProperties> {
    let bars = master.iter().enumerate().map(|(i, bar)| {
        let mut bar = bar.clone();
        bar.pickup &= index + i == 0;
        bar
    });
    bars.collect()
}

fn insert(
    doc: &mut Document,
    source: &Clip,
    pairs: &[(usize, Id)],
    command: &EditCommand,
    _cursor_start: Rational,
) -> Result<(Rational, Rational), Error> {
    let cursor = command.cursor;
    if !source.whole_bars {
        // Beats go into the cursor's voice in front of the cursor beat; the bar may overflow.
        // Other staves get them at the same time of the song.
        let before_start = {
            let here = locate(doc.score(), cursor.staff, cursor.bar)
                .ok_or(Error::NotFound("bar", cursor.bar))?;
            here.start
                + match cursor.beat {
                    Some(beat) => {
                        let i = here
                            .index_of(cursor.voice, beat)
                            .ok_or(Error::NotFound("beat", beat))?;
                        here.onsets(cursor.voice)[i]
                    }
                    None => here.fill(cursor.voice),
                }
        };
        for &(k, staff) in pairs {
            let list = source.staves[k]
                .voices
                .iter()
                .find(|l| !l.is_empty())
                .map(|l| l.iter().map(|(_, b)| b.clone()).collect::<Vec<_>>())
                .unwrap_or_default();
            let (bar, before) = if staff == cursor.staff {
                (cursor.bar, cursor.beat)
            } else {
                let Some(place) = position_at(doc.score(), staff, cursor.voice, before_start)
                else {
                    continue;
                };
                place
            };
            doc.apply(Op::InsertBeats {
                voice: VoiceRef {
                    staff,
                    bar,
                    voice: cursor.voice,
                },
                before,
                beats: list,
            })?;
        }
        return Ok((before_start, before_start + source.length));
    }
    let score = doc.score();
    let index = master_of(score, cursor.bar).ok_or(Error::NotFound("bar", cursor.bar))?;
    let before = score.master_bars[index].id;
    let start = score.master_bar_starts()[index];
    doc.apply(Op::InsertMasterBars {
        before: Some(before),
        bars: inserted(&source.master, index),
    })?;
    let ids = doc.created().to_vec();
    let spans = source.bar_spans();
    for &(k, staff) in pairs {
        for (v, list) in source.staves[k].voices.iter().enumerate() {
            for (i, &(from, length)) in spans.iter().enumerate() {
                let beats = bar_beats(source, list, from, length);
                if !beats.is_empty() {
                    doc.apply(Op::SetVoice {
                        voice: VoiceRef {
                            staff,
                            bar: ids[i],
                            voice: v as u8,
                        },
                        beats,
                    })?;
                }
            }
        }
    }
    for (offset, tempo) in &source.tempo {
        let i = spans
            .iter()
            .rposition(|&(from, _)| from <= *offset)
            .unwrap_or(0)
            .min(ids.len() - 1);
        doc.apply(Op::AddTempoChange {
            bar: ids[i],
            offset: *offset - spans[i].0,
            tempo: tempo.clone(),
        })?;
    }
    Ok((start, start + source.length))
}

/// Writes the clip's automation into the lanes of the pasted-into tracks, bar to bar from
/// master bar `first`. Insert adds to the lanes (what follows has moved with its bars),
/// overwrite replaces the points in the pasted range of the lanes the clip carries, merge
/// keeps what is there. Lanes the clip doesn't carry stay as they are.
fn paste_automation(
    doc: &mut Document,
    clip: &Clip,
    pairs: &[(usize, Id)],
    first: usize,
    mode: u8,
) -> Result<(), Error> {
    if clip.automation.is_empty() || !clip.whole_bars {
        return Ok(());
    }
    let score = doc.score();
    let count = clip
        .master
        .len()
        .min(score.master_bars.len().saturating_sub(first));
    if count == 0 {
        return Ok(());
    }
    let spans = clip.bar_spans();
    let spans = &spans[..count];
    let mut jobs: Vec<(AutomationTarget, Vec<automation::NewPoint>)> = Vec::new();
    for lane in &clip.automation {
        let points: Vec<automation::NewPoint> = lane
            .points
            .iter()
            .filter_map(|&(offset, value, shape)| {
                let i = spans.iter().rposition(|&(from, _)| from <= offset)?;
                // Inside the bar the clip put it; at most at the target bar's end.
                let within = (offset - spans[i].0).min(score.bar_length(first + i));
                Some((first + i, within, value, shape))
            })
            .collect();
        let mut targets: Vec<AutomationTarget> = Vec::new();
        match lane.target {
            ClipTarget::MasterVolume => targets.push(AutomationTarget::MasterVolume),
            ClipTarget::TrackVolume | ClipTarget::TrackPan | ClipTarget::DrumVolume(_) => {
                for &(k, staff) in pairs {
                    let Some((track, _)) = staff_of(score, staff) else {
                        continue;
                    };
                    if k != lane.staff {
                        continue;
                    }
                    targets.push(if let ClipTarget::DrumVolume(key) = lane.target {
                        AutomationTarget::DrumVolume(track.id, key)
                    } else if lane.target == ClipTarget::TrackVolume {
                        AutomationTarget::TrackVolume(track.id)
                    } else {
                        AutomationTarget::TrackPan(track.id)
                    });
                }
            }
        }
        for target in targets {
            if !jobs.iter().any(|(t, _)| *t == target) {
                jobs.push((target, points.clone()));
            }
        }
    }
    for (target, points) in jobs {
        let replace = if mode == INSERT || mode == MERGE {
            0..0
        } else {
            first..first + count
        };
        automation::write(doc, target, replace, &points)?;
    }
    Ok(())
}

pub(super) fn same_place(a: NotePitch, b: NotePitch) -> bool {
    match (a, b) {
        (NotePitch::Fretted { string: a, .. }, NotePitch::Fretted { string: b, .. }) => a == b,
        (NotePitch::Pitched { midi: a }, NotePitch::Pitched { midi: b }) => a == b,
        (NotePitch::Drum { piece: a }, NotePitch::Drum { piece: b }) => a == b,
        _ => false,
    }
}

/// A beat of one voice with where it sits in the bar.
pub(super) struct Placed {
    pub(super) on: Rational,
    pub(super) end: Rational,
    pub(super) beat: Beat,
}

pub(super) fn place(
    beats: impl Iterator<Item = (Rational, Beat)>,
) -> (Vec<Placed>, Vec<(Rational, Beat)>) {
    let mut placed = Vec::new();
    let mut graces = Vec::new();
    for (on, beat) in beats {
        if beat.grace.is_some() {
            graces.push((on, beat));
        } else {
            let end = on + beat.bar_fill();
            placed.push(Placed { on, end, beat });
        }
    }
    (placed, graces)
}

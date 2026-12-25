// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bars of a staff that has bars of its own (a meter region), cut at the bar lines of the
//! song: a beat that goes across one becomes tied beats.

use model::{
    Bar, BarClef, Beat, Duration, ExportIssue, Id, NoteEffects, Score, Staff, Voice, slide,
};
use timing::Rational;

use super::fit::{Issues, NEW};

/// The slides that belong to the beginning of a note.
const SLIDES_IN: u8 = slide::IN_FROM_BELOW + slide::IN_FROM_ABOVE;

/// The staff's bars, one for each bar of the song.
pub(super) fn bars(score: &Score, staff: &Staff, issues: &mut Issues) -> Vec<Bar> {
    let count = score.master_bars.len();
    let mut out = staff.bars.clone();
    let clef = out.last().map(Bar::bar_clef).unwrap_or_default();
    let empty = |clef: BarClef| Bar {
        simile: None,
        clef_octave: clef.octave,
        clef: clef.clef,
        voices: Vec::new(),
    };
    out.resize(count, empty(clef));
    for (index, bar) in out.iter_mut().enumerate() {
        bar.simile = score.simile(staff, index);
    }
    let timeline = score.staff_timeline(staff);
    if timeline.iter().all(|bar| bar.region.is_none()) {
        return out;
    }
    issues.add(ExportIssue::MeterRegions, true);
    let starts = score.master_bar_starts();
    let region_end = |id: Option<Id>| {
        let region = staff.regions.iter().find(|r| Some(r.id) == id)?;
        let mut bars = starts.iter().skip(1).zip(&score.master_bars);
        bars.find_map(|(&end, bar)| (bar.id == region.last_bar).then_some(end))
    };
    let index_at = |at: Rational| starts.partition_point(|&s| s <= at).saturating_sub(1);
    // The bars of the regions start empty.
    for (index, bar) in score.master_bars.iter().enumerate() {
        if !timeline.iter().any(|t| t.id == bar.id)
            && let Some(slot) = out.get_mut(index)
        {
            *slot = empty(slot.bar_clef());
        }
    }
    for local in timeline.iter().filter(|bar| bar.region.is_some()) {
        if let Some(bar) = out.get_mut(index_at(local.start)) {
            bar.set_bar_clef(local.bar.bar_clef());
        }
        // Bars that go on behind the region's last one have no bar to be in.
        let end = local.start + local.length;
        let end = region_end(local.region).map_or(end, |last| end.min(last));
        for voice in &local.bar.voices {
            let mut at = local.start;
            for beat in &voice.beats {
                if at >= end && !(at == end && beat.grace.is_some()) {
                    issues.add(ExportIssue::OverfullBars, !beat.is_rest());
                    at += beat.bar_fill();
                    continue;
                }
                let written = at + beat.bar_fill();
                issues.add(ExportIssue::OverfullBars, written > end && !beat.is_rest());
                let until = written.min(end);
                let mut from = at;
                loop {
                    let index = index_at(from).min(count.saturating_sub(1));
                    let bar_end = starts.get(index + 1).copied().unwrap_or(until);
                    let to = until.min(bar_end);
                    let start = starts.get(index).copied().unwrap_or(from);
                    if let Some(bar) = out.get_mut(index) {
                        let beats = voice_at(bar, voice.slot, from - start);
                        cut(beat, to - from, (from == at, to >= until), beats);
                    }
                    if to >= until {
                        break;
                    }
                    from = to;
                }
                at = written;
            }
        }
    }
    out
}

/// The beats of a voice of `bar`, filled with rests up to `at`.
fn voice_at(bar: &mut Bar, slot: u8, at: Rational) -> &mut Vec<Beat> {
    let place = bar.voices.partition_point(|v| v.slot < slot);
    if bar.voices.get(place).is_none_or(|v| v.slot != slot) {
        let beats = Vec::new();
        bar.voices.insert(place, Voice { slot, beats });
    }
    #[expect(clippy::indexing_slicing, reason = "the voice was put there above")]
    let beats = &mut bar.voices[place].beats;
    let filled: Rational = beats.iter().map(Beat::bar_fill).sum();
    beats.extend(values(at - filled, None).into_iter().map(rest));
    beats
}

fn rest(duration: Duration) -> Beat {
    Beat {
        id: NEW,
        duration,
        grace: None,
        dynamic: Default::default(),
        stroke: None,
        marks: Default::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes: Vec::new(),
    }
}

/// Note values that make up `length`, or come as close to it as they can.
pub(super) fn values(length: Rational, tuplet: Option<model::Tuplet>) -> Vec<Duration> {
    let of = |tuplet| Duration::decompose(length, tuplet);
    of(tuplet).or_else(|| of(None)).unwrap_or_else(|| {
        let step = Rational::new(1, 256);
        let steps = (length.to_f64() * 256.0) as i64;
        Duration::decompose(step * Rational::integer(steps), None).unwrap_or_default()
    })
}

/// Puts `length` of a beat into `out`; `(first, last)` says which ends of it these are.
pub(super) fn cut(beat: &Beat, length: Rational, (first, last): (bool, bool), out: &mut Vec<Beat>) {
    if length == beat.bar_fill() {
        out.push(beat.clone());
        return;
    }
    let durations = values(length, beat.duration.tuplet);
    let count = durations.len();
    for (index, duration) in durations.into_iter().enumerate() {
        let (first, last) = (first && index == 0, last && index + 1 == count);
        let mut piece = beat.clone();
        piece.duration = duration;
        if !first {
            piece.id = NEW;
            piece.stroke = None;
            piece.chord = None;
            piece.lyrics.clear();
            piece.text.clear();
            piece.marks.fade = None;
            piece.marks.whammy = None;
            piece.marks.slap = None;
        }
        piece.marks.ring_break &= last;
        for note in &mut piece.notes {
            if !first {
                note.id = NEW;
                note.tied = true;
                note.effects = held(&note.effects);
            }
            if !last {
                note.effects.hammer_pull = false;
                note.effects.slide_flags &= SLIDES_IN;
            }
        }
        out.push(piece);
    }
}

/// What a note still does where it is held: nothing that belongs to its beginning.
fn held(effects: &NoteEffects) -> NoteEffects {
    NoteEffects {
        accent_flags: 0,
        tapped: false,
        bend: None,
        slide_flags: effects.slide_flags & !SLIDES_IN,
        ..effects.clone()
    }
}

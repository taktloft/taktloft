// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The notes of a track on their way from the score to seconds: how written notes join into one
//! sounding note, and how that note bends, fades and swells while it sounds.

use std::collections::HashMap;

use model::{Bend, Fade, Id, Vibrato, slide};
use timing::Rational;

use crate::curve::{self, NoteCurve, combine, strictly_rising};
use crate::hairpin::Ramp;
use crate::tempo::TempoMap;

/// One written note's share of a span: the techniques that shape its sound.
#[derive(Clone, Debug)]
pub(crate) struct Seg {
    pub start: Rational,
    pub end: Rational,
    pub bend: Option<Bend>,
    /// The beat's whammy bar.
    pub whammy: Option<Bend>,
    pub fade: Option<Fade>,
    /// Of the note or with the whammy bar, the wider one.
    pub vibrato: Option<Vibrato>,
    pub slide: u8,
    /// Its part of a hairpin that changes the loudness.
    pub hairpin: Option<Ramp>,
}

/// A note span in whole notes before it is converted to seconds.
#[derive(Clone, Debug)]
pub(crate) struct Span {
    pub id: Id,
    pub start: Rational,
    pub end: Rational,
    pub key: u8,
    pub articulation: Option<u8>,
    /// The fader of the drum: see [`crate::drums::mixer_keys`].
    pub drum_lane: Option<u8>,
    pub velocity: f32,
    pub string: Option<u8>,
    /// See [`PlayedNote::strum`].
    pub strum: Option<f64>,
    pub staff: usize,
    pub let_ring: bool,
    /// Where the written note starts and ends, before trills, tremolo picking, staccato and
    /// the like split or shorten it.
    pub origin: Rational,
    pub written_end: Rational,
    /// The written notes this span sounds (more than one with ties); empty for notes
    /// without techniques.
    pub segs: Vec<Seg>,
    /// Slides to the next note on the string: where the glide's note starts and ends, and how
    /// far the next note is above the last one in semitones.
    pub slide_to: Vec<(Rational, Rational, f64)>,
    /// Played as part of the span before it (a legato slide's destination).
    pub merged: bool,
}

/// How far past its written end a let-ring note may sound when no later note stops it.
fn let_ring_tail() -> Rational {
    Rational::integer(2)
}

/// Joins a shift or legato slide to the next note on its string, if that one starts where
/// the slide's note is written to end. A legato destination is not struck again: the slide's
/// span goes on through it ([`Span::merged`]).
pub(crate) fn link_slides(spans: &mut [Span]) {
    // The slide a span ends with, if it goes to the next note.
    let slides = |s: &Span| {
        let flags = s.segs.last()?.slide;
        (flags & slide::TO_NEXT != 0).then_some(flags)
    };
    if !spans.iter().any(|s| slides(s).is_some()) {
        return;
    }
    // Spans per (staff, string) by start.
    let mut lanes: HashMap<(usize, u8), Vec<usize>> = HashMap::new();
    for (i, s) in spans.iter().enumerate() {
        if let Some(string) = s.string {
            lanes.entry((s.staff, string)).or_default().push(i);
        }
    }
    for lane in lanes.values_mut() {
        lane.sort_by_key(|&i| spans[i].start);
    }
    for i in 0..spans.len() {
        if spans[i].merged {
            continue;
        }
        let mut last_key = spans[i].key;
        // A legato slide goes on into the next note, which may slide on again.
        while let Some(flags) = slides(&spans[i]) {
            let Some(string) = spans[i].string else {
                break;
            };
            let at = spans[i].written_end;
            let Some(&j) = lanes.get(&(spans[i].staff, string)).and_then(|lane| {
                lane.iter()
                    .find(|&&j| j != i && spans[j].start == at && !spans[j].merged)
            }) else {
                break;
            };
            let delta = f64::from(spans[j].key) - f64::from(last_key);
            last_key = spans[j].key;
            let glide_from = spans[i].segs.last().map_or(spans[i].start, |g| g.start);
            spans[i].slide_to.push((glide_from, at, delta));
            if flags & slide::LEGATO == 0 {
                break;
            }
            let next = spans[j].clone();
            spans[j].merged = true;
            let span = &mut spans[i];
            span.end = next.end;
            span.written_end = next.written_end;
            span.segs.extend(next.segs);
        }
    }
}

/// How the note of `span` moves in pitch and loudness, relative to its start; `None` if it
/// stays as it is. The curve is worked out for the whole written note and then moved to the
/// span's start (trills and tremolo picking split a note).
pub(crate) fn note_curve(span: &Span, tempo: &TempoMap) -> Option<NoteCurve> {
    if span.segs.is_empty() && span.slide_to.is_empty() {
        return None;
    }
    let zero = tempo.seconds(span.origin);
    let sec = |r: Rational| tempo.seconds(r) - zero;
    let mut pitch: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut volume: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut vibrato: Option<curve::Vibrato> = None;
    // Hairpins: each tied note's goes on from where the one before it left the loudness.
    let mut swell: Vec<(f64, f64)> = Vec::new();
    let mut level = 1.0;
    // A part that is `rest` before `from`, then follows `points`, and holds its last value.
    let part = |from: f64, rest: f64, points: Vec<(f64, f64)>| {
        let mut out = Vec::with_capacity(points.len() + 1);
        if from > 0.0 {
            out.push((from - 1e-3, rest));
        }
        out.extend(points);
        strictly_rising(&mut out);
        out
    };
    for (n, seg) in span.segs.iter().enumerate() {
        let (a, b) = (sec(seg.start), sec(seg.end));
        let len = (b - a).max(1e-3);
        for curve in [seg.bend, seg.whammy].into_iter().flatten() {
            let points = curve
                .semitone_points()
                .into_iter()
                .map(|(o, v)| (a + o * len, v))
                .collect();
            pitch.push(part(a, 0.0, points));
        }
        if let Some(fade) = seg.fade {
            let points = match fade {
                Fade::In => vec![(a, 0.0), (b, 1.0)],
                Fade::Out => vec![(a, 1.0), (b, 0.0)],
                Fade::VolumeSwell => vec![(a, 0.0), ((a + b) / 2.0, 1.0), (b, 0.0)],
            };
            volume.push(part(a, 1.0, points));
        }
        if let Some(width) = seg.vibrato {
            let depth = match width {
                Vibrato::Slight => curve::VIBRATO_DEPTH,
                Vibrato::Wide => curve::WIDE_VIBRATO_DEPTH,
            };
            let vibrato = vibrato.get_or_insert(curve::Vibrato {
                start: a,
                until: b,
                depth,
            });
            vibrato.until = b;
            vibrato.depth = vibrato.depth.max(depth);
        }
        if let Some(ramp) = seg.hairpin {
            if swell.last().is_none_or(|p| p.0 < a) {
                swell.push((a, level));
            }
            level *= f64::from(ramp.end) / f64::from(ramp.start);
            swell.push((b, level));
        }
        // A slide in starts below or above the note and reaches it within a sixteenth.
        if n == 0 && seg.slide & slide::IN != 0 {
            let from = if seg.slide & slide::IN_FROM_BELOW != 0 {
                -3.0
            } else {
                3.0
            };
            // The first note's start is time 0.
            let time = sec(seg.start + Rational::new(1, 16)).min(0.5 * len);
            pitch.push(vec![(0.0, from), (time, 0.0)]);
        }
        // A pick scrape: an instrument without a pick's noise slides the note away instead.
        if seg.slide & slide::SCRAPE != 0 {
            let to = if seg.slide & slide::SCRAPE_UP != 0 {
                12.0
            } else {
                -12.0
            };
            pitch.push(part(a, 0.0, vec![(a, 0.0), (b, to)]));
            volume.push(part(a, 1.0, vec![(a, 1.0), (b, 0.25)]));
        }
        // A slide out leaves the note over its last part, fading away.
        if n + 1 == span.segs.len() && seg.slide & slide::OUT != 0 {
            let time = (0.4 * len).min(0.25);
            let to = if seg.slide & slide::OUT_DOWN != 0 {
                -5.0
            } else {
                5.0
            };
            pitch.push(part(b - time, 0.0, vec![(b - time, 0.0), (b, to)]));
            volume.push(part(b - time, 1.0, vec![(b - time, 1.0), (b, 0.25)]));
        }
    }
    for &(from, to, delta) in &span.slide_to {
        let (a, b) = (sec(from), sec(to));
        let time = (0.5 * (b - a)).min(0.12);
        pitch.push(part(b - time, 0.0, vec![(b - time, 0.0), (b, delta)]));
    }
    let curve = NoteCurve {
        pitch: combine(&pitch, |x, y| x + y).unwrap_or_default(),
        volume: combine(&volume, |x, y| x * y).unwrap_or_default(),
        swell,
        vibrato,
    };
    if curve.is_empty() {
        return None;
    }
    Some(curve.shifted(tempo.seconds(span.start) - zero))
}

/// A let-ring note sounds until the next note on its string (or key, without strings) or
/// the next ring break of its staff, at most [`let_ring_tail`] past its written end.
pub(crate) fn let_ring(spans: &mut [Span], ring_breaks: &[(usize, Rational)]) {
    if !spans.iter().any(|s| s.let_ring) {
        return;
    }
    // Each staff's breaks in time order.
    let mut breaks: HashMap<usize, Vec<Rational>> = HashMap::new();
    for &(staff, at) in ring_breaks {
        breaks.entry(staff).or_default().push(at);
    }
    for times in breaks.values_mut() {
        times.sort();
    }
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by_key(|&i| spans[i].start);
    // The next start on the same (staff, string or key), scanning backwards.
    let mut next: HashMap<(usize, Result<u8, u8>), Rational> = HashMap::new();
    for &i in order.iter().rev() {
        let span = &spans[i];
        let (start, end, ring) = (span.start, span.end, span.let_ring);
        let lane = (span.staff, span.string.ok_or(span.key));
        if ring {
            let limit = end + let_ring_tail();
            let mut stop = next.get(&lane).copied().unwrap_or(limit).min(limit);
            // The first break after the note's own beat stops it.
            if let Some(times) = breaks.get(&span.staff)
                && let Some(&at) = times.get(times.partition_point(|&t| t <= start))
            {
                stop = stop.min(at);
            }
            spans[i].end = end.max(stop);
        }
        next.insert(lane, start);
    }
}

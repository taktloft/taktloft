// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! When the beats of a voice sound: triplet feel, and grace notes, which take their time from
//! the note next to them (#797).
//!
//! Grace notes *before* the beat end where the beat starts. Their time is the note's before
//! them, over the bar line too, and at most half of it. Grace notes *on* the beat start there and
//! delay the note after them, by at most half of it. Several in a row share that time.
//!
//! How long one sounds is its note value if it was made or changed in Taktloft
//! ([`model::BeatMarks::grace_by_value`]), and the note before ends earlier. In a song that
//! doesn't say so (every imported one) it is a 32nd at most and the note before rings on.

use model::{Beat, Grace, Score, Voice};
use timing::Rational;

use crate::Occurrence;
use crate::groove::BarFeel;
use crate::staff::{PlacedBar, StaffBars};

/// The longest a grace note sounds that isn't heard for its note value: a 32nd.
fn short() -> Rational {
    Rational::new(1, 32)
}

fn half(time: Rational) -> Rational {
    time * Rational::new(1, 2)
}

/// When one beat of a voice sounds in one occurrence of its bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeatTime {
    /// Index into the voice's beats.
    pub beat: usize,
    /// Where the beat is written, from the bar start, in whole notes.
    pub offset: Rational,
    /// When it sounds, on the performance timeline (whole notes, as [`Occurrence::start`]):
    /// triplet feel applied, grace notes placed before or on the beat.
    pub start: Rational,
    pub end: Rational,
    /// The groove's velocity factor for this beat, in percent (100 when there is none).
    pub gain: u16,
}

/// What a voice's beats need to know about the bars played before and after theirs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Around {
    /// How long the last beat (or the silence) before the bar line lasts, for grace notes that
    /// open the bar; `None` where the music starts.
    before: Option<Rational>,
    /// The grace notes that open the next bar and sound in this one.
    next: Share,
}

/// The time grace notes before a beat take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Share {
    total: Rational,
    /// Whether the note before them ends where they start.
    shortens: bool,
}

/// How long a grace beat sounds if there is time for it.
fn wanted(grace: &Beat) -> Rational {
    let written = grace.duration.length();
    if grace.marks.grace_by_value {
        written
    } else {
        written.min(short())
    }
}

/// `part` of `whole`, or 1 if `whole` is no more than `part`.
fn scale(part: Rational, whole: Rational) -> Rational {
    if whole <= part {
        Rational::integer(1)
    } else {
        part * Rational::new(whole.den(), whole.num())
    }
}

/// The grace beats a voice starts with, and the beat they belong to.
fn opening(voice: &Voice) -> (&[Beat], Option<&Beat>) {
    let count = voice.beats.iter().take_while(|b| b.grace.is_some()).count();
    (&voice.beats[..count], voice.beats.get(count))
}

/// The time the grace beats of `graces` that sound before `main` take from what is before them,
/// which lasts `before`. Without a beat to be on, all of them come before the bar line.
fn share(graces: &[Beat], main: Option<&Beat>, before: Rational) -> Share {
    let mut early = graces.iter().filter(|g| comes_before(g, main)).peekable();
    if early.peek().is_none() {
        return NOTHING;
    }
    let tied = main.is_some_and(|b| b.notes.iter().any(|n| n.tied));
    let mut total = Rational::ZERO;
    let mut by_value = false;
    for grace in early {
        total += wanted(grace);
        by_value |= grace.marks.grace_by_value;
    }
    Share {
        total: total.min(half(before)),
        // A note that is held over the grace notes doesn't end.
        shortens: by_value && !tied,
    }
}

fn comes_before(grace: &Beat, main: Option<&Beat>) -> bool {
    grace.grace == Some(Grace::BeforeBeat) || main.is_none()
}

/// How long what is last before the bar line sounds: the last beat, or the silence after it.
fn last_before_bar_line(feel: &BarFeel, length: Rational, voice: Option<&Voice>) -> Rational {
    let mut offset = Rational::ZERO;
    let mut last = Rational::ZERO;
    for beat in voice.iter().flat_map(|v| &v.beats) {
        if offset >= length {
            break;
        }
        if beat.grace.is_none() {
            last = offset;
            offset += beat.duration.length();
        }
    }
    let from = if offset < length { offset } else { last };
    feel.place(length) - feel.place(from)
}

const NOTHING: Share = Share {
    total: Rational::ZERO,
    shortens: false,
};

impl<'a> StaffBars<'a> {
    /// The voices the staff plays in `bars[index]`, with the bar each is in and what
    /// [`beat_times`] has to know about the bars around it.
    pub fn voices<'s>(
        &'s self,
        score: &'s Score,
        bars: &'s [Occurrence],
        index: usize,
    ) -> impl Iterator<Item = (PlacedBar<'a>, &'a Voice, Around)> + 's {
        let placed = self.in_master(bars[index].bar);
        let feel = |bar: &Occurrence| BarFeel::of(score, bar.bar, bar.length);
        placed.iter().enumerate().flat_map(move |(k, here)| {
            here.bar.voices.iter().map(move |voice| {
                let same =
                    |bar: &PlacedBar<'a>| bar.bar.voices.iter().find(|v| v.slot == voice.slot);
                let mut around = Around {
                    before: None,
                    next: NOTHING,
                };
                if voice.beats.first().is_some_and(|b| b.grace.is_some()) {
                    let earlier = match k.checked_sub(1) {
                        Some(before) => Some((&bars[index], &placed[before])),
                        None => index
                            .checked_sub(1)
                            .and_then(|i| Some((&bars[i], self.in_master(bars[i].bar).last()?))),
                    };
                    around.before = earlier.map(|(bar, placed)| {
                        last_before_bar_line(&feel(bar), placed.length, same(placed))
                    });
                }
                let later = placed.get(k + 1).or_else(|| {
                    let next = bars.get(index + 1)?;
                    self.in_master(next.bar).first()
                });
                let (graces, main) = later.and_then(same).map_or((&[][..], None), opening);
                if !graces.is_empty() {
                    let last = last_before_bar_line(&feel(&bars[index]), here.length, Some(voice));
                    around.next = share(graces, main, last);
                }
                (*here, voice, around)
            })
        })
    }
}

/// When the beats of `voice` sound in `occurrence`: the timing every instrument shares (the
/// SoundFont's notes, the guitar engine's strokes). Beats that start after the bar line are left
/// out, and grace notes without a note to take their time from. `out` is cleared first.
pub fn beat_times(
    feel: &BarFeel,
    occurrence: &Occurrence,
    voice: &Voice,
    around: &Around,
    out: &mut Vec<BeatTime>,
) {
    out.clear();
    let place = |offset: Rational| occurrence.start + feel.place(offset);
    let mut offset = Rational::ZERO;
    // The last beat that isn't a grace beat: its place in `out`.
    let mut last: Option<usize> = None;
    let mut k = 0;
    loop {
        let rest = &voice.beats[k..];
        let graces = &rest[..rest.iter().take_while(|b| b.grace.is_some()).count()];
        // Guitar Pro lets a voice hold more than its bar; what starts after the bar line isn't
        // played. At the voice's end there is neither.
        let main = rest
            .get(graces.len())
            .filter(|_| offset < occurrence.length);
        if offset > occurrence.length || (graces.is_empty() && main.is_none()) {
            break;
        }
        let gain = feel.gain(offset);
        let time = |beat: usize, start: Rational, end: Rational| BeatTime {
            beat,
            offset,
            start,
            end,
            gain,
        };
        let mut start = place(offset);
        let end = place(offset + main.map_or(Rational::ZERO, |b| b.duration.length()));
        if !graces.is_empty() {
            let mut at = start;
            if offset == occurrence.length {
                at = at - around.next.total;
            }
            let before = match last {
                Some(slot) => Some(at - out[slot].start),
                None => around.before,
            };
            // Where the music starts there is no time before the beat: they are played on it.
            let is_early = |g: &Beat| before.is_some() && comes_before(g, main);
            if let Some(before) = before {
                let taken = share(graces, main, before);
                let whole = wanted_by(graces.iter().filter(|g| is_early(g)));
                let fit = scale(taken.total, whole);
                at = at - taken.total;
                if let Some(slot) = last.filter(|_| taken.shortens) {
                    shorten(&mut out[slot], at);
                }
                for (i, grace) in graces.iter().enumerate().filter(|(_, g)| is_early(g)) {
                    let next = at + wanted(grace) * fit;
                    out.push(time(k + i, at, next));
                    at = next;
                }
            }
            let whole = wanted_by(graces.iter().filter(|g| !is_early(g)));
            let fit = scale(half(end - start), whole);
            for (i, grace) in graces.iter().enumerate().filter(|(_, g)| !is_early(g)) {
                let next = start + wanted(grace) * fit;
                out.push(time(k + i, start, next));
                start = next;
            }
        }
        k += graces.len();
        if let Some(main) = main {
            last = Some(out.len());
            out.push(time(k, start, end));
            offset += main.duration.length();
            k += 1;
        }
    }
    if let Some(slot) = last.filter(|_| offset >= occurrence.length && around.next.shortens) {
        shorten(&mut out[slot], place(occurrence.length) - around.next.total);
    }
    out.retain(|time| time.end > time.start);
}

fn wanted_by<'b>(graces: impl Iterator<Item = &'b Beat>) -> Rational {
    graces.fold(Rational::ZERO, |sum, grace| sum + wanted(grace))
}

/// Ends a beat at `end` for the grace notes after it, but never before its middle.
fn shorten(time: &mut BeatTime, end: Rational) {
    let middle = time.start + half(time.end - time.start);
    time.end = time.end.min(end.max(middle));
}

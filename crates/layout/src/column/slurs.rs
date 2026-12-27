// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Legato slurs over several beats (#185): one curve from the first beat to the one the last
//! mark leads to, on every staff that shows the notes. A slur over bar lines is drawn part by part:
//! the parts have the same height, slope and thickness where they meet.

use model::{Bar, Beat, NotePitch};

use super::dynamics::in_voice;
use super::{Builder, STEM_LENGTH, ideal_space};
use crate::curves::{self, Joint};
use crate::display::color;
use crate::rows::Row;
use crate::{StaffKind, StaffLayout};

/// Between a slur's end and the beat it starts or ends at.
const CLEAR: f32 = 0.3;
/// From a bar line to the first beat after it, about.
const BAR_LINE: f32 = 1.8;
/// Space between a slur over bar lines and what it goes over, and the highest it rises for that.
const CLEARANCE: f32 = 0.4;
const MOST_HEIGHT: f32 = 6.0;
/// How far from its ends a long slur bends.
const SHOULDER: f32 = 12.0;
/// How many bars before and after a column are searched for the rest of a slur.
const REACH_BARS: usize = 64;

impl Builder<'_, '_> {
    /// `runs`: the shapes of each voice on each staff ([`Builder::voice_runs`]).
    pub(super) fn draw_legato_slurs(&mut self, x: &[f32], width: f32, runs: &[Vec<usize>]) {
        for run in runs {
            let staff = self.cx.layout.staves[self.shapes[run[0]].staff];
            if staff.kind == StaffKind::Slash && self.other_staves_show_notes(staff) {
                continue;
            }
            self.row(self.shapes[run[0]].staff, Row::Notes);
            self.voice_of(run[0]);
            let beat = |s: usize| self.slots[self.shapes[s].slot].beat;
            let mut slurs = Vec::new();
            let mut k = 0;
            while k < run.len() {
                let before = self.slots[self.shapes[run[k]].slot].previous;
                let from_edge = k == 0 && before.is_some_and(|b| b.marks.legato);
                if !from_edge && !beat(run[k]).marks.legato {
                    k += 1;
                    continue;
                }
                let first = k;
                while k + 1 < run.len() && beat(run[k]).marks.legato {
                    k += 1;
                }
                // The last beat's slur goes on if there is a beat for it to go to.
                let last = &self.slots[self.shapes[run[k]].slot];
                let to_edge = last.beat.marks.legato && last.next.is_some();
                slurs.push((first, k, from_edge, to_edge));
                k += 1;
            }
            for (first, last, from_edge, to_edge) in slurs {
                if first < last || from_edge || to_edge {
                    self.legato_slur(staff, x, width, &run[first..=last], (from_edge, to_edge));
                }
            }
        }
        self.display.voice = 0;
    }

    fn other_staves_show_notes(&self, staff: StaffLayout) -> bool {
        let model = &self.cx.layout.model_staves[usize::from(staff.model)];
        model.standard.is_some() || model.tab.is_some()
    }

    /// One slur over `shapes`, which goes on beyond the column's left and right edge if `beyond`
    /// says so.
    fn legato_slur(
        &mut self,
        staff: StaffLayout,
        x: &[f32],
        width: f32,
        shapes: &[usize],
        beyond: (bool, bool),
    ) {
        let tab = staff.kind == StaffKind::Tab;
        let (beats, before) = self.beats_under_slur(self.shapes[shapes[0]].slot);
        let up = tab || beats[0].first_voice;
        let clear = if up { -CLEAR } else { CLEAR };
        let points: Vec<(f32, f32)> = shapes
            .iter()
            .map(|&s| {
                let shape = &self.shapes[s];
                let y = if tab {
                    let frets = self.frets[shape.frets.clone()].iter();
                    frets.map(|f| f.y - 0.6).fold(staff.bottom(), f32::min)
                } else if up {
                    shape.top
                } else {
                    shape.bottom
                };
                (x[self.slots[shape.slot].event], y + clear)
            })
            .collect();
        let role = if tab { color::TAB_NUMBER } else { color::INK };
        let (from, to) = (points[0], points[points.len() - 1]);
        let natural = slur_height(to.0 - from.0);
        if beyond == (false, false) {
            let height = curves::height_over(from, to, up, points.iter().copied(), natural);
            curves::tie(&mut self.display, from, to, height, up, role);
            return;
        }
        // The columns can't see each other's drawing, but all of them can work out this arch over
        // the whole slur, and the parts meet on it at the bar lines.
        let arch = self.arch(staff, &beats, up, clear);
        let mut start = Joint {
            slope: arch.slope(0.0),
            ..Joint::at(from, 0.0)
        };
        let mut end = Joint {
            slope: arch.slope(1.0),
            ..Joint::at(to, 1.0)
        };
        if beyond.0 {
            start = arch.joint(0.0, edge(&arch.places, &beats, before));
        }
        if beyond.1 {
            end = arch.joint(width, edge(&arch.places, &beats, before + shapes.len()));
        }
        curves::part_of_arch(&mut self.display, start, end, &points, up, role);
    }

    /// The beats of the slur over `slot`'s beat, and how many of them come before that beat, also
    /// in the bars around the column (not across the bars of a meter region).
    fn beats_under_slur(&self, slot: usize) -> (Vec<SlurBeat<'_>>, usize) {
        let slot = &self.slots[slot];
        let own = &self.bars[slot.bar];
        let staff = &self.cx.layout.model_staves[slot.model];
        let bars = &self.cx.score.tracks[staff.track].staves[staff.staff].bars;
        // The beats of the voice in the bar `offset` bars on.
        let voice_in = |offset: isize| -> Vec<SlurBeat<'_>> {
            let index = self.index.saturating_add_signed(offset);
            let bar = match offset {
                0 => Some(own.bar),
                _ if own.local || offset.unsigned_abs() > REACH_BARS => None,
                _ if self.index.checked_add_signed(offset).is_none() => None,
                _ => bars.get(index),
            };
            let Some(bar) = bar else {
                return Vec::new();
            };
            let mut voices = bar.voices.iter().filter(|v| !v.beats.is_empty());
            let first = voices.next().map(|v| v.slot);
            let alone = voices.next().is_none();
            let beats = in_voice(bar, slot.voice).map_or(&[][..], |v| &v.beats);
            let beats = beats.iter().filter(|b| b.grace.is_none()).enumerate();
            beats
                .map(|(k, beat)| SlurBeat {
                    beat,
                    bar,
                    index,
                    opens_bar: k == 0,
                    first_voice: alone || first == Some(slot.voice),
                    alone,
                })
                .collect()
        };
        let mut beats = voice_in(0);
        let mut at = beats
            .iter()
            .position(|b| std::ptr::eq(b.beat, slot.beat))
            .unwrap_or(0);
        // Back to where the slur starts …
        let mut offset = 0;
        let mut start = at;
        loop {
            if start == 0 {
                offset -= 1;
                let mut earlier = voice_in(offset);
                if earlier.is_empty() {
                    break;
                }
                start = earlier.len();
                at += start;
                earlier.append(&mut beats);
                beats = earlier;
            }
            if !beats[start - 1].beat.marks.legato {
                break;
            }
            start -= 1;
        }
        // … and on to where it ends.
        let mut offset = 0;
        let mut end = at;
        while beats[end].beat.marks.legato {
            if end + 1 == beats.len() {
                offset += 1;
                let mut later = voice_in(offset);
                if later.is_empty() {
                    break;
                }
                beats.append(&mut later);
            }
            end += 1;
        }
        beats.truncate(end + 1);
        beats.drain(..start);
        (beats, at - start)
    }

    /// The slur as one arch over all its `beats`, at the widths that their durations ask for.
    fn arch(&self, staff: StaffLayout, beats: &[SlurBeat], up: bool, clear: f32) -> Arch {
        let mut places = Vec::with_capacity(beats.len());
        let mut x = 0.0;
        for (k, beat) in beats.iter().enumerate() {
            if k > 0 && beat.opens_bar {
                x += BAR_LINE;
            }
            places.push(x);
            x += ideal_space(beat.beat.bar_fill());
        }
        let ys: Vec<Option<f32>> = beats
            .iter()
            .map(|b| self.outside(staff, b, up).map(|y| y + clear))
            .collect();
        // A rest says nothing about the height.
        let level = |mut ys: std::vec::IntoIter<Option<f32>>| {
            let y = ys.find_map(|y| y);
            y.unwrap_or(if up { staff.top } else { staff.bottom() } + clear)
        };
        let from = level(ys.clone().into_iter());
        let back: Vec<_> = ys.iter().rev().copied().collect();
        let to = level(back.into_iter());
        let mut arch = Arch {
            places,
            from,
            to,
            bulge: if up { -1.0 } else { 1.0 },
        };
        // High enough for the beat that needs most: one height for all bars, so that the slur
        // doesn't go up and down with each of them.
        let height = arch
            .places
            .iter()
            .zip(&ys)
            .filter_map(|(&x, &y)| {
                let t = x / arch.length();
                let over = (y? - (from + (to - from) * t)) * arch.bulge;
                // Near an end no curve gets over anything.
                Some((over + CLEARANCE) / arch.rise(t).0.max(0.5))
            })
            .fold(slur_height(arch.length()), f32::max);
        arch.bulge *= height.min(MOST_HEIGHT);
        arch
    }

    /// About where a beat ends on the slur's side: its outermost note, and a stem that points
    /// there. `None` for a rest.
    fn outside(&self, staff: StaffLayout, beat: &SlurBeat, up: bool) -> Option<f32> {
        let notes = beat.beat.notes.iter();
        if staff.kind == StaffKind::Tab {
            let strings = notes.filter_map(|n| match n.pitch {
                NotePitch::Fretted { string, .. } => Some(string),
                _ => None,
            });
            let line = f32::from(staff.lines.saturating_sub(1).saturating_sub(strings.max()?));
            return Some(staff.top + line * staff.line_spacing - 0.6);
        }
        let model = usize::from(staff.model);
        let key = self.cx.score.master_bars[beat.index].key_signature;
        let slash = super::slash::slashed(beat.beat, staff.kind);
        let positions: Vec<i32> = notes
            .filter_map(|n| match n.pitch {
                _ if slash => Some(4),
                NotePitch::Drum { piece } => {
                    let track = &self.cx.score.tracks[self.cx.layout.model_staves[model].track];
                    let piece = track.instrument.drum_pieces.get(usize::from(piece))?;
                    Some(i32::from(piece.staff_line))
                }
                pitch => {
                    let octave = beat.beat.marks.octave;
                    let written = self.written_in(model, beat.bar, key, pitch, octave);
                    written.map(|(position, _)| position)
                }
            })
            .collect();
        let (&high, &low) = (positions.iter().min()?, positions.iter().max()?);
        let stem_up = match staff.kind {
            _ if !beat.alone => beat.first_voice,
            StaffKind::Slash | StaffKind::Percussion => true,
            _ => low + high > 8,
        };
        let stem = if stem_up == up { STEM_LENGTH } else { 0.5 };
        let outer = if up { high } else { low };
        let y = staff.top + outer as f32 * 0.5;
        Some(if up { y - stem } else { y + stem })
    }
}

/// A beat under a slur, in the column or in a bar beside it.
struct SlurBeat<'a> {
    beat: &'a Beat,
    bar: &'a Bar,
    /// Its master bar.
    index: usize,
    opens_bar: bool,
    /// Its voice is the first of its bar.
    first_voice: bool,
    /// … and the only one.
    alone: bool,
}

/// A whole slur, as every column it is in works it out from the score.
struct Arch {
    /// Where its beats are, from 0 on.
    places: Vec<f32>,
    from: f32,
    to: f32,
    bulge: f32,
}

impl Arch {
    fn length(&self) -> f32 {
        self.places[self.places.len() - 1].max(1.0)
    }

    /// How high the arch is at `t`, from 0 at its ends to 1, and how fast that grows with `t`.
    /// It bends near its ends only, so a long slur is level between them.
    fn rise(&self, t: f32) -> (f32, f32) {
        let bend = (SHOULDER / self.length()).min(0.5);
        let (inside, direction) = if t < 0.5 { (t, 1.0) } else { (1.0 - t, -1.0) };
        let left = (1.0 - inside / bend).max(0.0);
        (1.0 - left * left, direction * 2.0 * left / bend)
    }

    /// How steep it is at `t`, from 0 at its start to 1 at its end.
    fn slope(&self, t: f32) -> f32 {
        (self.to - self.from + self.bulge * self.rise(t).1) / self.length()
    }

    /// The point `place` of the arch, drawn at `x`.
    fn joint(&self, x: f32, place: f32) -> Joint {
        let t = place / self.length();
        Joint {
            x,
            y: self.from + (self.to - self.from) * t + self.bulge * self.rise(t).0,
            slope: self.slope(t),
            t,
        }
    }
}

/// Where the column's edge before beat `k` is on the arch.
fn edge(places: &[f32], beats: &[SlurBeat], k: usize) -> f32 {
    let (before, after) = (places[k - 1], places[k]);
    if beats[k].opens_bar {
        after - BAR_LINE
    } else {
        (before + after) / 2.0
    }
}

/// How high a slur rises over beats of one height.
fn slur_height(length: f32) -> f32 {
    (0.35 + 0.07 * length.max(0.0)).min(1.8)
}

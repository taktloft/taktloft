// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What all tracks of a MIDI file share: its bars, tempo changes, keys and section names.

use model::{
    IdGen, ImportIssue, ImportReport, KeySignature, MasterBar, Section, TempoChange, TripletFeel,
};
use timing::{Rational, TimeSignature};

use crate::rhythm::{Fine, Ruler};
use crate::smf::{Event, File, Kind, meta};
use crate::{Result, damaged};

/// Longer songs are damaged files, or not songs: 20,000 whole notes are eleven hours at 120.
const MAX_WHOLES: u64 = 20_000;
const MAX_BARS: usize = 10_000;
/// Units of [`Fine`] in a tick.
const TICK: Fine = 64;
/// Tempo changes and automation points are placed in this part of a whole note.
const GRID: i64 = 192;

/// Where a master bar is, in the file and in the song.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BarAt {
    pub at: Fine,
    pub start: Rational,
    pub length: Rational,
}

pub(crate) struct Song {
    pub ruler: Ruler,
    pub bars: Vec<BarAt>,
    pub master: Vec<MasterBar>,
    pub sections: Vec<Section>,
    pub tempo: Vec<TempoChange>,
}

/// Text of a meta event: UTF-8, or else the Latin-1 of older files.
pub(crate) fn text(data: &[u8]) -> String {
    let text = match std::str::from_utf8(data) {
        Ok(text) => text.to_string(),
        Err(_) => data.iter().map(|&b| char::from(b)).collect(),
    };
    text.replace(|c: char| c.is_control() && c != '\n' && c != '\r', "")
}

/// A time in ticks as [`Fine`].
pub(crate) fn fine(ticks: u64) -> Fine {
    ticks * TICK
}

pub(crate) fn read(file: &File, ids: &mut IdGen, report: &mut ImportReport) -> Result<Song> {
    let ruler = Ruler {
        whole: fine(u64::from(file.division) * 4),
        tick: TICK,
    };
    let last = file.tracks.iter().filter_map(|t| t.last()).map(|e| e.at);
    if last.max().unwrap_or(0) / (u64::from(file.division) * 4) > MAX_WHOLES {
        return Err(damaged("it is too long"));
    }
    let sounding = file.tracks.iter().flatten();
    let end = sounding
        .filter(|e| matches!(e.kind, Kind::On { .. } | Kind::Off { .. }))
        .map(|e| e.at)
        .max();
    let mut metas: Vec<(Fine, u8, &[u8])> = Vec::new();
    for Event { at, kind } in file.tracks.iter().flatten() {
        if let Kind::Meta { kind, data } = kind {
            metas.push((fine(*at), *kind, data));
        }
    }
    metas.sort_by_key(|m| m.0);
    let of = |wanted: u8| metas.iter().filter(move |m| m.1 == wanted);

    let mut times: Vec<(Fine, TimeSignature)> = Vec::new();
    for &(at, _, data) in of(meta::TIME_SIGNATURE) {
        match *data {
            [numerator @ 1..=99, power @ 0..=6, ..] => times.push((
                at,
                TimeSignature {
                    numerator,
                    denominator: 1 << power,
                },
            )),
            _ => report.add(ImportIssue::Rhythm),
        }
    }
    let bars = bars(ruler, &times, fine(end.unwrap_or(0)), report)?;
    let mut song = Song {
        ruler,
        master: Vec::with_capacity(bars.len()),
        bars: Vec::with_capacity(bars.len()),
        sections: Vec::new(),
        tempo: Vec::new(),
    };
    for (bar, time_signature) in bars {
        song.bars.push(bar);
        song.master.push(MasterBar {
            id: ids.next_id(),
            time_signature,
            key_signature: KeySignature::default(),
            repeat_start: false,
            repeat_end: None,
            alternate_endings: 0,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel: TripletFeel::None,
            double_bar: false,
            free_time: false,
            fermatas: Vec::new(),
            pickup: false,
        });
    }
    let keys = of(meta::KEY_SIGNATURE).filter_map(|&(at, _, data)| match *data {
        [accidentals, minor, ..] => Some((at, accidentals as i8, minor == 1)),
        _ => None,
    });
    song.set_keys(keys);
    for &(at, _, data) in of(meta::MARKER) {
        let name = text(data).trim().to_string();
        let first_bar = nearest(&song.bars, ruler, at);
        let taken = song
            .sections
            .last()
            .is_some_and(|s| s.first_bar >= first_bar);
        if name.is_empty() || first_bar >= song.bars.len() || taken {
            continue;
        }
        song.sections.push(Section {
            id: ids.next_id(),
            first_bar,
            letter: String::new(),
            name,
            groove: None,
        });
    }
    let tempo = of(meta::TEMPO).filter_map(|&(at, _, data)| match *data {
        [a, b, c, ..] => Some((at, u32::from_be_bytes([0, a, b, c]))),
        _ => None,
    });
    song.tempo = song.tempo_changes(tempo.collect(), ids, report);
    Ok(song)
}

/// The bars up to `end`, at least one. A time signature inside a bar cuts that bar short.
fn bars(
    ruler: Ruler,
    times: &[(Fine, TimeSignature)],
    end: Fine,
    report: &mut ImportReport,
) -> Result<Vec<(BarAt, TimeSignature)>> {
    let mut found = Vec::new();
    let (mut at, mut start) = (0, Rational::ZERO);
    let units = |time: TimeSignature| {
        ruler.whole / Fine::from(time.denominator.max(1)) * Fine::from(time.numerator)
    };
    while found.is_empty() || at < end {
        if found.len() >= MAX_BARS {
            return Err(damaged("it has too many bars"));
        }
        let next = times.partition_point(|t| t.0 <= at);
        let current = next.checked_sub(1).and_then(|i| times.get(i));
        let mut time = current.map_or(
            TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            |t| t.1,
        );
        if let Some(&(change, _)) = times.get(next)
            && change < at + units(time)
        {
            let short = [4u8, 8, 16, 32, 64].into_iter().find_map(|denominator| {
                let unit = ruler.whole / Fine::from(denominator);
                let count = (change - at + unit / 2) / unit;
                let exact = (count * unit).abs_diff(change - at) < ruler.tick;
                let numerator = u8::try_from(count).ok().filter(|n| (1..=99).contains(n))?;
                exact.then_some(TimeSignature {
                    numerator,
                    denominator,
                })
            });
            match short {
                Some(short) => time = short,
                None => report.add(ImportIssue::Rhythm),
            }
        }
        let length = time.bar_length();
        found.push((BarAt { at, start, length }, time));
        at += units(time);
        start += length;
    }
    Ok(found)
}

/// The bar whose start is nearest to `at`; behind the last one if that is its end.
fn nearest(bars: &[BarAt], ruler: Ruler, at: Fine) -> usize {
    let index = bars.partition_point(|b| b.at <= at).saturating_sub(1);
    bars.get(index).map_or(0, |bar| {
        let length = (bar.length.to_f64() * ruler.whole as f64) as Fine;
        index + usize::from((at - bar.at) * 2 > length)
    })
}

impl Song {
    /// Key signatures (time, accidentals, minor) in the order of their times. Each holds until
    /// the next one. The bars are gone through once, however many there are.
    fn set_keys(&mut self, keys: impl Iterator<Item = (Fine, i8, bool)>) {
        let mut done = 0;
        let mut key = KeySignature::default();
        let mut fill = |from: &mut usize, to: usize, key: KeySignature| {
            for bar in self.master.iter_mut().take(to).skip(*from) {
                bar.key_signature = key;
            }
            *from = to.max(*from);
        };
        for (at, accidentals, minor) in keys {
            fill(&mut done, nearest(&self.bars, self.ruler, at), key);
            key = KeySignature {
                accidentals: accidentals.clamp(-7, 7),
                minor,
            };
        }
        fill(&mut done, usize::MAX, key);
    }

    /// The bar and the offset in it of a time in the file, on a fine grid; `None` behind the
    /// last bar.
    pub fn place(&self, at: Fine) -> Option<(usize, Rational)> {
        let index = self.bars.partition_point(|b| b.at <= at).checked_sub(1)?;
        let bar = self.bars.get(index)?;
        let grid = GRID as u64;
        let steps = ((at - bar.at) * grid * 2 + self.ruler.whole) / (self.ruler.whole * 2);
        let offset = Rational::new(i64::try_from(steps).ok()?, GRID);
        if offset < bar.length {
            Some((index, offset))
        } else {
            (index + 1 < self.bars.len()).then_some((index + 1, Rational::ZERO))
        }
    }

    fn tempo_changes(
        &self,
        changes: Vec<(Fine, u32)>,
        ids: &mut IdGen,
        report: &mut ImportReport,
    ) -> Vec<TempoChange> {
        let mut points: Vec<Point> = Vec::new();
        for (at, microseconds) in changes {
            let exact = 60e6 / f64::from(microseconds.max(1));
            let tempo = exact.clamp(5.0, 1000.0);
            if tempo != exact {
                report.add(ImportIssue::Tempo);
            }
            let Some((bar, offset)) = self.place(at) else {
                continue;
            };
            let start = self.bars.get(bar).map_or(Rational::ZERO, |b| b.start);
            let point = Point {
                bar,
                offset,
                at: (start + offset).to_f64(),
                // Microseconds are a little off the tempo somebody typed.
                tempo: (tempo * 100.0).round() / 100.0,
            };
            match points.last_mut() {
                Some(last) if last.at >= point.at => *last = point,
                _ => points.push(point),
            }
        }
        // The same tempo again changes nothing, except where a ramp starts.
        let mut before = None;
        let mut next = points
            .iter()
            .skip(1)
            .map(|p| p.at)
            .collect::<Vec<_>>()
            .into_iter();
        points.retain(|point| {
            let starts = next.next().is_some_and(|next| next - point.at <= RAMP_STEP);
            before.replace(point.tempo) != Some(point.tempo) || starts
        });
        if points.first().is_none_or(|p| p.at > 0.0) {
            points.insert(
                0,
                Point {
                    bar: 0,
                    offset: Rational::ZERO,
                    at: 0.0,
                    tempo: 120.0,
                },
            );
        }
        ramps(&points)
            .into_iter()
            .map(|(point, ramp_to_next)| TempoChange {
                id: ids.next_id(),
                bar: point.bar,
                offset: point.offset,
                quarters_per_minute: point.tempo,
                beats_per_minute: point.tempo,
                beat_unit: Rational::new(1, 4),
                ramp_to_next,
                text: String::new(),
            })
            .collect()
    }
}

/// A tempo from a place on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    bar: usize,
    offset: Rational,
    /// Whole notes from the start.
    at: f64,
    tempo: f64,
}

/// Steps closer together than this many whole notes are a ramp, if there are enough of them and
/// they lie on a line.
const RAMP_STEP: f64 = 1.0 / 16.0;
const RAMP_POINTS: usize = 4;

/// The points without those inside a ramp, and whether each leads to the next.
fn ramps(points: &[Point]) -> Vec<(Point, bool)> {
    let mut found = Vec::new();
    let mut index = 0;
    while let Some(&from) = points.get(index) {
        // The slopes of the lines from `from` that all points so far are close to.
        let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
        let mut last = index;
        let mut before = from.at;
        for (next, point) in points.iter().enumerate().skip(index + 1) {
            let run = point.at - from.at;
            let slack = 0.02 + from.tempo * 1e-4;
            let slope = (point.tempo - from.tempo) / run;
            if point.at - before > RAMP_STEP + 1e-9 || slope < low || slope > high {
                break;
            }
            low = low.max((point.tempo - slack - from.tempo) / run);
            high = high.min((point.tempo + slack - from.tempo) / run);
            before = point.at;
            last = next;
        }
        let ramp = last - index + 1 >= RAMP_POINTS;
        found.push((from, ramp));
        index = if ramp { last } else { index + 1 };
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(division: u16, end: u64, metas: &[(u64, u8, &[u8])]) -> (Song, ImportReport) {
        let mut track: Vec<Event> = metas
            .iter()
            .map(|&(at, kind, data)| Event {
                at,
                kind: Kind::Meta {
                    kind,
                    data: data.to_vec(),
                },
            })
            .collect();
        track.push(Event {
            at: end,
            kind: Kind::Off { channel: 0, key: 1 },
        });
        let file = File {
            format: 1,
            division,
            tracks: vec![track],
        };
        let mut report = ImportReport::default();
        let song = read(&file, &mut IdGen::default(), &mut report).unwrap();
        (song, report)
    }

    fn times(song: &Song) -> Vec<String> {
        song.master
            .iter()
            .map(|b| b.time_signature.to_string())
            .collect()
    }

    #[test]
    fn a_time_signature_inside_a_bar_cuts_it_short() {
        let (found, report) = song(96, 1000, &[(0, 0x58, &[3, 2, 24, 8]), (384, 0x58, &[7, 3])]);
        assert_eq!(times(&found), ["3/4", "1/4", "7/8", "7/8"]);
        assert!(report.is_empty());
        let (found, report) = song(96, 400, &[(100, 0x58, &[3, 2, 24, 8]), (0, 0x58, &[0, 2])]);
        assert_eq!(times(&found), ["4/4", "3/4"]);
        assert_eq!(report.count(ImportIssue::Rhythm), 2);
    }

    #[test]
    fn markers_and_keys_go_to_the_nearest_bar() {
        let metas: [(u64, u8, &[u8]); 5] = [
            (0, 6, b"Intro"),
            (380, 6, b"Verse"),
            (390, 6, b"again"),
            (384, 0x59, &[0xFE, 1]),
            (9000, 6, b"End"),
        ];
        let (found, _) = song(96, 1000, &metas);
        let names: Vec<(usize, &str)> = found
            .sections
            .iter()
            .map(|s| (s.first_bar, s.name.as_str()))
            .collect();
        assert_eq!(names, [(0, "Intro"), (1, "Verse")]);
        let keys: Vec<i8> = found
            .master
            .iter()
            .map(|b| b.key_signature.accidentals)
            .collect();
        assert_eq!(keys, [0, -2, -2]);
    }

    /// Every bar is written once, not once per key signature before it: with 5,000 bars and
    /// 300,000 key signatures that would take minutes.
    #[test]
    fn many_key_signatures_are_no_work() {
        let bar = 4 * 96;
        let keys: Vec<[u8; 2]> = (0..300_000u32).map(|k| [(k % 8) as u8, 0]).collect();
        let metas: Vec<(u64, u8, &[u8])> = keys
            .iter()
            .enumerate()
            .map(|(k, key)| (k as u64 / 60 * bar, 0x59, &key[..]))
            .collect();
        let (found, _) = song(96, 5_000 * bar, &metas);
        assert_eq!(found.master.len(), 5_000);
        for (index, bar) in found.master.iter().enumerate() {
            // The last of the bar's 60.
            let expected = (index * 60 + 59) % 8;
            assert_eq!(bar.key_signature.accidentals, expected as i8, "{index}");
        }
    }

    #[test]
    fn steps_on_a_line_are_a_ramp() {
        let data = |tempo: f64| ((60e6 / tempo).round() as u32).to_be_bytes();
        let mut steps = vec![(0u64, data(100.0))];
        steps.extend((0..=32).map(|k| (384 + k * 6, data(100.0 + k as f64))));
        steps.push((960, data(90.0)));
        let metas: Vec<(u64, u8, &[u8])> =
            steps.iter().map(|(at, d)| (*at, 0x51, &d[1..])).collect();
        let (found, report) = song(96, 1000, &metas);
        let tempo: Vec<(usize, Rational, f64, bool)> = found
            .tempo
            .iter()
            .map(|t| (t.bar, t.offset, t.quarters_per_minute, t.ramp_to_next))
            .collect();
        let zero = Rational::ZERO;
        let expected = [
            (0, zero, 100.0, false),
            (1, zero, 100.0, true),
            (1, Rational::new(1, 2), 132.0, false),
            (2, Rational::new(1, 2), 90.0, false),
        ];
        assert_eq!(tempo, expected);
        assert!(report.is_empty());
    }

    #[test]
    fn a_song_without_an_end_is_refused() {
        let file = |at| File {
            format: 0,
            division: 1,
            tracks: vec![vec![Event {
                at,
                kind: Kind::Off { channel: 0, key: 1 },
            }]],
        };
        let read = |at| {
            read(
                &file(at),
                &mut IdGen::default(),
                &mut ImportReport::default(),
            )
        };
        assert!(read(1 << 40).is_err());
        assert!(read(39_999).is_ok());
        assert!(read(60_000).is_err());
    }
}

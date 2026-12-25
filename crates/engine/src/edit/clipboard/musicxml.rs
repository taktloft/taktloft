// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A clip as MusicXML for other notation programs, and MusicXML text from them as a clip (#155).
//! Both go through the song that the files' exporter and importer work on.

use io_musicxml::Staves;
use model::{
    Bar, BarClef, Beat, DrumPiece, Id, IdGen, LocalBar, MasterBar, MasterBarProperties,
    MeterRegion, NotePitch, Score, Staff, TempoChange, Track, Voice,
};
use timing::{Rational, TimeSignature};

use super::write::{plain, rests};
use super::{Clip, ClipStaff, NONE_ID, copy};
use crate::edit::Selection;
use crate::edit::cursor::staff_of;
use crate::edit::selection::master_of;

/// The time signature of a bar of this length, or of the next longer one that has any.
fn signature(length: Rational) -> TimeSignature {
    let (unit, count) = [4, 8, 16, 32, 64]
        .into_iter()
        .map(|unit: i64| (unit, length * Rational::integer(unit)))
        .find(|(unit, count)| count.den() == 1 || *unit == 64)
        .map_or((4, 4), |(unit, count)| {
            (unit, (count.num() + count.den() - 1) / count.den())
        });
    TimeSignature {
        numerator: count.clamp(1, 255) as u8,
        denominator: unit as u8,
    }
}

/// The beats of a voice in `[from, to)`, with rests where the clip has nothing.
fn filled(list: &[(Rational, Beat)], from: Rational, to: Rational, ids: &mut IdGen) -> Vec<Beat> {
    let mut found: Vec<Beat> = Vec::new();
    let mut at = from;
    for (onset, beat) in list.iter().filter(|(o, _)| *o >= from && *o < to) {
        if *onset > at {
            found.extend(rests(*onset - at, &plain()));
        }
        at = *onset + beat.bar_fill();
        found.push(beat.clone());
    }
    for beat in &mut found {
        beat.id = ids.next_id();
        for note in &mut beat.notes {
            note.id = ids.next_id();
        }
    }
    found
}

fn bar(source: &ClipStaff, clef: BarClef, from: Rational, to: Rational, ids: &mut IdGen) -> Bar {
    let voices = source.voices.iter().enumerate().map(|(slot, list)| Voice {
        slot: slot as u8,
        beats: filled(list, from, to, ids),
    });
    Bar {
        simile: None,
        clef_octave: clef.octave,
        clef: clef.clef,
        voices: voices.filter(|v| !v.beats.is_empty()).collect(),
    }
}

/// The clip as a song of its own: its bars, tracks and tempo changes.
fn song(score: &Score, selection: &Selection, clip: &Clip) -> Option<Score> {
    let ids = &mut IdGen::default();
    let first = master_of(score, selection.start_bar)?;
    let last = master_of(score, selection.end_bar)?;
    let first = first.min(last);
    // Beats of a staff with bars of its own can be longer than the clip.
    let beats = clip.staves.iter().flat_map(|s| s.voices.iter().flatten());
    let length = beats.fold(clip.length, |end, (at, beat)| {
        end.max(*at + beat.bar_fill())
    });
    let inner = clip.bar_lines.iter().filter(|&&line| line < length);
    let lines: Vec<Rational> = [Rational::ZERO]
        .into_iter()
        .chain(inner.copied())
        .chain([length])
        .collect();
    let mut master_bars = Vec::new();
    for (index, line) in lines.windows(2).enumerate() {
        let id = ids.next_id();
        master_bars.push(match clip.master.get(index) {
            Some(properties) if clip.whole_bars => {
                MasterBar::with_properties(id, properties.clone())
            }
            _ => {
                let part = MasterBarProperties {
                    time_signature: signature(line[1] - line[0]),
                    repeat_start: false,
                    repeat_end: None,
                    alternate_endings: 0,
                    targets: Vec::new(),
                    jumps: Vec::new(),
                    double_bar: false,
                    free_time: false,
                    fermatas: Vec::new(),
                    pickup: false,
                    ..score.master_bars.get(first + index)?.properties()
                };
                MasterBar::with_properties(id, part)
            }
        });
    }
    let ends = (master_bars.first()?.id, master_bars.last()?.id);
    let mut tracks: Vec<Track> = Vec::new();
    let mut before: Option<Id> = None;
    let sources = selection
        .staves
        .iter()
        .filter_map(|&id| staff_of(score, id));
    for ((track, staff), source) in sources.zip(&clip.staves) {
        if before != Some(track.id) {
            before = Some(track.id);
            tracks.push(Track {
                id: ids.next_id(),
                name: track.name.clone(),
                short_name: track.short_name.clone(),
                color: track.color,
                instrument: track.instrument.clone(),
                staves: Vec::new(),
                drum_lanes: None,
                notation: track.notation,
                humanize: track.humanize,
            });
        }
        let clef = |index: usize| {
            staff
                .bars
                .get(first + index)
                .map(Bar::bar_clef)
                .unwrap_or_default()
        };
        let bars = lines
            .windows(2)
            .enumerate()
            .map(|(index, line)| bar(source, clef(index), line[0], line[1], ids));
        let bars = bars.collect();
        let regions = own_bars(source, clef(0), &lines, ends, ids);
        tracks.last_mut()?.staves.push(Staff {
            id: ids.next_id(),
            tuning: source.tuning.clone(),
            capo_fret: source.capo,
            bars,
            regions: regions.into_iter().collect(),
            chords: source.chords.clone(),
        });
    }
    let changes = clip.tempo.iter().filter_map(|(at, tempo)| {
        let bar = lines.partition_point(|line| line <= at).checked_sub(1)?;
        let offset = *at - *lines.get(bar)?;
        Some(TempoChange {
            id: ids.next_id(),
            bar,
            offset,
            quarters_per_minute: tempo.quarters_per_minute,
            beats_per_minute: tempo.beats_per_minute,
            beat_unit: tempo.beat_unit,
            ramp_to_next: tempo.ramp_to_next,
            text: tempo.text.clone(),
        })
    });
    let tempo_changes = changes.filter(|c| c.bar < master_bars.len()).collect();
    Some(Score {
        master_bars,
        tracks,
        tempo_changes,
        ..Score::default()
    })
}

/// If notes of the staff go over the clip's bar lines, it has bars of its own there: they become
/// one region, cut where no note is; the exporter ties its notes over the bar lines.
fn own_bars(
    source: &ClipStaff,
    clef: BarClef,
    lines: &[Rational],
    (first_bar, last_bar): (Id, Id),
    ids: &mut IdGen,
) -> Option<MeterRegion> {
    let beats = || source.voices.iter().flatten();
    let over = |line: Rational| beats().any(|(at, b)| *at < line && *at + b.bar_fill() > line);
    let end = *lines.last()?;
    let inner = lines.get(1..lines.len() - 1)?;
    if !inner.iter().any(|&line| over(line)) {
        return None;
    }
    let mut cuts = vec![Rational::ZERO];
    let starts = beats()
        .map(|(at, _)| *at)
        .filter(|&at| at > Rational::ZERO && at < end);
    let mut starts: Vec<Rational> = starts.collect();
    starts.sort_unstable();
    starts.dedup();
    for at in starts {
        let last = cuts.last().copied().unwrap_or(Rational::ZERO);
        // A length that a time signature can say.
        let whole = signature(at - last).bar_length() == at - last;
        if whole && !over(at) && (inner.contains(&at) || at - last >= Rational::integer(1)) {
            cuts.push(at);
        }
    }
    cuts.push(end);
    // Longer than any time signature.
    let short = |c: &[Rational]| signature(c[1] - c[0]).bar_length() < c[1] - c[0];
    if cuts.windows(2).any(short) {
        return None;
    }
    let bars = cuts.windows(2).map(|cut| LocalBar {
        id: ids.next_id(),
        time_signature: signature(cut[1] - cut[0]),
        bar: bar(source, clef, cut[0], cut[1], ids),
    });
    let bars = bars.collect();
    Some(MeterRegion {
        id: ids.next_id(),
        first_bar,
        last_bar,
        bars,
    })
}

/// The most beats a copy also writes as MusicXML (#758). A copy has to have it ready, wanted or
/// not, and a thousand beats take about 5 ms; whoever wants more in another program saves a file.
pub(in crate::edit) const MOST_BEATS: usize = 1000;

/// The clip that was copied from `selection` as a MusicXML document; none if it is a large one.
pub(crate) fn write(score: &Score, selection: &Selection, clip: &Clip) -> Option<String> {
    let voices = clip.staves.iter().flat_map(|s| &s.voices);
    if voices.map(Vec::len).sum::<usize>() > MOST_BEATS {
        return None;
    }
    let song = song(score, selection, clip)?;
    io_musicxml::export(song, None, Staves::Shown, &mut |_| true)
}

/// The drum kit of each staff of a clip from another program: its pieces have other numbers
/// than in the song's kits.
pub(super) type Kits = Vec<Vec<DrumPiece>>;

/// Gives the drum notes the numbers of the kits they are pasted into (`pairs`: the clip's staff
/// and the score's). A sound the kit doesn't have is left out; the number says how many notes.
pub(super) fn fit_drums(
    clip: &Clip,
    kits: &Kits,
    score: &Score,
    pairs: &[(usize, Id)],
) -> (Clip, usize) {
    let mut clip = clip.clone();
    let mut dropped = 0;
    for (index, (staff, kit)) in clip.staves.iter_mut().zip(kits).enumerate() {
        let target = pairs.iter().find(|(from, _)| *from == index);
        let Some((track, _)) = target.and_then(|&(_, id)| staff_of(score, id)) else {
            continue;
        };
        let there = &track.instrument.drum_pieces;
        let fits = |piece: u16| -> Option<u16> {
            let piece = kit.get(usize::from(piece))?;
            let same = |p: &DrumPiece| p.midi_note == piece.midi_note;
            let named = there.iter().position(|p| same(p) && p.name == piece.name);
            let found = named.or_else(|| there.iter().position(same))?;
            u16::try_from(found).ok()
        };
        for (_, beat) in staff.voices.iter_mut().flatten() {
            let before = beat.notes.len();
            beat.notes.retain_mut(|note| match &mut note.pitch {
                NotePitch::Drum { piece } => fits(*piece).map(|p| *piece = p).is_some(),
                _ => true,
            });
            dropped += before - beat.notes.len();
        }
    }
    (clip, dropped)
}

/// A MusicXML document as a clip of its notes. They go where the cursor is, like a part of a
/// bar: the bars of the other song stay there.
pub(super) fn read(text: &str) -> Option<(Clip, Kits)> {
    if !io_musicxml::is_musicxml(text.as_bytes()) {
        return None;
    }
    let score = io_musicxml::import_text(text).ok()?.score;
    let staves = score.tracks.iter().flat_map(|t| &t.staves);
    let everything = Selection {
        start_bar: score.master_bars.first()?.id,
        start_beat: None,
        end_bar: score.master_bars.last()?.id,
        end_beat: None,
        staves: staves.map(|s| s.id).collect(),
        voices: 0b1111,
        pieces: None,
        notes: None,
        whole_bars: false,
        whole_tracks: false,
    };
    let mut clip = copy(&score, &everything).ok()?;
    for beat in clip
        .staves
        .iter_mut()
        .flat_map(|s| s.voices.iter_mut().flatten())
    {
        beat.1.id = NONE_ID;
    }
    let tracks = score.tracks.iter();
    let kits = tracks.flat_map(|t| t.staves.iter().map(|_| t.instrument.drum_pieces.clone()));
    Some((clip, kits.collect()))
}

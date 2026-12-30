// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! From a MIDI file to a score: voices, note values, strings and frets.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use fingering::{Refinger, Stats, tuning_for};
use model::{
    AutomationLane, AutomationPoint, AutomationTarget, Bar, Beat, BeatMarks, Clef, CurveShape,
    Duration, Dynamic, GpSound, IdGen, ImportIssue, ImportReport, Instrument, InstrumentKind, Meta,
    Notation, Note, NoteEffects, NotePitch, Score, Staff, Track, Voice,
};
use timing::Rational;

use crate::rhythm::{Fit, Window, split, windows};
use crate::smf::{self, Event, File, Kind, meta};
use crate::song::{self, Song, fine, text};
use crate::tracks::{Raw, Source, entry, has_two_staves, sources};
use crate::{Import, Result, damaged};

/// More tracks or notes than this is not a song. A note held over many bars counts once per bar.
const MAX_TRACKS: usize = 256;
const MAX_NOTES: usize = 2_000_000;
const MAX_POINTS: usize = 100_000;

/// Voices of a staff: a guitar has a melody and a bass, and lets the rest ring.
const VOICES: usize = 4;
const FRETTED_VOICES: usize = 2;

/// A note that ends less than this before the next one was only played shorter.
const LEGATO_GAP: (i64, i64) = (1, 8);

/// Imports a MIDI file from its bytes.
pub fn import(file: &[u8]) -> Result<Import> {
    let file = smf::read(file)?;
    let mut ids = IdGen::default();
    let mut report = ImportReport::default();
    let song = song::read(&file, &mut ids, &mut report)?;
    let (sources, unsung) = sources(&file);
    report.add_many(ImportIssue::Lyrics, unsung);
    let instruments = join_staves(sources);
    if instruments.len() > MAX_TRACKS {
        return Err(damaged("it has too many tracks"));
    }
    let mut importer = Importer {
        song: &song,
        ids,
        report,
        notes: 0,
        points: song.tempo.len(),
        automation: Vec::new(),
    };
    let mut tracks = Vec::with_capacity(instruments.len());
    for staves in instruments {
        let track = importer.track(staves, tracks.len())?;
        tracks.push(track);
    }
    let Importer {
        report, automation, ..
    } = importer;
    let mut score = Score {
        meta: song_info(&file),
        master_bars: song.master,
        sections: song.sections,
        tempo_changes: song.tempo,
        automation,
        tracks,
        mixer: Default::default(),
        stylesheet: Default::default(),
    };
    find_pickup(&mut score);
    Ok(Import { score, report })
}

/// MIDI has no pickup bars: a first bar shorter than the second one is what programs write for
/// one, as long as there are notes in it.
fn find_pickup(score: &mut Score) {
    let [first, second, ..] = score.master_bars.as_mut_slice() else {
        return;
    };
    let (own, next) = (first.time_signature, second.time_signature);
    let bars = score.tracks.iter().flat_map(|t| &t.staves);
    let mut beats = bars.filter_map(|s| s.bars.first()).flat_map(|b| b.beats());
    if own.bar_length() >= next.bar_length() || beats.all(|b| b.is_rest()) {
        return;
    }
    (first.time_signature, first.pickup) = (next, true);
    if score.bar_length(0) != own.bar_length()
        && let Some(first) = score.master_bars.first_mut()
    {
        (first.time_signature, first.pickup) = (own, false);
    }
}

/// The first chunk names the song, if it isn't an instrument's.
fn song_info(file: &File) -> Meta {
    let first = file.tracks.first().map_or(&[][..], Vec::as_slice);
    let label = |wanted: u8| {
        let mut texts = first.iter().filter_map(|e| match &e.kind {
            Kind::Meta { kind, data } if *kind == wanted => Some(text(data).trim().to_string()),
            _ => None,
        });
        texts.find(|t| !t.is_empty()).unwrap_or_default()
    };
    let played = |e: &Event| matches!(e.kind, Kind::On { .. } | Kind::Program { .. });
    Meta {
        title: if file.format == 1 && first.iter().any(played) {
            String::new()
        } else {
            label(meta::NAME)
        },
        copyright: label(meta::COPYRIGHT),
        ..Meta::default()
    }
}

/// Puts the staves of one instrument together: chunks after each other with the same name on
/// the same channel, as Taktloft writes them, or a piano part that needs both.
fn join_staves(sources: Vec<Source>) -> Vec<Vec<Source>> {
    let mut found: Vec<Vec<Source>> = Vec::new();
    for source in sources {
        if let Some([upper]) = found.last_mut().map(Vec::as_mut_slice)
            && !source.drums
            && !source.name.is_empty()
            && source.chunk != upper.chunk
            && (&source.name, source.port, source.channel, source.program)
                == (&upper.name, upper.port, upper.channel, upper.program)
            && let Some(staves) = found.last_mut()
        {
            staves.push(source);
            continue;
        }
        found.push(vec![source]);
    }
    for staves in &mut found {
        if let [source] = &mut staves[..]
            && !source.drums
            && has_two_staves(source.program)
            && source.notes.iter().any(|n| n.key < 53)
            && source.notes.iter().any(|n| n.key > 67)
        {
            let all = std::mem::take(&mut source.notes);
            let (upper, lower) = all.into_iter().partition(|n| n.key >= 60);
            source.notes = upper;
            let lower = Source {
                notes: lower,
                name: source.name.clone(),
                wheels: std::mem::take(&mut source.wheels),
                ..Source::default()
            };
            staves.push(lower);
        }
    }
    found
}

/// Notes that start and end together, in song time.
#[derive(Clone, Debug)]
struct Chord {
    start: Rational,
    end: Rational,
    notes: Vec<Raw>,
    /// A later chord cut it short: it rings on.
    rings: bool,
}

impl Chord {
    /// Whether all its notes are lower than those of `other`.
    fn is_below(&self, other: &Chord) -> bool {
        let highest = self.notes.iter().map(|n| n.key).max();
        highest < other.notes.iter().map(|n| n.key).min()
    }

    /// Takes the notes it doesn't have yet from `other`.
    fn join(&mut self, other: Chord) {
        for note in other.notes {
            if self.notes.iter().all(|n| n.key != note.key) {
                self.notes.push(note);
            }
        }
        self.rings = true;
    }
}

struct Importer<'a> {
    song: &'a Song,
    ids: IdGen,
    report: ImportReport,
    notes: usize,
    points: usize,
    automation: Vec<AutomationLane>,
}

impl Importer<'_> {
    fn track(&mut self, sources: Vec<Source>, index: usize) -> Result<Track> {
        let Some(first) = sources.first() else {
            return Err(damaged("a track without a staff"));
        };
        let keys = || sources.iter().flat_map(|s| s.notes.iter().map(|n| n.key));
        let (lowest, highest) = (keys().min().unwrap_or(60), keys().max().unwrap_or(60));
        let tuning = if first.drums || sources.len() > 1 {
            None
        } else {
            tuning_for(first.program, lowest, highest)
        };
        let kind = match &tuning {
            _ if first.drums => InstrumentKind::Drums,
            Some(_) => InstrumentKind::Fretted,
            None => InstrumentKind::Pitched,
        };
        if first.program_changes > 0 {
            self.report
                .add_many(ImportIssue::SoundChanges, first.program_changes);
        }
        let id = self.ids.next_id();
        let (mixer_volume, mixer_pan) = self.mixer(first, id)?;
        let instrument = Instrument {
            kind,
            gp_type: if first.drums {
                "drumKit"
            } else {
                entry(first.program).gp_type()
            }
            .to_string(),
            midi_program: if first.drums { 0 } else { first.program },
            midi_bank: if first.drums {
                first.program
            } else {
                first.bank
            },
            drum_pieces: if first.drums {
                model::drums::import_kit()
            } else {
                Vec::new()
            },
            pickup: None,
            gp_sound: GpSound {
                mixer_volume,
                mixer_pan,
                ..GpSound::default()
            },
        };
        let name = first.name.clone();
        let mut staves = Vec::with_capacity(sources.len());
        for (index, source) in sources.iter().enumerate() {
            let clef = clef(kind, source, index);
            let bars = self.bars(source, kind, tuning.as_deref(), clef)?;
            staves.push(Staff {
                id: self.ids.next_id(),
                tuning: tuning.clone().unwrap_or_default(),
                capo_fret: 0,
                bars,
                regions: Vec::new(),
                chords: Vec::new(),
            });
        }
        // The staves share their channel, so one says what the pedal does.
        let pedal = sources.iter().map(|s| &s.pedal[..]);
        self.pedal(pedal.max_by_key(|p| p.len()), &instrument, &mut staves);
        let colors = model::instruments::TRACK_COLORS;
        Ok(Track {
            id,
            name,
            short_name: String::new(),
            color: colors
                .get(index % colors.len())
                .copied()
                .unwrap_or_default(),
            instrument,
            staves,
            drum_lanes: None,
            notation: Notation::default(),
            humanize: Default::default(),
        })
    }

    fn pedal(&mut self, values: Option<&[(u64, u8)]>, of: &Instrument, staves: &mut [Staff]) {
        let mut down = false;
        let mut moves = Vec::new();
        let mut lifted: Option<u64> = None;
        for &(at, value) in values.unwrap_or_default() {
            if (value >= 64) != down {
                down = !down;
                // A foot is a moment late when it goes down again: that is one change.
                let soon = |lift: &u64| fine(at - lift) < self.song.ruler.whole / 16;
                let at = lifted.filter(|lift| down && soon(lift)).unwrap_or(at);
                lifted = (!down).then_some(at);
                let place = self.song.place(fine(at));
                moves.extend(place.map(|(bar, offset)| (bar, offset, down)));
            }
        }
        if of.has_pedal() {
            let lengths: Vec<Rational> = self.song.bars.iter().map(|bar| bar.length).collect();
            let lost = model::write_pedal(staves, &lengths, moves);
            self.report.add_many(ImportIssue::Pedal, lost);
        } else if !moves.is_empty() {
            self.report.add(ImportIssue::Pedal);
        }
    }

    // ---- Volume and pan ---------------------------------------------------------------------

    /// The fader and the pan the track starts with; later changes become automation.
    fn mixer(&mut self, source: &Source, track: model::Id) -> Result<(Option<f32>, Option<f32>)> {
        let start = |values: &[(u64, u8)]| values.first().map(|v| v.1);
        // A track that fades in from silence starts at its loudest, turned down.
        let fader =
            start(&source.volume)
                .filter(|&v| v > 0)
                .or(source.volume.iter().map(|v| v.1).max());
        let of = |value: u8| f32::from(value) / 127.0;
        let zero = fader.map_or(0.0, |v| model::db_from_gp_fader(of(v)));
        let target = AutomationTarget::TrackVolume(track);
        self.lane(target, &source.volume, |v| {
            model::db_from_gp_fader(of(v)) - zero
        })?;
        let pan = |v: u8| (f32::from(v) - 64.0) / 63.0;
        self.lane(AutomationTarget::TrackPan(track), &source.pan, pan)?;
        Ok((fader.map(of), start(&source.pan).map(|v| pan(v).max(-1.0))))
    }

    fn lane(
        &mut self,
        target: AutomationTarget,
        values: &[(u64, u8)],
        value: impl Fn(u8) -> f32,
    ) -> Result<()> {
        let (low, high) = target.range();
        let mut points: Vec<AutomationPoint> = Vec::new();
        let place = |at: u64| self.song.place(fine(at));
        // The value before the first change counts from the start.
        let first = values
            .iter()
            .take(1)
            .map(|v| (Some((0, Rational::ZERO)), v.1));
        let later = values.iter().skip(1).map(|v| (place(v.0), v.1));
        for (at, raw) in first.chain(later) {
            let Some((bar, offset)) = at else { continue };
            let value = value(raw).clamp(low, high);
            match points.last_mut() {
                Some(last) if (last.bar, last.offset) == (bar, offset) => last.value = value,
                Some(last) if last.value == value => {}
                _ => points.push(AutomationPoint {
                    id: self.ids.next_id(),
                    bar,
                    offset,
                    value,
                    shape: CurveShape::Step,
                }),
            }
        }
        self.points += points.len();
        if self.points > MAX_POINTS {
            return Err(damaged("it has too many volume and pan changes"));
        }
        if points.iter().any(|p| p.value != target.neutral()) && points.len() > 1
            || points
                .first()
                .is_some_and(|p| target.is_volume() && p.value != 0.0)
        {
            let id = self.ids.next_id();
            self.automation.push(AutomationLane { id, target, points });
        }
        Ok(())
    }

    // ---- Notes ------------------------------------------------------------------------------

    fn bars(
        &mut self,
        source: &Source,
        kind: InstrumentKind,
        tuning: Option<&[u8]>,
        clef: Clef,
    ) -> Result<Vec<Bar>> {
        let drums = kind == InstrumentKind::Drums;
        let starts: Vec<u64> = source.notes.iter().map(|n| fine(n.start)).collect();
        let mut ends: Vec<u64> = source.notes.iter().map(|n| fine(n.end)).collect();
        ends.sort_unstable();
        if drums {
            // A drum's note-off means nothing.
            ends.clear();
        }
        let song = self.song;
        let grid: Vec<Vec<Window>> = song
            .bars
            .iter()
            .map(|b| windows(song.ruler, (b.at, b.start), b.length, &starts, &ends))
            .collect();
        let guessed = grid.iter().flatten().filter(|w| w.fit == Fit::Guess);
        self.report.add_many(ImportIssue::Rhythm, guessed.count());
        let mut chords = self.chords(source, &grid, drums);
        // By their start; of those that start together the highest first.
        chords.sort_by_key(|c| (c.start, Reverse(c.notes.iter().map(|n| n.key).max())));
        let voices = match kind {
            InstrumentKind::Drums => vec![chords],
            InstrumentKind::Fretted => ring_or_hold(chords),
            InstrumentKind::Pitched => share_voices(chords, VOICES),
        };
        let mut lyrics = self.lyrics(source);
        let mut bars: Vec<Bar> = song
            .bars
            .iter()
            .map(|_| Bar {
                simile: None,
                clef_octave: None,
                clef,
                voices: Vec::new(),
            })
            .collect();
        for (slot, chords) in voices.iter().enumerate() {
            let mut rest = &chords[..];
            for (bar, (place, grid)) in bars.iter_mut().zip(song.bars.iter().zip(&grid)) {
                let span = (place.start, place.start + place.length);
                let beats = self.beats(source, &mut rest, span, grid, drums, &mut lyrics);
                if self.notes > MAX_NOTES {
                    return Err(damaged("it has too many notes"));
                }
                if beats.iter().any(|b| !b.is_rest()) {
                    bar.voices.push(Voice {
                        slot: slot as u8,
                        beats,
                    });
                }
            }
        }
        if let Some(tuning) = tuning {
            self.finger(&mut bars, tuning);
        }
        Ok(bars)
    }

    /// The notes in song time, those with the same start and end together.
    fn chords(&self, source: &Source, grid: &[Vec<Window>], drums: bool) -> Vec<Chord> {
        let window = |at: u64| {
            let bar = self.song.bars.partition_point(|b| b.at <= at);
            let windows = grid.get(bar.checked_sub(1)?)?;
            let index = windows.partition_point(|w| w.at <= at);
            windows.get(index.checked_sub(1)?)
        };
        // The window of a start; a note at the very end of one moves on to the next.
        let beat_of = |start: Rational| {
            let bar = self.song.bars.partition_point(|b| b.start <= start);
            let mut windows = grid.get(bar.checked_sub(1)?)?.iter();
            windows.find(|w| w.end() > start)
        };
        let song_end = self.song.bars.last().map(|b| b.start + b.length);
        let song_end = song_end.unwrap_or(Rational::ZERO);
        let mut placed: Vec<(Rational, Rational, bool, Raw)> = Vec::new();
        for raw in &source.notes {
            let Some(from) = window(fine(raw.start)) else {
                continue;
            };
            let start = from.place(fine(raw.start));
            let to = window(fine(raw.end));
            let mut end = to.map_or(song_end, |w| w.place(fine(raw.end)));
            if drums {
                // Up to the next stroke, but no longer than the beat.
                end = beat_of(start).map_or(song_end, Window::end);
            }
            let exact = to.is_none_or(|w| w.fit == Fit::Exact);
            if end <= start {
                end = beat_of(start).map_or(song_end, |w| start + w.step());
            }
            if start < song_end {
                placed.push((start, end.min(song_end), exact && !drums, *raw));
            }
        }
        let mut starts: Vec<Rational> = placed.iter().map(|p| p.0).collect();
        starts.sort_unstable();
        starts.dedup();
        let gap = Rational::new(LEGATO_GAP.0, LEGATO_GAP.1);
        let mut found: BTreeMap<(Rational, Rational), Vec<Raw>> = BTreeMap::new();
        for (start, mut end, exact, raw) in placed {
            let next = starts.get(starts.partition_point(|&s| s <= start)).copied();
            let next = next.unwrap_or(song_end);
            if drums {
                end = end.min(next);
            } else if !exact && end < next && next - end < gap {
                end = next;
            }
            let notes = found.entry((start, end)).or_default();
            // A key can only be struck once at a time.
            match notes.iter_mut().find(|n| n.key == raw.key) {
                Some(same) => same.velocity = same.velocity.max(raw.velocity),
                None => notes.push(raw),
            }
        }
        let chords = found.into_iter().map(|((start, end), notes)| Chord {
            start,
            end,
            notes,
            rings: false,
        });
        chords.collect()
    }

    /// The syllables by the start of the note they are sung on.
    fn lyrics(&mut self, source: &Source) -> BTreeMap<u64, String> {
        let near = self.song.ruler.whole / self.song.ruler.tick / 32;
        let mut found = BTreeMap::new();
        for (at, syllable) in &source.lyrics {
            let after = source.notes.partition_point(|n| n.start < *at);
            let around = [after.checked_sub(1), Some(after)];
            let starts = around
                .into_iter()
                .flatten()
                .filter_map(|i| source.notes.get(i));
            let nearest = starts.map(|n| n.start).min_by_key(|s| s.abs_diff(*at));
            match nearest.filter(|s| s.abs_diff(*at) <= near) {
                Some(start) => {
                    found.entry(start).or_insert_with(|| syllable.clone());
                }
                None => self.report.add(ImportIssue::Lyrics),
            }
        }
        found
    }

    /// The beats of a voice in the bar `span`. `rest` are the voice's chords from this bar on.
    fn beats(
        &mut self,
        source: &Source,
        rest: &mut &[Chord],
        span: (Rational, Rational),
        grid: &[Window],
        drums: bool,
        lyrics: &mut BTreeMap<u64, String>,
    ) -> Vec<Beat> {
        let mut beats = Vec::new();
        let mut now = span.0;
        while let Some((chord, after)) = rest.split_first() {
            if chord.start >= span.1 {
                break;
            }
            let (from, to) = (chord.start.max(span.0), chord.end.min(span.1));
            for duration in split(grid, now, from) {
                beats.push(self.beat(duration));
            }
            now = from;
            for (index, duration) in split(grid, from, to).into_iter().enumerate() {
                let until = now + duration.length();
                let mut beat = self.beat(duration);
                if drums && index > 0 {
                    // Only its start counts: the rest is silence.
                    beats.push(beat);
                    now = until;
                    continue;
                }
                let tied = index > 0 || chord.start < span.0;
                self.fill(&mut beat, source, chord, (now, until), tied);
                if !tied
                    && let Some(syllable) = chord.notes.iter().find_map(|n| lyrics.remove(&n.start))
                {
                    beat.lyrics = vec![syllable];
                }
                beats.push(beat);
                now = until;
            }
            if chord.end > span.1 && !drums {
                break;
            }
            *rest = after;
            now = to;
        }
        if now < span.1 {
            for duration in split(grid, now, span.1) {
                beats.push(self.beat(duration));
            }
        }
        beats
    }

    /// A rest.
    fn beat(&mut self, duration: Duration) -> Beat {
        Beat {
            id: self.ids.next_id(),
            duration,
            grace: None,
            dynamic: Dynamic::default(),
            stroke: None,
            marks: BeatMarks::default(),
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
            notes: Vec::new(),
        }
    }

    /// Gives a beat the notes of `chord`, of which it is the part from `span.0` to `span.1`.
    fn fill(
        &mut self,
        beat: &mut Beat,
        source: &Source,
        chord: &Chord,
        span: (Rational, Rational),
        tied: bool,
    ) {
        self.notes += chord.notes.len();
        let loudest = chord.notes.iter().map(|n| n.velocity).max().unwrap_or(0);
        beat.dynamic = dynamic(loudest);
        let length = (chord.end - chord.start).to_f64();
        for raw in &chord.notes {
            let ticks = |at: Rational| {
                let part = (at - chord.start).to_f64() / length;
                raw.start + ((raw.end.saturating_sub(raw.start)) as f64 * part).round() as u64
            };
            let shape = source
                .wheels
                .shape(raw.channel, ticks(span.0), ticks(span.1));
            if shape.rough {
                self.report.add(ImportIssue::Pitches);
            }
            if shape.down {
                beat.marks.whammy = shape.bend;
            }
            let pitch = if source.drums {
                let (piece, known) = model::drums::import_piece(raw.key);
                if !known {
                    self.report.add(ImportIssue::DrumSounds);
                }
                NotePitch::Drum { piece }
            } else {
                NotePitch::Pitched { midi: raw.key }
            };
            // Two sounds the kit doesn't know are one.
            if beat.notes.iter().any(|n| n.pitch == pitch) {
                continue;
            }
            let own = Some(dynamic(raw.velocity)).filter(|d| *d != beat.dynamic);
            beat.notes.push(Note {
                id: self.ids.next_id(),
                pitch,
                tied,
                effects: NoteEffects {
                    let_ring: chord.rings,
                    vibrato: shape.vibrato,
                    bend: shape.bend.filter(|_| !shape.down),
                    dynamic: own,
                    ..NoteEffects::default()
                },
            });
        }
    }

    /// Gives the pitches of all bars strings and frets, one voice after the other.
    fn finger(&mut self, bars: &mut [Bar], tuning: &[u8]) {
        let mut stats = Stats::default();
        let mut hand = Refinger::new(&[], 0, InstrumentKind::Fretted, tuning, 0, 0);
        for slot in 0..FRETTED_VOICES as u8 {
            hand.start_voice();
            for bar in bars.iter_mut() {
                for voice in bar.voices.iter_mut().filter(|v| v.slot == slot) {
                    for beat in &mut voice.beats {
                        hand.beat(beat, &mut stats);
                    }
                }
            }
        }
        self.report.add_many(ImportIssue::Notes, stats.dropped);
        self.report.add_many(ImportIssue::Pitches, stats.shifted);
    }
}

/// Puts every chord into the first voice that is free. When none of `count` is, the one that
/// ends first makes room, and its notes ring on.
fn share_voices(chords: Vec<Chord>, count: usize) -> Vec<Vec<Chord>> {
    let mut voices: Vec<Vec<Chord>> = Vec::new();
    for chord in chords {
        let free = voices
            .iter()
            .position(|v| v.last().is_none_or(|last| last.end <= chord.start));
        if let Some(voice) = free.and_then(|i| voices.get_mut(i)) {
            voice.push(chord);
        } else if voices.len() < count {
            voices.push(vec![chord]);
        } else {
            let first = voices.iter_mut().min_by_key(|v| {
                v.last()
                    .map_or((Rational::ZERO, Rational::ZERO), |l| (l.start, l.end))
            });
            let Some(voice) = first else { continue };
            match voice.last_mut() {
                // All start now: it joins one of them.
                Some(last) if last.start >= chord.start => last.join(chord),
                Some(last) => {
                    last.end = chord.start;
                    last.rings = true;
                    voice.push(chord);
                }
                None => voice.push(chord),
            }
        }
    }
    voices
}

/// The voices of a guitar or a bass (#819). Notes that start one after the other while the
/// earlier ones still sound are one voice that rings. Only notes that start together and last
/// differently are two, the higher ones in the first; as long as one of them is held, the other
/// voice goes on beside it.
fn ring_or_hold(chords: Vec<Chord>) -> Vec<Vec<Chord>> {
    let mut high: Vec<Chord> = Vec::new();
    let mut low: Vec<Chord> = Vec::new();
    // Until when the first voice holds a note above the second.
    let mut held = Rational::ZERO;
    let mut chords = chords.into_iter().peekable();
    // Those that start together come one after the other, the highest first.
    while let Some(first) = chords.next() {
        let start = first.start;
        let mut below: Option<Chord> = None;
        while let Some(next) = chords.next_if(|c| c.start == start) {
            match &mut below {
                None => below = Some(next),
                Some(below) => {
                    below.end = below.end.max(next.end);
                    below.join(next);
                }
            }
        }
        if let Some(below) = below {
            held = first.end;
            follow(&mut high, first);
            follow(&mut low, below);
        } else if held > start && high.last().is_some_and(|h| first.is_below(h)) {
            follow(&mut low, first);
        } else {
            held = Rational::ZERO;
            follow(&mut high, first);
        }
    }
    vec![high, low]
}

/// Adds a chord to a voice; what still sounds there rings on.
fn follow(voice: &mut Vec<Chord>, chord: Chord) {
    if let Some(last) = voice.last_mut().filter(|last| last.end > chord.start) {
        last.end = chord.start;
        last.rings = true;
    }
    voice.push(chord);
}

fn clef(kind: InstrumentKind, source: &Source, staff: usize) -> Clef {
    let mut keys: Vec<u8> = source.notes.iter().map(|n| n.key).collect();
    keys.sort_unstable();
    let middle = keys.get(keys.len() / 2).copied();
    match kind {
        InstrumentKind::Drums => Clef::Neutral,
        InstrumentKind::Fretted if (32..40).contains(&source.program) => Clef::Bass,
        InstrumentKind::Fretted => Clef::Treble,
        InstrumentKind::Pitched => match middle {
            Some(middle) if middle < 57 => Clef::Bass,
            None if staff > 0 => Clef::Bass,
            _ => Clef::Treble,
        },
    }
}

/// The dynamic whose velocity is nearest.
fn dynamic(velocity: u8) -> Dynamic {
    use Dynamic::*;
    let off = |d: &Dynamic| (playback::velocity(*d) * 127.0 - f32::from(velocity)).abs();
    let all = [PPP, PP, P, MP, MF, F, FF, FFF];
    let nearest = all.into_iter().min_by(|a, b| off(a).total_cmp(&off(b)));
    nearest.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chords from (start, end, keys) in eighths, as [`Importer::chords`] sorts them.
    fn chords(of: &[(i64, i64, &[u8])]) -> Vec<Chord> {
        let chord = |&(start, end, keys): &(i64, i64, &[u8])| Chord {
            start: Rational::new(start, 8),
            end: Rational::new(end, 8),
            notes: keys
                .iter()
                .map(|&key| Raw {
                    start: 0,
                    end: 0,
                    key,
                    velocity: 90,
                    channel: 0,
                })
                .collect(),
            rings: false,
        };
        of.iter().map(chord).collect()
    }

    /// A chord as (start, end, keys, rings) in eighths.
    type Eighths = (f64, f64, Vec<u8>, bool);

    fn voices(of: &[(i64, i64, &[u8])]) -> [Vec<Eighths>; 2] {
        let eighths = |r: Rational| r.to_f64() * 8.0;
        let voices = ring_or_hold(chords(of)).into_iter().map(|voice| {
            let chord = |c: Chord| {
                let keys = c.notes.iter().map(|n| n.key).collect();
                (eighths(c.start), eighths(c.end), keys, c.rings)
            };
            voice.into_iter().map(chord).collect()
        });
        voices.collect::<Vec<_>>().try_into().unwrap()
    }

    #[test]
    fn an_arpeggio_that_rings_is_one_voice() {
        let [high, low] = voices(&[(0, 8, &[40]), (1, 8, &[47]), (2, 8, &[52]), (3, 8, &[59])]);
        assert_eq!(
            high,
            [
                (0.0, 1.0, vec![40], true),
                (1.0, 2.0, vec![47], true),
                (2.0, 3.0, vec![52], true),
                (3.0, 8.0, vec![59], false),
            ]
        );
        assert!(low.is_empty());
    }

    #[test]
    fn a_melody_over_a_held_bass_is_two_voices() {
        let [high, low] = voices(&[(0, 2, &[64]), (0, 8, &[40]), (2, 4, &[65]), (4, 8, &[67])]);
        assert_eq!(high.len(), 3);
        assert_eq!(low, [(0.0, 8.0, vec![40], false)]);
        assert!(high.iter().all(|c| !c.3));
    }

    #[test]
    fn a_bass_goes_on_below_a_held_note() {
        let [high, low] = voices(&[(0, 6, &[64]), (0, 2, &[40]), (2, 4, &[47]), (4, 6, &[40])]);
        assert_eq!(high, [(0.0, 6.0, vec![64], false)]);
        assert_eq!(low.len(), 3);
        // A higher one is the next note of the first voice.
        let [high, low] = voices(&[(0, 6, &[64]), (0, 2, &[40]), (2, 4, &[67]), (4, 6, &[40])]);
        assert_eq!(high.len(), 3);
        assert_eq!((low.len(), high[0].3), (1, true));
    }

    #[test]
    fn three_that_start_together_are_two_voices() {
        let [high, low] = voices(&[(0, 2, &[64]), (0, 4, &[52, 47]), (0, 8, &[40, 47])]);
        assert_eq!(high, [(0.0, 2.0, vec![64], false)]);
        assert_eq!(low, [(0.0, 8.0, vec![52, 47, 40], true)]);
    }
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Paste special (plan §5.2): the options of a paste and what they do to a clip before it is
//! written. [`prepare`] turns the clip into one clip staff per target staff:
//!
//! 1. **Across instruments.** Fretted → fretted on another tuning, and fretted ↔ pitched,
//!    convert the notes. Between fretted staves the default is to keep the fret shape: the
//!    string index (counted from the lowest) and the fret stay, and notes on strings the
//!    target doesn't have are dropped. *Keep pitch* finds a string and fret for every pitch on
//!    the target instead (see [`Fretboard`]). Between fretted and pitched staves the pitch is
//!    always kept. Drums and melodic instruments never exchange notes.
//! 2. **Drums.** Only the pieces of the filter, then the pieces renamed by the remap.
//! 3. **Repeat and fill.** The clip is laid out several times, or until N bars are filled.
//! 4. **What.** Rhythm, pitches, effects or dynamics only: the clip is combined with the
//!    beats that are in the target now, and the result is written over them in place.

use document::Error;
use model::{Beat, Id, InstrumentKind, Note, NoteEffects, NotePitch, Score, Staff};
use timing::Rational;

use super::clipboard::{Clip, ClipLane, ClipStaff, ClipTarget, target_voice};
use super::cursor::{locate, staff_of};
use super::{CursorRef, Problem, Reader, put_id};
use fingering::{Refinger, Stats};

/// The most copies a paste makes (and the most bars it fills).
const MAX_REPEAT: u16 = 999;

const NONE_ID: Id = Id {
    origin: 0,
    counter: 0,
};

/// What part of the clip a paste writes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum PasteWhat {
    /// Everything: notes, effects, dynamics, chords, lyrics, texts.
    #[default]
    All = 0,
    /// The durations and rests of the clip; the notes stay the target's.
    Rhythm = 1,
    /// The notes of the clip on the target's rhythm.
    Pitches = 2,
    /// Note effects and beat marks of the clip on the target's notes at the same onsets.
    Effects = 3,
    /// The dynamics of the clip's beats and notes on the target's at the same onsets.
    Dynamics = 4,
}

impl PasteWhat {
    fn from_u8(value: u8) -> Option<PasteWhat> {
        Some(match value {
            0 => PasteWhat::All,
            1 => PasteWhat::Rhythm,
            2 => PasteWhat::Pitches,
            3 => PasteWhat::Effects,
            4 => PasteWhat::Dynamics,
            _ => return None,
        })
    }
}

/// The options of a paste (the mode — insert, overwrite, merge — is the command's `a`).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PasteOptions {
    pub what: PasteWhat,
    /// How often the clip is pasted, one after the other; 0 and 1 mean once.
    pub repeat: u16,
    /// Fill this many bars from the cursor's bar with the clip, repeated and cut at the end
    /// (0: no fill; replaces `repeat`).
    pub fill_bars: u16,
    /// Across tunings: keep the pitch and find strings and frets for it, instead of keeping
    /// string index and fret (what a paste without options does between two fretted staves).
    pub keep_pitch: bool,
    /// Octaves added to the pitches when they are converted (only with `keep_pitch`, or
    /// between fretted and pitched staves).
    pub octaves: i8,
    /// Drums: only these pieces (kit indices) of the clip are pasted; none: all. With
    /// overwrite, only these pieces (after the remap) are cleared in the target.
    pub pieces: Vec<u16>,
    /// Drums: pieces that are pasted as another piece, (from, to).
    pub remap: Vec<(u16, u16)>,
    /// The staves to paste into, in order (fan-out); none: the cursor's staff and those after
    /// it. The clip's only staff goes into each; with several clip staves, the n-th goes into
    /// the n-th.
    pub staves: Vec<Id>,
}

impl PasteOptions {
    pub fn encode(&self, out: &mut Vec<u8>) {
        let start = out.len();
        out.push(self.what as u8);
        out.push(u8::from(self.keep_pitch));
        out.push(self.octaves as u8);
        out.push(0);
        for value in [
            self.repeat,
            self.fill_bars,
            self.pieces.len() as u16,
            self.remap.len() as u16,
            self.staves.len() as u16,
            0,
        ] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for &piece in &self.pieces {
            out.extend_from_slice(&piece.to_le_bytes());
        }
        for &(from, to) in &self.remap {
            out.extend_from_slice(&from.to_le_bytes());
            out.extend_from_slice(&to.to_le_bytes());
        }
        for &staff in &self.staves {
            put_id(out, Some(staff));
        }
        while !(out.len() - start).is_multiple_of(4) {
            out.push(0);
        }
    }

    pub(super) fn read(r: &mut Reader) -> Option<PasteOptions> {
        let start = r.at;
        let what = PasteWhat::from_u8(r.u8()?)?;
        let flags = r.u8()?;
        let octaves = r.u8()? as i8;
        r.u8()?;
        let (repeat, fill_bars) = (r.u16()?, r.u16()?);
        let pieces = usize::from(r.u16()?);
        let remap = usize::from(r.u16()?);
        let staves = usize::from(r.u16()?);
        r.u16()?;
        let mut options = PasteOptions {
            what,
            repeat,
            fill_bars,
            keep_pitch: flags & 1 != 0,
            octaves,
            ..PasteOptions::default()
        };
        for _ in 0..pieces {
            options.pieces.push(r.u16()?);
        }
        for _ in 0..remap {
            options.remap.push((r.u16()?, r.u16()?));
        }
        for _ in 0..staves {
            options.staves.push(r.some_id()?);
        }
        while !(r.at - start).is_multiple_of(4) {
            r.u8()?;
        }
        Some(options)
    }
}

/// A clip made ready for one paste.
pub(crate) struct Prepared {
    /// One staff per target; `pairs[j].1` is the target of `clip.staves[j]`.
    pub clip: Clip,
    pub pairs: Vec<(usize, Id)>,
    /// With overwrite and a piece filter: the drum pieces the paste clears in the target
    /// (everything else there stays).
    pub clear: Option<Vec<u16>>,
    pub problems: Vec<(Problem, String)>,
}

/// Makes the clip ready for the targets. `t0` is where it starts in the song (the start of the
/// cursor's bar for whole bars when `what` is not everything).
pub(crate) fn prepare(
    score: &Score,
    source: &Clip,
    pairs: &[(usize, Id)],
    options: &PasteOptions,
    mode: u8,
    cursor: &CursorRef,
    t0: Rational,
) -> Result<Prepared, Error> {
    let mut stats = Stats::default();
    let insert = mode == super::clipboard::INSERT;
    let filtered = !options.pieces.is_empty();
    let mut staves = Vec::with_capacity(pairs.len());
    let mut clear = None;
    for &(k, target) in pairs {
        let (track, staff) = staff_of(score, target).ok_or(Error::NotFound("staff", target))?;
        let kind = track.instrument.kind;
        let mut converted = convert(&source.staves[k], staff, kind, options, &mut stats);
        if kind == InstrumentKind::Drums {
            drum_pieces(
                &mut converted,
                options,
                !insert && options.what == PasteWhat::All,
            );
        }
        if kind == InstrumentKind::Drums && filtered && !insert && options.what == PasteWhat::All {
            clear = Some(
                options
                    .pieces
                    .iter()
                    .map(|&p| remapped(&options.remap, p))
                    .collect(),
            );
        }
        staves.push(converted);
    }
    let mut clip = Clip {
        length: source.length,
        whole_bars: source.whole_bars,
        master: source.master.clone(),
        tempo: source.tempo.clone(),
        // A track's lane goes to every prepared staff that stands for its clip staff.
        automation: source
            .automation
            .iter()
            .flat_map(|lane| {
                let staves: Vec<usize> = if lane.target == ClipTarget::MasterVolume {
                    vec![0]
                } else {
                    pairs
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.0 == lane.staff)
                        .map(|(j, _)| j)
                        .collect()
                };
                staves.into_iter().map(|staff| ClipLane {
                    staff,
                    ..lane.clone()
                })
            })
            .collect(),
        bar_lines: source.bar_lines.clone(),
        staves,
        pieces: Vec::new(),
        text: String::new(),
        whole_tracks: source.whole_tracks,
    };
    let window = fill_window(score, cursor, t0, options.fill_bars);
    clip = expand(clip, options, window);
    if options.what != PasteWhat::All {
        special(score, &mut clip, pairs, options, cursor, t0);
    }
    let mut problems = Vec::new();
    if stats.dropped > 0 {
        problems.push((Problem::NotesDropped, stats.dropped.to_string()));
    }
    if stats.shifted > 0 {
        problems.push((Problem::NotesShifted, stats.shifted.to_string()));
    }
    Ok(Prepared {
        clip,
        pairs: pairs
            .iter()
            .enumerate()
            .map(|(j, &(_, target))| (j, target))
            .collect(),
        clear,
        problems,
    })
}

// ---- Across instruments ---------------------------------------------------------------------

/// The clip staff as it sounds on `target`. Notes are re-fingered to keep their pitch
/// (octaves added first), or, with `keep_frets`, keep string index and fret.
fn convert(
    src: &ClipStaff,
    target: &Staff,
    kind: InstrumentKind,
    options: &PasteOptions,
    stats: &mut Stats,
) -> ClipStaff {
    let mut out = src.clone();
    if kind == InstrumentKind::Drums || src.kind == InstrumentKind::Drums {
        return out;
    }
    let fretted = src.kind == InstrumentKind::Fretted && kind == InstrumentKind::Fretted;
    let octaves = if fretted && !options.keep_pitch {
        0
    } else {
        options.octaves
    };
    let same = src.kind == kind
        && src.tuning == target.tuning
        && src.capo == target.capo_fret
        && octaves == 0;
    out.kind = kind;
    out.tuning = target.tuning.clone();
    out.capo = target.capo_fret;
    if same {
        return out;
    }
    if fretted && !options.keep_pitch {
        let strings = target.tuning.len();
        for (_, beat) in out.voices.iter_mut().flatten() {
            let before = beat.notes.len();
            beat.notes.retain(
                |n| !matches!(n.pitch, NotePitch::Fretted { string, .. } if usize::from(string) >= strings),
            );
            stats.dropped += before - beat.notes.len();
        }
        return out;
    }
    let mut refinger = Refinger::new(
        &src.tuning,
        src.capo,
        kind,
        &target.tuning,
        target.capo_fret,
        octaves,
    );
    for voice in &mut out.voices {
        refinger.start_voice();
        for (_, beat) in voice.iter_mut() {
            refinger.beat(beat, stats);
        }
    }
    out
}

// ---- Drums ----------------------------------------------------------------------------------

fn remapped(remap: &[(u16, u16)], piece: u16) -> u16 {
    remap
        .iter()
        .find(|(from, _)| *from == piece)
        .map_or(piece, |&(_, to)| to)
}

/// Keeps only the pieces of the filter, then renames pieces by the remap (a beat that would
/// get a piece twice keeps one). `drop_empty`: beats that are left without a note are
/// removed when a filter is set, so the paste doesn't cut the target's rhythm for hits it
/// doesn't write.
fn drum_pieces(staff: &mut ClipStaff, options: &PasteOptions, drop_empty: bool) {
    let filtered = !options.pieces.is_empty();
    for voice in &mut staff.voices {
        for (_, beat) in voice.iter_mut() {
            if filtered {
                beat.notes.retain(
                    |n| matches!(n.pitch, NotePitch::Drum { piece } if options.pieces.contains(&piece)),
                );
            }
            if !options.remap.is_empty() {
                let mut seen: Vec<u16> = Vec::new();
                beat.notes.retain_mut(|n| {
                    if let NotePitch::Drum { piece } = &mut n.pitch {
                        *piece = remapped(&options.remap, *piece);
                        if seen.contains(piece) {
                            return false;
                        }
                        seen.push(*piece);
                    }
                    true
                });
            }
        }
        if filtered && drop_empty {
            voice.retain(|(_, beat)| !beat.notes.is_empty());
        }
    }
}

// ---- Repeat and fill ------------------------------------------------------------------------

/// How long the fill is, in whole notes from `t0`: to the end of the `bars`-th bar from the
/// cursor's bar; bars past the song's end count in its last bar's meter, as the paste appends
/// them (#469). `None` without a fill.
fn fill_window(score: &Score, cursor: &CursorRef, t0: Rational, bars: u16) -> Option<Rational> {
    if bars == 0 {
        return None;
    }
    let here = locate(score, cursor.staff, cursor.bar)?;
    let timeline = score.staff_timeline(here.staff);
    let want = here.index + usize::from(bars.min(MAX_REPEAT));
    let end = timeline.last()?;
    let bar = timeline.get(want - 1).unwrap_or(end);
    let missing = Rational::integer(want.saturating_sub(timeline.len()) as i64);
    let new = end.time_signature.bar_length() * missing;
    Some(bar.start + bar.length + new - t0)
}

/// The clip laid out `repeat` times one after the other, or over `window` (a fill). A clip of
/// whole bars repeats its bars (a fill is cut at a bar); a clip of beats is cut at the end of
/// the window, dropping beats that would reach past it.
fn expand(mut clip: Clip, options: &PasteOptions, window: Option<Rational>) -> Clip {
    let repeat = usize::from(options.repeat.clamp(1, MAX_REPEAT));
    if clip.length <= Rational::ZERO || (repeat == 1 && options.fill_bars == 0) {
        return clip;
    }
    let one = clip.length;
    let (copies, length) = if clip.whole_bars {
        let per_copy = clip.master.len().max(1);
        let bars = if options.fill_bars > 0 {
            usize::from(options.fill_bars.min(MAX_REPEAT))
        } else {
            repeat * clip.master.len()
        };
        let master: Vec<_> = clip.master.iter().cycle().take(bars).cloned().collect();
        let spans = clip.bar_spans();
        let lengths = spans.iter().map(|&(_, length)| length).cycle().take(bars);
        let length = lengths.clone().sum();
        let mut at = Rational::ZERO;
        clip.bar_lines = lengths
            .map(|bar| {
                let line = at;
                at += bar;
                line
            })
            .skip(1)
            .collect();
        clip.master = master;
        (bars.div_ceil(per_copy).max(1), length)
    } else {
        let length = window.unwrap_or(one * Rational::integer(repeat as i64));
        let mut copies = 1;
        while one * Rational::integer(copies) < length {
            copies += 1;
        }
        (copies as usize, length)
    };
    // The bars of the first copy are repeated with it.
    let tempo = std::mem::take(&mut clip.tempo);
    let automation = std::mem::take(&mut clip.automation);
    for staff in &mut clip.staves {
        for voice in &mut staff.voices {
            let first = std::mem::take(voice);
            for r in 0..copies {
                let shift = one * Rational::integer(r as i64);
                for (onset, beat) in &first {
                    let at = *onset + shift;
                    let end = at + beat.bar_fill();
                    let last = *onset == one && at == length && beat.grace.is_some();
                    let fits = if clip.whole_bars && !last {
                        at < length
                    } else {
                        end <= length
                    };
                    if fits {
                        voice.push((at, beat.clone()));
                    }
                }
            }
        }
    }
    if clip.whole_bars {
        for r in 0..copies {
            let shift = one * Rational::integer(r as i64);
            for (offset, change) in &tempo {
                if *offset + shift < length {
                    clip.tempo.push((*offset + shift, change.clone()));
                }
            }
        }
        for lane in &automation {
            let mut copy = lane.clone();
            copy.points = (0..copies)
                .flat_map(|r| {
                    let shift = one * Rational::integer(r as i64);
                    lane.points
                        .iter()
                        .map(move |&(at, v, s)| (at + shift, v, s))
                })
                .filter(|&(at, _, _)| at < length)
                .collect();
            if !copy.points.is_empty() {
                clip.automation.push(copy);
            }
        }
    } else {
        clip.bar_lines.clear();
    }
    clip.length = length;
    clip
}

// ---- What: rhythm, pitches, effects, dynamics -----------------------------------------------

type Placed = Vec<(Rational, Beat)>;

/// A beat that sounds: it has notes and is no grace beat.
fn struck(beat: &Beat) -> bool {
    beat.grace.is_none() && !beat.notes.is_empty()
}

/// The beats of one voice of a staff that start in `[from, to)`, with onsets relative to
/// `from`.
fn voice_window(score: &Score, staff: Id, voice: u8, from: Rational, to: Rational) -> Placed {
    let Some((_, staff)) = staff_of(score, staff) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for bar in score.staff_timeline(staff) {
        let mut at = bar.start;
        if bar.start >= to {
            break;
        }
        let Some(v) = bar.bar.voices.iter().find(|v| v.slot == voice) else {
            continue;
        };
        for beat in &v.beats {
            if at >= from && at < to {
                out.push((at - from, beat.clone()));
            }
            at += beat.bar_fill();
        }
    }
    out
}

fn special(
    score: &Score,
    clip: &mut Clip,
    pairs: &[(usize, Id)],
    options: &PasteOptions,
    cursor: &CursorRef,
    t0: Rational,
) {
    let end = t0 + clip.length;
    for (j, &(_, target)) in pairs.iter().enumerate() {
        let staff = &mut clip.staves[j];
        let drums = staff.kind == InstrumentKind::Drums;
        let targets: [u8; 4] = std::array::from_fn(|v| target_voice(staff, v, cursor.voice));
        for (voice, &to) in staff.voices.iter_mut().zip(&targets) {
            if voice.is_empty() {
                continue;
            }
            let current = voice_window(score, target, to, t0, end);
            *voice = match options.what {
                PasteWhat::Rhythm => rhythm(voice, &current),
                PasteWhat::Pitches => pitches(voice, current),
                PasteWhat::Effects => combine(voice, current, drums, true),
                _ => combine(voice, current, drums, false),
            };
        }
        staff.targets = Some(targets);
    }
    clip.whole_bars = false;
    clip.master.clear();
    clip.tempo.clear();
    clip.automation.clear();
}

fn rest_of(beat: &Beat) -> Beat {
    let mut properties = beat.properties();
    properties.chord = None;
    properties.lyrics.clear();
    properties.text.clear();
    properties.stroke = None;
    Beat::rest(NONE_ID, properties)
}

/// The clip's durations and rests with the target's notes: the target's sounding beats go
/// one after the other onto the clip's sounding beats, and start again from the first when
/// the clip has more. A beat that continues the one before it (all notes tied) continues the
/// same notes. Without notes in the target, the clip's beats are all rests.
fn rhythm(clip: &Placed, target: &Placed) -> Placed {
    let sources: Vec<&Beat> = target
        .iter()
        .map(|(_, b)| b)
        .filter(|b| struck(b))
        .collect();
    let mut out = Vec::with_capacity(clip.len());
    let (mut next, mut last) = (0usize, None);
    for (onset, beat) in clip {
        let source = if sources.is_empty() || beat.notes.is_empty() {
            None
        } else if beat.notes.iter().all(|n| n.tied) && last.is_some() {
            last.map(|i: usize| (i, true))
        } else {
            next += 1;
            last = Some((next - 1) % sources.len());
            last.map(|i| (i, false))
        };
        let Some((i, tie)) = source else {
            out.push((*onset, rest_of(beat)));
            continue;
        };
        let from = sources[i];
        let mut properties = from.properties();
        properties.duration = beat.duration;
        properties.grace = beat.grace;
        // A syllable is sung once, however often the notes come round, and a text stands once.
        if next > sources.len() || tie {
            properties.lyrics.clear();
            properties.text.clear();
        }
        let mut made = Beat::rest(NONE_ID, properties);
        made.notes = from
            .notes
            .iter()
            .map(|n| Note {
                id: NONE_ID,
                tied: tie,
                ..n.clone()
            })
            .collect();
        out.push((*onset, made));
    }
    out
}

/// The notes of the clip's sounding beats, one after the other, on the target's sounding
/// beats (the clip's again from the first when the target has more). Rhythm, effects,
/// dynamics and ties stay the target's.
fn pitches(clip: &Placed, mut target: Placed) -> Placed {
    let sources: Vec<&Beat> = clip.iter().map(|(_, b)| b).filter(|b| struck(b)).collect();
    if sources.is_empty() {
        return target;
    }
    let mut next = 0;
    for (_, beat) in &mut target {
        if !struck(beat) {
            continue;
        }
        let from = sources[next % sources.len()];
        next += 1;
        let old = std::mem::take(&mut beat.notes);
        beat.notes = from
            .notes
            .iter()
            .enumerate()
            .map(|(k, n)| Note {
                id: NONE_ID,
                pitch: n.pitch,
                tied: old.get(k).is_some_and(|o| o.tied),
                effects: old.get(k).map(|o| o.effects.clone()).unwrap_or_default(),
            })
            .collect();
    }
    target
}

fn place_of(pitch: NotePitch) -> (u8, i32) {
    match pitch {
        NotePitch::Fretted { string, .. } => (0, i32::from(string)),
        NotePitch::Pitched { midi } => (1, i32::from(midi)),
        NotePitch::Drum { piece } => (2, i32::from(piece)),
    }
}

/// The target beats with something of the clip's beats at the same onsets: effects (note
/// effects except the dynamic, and the stroke and marks of the beat) or dynamics (the beat's
/// and the notes'). A clip note goes to the target note on the same string, pitch or piece;
/// on strings and pitches, else to the one at the same place in the chord.
fn combine(clip: &Placed, mut target: Placed, drums: bool, effects: bool) -> Placed {
    for (onset, beat) in &mut target {
        let Some((_, from)) = clip
            .iter()
            .find(|(at, c)| at == onset && c.grace.is_some() == beat.grace.is_some())
        else {
            continue;
        };
        if from.notes.is_empty() || beat.notes.is_empty() {
            continue;
        }
        if effects {
            beat.stroke = from.stroke;
            beat.marks = from.marks.clone();
        } else {
            beat.dynamic = from.dynamic;
        }
        for (k, note) in beat.notes.iter_mut().enumerate() {
            let same = from
                .notes
                .iter()
                .find(|c| place_of(c.pitch) == place_of(note.pitch));
            let Some(c) = same.or(if drums { None } else { from.notes.get(k) }) else {
                continue;
            };
            if effects {
                note.effects = NoteEffects {
                    dynamic: note.effects.dynamic,
                    ..c.effects.clone()
                };
            } else {
                note.effects.dynamic = c.effects.dynamic;
            }
        }
    }
    target
}

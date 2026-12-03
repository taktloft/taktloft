// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Copy and paste: a clip is the selected beats of each staff with their onsets, and for whole
//! bars also the bars' properties, the tempo changes and the automation points. Pasting overwrites, inserts or
//! merges.

use std::collections::HashMap;

use document::{Document, Error, Op, VoiceRef};
use model::{
    AutomationTarget, Beat, Chord, CurveShape, Duration, Id, InstrumentKind, MasterBar,
    MasterBarProperties, Note, NotePitch, Score, Tempo,
};
use timing::Rational;

use super::automation;
use super::cursor::{locate, staff_of};
use super::paste::{self, PasteWhat};
use super::selection::{self, master_of, master_range};
use super::{CursorRef, EditCommand, Outcome, Problem, Selection};

const NONE_ID: Id = Id {
    origin: 0,
    counter: 0,
};

/// What was copied.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// In whole notes.
    pub length: Rational,
    /// Whole bars were selected: they are pasted bar to bar, and insert makes new bars.
    pub whole_bars: bool,
    /// The properties of the bars (whole bars only).
    pub master: Vec<MasterBarProperties>,
    /// Tempo changes, with offsets into the clip.
    pub tempo: Vec<(Rational, Tempo)>,
    /// The automation points of the copied tracks and of the master volume (whole bars
    /// only; part of a bar carries none).
    pub automation: Vec<ClipLane>,
    /// Where bar lines fall inside the clip.
    pub bar_lines: Vec<Rational>,
    pub staves: Vec<ClipStaff>,
    /// The drum pieces the clip's notes use, with the names the source kit gives them (only
    /// for a clip copied in this window; the text form doesn't carry them).
    pub pieces: Vec<(u16, String)>,
    /// The ASCII tab sent to the system clipboard.
    pub text: String,
}

/// Which lane a clip's automation points belong to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipTarget {
    MasterVolume,
    TrackVolume,
    TrackPan,
}

/// The points of one lane in the clip. A track's lane goes to the track of the target staff
/// that the clip's staff `staff` is pasted into.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipLane {
    pub target: ClipTarget,
    /// The clip staff (first of its track) that stands for the track; 0 for the master.
    pub staff: usize,
    /// Offsets from the start of the clip, with value and the curve to the next point.
    pub points: Vec<(Rational, f32, CurveShape)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClipStaff {
    pub kind: InstrumentKind,
    pub tuning: Vec<u8>,
    pub capo: u8,
    /// Per voice: the beats with their onsets from the start of the clip.
    pub voices: [Vec<(Rational, Beat)>; 4],
    /// The chords of the source staff that the copied beats refer to. A beat pasted into
    /// another staff gets the chord of that staff that equals one of these, or a new one.
    pub chords: Vec<Chord>,
    /// Set by paste special: the target voice of each clip voice (otherwise
    /// [`target_voice`] works it out).
    pub targets: Option<[u8; 4]>,
}

/// Copies the selection; `NothingSelected` if there is nothing to copy.
pub(crate) fn copy(score: &Score, selection: &Selection) -> Result<Clip, Problem> {
    let resolved = selection::resolve(score, selection).ok_or(Problem::NothingSelected)?;
    let mut staves = Vec::new();
    let mut staff_tracks: Vec<Id> = Vec::new();
    for &staff_id in &selection.staves {
        let Some((track, staff)) = staff_of(score, staff_id) else {
            continue;
        };
        staff_tracks.push(track.id);
        // Every beat of the window, so the clip keeps its rhythm; a selection of single notes
        // or drum pieces keeps only those notes (the other beats become empty).
        let one = selection::Resolved {
            staves: vec![staff_id],
            ..resolved.all_notes()
        };
        let mut voices: [Vec<(Rational, Beat)>; 4] = Default::default();
        for hit in selection::beats_in(score, &one) {
            let mut beat = hit.beat.clone();
            if resolved.notes.is_some()
                || (track.instrument.kind == InstrumentKind::Drums && resolved.pieces.is_some())
            {
                beat.notes.retain(|n| resolved.takes(n));
            }
            voices[usize::from(hit.voice).min(3)].push((hit.onset - resolved.start, beat));
        }
        let chords = staff
            .chords
            .iter()
            .filter(|chord| {
                voices
                    .iter()
                    .flatten()
                    .any(|(_, beat)| beat.chord == Some(chord.id))
            })
            .cloned()
            .collect();
        staves.push(ClipStaff {
            kind: track.instrument.kind,
            tuning: staff.tuning.clone(),
            capo: staff.capo_fret,
            voices,
            chords,
            targets: None,
        });
    }
    if staves.iter().all(|s| s.voices.iter().all(Vec::is_empty)) {
        return Err(Problem::NothingSelected);
    }
    let starts = score.master_bar_starts();
    let bar_lines = starts
        .iter()
        .filter(|&&s| s > resolved.start && s < resolved.end)
        .map(|&s| s - resolved.start)
        .collect();
    let (mut master, mut tempo, mut automation) = (Vec::new(), Vec::new(), Vec::new());
    let mut start = resolved.start;
    let mut end = resolved.end;
    if selection.whole_bars
        && let Some(range) = master_range(score, selection)
    {
        start = starts[range.start];
        end = starts[range.end];
        master = score.master_bars[range.clone()]
            .iter()
            .map(MasterBar::properties)
            .collect();
        for change in &score.tempo_changes {
            if range.contains(&change.bar) {
                tempo.push((starts[change.bar] - start + change.offset, change.tempo()));
            }
        }
        for lane in &score.automation {
            let (target, staff) = match lane.target {
                AutomationTarget::MasterVolume => (ClipTarget::MasterVolume, 0),
                AutomationTarget::TrackVolume(track) | AutomationTarget::TrackPan(track) => {
                    let Some(staff) = staff_tracks.iter().position(|&t| t == track) else {
                        continue;
                    };
                    let kind = if lane.target.is_volume() {
                        ClipTarget::TrackVolume
                    } else {
                        ClipTarget::TrackPan
                    };
                    (kind, staff)
                }
            };
            let points: Vec<_> = lane
                .points
                .iter()
                .filter(|p| range.contains(&p.bar))
                .map(|p| (starts[p.bar] - start + p.offset, p.value, p.shape))
                .collect();
            if !points.is_empty() {
                automation.push(ClipLane {
                    target,
                    staff,
                    points,
                });
            }
        }
    }
    let mut clip = Clip {
        length: end - start,
        whole_bars: selection.whole_bars && !master.is_empty(),
        master,
        tempo,
        automation,
        bar_lines,
        staves,
        pieces: Vec::new(),
        text: String::new(),
    };
    if clip.whole_bars && start != resolved.start {
        // Rounded outwards to whole bars: the onsets move with the start.
        let shift = resolved.start - start;
        for staff in &mut clip.staves {
            for voice in &mut staff.voices {
                for (onset, _) in voice.iter_mut() {
                    *onset += shift;
                }
            }
        }
    }
    for &staff_id in &selection.staves {
        let Some((track, _)) = staff_of(score, staff_id) else {
            continue;
        };
        if track.instrument.kind != InstrumentKind::Drums {
            continue;
        }
        for (piece, kit) in track.instrument.drum_pieces.iter().enumerate() {
            let piece = piece as u16;
            let used = clip
                .staves
                .iter()
                .flat_map(|s| s.voices.iter().flatten())
                .any(|(_, b)| {
                    b.notes
                        .iter()
                        .any(|n| matches!(n.pitch, NotePitch::Drum { piece: p } if p == piece))
                });
            if used && !clip.pieces.iter().any(|(p, _)| *p == piece) {
                clip.pieces.push((piece, kit.name.clone()));
            }
        }
    }
    clip.text = ascii_tab(&clip);
    Ok(clip)
}

// ---- ASCII tab ------------------------------------------------------------------------------

fn note_name(midi: u8) -> &'static str {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    NAMES[usize::from(midi % 12)]
}

/// The fretted staves of a clip as ASCII tab: a block per staff, the highest string first,
/// labelled with the open string's note; every beat is as wide as its longest fret number
/// plus one (at least two), with `-` as filler and `|` at bar lines.
fn ascii_tab(clip: &Clip) -> String {
    let mut text = String::new();
    for staff in clip
        .staves
        .iter()
        .filter(|s| s.kind == InstrumentKind::Fretted)
    {
        // Every onset of the staff, with the frets (string → text) sounding there.
        let mut columns: Vec<(Rational, Vec<(u8, String)>)> = Vec::new();
        for (onset, beat) in staff.voices.iter().flatten() {
            if beat.grace.is_some() {
                continue;
            }
            let notes: Vec<(u8, String)> = beat
                .notes
                .iter()
                .filter_map(|n| match n.pitch {
                    NotePitch::Fretted { string, fret } => Some((string, fret.to_string())),
                    _ => None,
                })
                .collect();
            match columns.iter_mut().find(|c| c.0 == *onset) {
                Some(column) => column.1.extend(notes),
                None => columns.push((*onset, notes)),
            }
        }
        columns.sort_by_key(|c| c.0);
        let mut lines: Vec<String> = (0..staff.tuning.len())
            .rev()
            .map(|s| format!("{}|", note_name(staff.tuning[s])))
            .collect();
        let width_of = |notes: &[(u8, String)]| {
            notes
                .iter()
                .map(|n| n.1.len() + 1)
                .max()
                .unwrap_or(2)
                .max(2)
        };
        let mut next_bar_line = 0;
        for (onset, notes) in &columns {
            let mut bar_line = false;
            while next_bar_line < clip.bar_lines.len() && clip.bar_lines[next_bar_line] <= *onset {
                bar_line = true;
                next_bar_line += 1;
            }
            let width = width_of(notes);
            for (row, line) in lines.iter_mut().enumerate() {
                let string = (staff.tuning.len() - 1 - row) as u8;
                if bar_line {
                    line.push('|');
                }
                let fret = notes.iter().find(|n| n.0 == string).map(|n| n.1.as_str());
                let cell = fret.unwrap_or("");
                line.push_str(cell);
                line.extend(std::iter::repeat_n('-', width - cell.len()));
            }
        }
        for line in &mut lines {
            line.push('|');
        }
        for line in lines {
            text.push_str(&line);
            text.push('\n');
        }
        text.push('\n');
    }
    text.trim_end().to_string()
}

// ---- Text form (for pasting between windows) ------------------------------------------------

const TEXT_HEADER: &str = "taktloft-clip 1\n";

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= chunk.len() {
                out.push(BASE64[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0);
    for byte in text.bytes() {
        if byte.is_ascii_whitespace() || byte == b'=' {
            continue;
        }
        let value = BASE64.iter().position(|&c| c == byte)? as u32;
        bits = bits << 6 | value;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count & 0xFF) as u8);
        }
    }
    Some(out)
}

struct Put(Vec<u8>);

impl Put {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn i64(&mut self, v: i64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f64(&mut self, v: f64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn rational(&mut self, v: Rational) {
        self.i64(v.num());
        self.i64(v.den());
    }
    fn bytes(&mut self, b: &[u8]) {
        self.u32(b.len() as u32);
        self.0.extend_from_slice(b);
    }
}

struct Get<'a>(&'a [u8]);

impl<'a> Get<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn i64(&mut self) -> Option<i64> {
        Some(i64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn f32(&mut self) -> Option<f32> {
        Some(f32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn f64(&mut self) -> Option<f64> {
        Some(f64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn rational(&mut self) -> Option<Rational> {
        let (n, d) = (self.i64()?, self.i64()?);
        (d != 0).then(|| Rational::new(n, d))
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.u32()? as usize;
        self.take(n)
    }
}

impl Clip {
    /// The clip as text that another window can paste: a header line and the clip in the
    /// document's own value encoding, as base64.
    pub fn to_text(&self) -> String {
        let mut w = Put(Vec::new());
        w.u8(u8::from(self.whole_bars));
        w.rational(self.length);
        w.u32(self.bar_lines.len() as u32);
        for &line in &self.bar_lines {
            w.rational(line);
        }
        w.u32(self.master.len() as u32);
        for properties in &self.master {
            let bar = MasterBar::with_properties(NONE_ID, properties.clone());
            w.bytes(&document::codec::encode_master_bar(&bar, None));
        }
        w.u32(self.tempo.len() as u32);
        for (offset, tempo) in &self.tempo {
            w.rational(*offset);
            w.f64(tempo.quarters_per_minute);
            w.f64(tempo.beats_per_minute);
            w.rational(tempo.beat_unit);
            w.u8(u8::from(tempo.ramp_to_next));
        }
        w.u32(self.staves.len() as u32);
        for staff in &self.staves {
            w.u8(staff.kind as u8);
            w.bytes(&staff.tuning);
            w.u8(staff.capo);
            for voice in &staff.voices {
                w.u32(voice.len() as u32);
                for (onset, beat) in voice {
                    w.rational(*onset);
                    w.bytes(&document::codec::encode_beat(beat));
                }
            }
        }
        // The chords come after everything older versions read, so they ignore them.
        for staff in &self.staves {
            w.u32(staff.chords.len() as u32);
            for chord in &staff.chords {
                w.bytes(&document::codec::encode_chord(chord));
            }
        }
        // The automation comes after the chords, for the same reason.
        w.u32(self.automation.len() as u32);
        for lane in &self.automation {
            w.u8(lane.target as u8);
            w.u32(lane.staff as u32);
            w.u32(lane.points.len() as u32);
            for (offset, value, shape) in &lane.points {
                w.rational(*offset);
                w.f32(*value);
                w.u8(*shape as u8);
            }
        }
        // The tempo texts come last, for the same reason.
        for (_, tempo) in &self.tempo {
            w.bytes(tempo.text.as_bytes());
        }
        format!("{TEXT_HEADER}{}", base64_encode(&w.0))
    }

    /// Reads what [`Clip::to_text`] wrote.
    pub fn from_text(text: &str) -> Option<Clip> {
        let bytes = base64_decode(text.strip_prefix(TEXT_HEADER)?)?;
        let mut r = Get(&bytes);
        let whole_bars = r.u8()? != 0;
        let length = r.rational()?;
        let mut bar_lines = Vec::new();
        for _ in 0..r.u32()? {
            bar_lines.push(r.rational()?);
        }
        let mut master = Vec::new();
        for _ in 0..r.u32()? {
            let (bar, _) = document::codec::decode_master_bar(r.bytes()?).ok()?;
            master.push(bar.properties());
        }
        let mut tempo = Vec::new();
        for _ in 0..r.u32()? {
            let offset = r.rational()?;
            tempo.push((
                offset,
                Tempo {
                    quarters_per_minute: r.f64()?,
                    beats_per_minute: r.f64()?,
                    beat_unit: r.rational()?,
                    ramp_to_next: r.u8()? != 0,
                    text: String::new(),
                },
            ));
        }
        let mut staves = Vec::new();
        for _ in 0..r.u32()? {
            let kind = match r.u8()? {
                0 => InstrumentKind::Fretted,
                1 => InstrumentKind::Drums,
                2 => InstrumentKind::Pitched,
                _ => return None,
            };
            let tuning = r.bytes()?.to_vec();
            let capo = r.u8()?;
            let mut voices: [Vec<(Rational, Beat)>; 4] = Default::default();
            for voice in &mut voices {
                for _ in 0..r.u32()? {
                    let onset = r.rational()?;
                    voice.push((onset, document::codec::decode_beat(r.bytes()?).ok()?));
                }
            }
            staves.push(ClipStaff {
                kind,
                tuning,
                capo,
                voices,
                chords: Vec::new(),
                targets: None,
            });
        }
        // Clips written before chords existed end here.
        for staff in &mut staves {
            let Some(count) = r.u32() else { break };
            for _ in 0..count {
                staff
                    .chords
                    .push(document::codec::decode_chord(r.bytes()?).ok()?);
            }
        }
        // Clips written before automation existed end here.
        let mut automation = Vec::new();
        if let Some(count) = r.u32() {
            for _ in 0..count {
                let target = match r.u8()? {
                    0 => ClipTarget::MasterVolume,
                    1 => ClipTarget::TrackVolume,
                    2 => ClipTarget::TrackPan,
                    _ => return None,
                };
                let staff = r.u32()? as usize;
                let mut points = Vec::new();
                for _ in 0..r.u32()? {
                    let offset = r.rational()?;
                    let value = r.f32()?;
                    let shape = CurveShape::ALL.get(usize::from(r.u8()?))?.1;
                    points.push((offset, value, shape));
                }
                automation.push(ClipLane {
                    target,
                    staff,
                    points,
                });
            }
        }
        // Clips written before tempo texts existed end here.
        for (_, tempo) in &mut tempo {
            let Some(text) = r.bytes() else { break };
            tempo.text = String::from_utf8(text.to_vec()).ok()?;
        }
        let mut clip = Clip {
            length,
            whole_bars,
            master,
            tempo,
            automation,
            bar_lines,
            staves,
            pieces: Vec::new(),
            text: String::new(),
        };
        clip.text = ascii_tab(&clip);
        Some(clip)
    }
}

// ---- Paste ----------------------------------------------------------------------------------

/// Whether the system clipboard's `text` is the ASCII tab we wrote: the clipboard may change
/// line endings (Windows stores CR LF) or the whitespace at the end.
fn same_text(ours: &str, text: &str) -> bool {
    ours.trim_end()
        .lines()
        .eq(text.trim_end().lines().map(str::trim_end))
}

pub(super) const INSERT: u8 = 1;
const MERGE: u8 = 2;

pub(crate) fn paste(
    doc: &mut Document,
    clip: &mut Option<Clip>,
    staff_order: &[Id],
    command: &EditCommand,
) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    // Which clip: ours, or one another window wrote as text.
    let foreign;
    let source: &Clip = match &command.text {
        Some(text) if clip.as_ref().is_none_or(|own| !same_text(&own.text, text)) => {
            foreign = Clip::from_text(text);
            match &foreign {
                Some(clip) => clip,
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
    outcome.selection = selection_for(score, &staves, voice, voices.max(1), start, end, whole_bars);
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
    let length = |b: &model::TimelineBar| b.time_signature.bar_length();
    let first = timeline
        .iter()
        .find(|b| b.start <= start && start < b.start + length(b))?;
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
    let last_end = last.start + length(last);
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
    })
}

/// The voice of the target a clip voice goes to: a clip with one voice goes into the cursor's
/// voice, otherwise voices keep their numbers.
pub(super) fn target_voice(source: &ClipStaff, v: usize, cursor_voice: u8) -> u8 {
    if let Some(targets) = source.targets {
        return targets[v];
    }
    let used = source.voices.iter().filter(|l| !l.is_empty()).count();
    if used == 1 { cursor_voice } else { v as u8 }
}

fn rests(length: Rational, template: &Beat) -> Vec<Beat> {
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
fn plain() -> Beat {
    Beat::rest(
        NONE_ID,
        Beat {
            id: NONE_ID,
            duration: super::cursor::quarter(),
            grace: None,
            dynamic: model::Dynamic::default(),
            stroke: None,
            marks: Default::default(),
            chord: None,
            lyrics: Vec::new(),
            notes: Vec::new(),
        }
        .properties(),
    )
}

/// The clip's beats of one clip bar (whole bars): those with onsets in
/// `[from, from + length)`.
fn bar_beats(list: &[(Rational, Beat)], from: Rational, length: Rational) -> Vec<Beat> {
    list.iter()
        .filter(|(onset, _)| *onset >= from && *onset < from + length)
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
            let mut from = Rational::ZERO;
            for (i, properties) in source.master.iter().enumerate() {
                let length = properties.time_signature.bar_length();
                let Some(bar) = timeline.get(here_index + i) else {
                    break;
                };
                for v in 0..4u8 {
                    let list = &clip_staff.voices[usize::from(v)];
                    let beats = bar_beats(list, from, length);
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
                from += length;
            }
            continue;
        }
        for bar in &timeline {
            let length = bar.time_signature.bar_length();
            let bar_end = bar.start + length;
            if bar.start >= we || bar_end <= ws {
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
                    if abs >= bar.start + ws_rel && abs < bar.start + we_rel {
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
        .find(|b| b.start <= time && time < b.start + b.time_signature.bar_length())?;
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
        bars: source.master.clone(),
    })?;
    let ids = doc.created().to_vec();
    let mut from = Rational::ZERO;
    let mut starts = Vec::new();
    for properties in &source.master {
        starts.push(from);
        from += properties.time_signature.bar_length();
    }
    for &(k, staff) in pairs {
        for (v, list) in source.staves[k].voices.iter().enumerate() {
            for (i, properties) in source.master.iter().enumerate() {
                let beats = bar_beats(list, starts[i], properties.time_signature.bar_length());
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
        let i = starts
            .iter()
            .rposition(|&s| s <= *offset)
            .unwrap_or(0)
            .min(ids.len() - 1);
        doc.apply(Op::AddTempoChange {
            bar: ids[i],
            offset: *offset - starts[i],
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
    let mut starts = Vec::with_capacity(count);
    let mut at = Rational::ZERO;
    for properties in &clip.master[..count] {
        starts.push(at);
        at += properties.time_signature.bar_length();
    }
    let mut jobs: Vec<(AutomationTarget, Vec<automation::NewPoint>)> = Vec::new();
    for lane in &clip.automation {
        let points: Vec<automation::NewPoint> = lane
            .points
            .iter()
            .filter_map(|&(offset, value, shape)| {
                let i = starts.iter().rposition(|&s| s <= offset)?;
                // Inside the bar the clip put it; at most at the target bar's end.
                let bar = &score.master_bars[first + i];
                let within = (offset - starts[i]).min(bar.time_signature.bar_length());
                Some((first + i, within, value, shape))
            })
            .collect();
        let mut targets: Vec<AutomationTarget> = Vec::new();
        match lane.target {
            ClipTarget::MasterVolume => targets.push(AutomationTarget::MasterVolume),
            ClipTarget::TrackVolume | ClipTarget::TrackPan => {
                for &(k, staff) in pairs {
                    let Some((track, _)) = staff_of(score, staff) else {
                        continue;
                    };
                    if k != lane.staff {
                        continue;
                    }
                    targets.push(if lane.target == ClipTarget::TrackVolume {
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

// ---- Merge ----------------------------------------------------------------------------------

fn same_place(a: NotePitch, b: NotePitch) -> bool {
    match (a, b) {
        (NotePitch::Fretted { string: a, .. }, NotePitch::Fretted { string: b, .. }) => a == b,
        (NotePitch::Pitched { midi: a }, NotePitch::Pitched { midi: b }) => a == b,
        (NotePitch::Drum { piece: a }, NotePitch::Drum { piece: b }) => a == b,
        _ => false,
    }
}

/// A beat of one voice with where it sits in the bar.
struct Placed {
    on: Rational,
    end: Rational,
    beat: Beat,
}

fn place(beats: impl Iterator<Item = (Rational, Beat)>) -> (Vec<Placed>, Vec<(Rational, Beat)>) {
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
    target_graces: Vec<(Rational, Beat)>,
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
            }
            // The rest of a beat that goes on under the other one is not sung again.
            (None, None) => properties.lyrics.clear(),
            _ => {}
        }
        let parts = Duration::decompose(e - s, properties.duration.tuplet)?;
        // Graces of the target stay in front of their beat.
        for (on, grace) in &target_graces {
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
    Some(out)
}

fn merge(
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
            let length = bar.time_signature.bar_length();
            let bar_end = bar.start + length;
            if bar.start >= we || bar_end <= ws {
                continue;
            }
            let mut used: Vec<u8> = bar.bar.voices.iter().map(|v| v.slot).collect();
            for (v, list) in clip_staff.voices.iter().enumerate() {
                if list.is_empty() {
                    continue;
                }
                let in_bar: Vec<(Rational, Beat)> = list
                    .iter()
                    .filter(|(on, _)| t0 + *on >= bar.start.max(ws) && t0 + *on < bar_end.min(we))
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
                let (target, graces) = place(current.iter().cloned());
                let (clipped, _) = place(in_bar.iter().cloned());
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

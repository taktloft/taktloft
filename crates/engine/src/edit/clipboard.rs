// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Copy and paste: a clip is the selected beats of each staff with their onsets, and for whole
//! bars also the bars' properties, the tempo changes and the automation points. Pasting overwrites, inserts or
//! merges.

mod merge;
pub(super) mod musicxml;
mod text;
mod write;

use model::{
    AutomationTarget, Beat, Chord, CurveShape, Id, InstrumentKind, MasterBarProperties, NotePitch,
    Score, Tempo,
};
use timing::Rational;

use super::cursor::staff_of;
use super::selection::{self, master_range};
use super::{Problem, Selection};

use text::ascii_tab;
pub(super) use write::{paste, target_voice};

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
    /// Copied as whole tracks ([`Selection::whole_tracks`]): a paste puts its staves on the
    /// score's staves one after the other from the cursor's staff, hidden tracks too, so each
    /// track lands on a track. Any other clip goes onto the staves the UI shows. Only for a
    /// clip copied in this window (the text form doesn't carry it).
    pub whole_tracks: bool,
}

impl Clip {
    /// Whether the beat is a grace beat at the clip's end: it follows the last beat.
    fn ends_with_grace(&self, onset: Rational, beat: &Beat) -> bool {
        beat.grace.is_some() && onset == self.length
    }

    /// Whether the clip, from `t0` on, writes into the bar. One of grace beats alone has no
    /// length, but a place.
    fn reaches(&self, t0: Rational, start: Rational, end: Rational) -> bool {
        let to = t0 + self.length;
        start < to && end > t0 || t0 == to && start <= t0 && t0 < end
    }

    /// Where each bar of a clip of whole bars starts and how long it is. A copied pickup bar is
    /// shorter than its time signature; the bar lines say where it ends.
    pub(crate) fn bar_spans(&self) -> Vec<(Rational, Rational)> {
        let mut at = Rational::ZERO;
        let spans = self.master.iter().enumerate().map(|(i, properties)| {
            let from = at;
            at = match self.bar_lines.get(i) {
                Some(&line) => line,
                None if i + 1 == self.master.len() => self.length,
                None => from + properties.time_signature.bar_length(),
            };
            (from, at - from)
        });
        spans.collect()
    }
}

/// Which lane a clip's automation points belong to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipTarget {
    MasterVolume,
    TrackVolume,
    TrackPan,
    DrumVolume(u8),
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
        for hit in selection::played_in(score, &one) {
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
        master = range
            .clone()
            .map(|bar| MasterBarProperties {
                pickup: score.is_pickup(bar),
                ..score.master_bars[bar].properties()
            })
            .collect();
        for change in &score.tempo_changes {
            if range.contains(&change.bar) {
                tempo.push((starts[change.bar] - start + change.offset, change.tempo()));
            }
        }
        for lane in &score.automation {
            let (target, staff) = match lane.target {
                AutomationTarget::MasterVolume => (ClipTarget::MasterVolume, 0),
                AutomationTarget::TrackVolume(track)
                | AutomationTarget::TrackPan(track)
                | AutomationTarget::DrumVolume(track, _) => {
                    let Some(staff) = staff_tracks.iter().position(|&t| t == track) else {
                        continue;
                    };
                    let kind = if let AutomationTarget::DrumVolume(_, key) = lane.target {
                        ClipTarget::DrumVolume(key)
                    } else if lane.target.is_volume() {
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
        whole_tracks: selection.whole_tracks,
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

/// Whether the system clipboard's `text` is the ASCII tab we wrote: the clipboard may change
/// line endings (Windows stores CR LF) or the whitespace at the end.
fn same_text(ours: &str, text: &str) -> bool {
    ours.trim_end()
        .lines()
        .eq(text.trim_end().lines().map(str::trim_end))
}

pub(super) const INSERT: u8 = 1;
const MERGE: u8 = 2;

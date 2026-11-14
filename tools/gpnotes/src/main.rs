// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `gpnotes`: the notes of a Guitar Pro file with their times, as JSON.
//!
//! ```text
//! gpnotes song.gp > song.notes.json          # every track
//! gpnotes song.gp --tracks 1,3 --pretty      # some tracks (1-based), indented
//! ```
//!
//! Made for preparing training data for a notes-to-audio model (`ml/README.md`): the output
//! says, for every note of every fretted track, when it starts and ends (in seconds and in
//! quarter notes from the start of bar 1), on which string and fret, at which MIDI pitch, and
//! with which techniques. Bars are in playback order. Repeats, alternate endings and jumps are
//! expanded; tempo ramps are linear in score position, as Guitar Pro plays them.
//!
//! Ties are merged: a tied note extends the note it continues and has no entry of its own.
//! Grace notes get their written length (at most 0.1 s) before the beat, or on it.

use std::fmt::Write as _;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use model::{
    DirectionJump, DirectionTarget, Dynamic, Grace, InstrumentKind, NotePitch, Score, Track,
};
use timing::Rational;

#[derive(Parser)]
#[command(about = "Exports the timed notes of a Guitar Pro file as JSON")]
struct Cli {
    /// The .gp file
    file: PathBuf,
    /// Only these tracks, 1-based and comma-separated (default: all)
    #[arg(long, value_delimiter = ',')]
    tracks: Vec<usize>,
    /// Indent the JSON
    #[arg(long)]
    pretty: bool,
}

const FORMAT_VERSION: u32 = 1;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let bytes =
        std::fs::read(&cli.file).with_context(|| format!("reading {}", cli.file.display()))?;
    let import =
        io_gp::import(&bytes).with_context(|| format!("importing {}", cli.file.display()))?;
    let score = &import.score;
    let order = playback_order(score);
    let timeline = Timeline::new(score, &order);
    let tracks: Vec<usize> = if cli.tracks.is_empty() {
        (0..score.tracks.len()).collect()
    } else {
        cli.tracks.iter().map(|t| t.saturating_sub(1)).collect()
    };
    let mut out = Json::new(cli.pretty);
    out.open('{');
    out.key("format").string("taktloft-notes");
    out.key("version").number(f64::from(FORMAT_VERSION));
    out.key("gp_version").string(&import.info.gp_version);
    out.key("title").string(&score.meta.title);
    out.key("duration_s").number(timeline.end_seconds());
    out.key("not_imported");
    out.open('{');
    for (k, v) in &import.info.not_imported {
        out.key(k).number(*v as f64);
    }
    out.close('}');
    write_bars(&mut out, score, &order, &timeline);
    out.key("tracks");
    out.open('[');
    for &t in &tracks {
        if let Some(track) = score.tracks.get(t) {
            write_track(&mut out, t, track, &order, &timeline);
        }
    }
    out.close(']');
    out.close('}');
    println!("{}", out.finish());
    Ok(())
}

/// The master bars in the order they are played.
fn playback_order(score: &Score) -> Vec<usize> {
    let bars = &score.master_bars;
    let find = |target: DirectionTarget| bars.iter().position(|b| b.targets.contains(&target));
    let mut order = Vec::new();
    let mut i = 0;
    let mut repeat_start = 0;
    // Pass through the current repeated range (1-based); alternate endings after the range's
    // closing bar still see the pass that ended it.
    let mut pass: u32 = 1;
    let mut jumping_back = false;
    let mut jumped = false;
    let mut stop_at_fine = false;
    let mut to_coda: Option<DirectionTarget> = None;
    let mut guard = 0;
    while i < bars.len() && guard < 100_000 {
        guard += 1;
        let bar = &bars[i];
        if bar.repeat_start {
            repeat_start = i;
            if !jumping_back {
                pass = 1;
            }
        }
        jumping_back = false;
        if bar.alternate_endings != 0 && bar.alternate_endings & (1 << (pass - 1).min(31)) == 0 {
            i += 1;
            continue;
        }
        order.push(i);
        if stop_at_fine && bar.targets.contains(&DirectionTarget::Fine) {
            break;
        }
        if let Some(times) = bar.repeat_end
            && !jumped
            && pass < times
        {
            pass += 1;
            jumping_back = true;
            i = repeat_start;
            continue;
        }
        if let Some(coda) = to_coda
            && bar.jumps.iter().any(|j| {
                matches!(
                    (j, coda),
                    (DirectionJump::DaCoda, DirectionTarget::Coda)
                        | (DirectionJump::DaDoubleCoda, DirectionTarget::DoubleCoda)
                )
            })
            && let Some(c) = find(coda)
        {
            to_coda = None;
            i = c;
            continue;
        }
        if !jumped && let Some(jump) = bar.jumps.first() {
            use DirectionJump::*;
            let (target, coda, fine) = match jump {
                DaCapo => (None, None, false),
                DaCapoAlCoda => (None, Some(DirectionTarget::Coda), false),
                DaCapoAlDoubleCoda => (None, Some(DirectionTarget::DoubleCoda), false),
                DaCapoAlFine => (None, None, true),
                DalSegno => (Some(DirectionTarget::Segno), None, false),
                DalSegnoAlCoda => (
                    Some(DirectionTarget::Segno),
                    Some(DirectionTarget::Coda),
                    false,
                ),
                DalSegnoAlDoubleCoda => (
                    Some(DirectionTarget::Segno),
                    Some(DirectionTarget::DoubleCoda),
                    false,
                ),
                DalSegnoAlFine => (Some(DirectionTarget::Segno), None, true),
                DalSegnoSegno => (Some(DirectionTarget::SegnoSegno), None, false),
                DalSegnoSegnoAlCoda => (
                    Some(DirectionTarget::SegnoSegno),
                    Some(DirectionTarget::Coda),
                    false,
                ),
                DalSegnoSegnoAlDoubleCoda => (
                    Some(DirectionTarget::SegnoSegno),
                    Some(DirectionTarget::DoubleCoda),
                    false,
                ),
                DalSegnoSegnoAlFine => (Some(DirectionTarget::SegnoSegno), None, true),
                DaCoda | DaDoubleCoda => {
                    i += 1;
                    continue;
                }
            };
            jumped = true;
            to_coda = coda;
            stop_at_fine = fine;
            i = match target {
                None => 0,
                Some(t) => find(t).unwrap_or(0),
            };
            continue;
        }
        i += 1;
    }
    order
}

/// Score positions (whole notes, as if the bars were written out in playback order) to
/// seconds, with tempo changes and linear ramps.
struct Timeline {
    /// Start of each played bar in whole notes, plus the end.
    bar_starts: Vec<Rational>,
    /// (position in whole notes, seconds there, quarters per minute there, ramp target or
    /// the same value), ordered by position.
    segments: Vec<(f64, f64, f64, f64)>,
}

impl Timeline {
    fn new(score: &Score, order: &[usize]) -> Timeline {
        let mut bar_starts = Vec::with_capacity(order.len() + 1);
        let mut pos = Rational::ZERO;
        for &b in order {
            bar_starts.push(pos);
            pos += score.master_bars[b].time_signature.bar_length();
        }
        bar_starts.push(pos);
        // Every played instance of a bar gets the tempo changes of that bar.
        let mut changes: Vec<(f64, f64, bool)> = Vec::new();
        for (played, &b) in order.iter().enumerate() {
            for t in score.tempo_changes.iter().filter(|t| t.bar == b) {
                changes.push((
                    (bar_starts[played] + t.offset).to_f64(),
                    t.quarters_per_minute.max(1.0),
                    t.ramp_to_next,
                ));
            }
        }
        changes.sort_by(|a, b| a.0.total_cmp(&b.0));
        if changes.first().is_none_or(|c| c.0 > 0.0) {
            let first = score
                .tempo_changes
                .first()
                .map_or(120.0, |t| t.quarters_per_minute);
            changes.insert(0, (0.0, first, false));
        }
        let mut segments: Vec<(f64, f64, f64, f64)> = Vec::new();
        for (k, &(p, qpm, ramp)) in changes.iter().enumerate() {
            let target = if ramp {
                changes.get(k + 1).map_or(qpm, |n| n.1)
            } else {
                qpm
            };
            let seconds = match segments.last() {
                None => 0.0,
                Some(&(p0, s0, q0, q1)) => s0 + segment_seconds(p0, p, q0, q1, p),
            };
            segments.push((p, seconds, qpm, target));
        }
        Timeline {
            bar_starts,
            segments,
        }
    }

    fn seconds(&self, pos: f64) -> f64 {
        let i = self.segments.partition_point(|s| s.0 <= pos).max(1) - 1;
        let (p0, s0, q0, q1) = self.segments[i];
        let p1 = self.segments.get(i + 1).map_or(f64::INFINITY, |s| s.0);
        s0 + segment_seconds(p0, p1, q0, q1, pos)
    }

    fn tempo(&self, pos: f64) -> f64 {
        let i = self.segments.partition_point(|s| s.0 <= pos).max(1) - 1;
        let (p0, _, q0, q1) = self.segments[i];
        let p1 = self.segments.get(i + 1).map_or(f64::INFINITY, |s| s.0);
        if q0 == q1 || !p1.is_finite() {
            q0
        } else {
            q0 + (q1 - q0) * (pos - p0) / (p1 - p0)
        }
    }

    fn end_seconds(&self) -> f64 {
        self.seconds(self.bar_starts.last().map_or(0.0, |p| p.to_f64()))
    }
}

/// Seconds from `p0` to `pos` (whole notes) in a segment from `p0` to `p1` whose tempo goes
/// linearly from `q0` to `q1` quarters per minute.
fn segment_seconds(p0: f64, p1: f64, q0: f64, q1: f64, pos: f64) -> f64 {
    let quarters = 4.0 * (pos - p0);
    if (q1 - q0).abs() < 1e-9 || !p1.is_finite() {
        return quarters * 60.0 / q0;
    }
    let length = 4.0 * (p1 - p0);
    let slope = (q1 - q0) / length; // qpm per quarter
    let q = q0 + slope * quarters;
    60.0 / slope * (q / q0).ln()
}

fn write_bars(out: &mut Json, score: &Score, order: &[usize], tl: &Timeline) {
    out.key("bars");
    out.open('[');
    for (played, &b) in order.iter().enumerate() {
        let bar = &score.master_bars[b];
        let start = tl.bar_starts[played].to_f64();
        let end = tl.bar_starts[played + 1].to_f64();
        let section = score
            .sections
            .iter()
            .rev()
            .find(|s| s.first_bar <= b)
            .map(|s| (s.letter.as_str(), s.name.as_str()));
        out.open('{');
        out.key("played").number(played as f64);
        out.key("bar").number(b as f64);
        out.key("start_s").number(tl.seconds(start));
        out.key("end_s").number(tl.seconds(end));
        out.key("start_q").number(4.0 * start);
        out.key("length_q").number(4.0 * (end - start));
        out.key("time_signature")
            .string(&bar.time_signature.to_string());
        out.key("qpm").number(tl.tempo(start));
        if let Some((letter, name)) = section {
            out.key("section_letter").string(letter);
            out.key("section").string(name);
            out.key("section_start")
                .boolean(score.sections.iter().any(|s| s.first_bar == b));
        }
        out.close('}');
    }
    out.close(']');
}

fn dynamic_name(d: Dynamic) -> &'static str {
    match d {
        Dynamic::PPP => "ppp",
        Dynamic::PP => "pp",
        Dynamic::P => "p",
        Dynamic::MP => "mp",
        Dynamic::MF => "mf",
        Dynamic::F => "f",
        Dynamic::FF => "ff",
        Dynamic::FFF => "fff",
    }
}

/// A note before writing, with its index so ties can extend it.
struct Out {
    played_bar: usize,
    voice: u8,
    start_q: f64,
    end_q: f64,
    start_s: f64,
    end_s: f64,
    string: u8,
    fret: u8,
    pitch: u8,
    grace: Option<Grace>,
    dynamic: Dynamic,
    chord_size: usize,
    tied_bars: usize,
    hammer_from_previous: bool,
    note: model::Note,
}

fn write_track(out: &mut Json, index: usize, track: &Track, order: &[usize], tl: &Timeline) {
    out.open('{');
    out.key("index").number(index as f64 + 1.0);
    out.key("name").string(&track.name);
    out.key("gp_type").string(&track.instrument.gp_type);
    out.key("midi_program")
        .number(f64::from(track.instrument.midi_program));
    let kind = match track.instrument.kind {
        InstrumentKind::Fretted => "fretted",
        InstrumentKind::Drums => "drums",
        InstrumentKind::Pitched => "pitched",
    };
    out.key("kind").string(kind);
    let Some(staff) = track.staves.first() else {
        out.close('}');
        return;
    };
    out.key("tuning");
    out.open('[');
    for &p in &staff.tuning {
        out.number(f64::from(p));
    }
    out.close(']');
    out.key("capo").number(f64::from(staff.capo_fret));
    out.key("has_meter_regions")
        .boolean(!staff.regions.is_empty());
    let mut notes: Vec<Out> = Vec::new();
    if track.instrument.kind == InstrumentKind::Fretted && !staff.tuning.is_empty() {
        // Last note per string, to extend on ties and mark hammer-ons.
        let mut last: Vec<Option<usize>> = vec![None; staff.tuning.len()];
        // Beats of all voices in time order, so ties connect across voices too.
        let mut beats: Vec<(Rational, usize, u8, &model::Beat)> = Vec::new();
        for (played, &b) in order.iter().enumerate() {
            let Some(bar) = staff.bars.get(b) else {
                continue;
            };
            for voice in &bar.voices {
                let mut onset = tl.bar_starts[played];
                for beat in &voice.beats {
                    beats.push((onset, played, voice.slot, beat));
                    onset += beat.bar_fill();
                }
            }
        }
        beats.sort_by_key(|b| (b.0, b.3.grace.is_none()));
        for (onset, played, slot, beat) in beats {
            let pos = onset.to_f64();
            let len = beat.duration.length().to_f64();
            let (start_q, end_q, start_s, end_s) = match beat.grace {
                None => (pos, pos + len, tl.seconds(pos), tl.seconds(pos + len)),
                Some(g) => {
                    let seconds = (tl.seconds(pos + len) - tl.seconds(pos)).min(0.1);
                    let t = tl.seconds(pos);
                    match g {
                        Grace::BeforeBeat => (pos, pos, t - seconds, t),
                        Grace::OnBeat => (pos, pos, t, t + seconds),
                    }
                }
            };
            let chord_size = beat.notes.len();
            for note in &beat.notes {
                let NotePitch::Fretted { string, fret } = note.pitch else {
                    continue;
                };
                let s = usize::from(string);
                if s >= staff.tuning.len() {
                    continue;
                }
                if note.tied
                    && let Some(k) = last[s]
                {
                    let prev = &mut notes[k];
                    prev.end_q = prev.end_q.max(end_q);
                    prev.end_s = prev.end_s.max(end_s);
                    prev.tied_bars += usize::from(prev.played_bar != played);
                    // A tie keeps the previous note's hammer-on to whatever follows.
                    prev.note.effects.hammer_pull |= note.effects.hammer_pull;
                    prev.note.effects.vibrato |= note.effects.vibrato;
                    if prev.note.effects.bend.is_none() {
                        prev.note.effects.bend = note.effects.bend;
                    }
                    continue;
                }
                let hammer_from_previous =
                    last[s].is_some_and(|k| notes[k].note.effects.hammer_pull);
                let pitch = staff.tuning[s]
                    .saturating_add(staff.capo_fret)
                    .saturating_add(fret);
                last[s] = Some(notes.len());
                notes.push(Out {
                    played_bar: played,
                    voice: slot,
                    start_q: 4.0 * start_q,
                    end_q: 4.0 * end_q,
                    start_s,
                    end_s,
                    string,
                    fret,
                    pitch,
                    grace: beat.grace,
                    dynamic: beat.dynamic,
                    chord_size,
                    tied_bars: 0,
                    hammer_from_previous,
                    note: note.clone(),
                });
            }
        }
    }
    notes.sort_by(|a, b| {
        a.start_s
            .total_cmp(&b.start_s)
            .then(a.string.cmp(&b.string))
    });
    out.key("notes");
    out.open('[');
    for n in &notes {
        write_note(out, n);
    }
    out.close(']');
    out.close('}');
}

fn write_note(out: &mut Json, n: &Out) {
    let fx = &n.note.effects;
    out.open('{');
    out.key("bar").number(n.played_bar as f64);
    out.key("voice").number(f64::from(n.voice));
    out.key("start_s").number(n.start_s);
    out.key("end_s").number(n.end_s);
    out.key("start_q").number(n.start_q);
    out.key("end_q").number(n.end_q);
    out.key("string").number(f64::from(n.string));
    out.key("fret").number(f64::from(n.fret));
    out.key("pitch").number(f64::from(n.pitch));
    out.key("dynamic").string(dynamic_name(n.dynamic));
    out.key("chord_size").number(n.chord_size as f64);
    if let Some(g) = n.grace {
        out.key("grace").string(match g {
            Grace::BeforeBeat => "before",
            Grace::OnBeat => "on",
        });
    }
    if n.tied_bars > 0 {
        out.key("tied_bars").number(n.tied_bars as f64);
    }
    let flag = |out: &mut Json, name: &str, on: bool| {
        if on {
            out.key(name).boolean(true);
        }
    };
    flag(out, "hammer_from_previous", n.hammer_from_previous);
    flag(out, "hammer_to_next", fx.hammer_pull);
    flag(out, "palm_mute", fx.palm_mute);
    flag(out, "let_ring", fx.let_ring);
    flag(out, "dead", fx.dead);
    flag(out, "ghost", fx.ghost);
    flag(out, "vibrato", fx.vibrato);
    flag(out, "tapped", fx.tapped);
    if fx.accent_flags != 0 {
        out.key("accent_flags").number(f64::from(fx.accent_flags));
    }
    if fx.slide_flags != 0 {
        out.key("slide_flags").number(f64::from(fx.slide_flags));
    }
    if let Some(h) = &fx.harmonic {
        out.key("harmonic");
        out.open('{');
        out.key("kind").string(&h.kind);
        out.key("fret").number(f64::from(h.fret));
        out.close('}');
    }
    if let Some(b) = &fx.bend {
        // Offsets in percent of the note, values in quarter tones × 25 (100 = whole tone).
        out.key("bend");
        out.open('[');
        for (o, v) in [b.origin, b.middle1, b.middle2, b.destination] {
            out.open('[');
            out.number(f64::from(o));
            out.number(f64::from(v));
            out.close(']');
        }
        out.close(']');
    }
    out.close('}');
}

/// A small JSON writer: objects, arrays, strings, numbers, booleans.
struct Json {
    text: String,
    pretty: bool,
    /// Per open container: has it had an entry yet?
    stack: Vec<bool>,
    after_key: bool,
}

impl Json {
    fn new(pretty: bool) -> Json {
        Json {
            text: String::new(),
            pretty,
            stack: Vec::new(),
            after_key: false,
        }
    }

    fn separator(&mut self) {
        if self.after_key {
            self.after_key = false;
            return;
        }
        if let Some(had) = self.stack.last_mut() {
            if *had {
                self.text.push(',');
            }
            *had = true;
            if self.pretty {
                self.text.push('\n');
                self.text.push_str(&"  ".repeat(self.stack.len()));
            }
        }
    }

    fn open(&mut self, c: char) {
        self.separator();
        self.text.push(c);
        self.stack.push(false);
    }

    fn close(&mut self, c: char) {
        let had = self.stack.pop().unwrap_or(false);
        if self.pretty && had {
            self.text.push('\n');
            self.text.push_str(&"  ".repeat(self.stack.len()));
        }
        self.text.push(c);
    }

    fn key(&mut self, k: &str) -> &mut Json {
        self.separator();
        self.quote(k);
        self.text.push(':');
        if self.pretty {
            self.text.push(' ');
        }
        self.after_key = true;
        self
    }

    fn string(&mut self, s: &str) {
        self.separator();
        self.quote(s);
    }

    fn number(&mut self, x: f64) {
        self.separator();
        if !x.is_finite() {
            self.text.push_str("null");
        } else if x == x.trunc() && x.abs() < 1e15 {
            let _ = write!(self.text, "{}", x as i64);
        } else {
            let _ = write!(self.text, "{}", (x * 1e6).round() / 1e6);
        }
    }

    fn boolean(&mut self, b: bool) {
        self.separator();
        self.text.push_str(if b { "true" } else { "false" });
    }

    fn quote(&mut self, s: &str) {
        self.text.push('"');
        for c in s.chars() {
            match c {
                '"' => self.text.push_str("\\\""),
                '\\' => self.text.push_str("\\\\"),
                c if (c as u32) < 0x20 => {
                    let _ = write!(self.text, "\\u{:04x}", c as u32);
                }
                c => self.text.push(c),
            }
        }
        self.text.push('"');
    }

    fn finish(self) -> String {
        self.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_tempo_segment() {
        // 4 quarters at 120 qpm = 2 s.
        assert!((segment_seconds(0.0, f64::INFINITY, 120.0, 120.0, 1.0) - 2.0).abs() < 1e-12);
    }

    #[test]
    fn ramp_segment_is_between_its_tempos() {
        // A bar ramping from 60 to 120 qpm takes between 2 s and 4 s, ln 2 * 4 s exactly.
        let s = segment_seconds(0.0, 1.0, 60.0, 120.0, 1.0);
        assert!((s - 4.0 * std::f64::consts::LN_2).abs() < 1e-9, "{s}");
    }

    fn bars(n: usize) -> Score {
        let mut ids = model::IdGen::new(1);
        let master_bars = (0..n)
            .map(|_| model::MasterBar {
                id: ids.next_id(),
                time_signature: timing::TimeSignature {
                    numerator: 4,
                    denominator: 4,
                },
                key_signature: model::KeySignature::default(),
                repeat_start: false,
                repeat_end: None,
                alternate_endings: 0,
                targets: Vec::new(),
                jumps: Vec::new(),
                triplet_feel: model::TripletFeel::None,
                double_bar: false,
                free_time: false,
            })
            .collect();
        Score {
            master_bars,
            ..Score::default()
        }
    }

    #[test]
    fn repeats_and_alternate_endings_are_expanded() {
        // |: 0 1 [1. 2 :|[2. 3 | 4
        let mut score = bars(5);
        score.master_bars[0].repeat_start = true;
        score.master_bars[2].alternate_endings = 0b01;
        score.master_bars[2].repeat_end = Some(2);
        score.master_bars[3].alternate_endings = 0b10;
        assert_eq!(playback_order(&score), vec![0, 1, 2, 0, 1, 3, 4]);
    }

    #[test]
    fn da_capo_al_fine() {
        let mut score = bars(4);
        score.master_bars[1].targets.push(DirectionTarget::Fine);
        score.master_bars[3].jumps.push(DirectionJump::DaCapoAlFine);
        assert_eq!(playback_order(&score), vec![0, 1, 2, 3, 0, 1]);
    }

    #[test]
    fn tempo_change_mid_song() {
        let mut score = bars(2);
        let mut ids = model::IdGen::new(9);
        for (bar, qpm) in [(0, 60.0), (1, 120.0)] {
            score.tempo_changes.push(model::TempoChange {
                id: ids.next_id(),
                bar,
                offset: Rational::ZERO,
                quarters_per_minute: qpm,
                beats_per_minute: qpm,
                beat_unit: Rational::new(1, 4),
                ramp_to_next: false,
            });
        }
        let order = playback_order(&score);
        let tl = Timeline::new(&score, &order);
        // Bar 1: 4 quarters at 60 = 4 s; bar 2: 4 quarters at 120 = 2 s.
        assert!((tl.seconds(1.0) - 4.0).abs() < 1e-9);
        assert!((tl.end_seconds() - 6.0).abs() < 1e-9);
    }

    #[test]
    fn json_writer_nests() {
        let mut j = Json::new(false);
        j.open('{');
        j.key("a").number(1.5);
        j.key("b");
        j.open('[');
        j.string("x\"y");
        j.boolean(true);
        j.close(']');
        j.close('}');
        assert_eq!(j.finish(), r#"{"a":1.5,"b":["x\"y",true]}"#);
    }
}

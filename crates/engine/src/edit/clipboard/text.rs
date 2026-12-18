// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A clip as text: the ASCII tab that other programs can read, and the encoding another
//! window of Taktloft can paste back.

use model::{Beat, CurveShape, InstrumentKind, MasterBar, NotePitch, Tempo};
use timing::Rational;

use super::{Clip, ClipLane, ClipStaff, ClipTarget, NONE_ID};

fn note_name(midi: u8) -> &'static str {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    NAMES[usize::from(midi % 12)]
}

/// The fretted staves of a clip as ASCII tab: a block per staff, the highest string first,
/// labelled with the open string's note; every beat is as wide as its longest fret number
/// plus one (at least two), with `-` as filler and `|` at bar lines.
pub(super) fn ascii_tab(clip: &Clip) -> String {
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
            match lane.target {
                ClipTarget::MasterVolume => w.u8(0),
                ClipTarget::TrackVolume => w.u8(1),
                ClipTarget::TrackPan => w.u8(2),
                ClipTarget::DrumVolume(key) => {
                    w.u8(3);
                    w.u8(key);
                }
            }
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
                    3 => ClipTarget::DrumVolume(r.u8().filter(|v| *v < 128)?),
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
            whole_tracks: false,
        };
        clip.text = ascii_tab(&clip);
        Some(clip)
    }
}

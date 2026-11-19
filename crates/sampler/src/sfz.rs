// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The SFZ parser: the subset listed in ADR 0006 and the crate docs.
//!
//! Headers `<control>`, `<global>`, `<master>`, `<group>` and `<region>` are inherited in that
//! order; any other header is skipped with its opcodes, with one warning. A value runs to the
//! end of the line or to the next `name=`, so sample paths may contain spaces.

use std::collections::{BTreeSet, HashMap};

/// What the parser found.
#[derive(Clone, Debug, Default)]
pub struct Parsed {
    pub regions: Vec<RegionSpec>,
    /// `default_path` of `<control>`, with `/` as the separator and a trailing `/` (or empty).
    pub default_path: String,
    pub warnings: Vec<String>,
}

/// How a region ends when its group is switched off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffMode {
    /// A 6 ms linear fade.
    Fast,
    /// The region's `ampeg_release`.
    Normal,
}

/// One `<region>`, with everything inherited from its groups. Times are in seconds, gains in
/// the unit the opcode uses (see the fields).
#[derive(Clone, Debug, PartialEq)]
pub struct RegionSpec {
    /// Path relative to the .sfz folder (`default_path` already applied); empty for `*silence`.
    pub sample: String,
    pub silence: bool,
    pub lokey: u8,
    pub hikey: u8,
    pub keycenter: u8,
    pub lovel: u8,
    pub hivel: u8,
    pub lorand: f32,
    pub hirand: f32,
    pub seq_length: u32,
    pub seq_position: u32,
    pub group: u32,
    pub off_by: u32,
    pub off_mode: OffMode,
    pub polyphony: Option<u32>,
    pub note_polyphony: Option<u32>,
    /// Percent.
    pub amp_veltrack: f32,
    /// dB.
    pub volume: f32,
    /// -100 to 100.
    pub pan: f32,
    /// Cents.
    pub tune: f32,
    /// Semitones.
    pub transpose: i32,
    /// Cents per key.
    pub keytrack: f32,
    pub attack: f32,
    pub hold: f32,
    pub decay: f32,
    /// Percent.
    pub sustain: f32,
    pub release: f32,
    /// First frame, in frames of the sample.
    pub offset: u32,
    /// Last frame played (inclusive), in frames of the sample.
    pub end: Option<u32>,
    pub one_shot: bool,
}

impl Default for RegionSpec {
    fn default() -> RegionSpec {
        RegionSpec {
            sample: String::new(),
            silence: false,
            lokey: 0,
            hikey: 127,
            keycenter: 60,
            lovel: 0,
            hivel: 127,
            lorand: 0.0,
            hirand: 1.0,
            seq_length: 1,
            seq_position: 1,
            group: 0,
            off_by: 0,
            off_mode: OffMode::Fast,
            polyphony: None,
            note_polyphony: None,
            amp_veltrack: 100.0,
            volume: 0.0,
            pan: 0.0,
            tune: 0.0,
            transpose: 0,
            keytrack: 100.0,
            attack: 0.0,
            hold: 0.0,
            decay: 0.0,
            sustain: 100.0,
            release: 0.0,
            offset: 0,
            end: None,
            one_shot: false,
        }
    }
}

/// Opcodes we read. Everything else gets one warning per name.
const KNOWN: &[&str] = &[
    "default_path",
    "sample",
    "key",
    "lokey",
    "hikey",
    "lovel",
    "hivel",
    "lorand",
    "hirand",
    "seq_length",
    "seq_position",
    "group",
    "off_by",
    "off_mode",
    "polyphony",
    "note_polyphony",
    "amp_veltrack",
    "volume",
    "pan",
    "tune",
    "transpose",
    "pitch_keycenter",
    "pitch_keytrack",
    "ampeg_attack",
    "ampeg_hold",
    "ampeg_decay",
    "ampeg_sustain",
    "ampeg_release",
    "offset",
    "end",
    "loop_mode",
    "trigger",
];

type Opcodes = HashMap<String, String>;

/// Parses SFZ text. Never fails: what can't be used becomes a warning.
pub fn parse(text: &str) -> Parsed {
    let mut parsed = Parsed::default();
    let text = strip_comments(text);
    let mut warned: BTreeSet<String> = BTreeSet::new();

    let mut control = Opcodes::new();
    let mut global = Opcodes::new();
    let mut master = Opcodes::new();
    let mut group = Opcodes::new();
    let mut region: Option<Opcodes> = None;
    let mut skipping = false;
    let mut scope = String::new();

    let mut regions: Vec<Opcodes> = Vec::new();
    let mut finish =
        |region: &mut Option<Opcodes>, global: &Opcodes, master: &Opcodes, group: &Opcodes| {
            if let Some(own) = region.take() {
                let mut all = global.clone();
                all.extend(master.clone());
                all.extend(group.clone());
                all.extend(own);
                regions.push(all);
            }
        };

    for token in tokens(&text, &mut parsed.warnings) {
        match token {
            Token::Header(name) => {
                skipping = false;
                match name.as_str() {
                    "control" => {
                        finish(&mut region, &global, &master, &group);
                    }
                    "global" => {
                        finish(&mut region, &global, &master, &group);
                        global.clear();
                        master.clear();
                        group.clear();
                    }
                    "master" => {
                        finish(&mut region, &global, &master, &group);
                        master.clear();
                        group.clear();
                    }
                    "group" => {
                        finish(&mut region, &global, &master, &group);
                        group.clear();
                    }
                    "region" => {
                        finish(&mut region, &global, &master, &group);
                        region = Some(Opcodes::new());
                    }
                    other => {
                        finish(&mut region, &global, &master, &group);
                        skipping = true;
                        if warned.insert(format!("<{other}>")) {
                            parsed
                                .warnings
                                .push(format!("header <{other}> is not supported; skipped"));
                        }
                    }
                }
                // Opcodes that follow go to this scope.
                scope = name;
            }
            Token::Opcode(name, value) => {
                if skipping {
                    continue;
                }
                if !KNOWN.contains(&name.as_str()) && warned.insert(name.clone()) {
                    parsed
                        .warnings
                        .push(format!("opcode {name} is not supported; ignored"));
                }
                match scope.as_str() {
                    "control" => {
                        control.insert(name, value);
                    }
                    "global" => {
                        global.insert(name, value);
                    }
                    "master" => {
                        master.insert(name, value);
                    }
                    "group" => {
                        group.insert(name, value);
                    }
                    "region" => {
                        if let Some(r) = region.as_mut() {
                            r.insert(name, value);
                        }
                    }
                    // Opcodes before any header.
                    _ => {
                        if warned.insert("outside".into()) {
                            parsed
                                .warnings
                                .push("opcodes outside any header ignored".into());
                        }
                    }
                }
            }
        }
    }
    finish(&mut region, &global, &master, &group);

    if let Some(path) = control.get("default_path") {
        let mut path = path.replace('\\', "/");
        if !path.is_empty() && !path.ends_with('/') {
            path.push('/');
        }
        parsed.default_path = path;
    }
    for ops in &regions {
        if let Some(spec) = region_spec(ops, &parsed.default_path, &mut parsed.warnings) {
            parsed.regions.push(spec);
        }
    }
    parsed
}

/// Builds a region from its merged opcodes; `None` if it can't play.
fn region_spec(
    ops: &Opcodes,
    default_path: &str,
    warnings: &mut Vec<String>,
) -> Option<RegionSpec> {
    let mut r = RegionSpec::default();
    let mut bad = |name: &str, value: &str| {
        warnings.push(format!("{name}={value}: not a valid value; ignored"));
    };

    // Plain numbers.
    macro_rules! number {
        ($name:literal, $dst:expr, $ty:ty) => {
            if let Some(v) = ops.get($name) {
                match v.trim().parse::<f64>() {
                    Ok(n) => $dst = n as $ty,
                    Err(_) => bad($name, v),
                }
            }
        };
    }
    // Keys and velocities may be given as note names.
    macro_rules! key {
        ($name:literal, $dst:expr) => {
            if let Some(v) = ops.get($name) {
                match parse_key(v) {
                    Some(n) => $dst = n,
                    None => bad($name, v),
                }
            }
        };
    }

    if let Some(v) = ops.get("key") {
        match parse_key(v) {
            Some(n) => {
                r.lokey = n;
                r.hikey = n;
                r.keycenter = n;
            }
            None => bad("key", v),
        }
    }
    key!("lokey", r.lokey);
    key!("hikey", r.hikey);
    key!("pitch_keycenter", r.keycenter);
    number!("lovel", r.lovel, u8);
    number!("hivel", r.hivel, u8);
    number!("lorand", r.lorand, f32);
    number!("hirand", r.hirand, f32);
    number!("seq_length", r.seq_length, u32);
    number!("seq_position", r.seq_position, u32);
    number!("group", r.group, u32);
    number!("off_by", r.off_by, u32);
    number!("amp_veltrack", r.amp_veltrack, f32);
    number!("volume", r.volume, f32);
    number!("pan", r.pan, f32);
    number!("tune", r.tune, f32);
    number!("transpose", r.transpose, i32);
    number!("pitch_keytrack", r.keytrack, f32);
    number!("ampeg_attack", r.attack, f32);
    number!("ampeg_hold", r.hold, f32);
    number!("ampeg_decay", r.decay, f32);
    number!("ampeg_sustain", r.sustain, f32);
    number!("ampeg_release", r.release, f32);
    number!("offset", r.offset, u32);
    if let Some(v) = ops.get("polyphony") {
        match v.trim().parse::<u32>() {
            Ok(n) => r.polyphony = Some(n),
            Err(_) => bad("polyphony", v),
        }
    }
    if let Some(v) = ops.get("note_polyphony") {
        match v.trim().parse::<u32>() {
            Ok(n) => r.note_polyphony = Some(n),
            Err(_) => bad("note_polyphony", v),
        }
    }
    if let Some(v) = ops.get("end") {
        match v.trim().parse::<i64>() {
            Ok(n) if n >= 0 => r.end = Some(n as u32),
            Ok(_) => {
                warnings.push("end=-1: the region plays nothing; dropped".into());
                return None;
            }
            Err(_) => bad("end", v),
        }
    }
    if let Some(v) = ops.get("off_mode") {
        match v.trim() {
            "fast" => r.off_mode = OffMode::Fast,
            "normal" => r.off_mode = OffMode::Normal,
            _ => bad("off_mode", v),
        }
    }
    if let Some(v) = ops.get("loop_mode") {
        match v.trim() {
            "one_shot" => r.one_shot = true,
            "no_loop" => {}
            other => warnings.push(format!(
                "loop_mode={other}: loops are not supported; plays as no_loop"
            )),
        }
    }
    if let Some(v) = ops.get("trigger") {
        let kind = v.trim();
        if kind != "attack" {
            warnings.push(format!("trigger={kind}: not supported; region dropped"));
            return None;
        }
    }
    r.seq_length = r.seq_length.max(1);
    r.seq_position = r.seq_position.max(1);
    r.sustain = r.sustain.clamp(0.0, 100.0);

    match ops.get("sample") {
        Some(s) if s.trim() == "*silence" => r.silence = true,
        Some(s) if !s.trim().is_empty() => {
            let path = s.trim().replace('\\', "/");
            r.sample = format!("{default_path}{path}");
        }
        _ => {
            warnings.push("a region without a sample was dropped".into());
            return None;
        }
    }
    Some(r)
}

/// A key as a number (0–127) or a note name (`c4` = 60, `c#4`, `db4`, `c-1`).
pub fn parse_key(value: &str) -> Option<u8> {
    let v = value.trim();
    if let Ok(n) = v.parse::<i32>() {
        return (0..=127).contains(&n).then_some(n as u8);
    }
    let lower = v.to_ascii_lowercase();
    let mut chars = lower.chars();
    let base: i32 = match chars.next()? {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (accidental, octave) = if let Some(r) = rest.strip_prefix('#') {
        (1, r)
    } else if let Some(r) = rest.strip_prefix('b') {
        (-1, r)
    } else {
        (0, rest)
    };
    let octave: i32 = octave.parse().ok()?;
    let n = (octave + 1) * 12 + base + accidental;
    (0..=127).contains(&n).then_some(n as u8)
}

/// Removes `//` line comments and `/* */` block comments (a block comment keeps one space).
fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let line = rest.find("//");
        let block = rest.find("/*");
        match (line, block) {
            (Some(l), Some(b)) if b < l => {
                out.push_str(&rest[..b]);
                out.push(' ');
                rest = match rest[b + 2..].find("*/") {
                    Some(e) => &rest[b + 2 + e + 2..],
                    None => "",
                };
            }
            (Some(l), _) => {
                out.push_str(&rest[..l]);
                rest = match rest[l..].find('\n') {
                    Some(e) => &rest[l + e..],
                    None => "",
                };
            }
            (None, Some(b)) => {
                out.push_str(&rest[..b]);
                out.push(' ');
                rest = match rest[b + 2..].find("*/") {
                    Some(e) => &rest[b + 2 + e + 2..],
                    None => "",
                };
            }
            (None, None) => {
                out.push_str(rest);
                break;
            }
        }
    }
    out
}

enum Token {
    Header(String),
    Opcode(String, String),
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// Splits text into headers and `name=value` pairs.
fn tokens(text: &str, warnings: &mut Vec<String>) -> Vec<Token> {
    let mut out = Vec::new();
    let mut warned_directive = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#define") || trimmed.starts_with("#include") {
            if !warned_directive {
                warnings.push("#define and #include are not supported; ignored".into());
                warned_directive = true;
            }
            continue;
        }
        let mut rest = line;
        loop {
            rest = rest.trim_start();
            if rest.is_empty() {
                break;
            }
            if let Some(after) = rest.strip_prefix('<') {
                match after.find('>') {
                    Some(end) => {
                        out.push(Token::Header(after[..end].trim().to_string()));
                        rest = &after[end + 1..];
                        continue;
                    }
                    None => break,
                }
            }
            // name=value
            let name_len = rest.find(|c: char| !is_name_char(c)).unwrap_or(rest.len());
            if name_len == 0 || !rest[name_len..].starts_with('=') {
                // Junk: skip to the next whitespace.
                match rest.find(char::is_whitespace) {
                    Some(n) => {
                        rest = &rest[n..];
                        continue;
                    }
                    None => break,
                }
            }
            let name = rest[..name_len].to_string();
            let value_start = &rest[name_len + 1..];
            // The value ends before whitespace followed by `name=` or `<`.
            let mut end = value_start.len();
            let bytes = value_start.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i].is_ascii_whitespace() {
                    let after = value_start[i..].trim_start();
                    let skipped = value_start.len() - after.len();
                    if after.starts_with('<') {
                        end = i;
                        break;
                    }
                    let n = after
                        .find(|c: char| !is_name_char(c))
                        .unwrap_or(after.len());
                    if n > 0 && after[n..].starts_with('=') {
                        end = i;
                        break;
                    }
                    i = skipped.max(i + 1);
                } else {
                    i += 1;
                }
            }
            out.push(Token::Opcode(name, value_start[..end].trim().to_string()));
            rest = &value_start[end..];
        }
    }
    out
}

// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A sample player for drum kits (ADR 0006): reads the kit as an SFZ file, keeps every sample
//! decoded in memory and plays it as an [`audio::Processor`].
//!
//! # The SFZ subset
//!
//! - **Headers:** `<control>`, `<global>`, `<master>`, `<group>`, `<region>`, inherited in that
//!   order. Other headers are skipped with a warning, with their opcodes. `#define` and
//!   `#include` are ignored with a warning. Comments are `//` and `/* */`. A value runs to the
//!   end of the line or to the next `name=`, so paths may contain spaces. Note names work
//!   (`c4` = 60).
//! - **Opcodes:** `default_path`, `sample` (also `*silence`, a region without sound, for
//!   chokes), `key`, `lokey`, `hikey`, `lovel`, `hivel`, `lorand`, `hirand`, `seq_length`,
//!   `seq_position`, `group`, `off_by`, `off_mode` (`fast` is a 6 ms fade, `normal` uses
//!   `ampeg_release`), `polyphony`, `note_polyphony`, `amp_veltrack`, `volume`, `pan`,
//!   `tune`, `transpose`, `pitch_keycenter`, `pitch_keytrack`, `ampeg_attack`, `ampeg_hold`,
//!   `ampeg_decay`, `ampeg_sustain`, `ampeg_release`, `offset`, `end`, `loop_mode`
//!   (`no_loop` and `one_shot`) and `trigger=attack`.
//! - Anything else gets one warning per opcode name and the region stays; regions with
//!   `trigger=release`, `first` or `legato` are dropped with a warning.
//!
//! Round robins (`seq_length`, `seq_position`) count per velocity layer: all regions with the
//! same key range, velocity range, random range and `seq_length` share one counter, which steps
//! once per note that reaches the layer. (A counter per key would skip positions whenever a
//! key plays alternating velocity layers.)
//!
//! Sample files are WAV (16, 24, 32 bit integer or 32 bit float) or FLAC (16 and 24 bit),
//! mono or stereo, decoded at load to 16 bit and kept at their own rate.

mod decode;
mod instrument;
pub mod sfz;
mod voice;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub use instrument::KitInstrument;
use sfz::{OffMode, RegionSpec};

/// Voices per [`KitInstrument`].
pub const MAX_VOICES: usize = 128;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("zip: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("{0}")]
    NoSfz(String),
    #[error("the kit has no region that can play")]
    Empty,
}

/// Where a kit's sample files come from.
pub trait SampleSource: Sync {
    /// The bytes of the file at `path`, relative to the .sfz file, with `/` as separator.
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>>;
}

/// Sample files in a folder.
struct DirSource(PathBuf);

impl SampleSource for DirSource {
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        std::fs::read(self.0.join(path.trim_start_matches("./")))
    }
}

/// Sample files inside a zip held in memory.
struct ZipSource(Vec<u8>);

impl SampleSource for ZipSource {
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        let to_io = |e: zip::result::ZipError| std::io::Error::other(e.to_string());
        let mut archive = zip::ZipArchive::new(Cursor::new(&self.0[..])).map_err(to_io)?;
        let name = path.trim_start_matches("./");
        let mut file = archive.by_name(name).map_err(to_io)?;
        let mut bytes = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut bytes)?;
        Ok(bytes)
    }
}

/// What a kit is and what loading it cost.
#[derive(Clone, Debug, Default)]
pub struct KitInfo {
    pub name: String,
    pub regions: usize,
    pub samples: usize,
    /// Frames of audio, over all samples.
    pub frames: u64,
    /// Bytes of memory the decoded samples take.
    pub bytes: usize,
    pub load_time: Duration,
    pub decode_time: Duration,
    pub warnings: Vec<String>,
}

/// A region as the player uses it: units converted, defaults applied.
pub(crate) struct Region {
    /// Index into the kit's samples; `None` for `*silence`.
    pub sample: Option<u32>,
    pub lovel: u8,
    pub hivel: u8,
    pub lorand: f32,
    pub hirand: f32,
    pub seq_length: u32,
    pub seq_position: u32,
    /// The round-robin counter this region uses, and whether it is the one that steps it.
    pub slot: u32,
    pub slot_leader: bool,
    pub group: u32,
    pub off_by: u32,
    pub fast_off: bool,
    /// 0 = no limit.
    pub polyphony: u32,
    pub note_polyphony: u32,
    pub gain: f32,
    pub veltrack: f32,
    pub pan_l: f32,
    pub pan_r: f32,
    pub keycenter: u8,
    pub keytrack: f32,
    /// Cents from `tune` and `transpose`.
    pub cents: f32,
    pub attack: f32,
    pub hold: f32,
    pub decay: f32,
    /// 0.0–1.0.
    pub sustain: f32,
    pub release: f32,
    pub offset: u32,
    /// Last frame played, or `u32::MAX` for the sample's end.
    pub end: u32,
    pub one_shot: bool,
}

impl Region {
    pub fn matches(&self, velocity: u8, rand: f32) -> bool {
        (self.lovel..=self.hivel).contains(&velocity) && rand >= self.lorand && rand < self.hirand
    }

    fn new(spec: &RegionSpec, sample: Option<u32>, slot: u32, slot_leader: bool) -> Region {
        // Constant-power pan, scaled to 1.0 in the middle.
        let angle = (spec.pan.clamp(-100.0, 100.0) + 100.0) / 200.0 * std::f32::consts::FRAC_PI_2;
        let (sin, cos) = angle.sin_cos();
        Region {
            sample,
            lovel: spec.lovel,
            hivel: spec.hivel,
            lorand: spec.lorand,
            hirand: spec.hirand,
            seq_length: spec.seq_length,
            seq_position: spec.seq_position,
            slot,
            slot_leader,
            group: spec.group,
            off_by: spec.off_by,
            fast_off: spec.off_mode == OffMode::Fast,
            polyphony: spec.polyphony.unwrap_or(0),
            note_polyphony: spec.note_polyphony.unwrap_or(0),
            gain: 10f32.powf(spec.volume / 20.0),
            veltrack: (spec.amp_veltrack / 100.0).clamp(0.0, 1.0),
            pan_l: cos * std::f32::consts::SQRT_2,
            pan_r: sin * std::f32::consts::SQRT_2,
            keycenter: spec.keycenter,
            keytrack: spec.keytrack,
            cents: spec.tune + spec.transpose as f32 * 100.0,
            attack: spec.attack.max(0.0),
            hold: spec.hold.max(0.0),
            decay: spec.decay.max(0.0),
            sustain: spec.sustain / 100.0,
            release: spec.release.max(0.0),
            offset: spec.offset,
            end: spec.end.unwrap_or(u32::MAX),
            one_shot: spec.one_shot,
        }
    }
}

/// A loaded kit: regions and decoded samples. Shared between instruments (`Arc<Kit>`).
pub struct Kit {
    pub(crate) regions: Vec<Region>,
    pub(crate) samples: Vec<decode::Sample>,
    /// Region indices, grouped by key; `by_key[k]` is the part for key `k`.
    pub(crate) key_regions: Vec<u32>,
    pub(crate) by_key: [Range<usize>; 128],
    /// Round-robin counters needed.
    pub(crate) slots: usize,
    info: KitInfo,
}

impl std::fmt::Debug for Kit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Kit")
            .field("name", &self.info.name)
            .field("regions", &self.info.regions)
            .field("samples", &self.info.samples)
            .finish()
    }
}

impl Kit {
    pub fn info(&self) -> &KitInfo {
        &self.info
    }

    /// The keys that have at least one region.
    pub fn keys(&self) -> [bool; 128] {
        std::array::from_fn(|k| !self.by_key[k].is_empty())
    }
}

/// Loads a kit from a .sfz file, from a folder holding one .sfz, or from a .zip (stored or
/// deflated) with one .sfz at its root. Samples are decoded on all cores.
pub fn load(path: &Path) -> Result<Kit, Error> {
    let start = Instant::now();
    let io = Error::Io;
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();

    let (text, source): (String, Box<dyn SampleSource>) = if path.is_dir() {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(path).map_err(io)? {
            let p = entry.map_err(io)?.path();
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sfz")) {
                found.push(p);
            }
        }
        let [sfz] = &found[..] else {
            return Err(Error::NoSfz(format!(
                "{}: expected one .sfz file in the folder, found {}",
                path.display(),
                found.len()
            )));
        };
        let text = std::fs::read(sfz).map_err(io)?;
        (
            String::from_utf8_lossy(&text).into_owned(),
            Box::new(DirSource(path.to_path_buf())),
        )
    } else if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        let bytes = std::fs::read(path).map_err(io)?;
        let mut archive = zip::ZipArchive::new(Cursor::new(&bytes[..]))?;
        let sfz: Vec<String> = archive
            .file_names()
            .filter_map(Result::ok)
            .filter(|n| !n.contains('/') && n.to_ascii_lowercase().ends_with(".sfz"))
            .map(|n| n.into_owned())
            .collect();
        let [sfz] = &sfz[..] else {
            return Err(Error::NoSfz(format!(
                "{}: expected one .sfz file at the root of the zip, found {}",
                path.display(),
                sfz.len()
            )));
        };
        let mut text = Vec::new();
        archive.by_name(sfz)?.read_to_end(&mut text).map_err(io)?;
        (
            String::from_utf8_lossy(&text).into_owned(),
            Box::new(ZipSource(bytes)),
        )
    } else {
        let text = std::fs::read(path).map_err(io)?;
        let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        (
            String::from_utf8_lossy(&text).into_owned(),
            Box::new(DirSource(base)),
        )
    };
    let mut kit = build(&text, &*source)?;
    kit.info.name = name;
    kit.info.load_time = start.elapsed();
    Ok(kit)
}

/// Builds a kit from SFZ text, reading the samples from `source`. For tests and for kits that
/// aren't files.
pub fn load_sfz_text(text: &str, source: &dyn SampleSource) -> Result<Kit, Error> {
    let start = Instant::now();
    let mut kit = build(text, source)?;
    kit.info.load_time = start.elapsed();
    Ok(kit)
}

/// What regions share a round-robin counter: key range, velocity range, random range, length.
type SlotKey = (u8, u8, u8, u8, u32, u32, u32);

fn build(text: &str, source: &dyn SampleSource) -> Result<Kit, Error> {
    let parsed = sfz::parse(text);
    let mut warnings = parsed.warnings;

    // Each file once, in order of first use.
    let mut paths: Vec<String> = Vec::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    for spec in parsed.regions.iter().filter(|s| !s.silence) {
        index.entry(spec.sample.as_str()).or_insert_with(|| {
            paths.push(spec.sample.clone());
            paths.len() - 1
        });
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let decode_start = Instant::now();
    let decoded = decode::decode_all(&paths, source, threads);
    let decode_time = decode_start.elapsed();

    // Samples that loaded keep their place; the rest drop their regions.
    let mut samples = Vec::with_capacity(decoded.len());
    let mut slot_of_path: Vec<Option<u32>> = Vec::with_capacity(decoded.len());
    for (path, result) in paths.iter().zip(decoded) {
        match result {
            Ok(sample) => {
                slot_of_path.push(Some(samples.len() as u32));
                samples.push(sample);
            }
            Err(e) => {
                warnings.push(format!("sample {path}: {e}; its regions were dropped"));
                slot_of_path.push(None);
            }
        }
    }

    let mut regions: Vec<Region> = Vec::new();
    let mut slots: HashMap<SlotKey, u32> = HashMap::new();
    let mut key_lists: Vec<Vec<u32>> = vec![Vec::new(); 128];
    for spec in &parsed.regions {
        let sample = if spec.silence {
            None
        } else {
            match slot_of_path[index[spec.sample.as_str()]] {
                Some(s) => Some(s),
                None => continue,
            }
        };
        if spec.lokey > spec.hikey {
            warnings.push("a region with lokey above hikey was dropped".into());
            continue;
        }
        let next = slots.len() as u32;
        let key = (
            spec.lokey,
            spec.hikey,
            spec.lovel,
            spec.hivel,
            spec.lorand.to_bits(),
            spec.hirand.to_bits(),
            spec.seq_length,
        );
        let leader = !slots.contains_key(&key);
        let slot = *slots.entry(key).or_insert(next);
        let at = regions.len() as u32;
        regions.push(Region::new(spec, sample, slot, leader));
        for k in spec.lokey..=spec.hikey {
            key_lists[usize::from(k)].push(at);
        }
    }
    if regions.is_empty() {
        return Err(Error::Empty);
    }

    let mut key_regions = Vec::new();
    let by_key: [Range<usize>; 128] = std::array::from_fn(|k| {
        let start = key_regions.len();
        key_regions.extend_from_slice(&key_lists[k]);
        start..key_regions.len()
    });

    let info = KitInfo {
        name: String::new(),
        regions: regions.len(),
        samples: samples.len(),
        frames: samples.iter().map(|s| s.frames as u64).sum(),
        bytes: samples.iter().map(decode::Sample::bytes).sum(),
        load_time: Duration::ZERO,
        decode_time,
        warnings,
    };
    Ok(Kit {
        regions,
        samples,
        key_regions,
        by_key,
        slots: slots.len(),
        info,
    })
}

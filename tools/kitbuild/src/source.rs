// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The source kit as a zip on disk. Every call opens the file again, so several threads can read
//! at once; a hit is only inflated as far as it is read.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use sha2::{Digest, Sha256};

use crate::build::{Source, Wav};

/// SHA-256 of the MuldjordKit3 download (2018-08-07, 2,536,576,789 bytes) this tool is made for.
pub const MULDJORD_KIT_3_SHA256: &str =
    "db94f910913185ee17c5abb77d285a27476dee979db0ccebdc7ed68404514c96";

pub struct ZipSource {
    path: PathBuf,
    /// The kit folder inside the zip, with a trailing `/`.
    root: String,
}

/// SHA-256 of a file, as lower-case hex.
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| path.display().to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

impl ZipSource {
    pub fn open(path: &Path, kit_xml: &str) -> Result<ZipSource> {
        let archive =
            zip::ZipArchive::new(BufReader::new(File::open(path)?)).context("not a zip file")?;
        let roots: Vec<String> = archive
            .file_names()
            .filter_map(Result::ok)
            .filter_map(|n| {
                let n = n.into_owned();
                let folder = n.strip_suffix(kit_xml)?;
                (folder.is_empty() || (folder.ends_with('/') && folder.matches('/').count() == 1))
                    .then(|| folder.to_string())
            })
            .collect();
        match &roots[..] {
            [root] => Ok(ZipSource {
                path: path.to_path_buf(),
                root: root.clone(),
            }),
            _ => bail!("expected one {kit_xml} in the zip, found {}", roots.len()),
        }
    }

    fn archive(&self) -> Result<zip::ZipArchive<BufReader<File>>> {
        Ok(zip::ZipArchive::new(BufReader::new(File::open(
            &self.path,
        )?))?)
    }
}

impl Source for ZipSource {
    fn text(&self, path: &str) -> Result<String> {
        let mut archive = self.archive()?;
        let mut file = archive.by_name(&format!("{}{path}", self.root))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn frames(&self, path: &str) -> Result<usize> {
        let mut archive = self.archive()?;
        let file = archive.by_name(&format!("{}{path}", self.root))?;
        let reader = hound::WavReader::new(file).map_err(|e| anyhow!("{path}: {e}"))?;
        Ok(reader.duration() as usize)
    }

    fn read(&self, path: &str, max_frames: usize) -> Result<Wav> {
        let mut archive = self.archive()?;
        let file = archive.by_name(&format!("{}{path}", self.root))?;
        read_wav(BufReader::with_capacity(1 << 16, file), max_frames)
            .with_context(|| path.to_string())
    }
}

/// Reads up to `max_frames` frames of a WAV (32-bit float, or integer scaled to -1..1).
pub fn read_wav<R: Read>(reader: R, max_frames: usize) -> Result<Wav> {
    let mut reader = hound::WavReader::new(reader)?;
    let spec = reader.spec();
    let channels = usize::from(spec.channels);
    let frames = (reader.duration() as usize).min(max_frames);
    let wanted = frames * channels;
    let data: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .take(wanted)
            .collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .take(wanted)
                .map(|s| s.map(|v| v as f32 * scale))
                .collect::<Result<_, _>>()?
        }
    };
    Ok(Wav {
        channels,
        rate: spec.sample_rate,
        frames: data.len() / channels,
        data,
    })
}

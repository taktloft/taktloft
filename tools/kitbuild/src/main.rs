// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `kitbuild`: builds the Taktloft Rock Kit from the MuldjordKit3 download (ADR 0006).
//!
//! ```text
//! kitbuild --zip MuldjordKit3.zip --out Taktloft_Rock_Kit.zip [--wav-dir DIR] [--stats]
//! ```
//!
//! See `tools/kitbuild/README.md`.

mod build;
mod drumgizmo;
mod recipe;
mod source;

use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::Parser;

/// The built kit may not be larger than this (ADR 0006).
const MAX_ZIP_BYTES: usize = 60_000_000;

#[derive(Parser)]
#[command(about = "Builds the Taktloft Rock Kit from MuldjordKit3 (ADR 0006)")]
struct Cli {
    /// The MuldjordKit3 download (checked against its SHA-256)
    #[arg(long)]
    zip: PathBuf,
    /// Where to write the kit
    #[arg(long)]
    out: PathBuf,
    /// Also write every sample as a WAV file here, for listening
    #[arg(long)]
    wav_dir: Option<PathBuf>,
    /// Print what each instrument contributes; fail if the kit is over 60 MB
    #[arg(long)]
    stats: bool,
    /// Threads (default: all cores)
    #[arg(long)]
    threads: Option<usize>,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let sha = source::sha256_file(&cli.zip)?;
    if sha != source::MULDJORD_KIT_3_SHA256 {
        bail!(
            "{} has SHA-256 {sha}, but this tool is made for {}",
            cli.zip.display(),
            source::MULDJORD_KIT_3_SHA256
        );
    }
    let recipe = &recipe::ROCK_KIT;
    let source = source::ZipSource::open(&cli.zip, recipe.kit_xml)?;
    let options = build::Options {
        threads: cli
            .threads
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get())),
        wav_dir: cli.wav_dir,
    };
    let start = std::time::Instant::now();
    let built = build::build(&source, recipe, &options)?;
    std::fs::write(&cli.out, &built.zip)?;
    println!(
        "{}: {} bytes ({:.1} MB), built in {:.1} s, gain {:+.1} dB, SHA-256 {}",
        cli.out.display(),
        built.zip.len(),
        built.zip.len() as f64 / 1e6,
        start.elapsed().as_secs_f64(),
        built.gain_db,
        {
            use sha2::{Digest, Sha256};
            Sha256::digest(&built.zip)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        }
    );
    if cli.stats {
        println!(
            "{:<12} {:>5} {:>8} {:>10}",
            "instrument", "hits", "seconds", "bytes"
        );
        for s in &built.stats {
            println!(
                "{:<12} {:>5} {:>8.1} {:>10}",
                s.instrument, s.hits, s.seconds, s.flac_bytes
            );
        }
        let seconds: f64 = built.stats.iter().map(|s| s.seconds).sum();
        println!(
            "{:<12} {:>5} {:>8.1} {:>10}",
            "total",
            built.stats.iter().map(|s| s.hits).sum::<usize>(),
            seconds,
            built.zip.len()
        );
        if built.zip.len() > MAX_ZIP_BYTES {
            bail!(
                "the kit is {} bytes, over the {MAX_ZIP_BYTES} byte limit",
                built.zip.len()
            );
        }
    }
    Ok(())
}

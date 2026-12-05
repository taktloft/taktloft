// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `audiocheck`: audio devices, SoundFont playback and plugin hosting (spike S3).
//!
//! ```text
//! audiocheck devices                               # output devices of every audio host
//! audiocheck soundfont MuseScore_General.sf3      # load time of an SF2/SF3
//! audiocheck scan [--path DIR] [--load]            # find (and load) CLAP and VST3 plugins
//! audiocheck play --soundfont F.sf3 --buffer 128  # play the test riff, report the load
//! audiocheck play --instrument "clap:Surge XT" --effect "Dragonfly Room Reverb" --editor
//! audiocheck play --song song.gp --track 0 ...     # a track of a score instead of the riff
//! audiocheck play ... --offline --wav out.wav      # render without a device
//! audiocheck transport song.gp --soundfont F.sf3 --count-in --loop 4..8 --speed 0.75
//! audiocheck transport song.gp --soundfont F.sf3 --offline --wav out.wav --copies 8
//! audiocheck kit Taktloft_Rock_Kit.zip --wav groove.wav   # the drum kit: cost, levels, checks
//! audiocheck transport --demo --soundfont F.sf3 --kit K.zip --offline --wav drums.wav --track 3
//! audiocheck transport --demo --soundfont F.sf3 --offline --instrument 0="clap:Surge XT"
//! ```
//!
//! `transport` plays a score through the app's player (`crates/player`) and prints where the
//! cursor is every quarter second, to check the timing on a real device. With `--offline` it
//! renders the same tracks without a device instead (guitars and basses on the guitar engine
//! unless `--soundfont-track` names them) and reports levels, onsets and the render cost per
//! block; `--copies` plays every track several times over for a load test.
//!
//! Track names of scores are never printed, so the output can be shared.

mod inspect;
mod kit;
mod notes;
mod play;
mod report;
mod transport;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use plugins::HostInfo;

use inspect::{devices, scan, soundfont};
use play::{PlayArgs, play};
use transport::{TransportArgs, transport};

#[global_allocator]
static ALLOCATOR: audio::CountingAllocator = audio::CountingAllocator;

#[derive(Parser)]
#[command(about = "Audio devices, SoundFont playback and plugin hosting checks (spike S3)")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List the output devices of every audio host
    Devices,
    /// Load a SoundFont (SF2 or SF3) and report what it took
    Soundfont {
        file: PathBuf,
        /// Also list its presets
        #[arg(long)]
        presets: bool,
    },
    /// Find CLAP and VST3 plugins in the standard folders and in --path
    Scan {
        /// Extra folder or plugin file (repeatable)
        #[arg(long = "path")]
        paths: Vec<PathBuf>,
        /// Also load each plugin, process a few blocks and unload it
        #[arg(long)]
        load: bool,
        /// With --load: open each editor for two seconds
        #[arg(long)]
        editor: bool,
    },
    /// Play an instrument and effects, live or offline, and report the load
    Play(Box<PlayArgs>),
    /// Play a score through the app's player and print the cursor
    Transport(Box<TransportArgs>),
    /// Load a drum kit, render a dense pattern and report cost and levels (ADR 0006)
    Kit(kit::KitArgs),
}

fn host_info() -> HostInfo {
    HostInfo {
        name: "Taktloft audiocheck".into(),
        vendor: "Taktloft".into(),
        url: "https://github.com/".into(),
        version: env!("CARGO_PKG_VERSION").into(),
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Devices => devices(),
        Command::Soundfont { file, presets } => soundfont(&file, presets),
        Command::Scan {
            paths,
            load,
            editor,
        } => scan(&paths, load, editor),
        Command::Play(args) => play(*args),
        Command::Transport(args) => transport(*args),
        Command::Kit(args) => kit::run(args),
    }
}

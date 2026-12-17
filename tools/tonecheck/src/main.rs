// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `tonecheck`: the guitar sound checks of spike S4 (plan §17, ADR 0005).
//!
//! ```text
//! tonecheck etude [--out DIR] [--amp M.nam] [--ir CAB.wav]   # render the étude's phrases
//! tonecheck etude --tab                                      # the étude as ASCII tab
//! tonecheck render --song F.gp --track N --bars 5-8 --wav out.wav [--amp …]
//! tonecheck amp --input di.wav --amp M.nam --wav out.wav     # a recorded DI through the chain
//! tonecheck etude --preset crunch                            # the built-in amp instead of NAM
//! tonecheck ampcheck [--out DIR]                             # levels, aliasing, CPU of the built-in amp
//! tonecheck bench [--amp M.nam]…                             # CPU of engine, NAM, cabinet
//! tonecheck tuning                                           # pitch accuracy of the model
//! tonecheck acoustic [--out DIR]                             # demo of the acoustic guitars (#344)
//! tonecheck abtest --out DIR --name lead --source ours=a.wav --source gp8=b.wav …
//! ```

mod abtest;
mod acoustic;
mod ampcheck;
mod tab;
mod wav;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use amp::{BuiltinAmp, Chain, Convolver, Engine, NamAmp, Preset};
use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand};
use guitar::score::{Options, Performance};
use guitar::string::StringVoice;
use guitar::{Action, Attack, Event, Guitar, Kind, Mute, Pickup, Setup, Touch};
use player::guitar_score::compile_once as compile;

#[global_allocator]
static ALLOCATOR: audio::CountingAllocator = audio::CountingAllocator;

pub(crate) const RATE: u32 = 48000;
pub(crate) const BLOCK: usize = 128;

#[derive(Parser)]
#[command(about = "Guitar sound checks (spike S4): renders, amp models, CPU, listening test")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Render each phrase of the built-in technique étude (DI and, with --amp, amped)
    Etude {
        /// Folder for the WAV files
        #[arg(long, default_value = "etude")]
        out: PathBuf,
        /// Print the étude as ASCII tab instead of rendering it
        #[arg(long)]
        tab: bool,
        #[command(flatten)]
        chain: ChainArgs,
    },
    /// Render a guitar or bass track of a Guitar Pro file
    Render {
        #[arg(long)]
        song: PathBuf,
        /// Track number (1-based, as in Guitar Pro)
        #[arg(long)]
        track: usize,
        /// Bars to render, e.g. 5-8 (1-based, inclusive); default: all
        #[arg(long)]
        bars: Option<String>,
        #[arg(long)]
        wav: PathBuf,
        /// Also write the DI signal (before the amp) here
        #[arg(long)]
        di: Option<PathBuf>,
        #[command(flatten)]
        chain: ChainArgs,
    },
    /// Run a recorded DI file through the amp chain
    Amp {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        wav: PathBuf,
        #[command(flatten)]
        chain: ChainArgs,
    },
    /// Measure the CPU cost of the guitar engine, NAM models and the cabinet
    Bench {
        /// NAM models to measure (repeatable)
        #[arg(long)]
        amp: Vec<PathBuf>,
    },
    /// Measure how well the string model plays in tune
    Tuning,
    /// Render a demo of the acoustic guitars, steel-string and nylon (#344)
    Acoustic {
        /// Folder for the WAV files
        #[arg(long, default_value = "acoustic")]
        out: PathBuf,
    },
    /// Check the built-in amp's presets: loudness, DC, aliasing, spectra, CPU, denormals
    Ampcheck {
        /// Also write each preset's étude render here (WAV)
        #[arg(long)]
        out: Option<PathBuf>,
        /// Only loudness, spectrum and drive
        #[arg(long)]
        quick: bool,
    },
    /// Draw how a plucked string of the model moves, next to the ideal plucked string (SVG)
    Shape {
        /// The SVG file to write
        out: PathBuf,
        /// String of a 6-string guitar in standard tuning, 1 (high E) to 6 (low E)
        #[arg(long, default_value_t = 6)]
        string: u8,
    },
    /// Prepare a blind listening test: one excerpt from several sources
    Abtest {
        /// Folder for the test files and the test page
        #[arg(long)]
        out: PathBuf,
        /// Excerpt name (no "__")
        #[arg(long)]
        name: String,
        /// label=file.wav, repeatable; the first is the reference the excerpt is cut from.
        /// label=file.wav@SECONDS gives where the excerpt starts in that file (no search)
        #[arg(long, required = true)]
        source: Vec<String>,
        /// Start of the excerpt in the reference, seconds
        #[arg(long, default_value_t = 0.0)]
        start: f64,
        /// End of the excerpt in the reference, seconds (default: its end)
        #[arg(long)]
        end: Option<f64>,
    },
}

#[derive(Args, Clone)]
struct ChainArgs {
    /// NAM amp model (.nam, 48 kHz)
    #[arg(long, conflicts_with = "preset")]
    amp: Option<PathBuf>,
    /// The built-in amp instead of a NAM model: clean, crunch, high-gain or bass (with its
    /// own cabinet unless --ir or --no-cab)
    #[arg(long)]
    preset: Option<String>,
    /// Oversampling of the built-in amp: 1, 2, 4 or 8 (default: 4 at 48 kHz)
    #[arg(long, requires = "preset")]
    oversampling: Option<usize>,
    /// Cabinet impulse response (WAV); default with --amp: the built-in stand-in cabinet
    #[arg(long)]
    ir: Option<PathBuf>,
    /// No cabinet after the amp
    #[arg(long)]
    no_cab: bool,
    /// Input trim before the amp, dB (more or less drive)
    #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
    trim: f32,
    /// Pickup: bridge-humbucker, neck-humbucker, or the five Strat-style settings bridge-single,
    /// bridge-middle, middle-single, neck-middle, neck-single
    #[arg(long)]
    pickup: Option<String>,
    /// NAM engine: core (NAM's C++ core, the default) or rust (nam-rs)
    #[arg(long)]
    engine: Option<String>,
}

fn engine(name: Option<&str>) -> Result<Engine> {
    match name {
        None => Ok(Engine::best()),
        Some("core") => Ok(Engine::NamCore),
        Some("rust") => Ok(Engine::NamRs),
        Some(other) => bail!("unknown engine {other:?} (core or rust)"),
    }
}

/// Loads a NAM model file for `engine`.
fn load_amp(path: &Path, trim: f32, engine: Engine) -> Result<NamAmp> {
    let json =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    NamAmp::from_json(&json, RATE, trim, engine)
        .with_context(|| format!("loading {}", path.display()))
}

impl ChainArgs {
    fn pickup(&self) -> Result<Option<Pickup>> {
        let Some(name) = &self.pickup else {
            return Ok(None);
        };
        Pickup::ALL
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, p)| Some(*p))
            .with_context(|| format!("unknown pickup {name:?}"))
    }

    /// The amp chain, or `None` without `--amp` or `--preset` (DI only).
    fn build(&self) -> Result<Option<Box<dyn Amped>>> {
        if let Some(name) = &self.preset {
            let preset = Preset::from_name(name).with_context(|| {
                format!("unknown preset {name:?} (clean, crunch, high-gain or bass)")
            })?;
            let factor = self
                .oversampling
                .unwrap_or_else(|| preset.oversampling(RATE));
            let builtin_cab = self.ir.is_none() && !self.no_cab;
            let amp = BuiltinAmp::with_options(preset, RATE, factor, builtin_cab)?;
            println!(
                "amp: built-in {} ({}× oversampling), {}",
                preset.name(),
                amp.oversampling(),
                match (&self.ir, self.no_cab) {
                    (_, true) => "no cabinet".to_string(),
                    (Some(p), _) => format!("cabinet {}", p.display()),
                    (None, _) => format!("its cabinet ({:?})", preset.cabinet()),
                }
            );
            return Ok(Some(match &self.ir {
                Some(p) if !self.no_cab => {
                    let ir = wav::resample(&wav::read_mono(p)?, RATE);
                    Box::new(WithCabinet(amp, Convolver::new(&ir, BLOCK)?))
                }
                _ => Box::new(amp),
            }));
        }
        let Some(path) = &self.amp else {
            if self.ir.is_some() {
                bail!("--ir needs --amp or --preset");
            }
            return Ok(None);
        };
        let amp = load_amp(path, self.trim, engine(self.engine.as_deref())?)?;
        let cabinet = if self.no_cab {
            None
        } else {
            let ir = match &self.ir {
                Some(p) => wav::resample(&wav::read_mono(p)?, RATE),
                None => amp::stand_in_cabinet(RATE),
            };
            Some(Convolver::new(&ir, BLOCK)?)
        };
        println!(
            "amp: {} on {} ({}; input {:+.1} dB){}",
            path.display(),
            amp.engine.name(),
            if amp.description.is_empty() {
                "no description"
            } else {
                &amp.description
            },
            amp.input_gain_db(),
            match (&cabinet, &self.ir, amp.includes_cab) {
                (None, _, _) => ", no cabinet".to_string(),
                (Some(_), Some(p), _) => format!(", cabinet {}", p.display()),
                (Some(_), None, Some(true)) =>
                    ", stand-in cabinet (the model already includes one: use --no-cab)".to_string(),
                (Some(_), None, _) => ", stand-in cabinet".to_string(),
            }
        );
        Ok(Some(Box::new(Chain {
            amp: Some(amp),
            cabinet,
        })))
    }
}

/// Anything that runs a mono DI block in place: a NAM chain or the built-in amp.
trait Amped: Send {
    fn process(&mut self, io: &mut [f32]);
    fn latency(&self) -> usize;
}

impl Amped for Chain {
    fn process(&mut self, io: &mut [f32]) {
        Chain::process(self, io);
    }

    fn latency(&self) -> usize {
        Chain::latency(self)
    }
}

impl Amped for BuiltinAmp {
    fn process(&mut self, io: &mut [f32]) {
        BuiltinAmp::process(self, io);
    }

    fn latency(&self) -> usize {
        BuiltinAmp::latency(self)
    }
}

/// The built-in amp through another cabinet (`--preset` with `--ir`).
struct WithCabinet(BuiltinAmp, Convolver);

impl Amped for WithCabinet {
    fn process(&mut self, io: &mut [f32]) {
        self.0.process(io);
        self.1.process(io);
    }

    fn latency(&self) -> usize {
        self.0.latency() + self.1.latency()
    }
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Etude { out, tab, chain } => etude(&out, tab, &chain),
        Command::Render {
            song,
            track,
            bars,
            wav,
            di,
            chain,
        } => render(&song, track, bars.as_deref(), &wav, di.as_deref(), &chain),
        Command::Amp { input, wav, chain } => amp_file(&input, &wav, &chain),
        Command::Bench { amp } => bench(&amp),
        Command::Tuning => tuning(),
        Command::Acoustic { out } => acoustic::run(&out),
        Command::Ampcheck { out, quick } => ampcheck::run(out.as_deref(), quick),
        Command::Shape { out, string } => shape(&out, string),
        Command::Abtest {
            out,
            name,
            source,
            start,
            end,
        } => {
            let sources = source
                .iter()
                .map(|s| {
                    let (label, path) = s
                        .split_once('=')
                        .with_context(|| format!("--source {s:?}: expected label=file.wav"))?;
                    let (path, offset) = match path.rsplit_once('@') {
                        Some((file, seconds)) => match seconds.parse::<f64>() {
                            Ok(seconds) => (file, Some(seconds)),
                            Err(_) => (path, None),
                        },
                        None => (path, None),
                    };
                    Ok(abtest::Source {
                        label: label.to_string(),
                        path: PathBuf::from(path),
                        offset,
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            abtest::prepare(&out, &name, &sources, start, end)
        }
    }
}

/// Block processing times.
pub(crate) struct Timing {
    blocks: Vec<Duration>,
    allocations: u64,
}

impl Timing {
    fn percent(d: Duration) -> f64 {
        d.as_secs_f64() / (BLOCK as f64 / f64::from(RATE)) * 100.0
    }

    /// "median a %, p99 b %, max c %" of a 128-frame block's duration.
    fn summary(&self) -> String {
        if self.blocks.is_empty() {
            return "no blocks".into();
        }
        let mut sorted = self.blocks.clone();
        sorted.sort();
        let q = |p: f64| Timing::percent(sorted[((sorted.len() - 1) as f64 * p) as usize]);
        format!(
            "median {:.2} %, p99 {:.2} %, max {:.2} % of a {BLOCK}-frame block",
            q(0.5),
            q(0.99),
            q(1.0)
        )
    }

    fn median_percent(&self) -> f64 {
        let mut sorted = self.blocks.clone();
        sorted.sort();
        sorted
            .get(sorted.len() / 2)
            .map_or(0.0, |d| Timing::percent(*d))
    }

    fn real_time(&self) -> f64 {
        let total: f64 = self.blocks.iter().map(Duration::as_secs_f64).sum();
        self.blocks.len() as f64 * BLOCK as f64 / f64::from(RATE) / total.max(1e-12)
    }
}

/// Runs `work` for each 128-frame block on its own thread, flagged as the audio thread, and
/// times it. `work` gets the block index.
pub(crate) fn timed_blocks(count: usize, mut work: impl FnMut(usize) + Send) -> Timing {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let mut blocks = Vec::with_capacity(count);
                let before = audio::audio_thread_allocations();
                audio::set_audio_thread(true);
                for i in 0..count {
                    let t = Instant::now();
                    work(i);
                    blocks.push(t.elapsed());
                }
                audio::set_audio_thread(false);
                Timing {
                    blocks,
                    allocations: audio::audio_thread_allocations() - before,
                }
            })
            .join()
            .expect("render thread")
    })
}

/// Renders a performance to a mono DI signal.
pub(crate) fn render_di(perf: &Performance, pickup: Option<Pickup>) -> (Vec<f32>, Timing, usize) {
    let mut setup = perf.setup.clone();
    if let Some(p) = pickup {
        setup.pickup = p;
    }
    let mut guitar = Guitar::new(&setup, RATE);
    let mut out = vec![0.0f32; perf.frames as usize];
    let count = out.len().div_ceil(BLOCK);
    let mut cursor = 0;
    let mut scratch = Vec::with_capacity(512);
    let mut most_active = 0;
    let timing = {
        let out = &mut out;
        let most_active = &mut most_active;
        timed_blocks(count, |i| {
            let start = i * BLOCK;
            let end = (start + BLOCK).min(out.len());
            perf.render_block(
                &mut guitar,
                &mut cursor,
                start as u64,
                &mut out[start..end],
                &mut scratch,
            );
            *most_active = (*most_active).max(guitar.active_strings());
        })
    };
    (out, timing, most_active)
}

/// Runs `di` through `chain` in 128-frame blocks; the chain's latency is removed.
fn run_chain<A: Amped + ?Sized>(chain: &mut A, di: &[f32]) -> (Vec<f32>, Timing) {
    let latency = chain.latency();
    let mut io: Vec<f32> = di
        .iter()
        .copied()
        .chain(std::iter::repeat_n(0.0, latency))
        .collect();
    let count = io.len().div_ceil(BLOCK);
    let timing = {
        let io = &mut io;
        timed_blocks(count, |i| {
            let start = i * BLOCK;
            let end = (start + BLOCK).min(io.len());
            chain.process(&mut io[start..end]);
        })
    };
    io.drain(..latency);
    (io, timing)
}

pub(crate) fn peak_db(x: &[f32]) -> f64 {
    20.0 * f64::from(x.iter().fold(0.0f32, |m, s| m.max(s.abs())))
        .max(1e-9)
        .log10()
}

pub(crate) fn report(what: &str, timing: &Timing) {
    println!(
        "  {what}: {} ({:.0}× real time), allocations {}",
        timing.summary(),
        timing.real_time(),
        timing.allocations
    );
}

fn etude(out: &Path, print_tab: bool, args: &ChainArgs) -> Result<()> {
    let score = guitar::etude::score();
    if print_tab {
        println!("{}\n", tab::LEGEND);
        for p in guitar::etude::phrases() {
            println!("{}", tab::phrase(&score, &p));
        }
        return Ok(());
    }
    std::fs::create_dir_all(out)?;
    let mut chain = args.build()?;
    for phrase in guitar::etude::phrases() {
        let perf = compile(
            &score,
            phrase.track,
            phrase.bars.clone(),
            RATE,
            &Options::default(),
        )?;
        let (di, timing, active) = render_di(&perf, args.pickup()?);
        println!(
            "{}: {} notes, {:.1} s, DI peak {:.1} dBFS, up to {active} strings sounding",
            phrase.name,
            perf.notes,
            di.len() as f64 / f64::from(RATE),
            peak_db(&di)
        );
        report("engine", &timing);
        let path = out.join(format!("{}-di.wav", phrase.name));
        wav::write_stereo(&path, &di, RATE)?;
        if let Some(chain) = chain.as_mut() {
            let (amped, timing) = run_chain(chain.as_mut(), &di);
            report("amp + cabinet", &timing);
            let path = out.join(format!("{}-amp.wav", phrase.name));
            wav::write_stereo(&path, &amped, RATE)?;
            println!("  amped peak {:.1} dBFS", peak_db(&amped));
        }
    }
    println!("wrote {}", out.display());
    Ok(())
}

fn render(
    song: &Path,
    track: usize,
    bars: Option<&str>,
    out: &Path,
    di_out: Option<&Path>,
    args: &ChainArgs,
) -> Result<()> {
    let bytes = std::fs::read(song).with_context(|| format!("reading {}", song.display()))?;
    let score = io_gp::import(&bytes)?.score;
    let range = match bars {
        None => 0..score.master_bars.len(),
        Some(text) => {
            let (a, b) = text.split_once('-').unwrap_or((text, text));
            let a: usize = a.trim().parse().context("--bars: first bar")?;
            let b: usize = b.trim().parse().context("--bars: last bar")?;
            if a == 0 || b < a {
                bail!("--bars: expected FIRST-LAST, counting from 1");
            }
            a - 1..b
        }
    };
    if track == 0 {
        bail!("--track counts from 1");
    }
    let perf = compile(&score, track - 1, range.clone(), RATE, &Options::default())?;
    println!(
        "track {track} ({:?}, {} strings), bars {}–{}: {} notes, {:.1} s",
        perf.setup.kind,
        perf.setup.tuning.len(),
        range.start + 1,
        range.end.min(score.master_bars.len()),
        perf.notes,
        perf.frames as f64 / f64::from(RATE)
    );
    let (di, timing, active) = render_di(&perf, args.pickup()?);
    report("engine", &timing);
    println!(
        "  DI peak {:.1} dBFS, up to {active} strings sounding",
        peak_db(&di)
    );
    let end = perf.bar_seconds.last().copied().unwrap_or(0.0);
    println!(
        "  the last bar ends at {end:.3} s, then {:.1} s of ring-out (abtest --end {end:.3} leaves it out)",
        Options::default().tail
    );
    if let Some(path) = di_out {
        wav::write_stereo(path, &di, RATE)?;
    }
    let result = match args.build()? {
        Some(mut chain) => {
            let (amped, timing) = run_chain(chain.as_mut(), &di);
            report("amp + cabinet", &timing);
            amped
        }
        None => di,
    };
    wav::write_stereo(out, &result, RATE)?;
    println!(
        "wrote {} (peak {:.1} dBFS)",
        out.display(),
        peak_db(&result)
    );
    Ok(())
}

fn amp_file(input: &Path, out: &Path, args: &ChainArgs) -> Result<()> {
    let audio = wav::read_mono(input)?;
    let di = wav::resample(&audio, RATE);
    let Some(mut chain) = args.build()? else {
        bail!("amp needs --amp or --preset");
    };
    let (amped, timing) = run_chain(chain.as_mut(), &di);
    report("amp + cabinet", &timing);
    wav::write_stereo(out, &amped, RATE)?;
    println!("wrote {} (peak {:.1} dBFS)", out.display(), peak_db(&amped));
    Ok(())
}

/// Every phrase of the étude, one after the other, as DI.
pub(crate) fn etude_di() -> Result<Vec<f32>> {
    let score = guitar::etude::score();
    let mut all = Vec::new();
    for phrase in guitar::etude::phrases() {
        let perf = compile(&score, phrase.track, phrase.bars, RATE, &Options::default())?;
        all.extend(render_di(&perf, None).0);
    }
    Ok(all)
}

fn bench(models: &[PathBuf]) -> Result<()> {
    println!("Blocks of {BLOCK} frames at {RATE} Hz, one thread.");

    // The engine on the étude: what real parts cost.
    let score = guitar::etude::score();
    let mut etude_blocks = Vec::new();
    let mut allocations = 0;
    for phrase in guitar::etude::phrases() {
        let perf = compile(&score, phrase.track, phrase.bars, RATE, &Options::default())?;
        let (_, timing, _) = render_di(&perf, None);
        allocations += timing.allocations;
        etude_blocks.extend(timing.blocks);
    }
    let etude = Timing {
        blocks: etude_blocks,
        allocations,
    };
    println!("guitar engine, the étude (all phrases):");
    report("engine", &etude);

    // Worst case: every string of an 8-string sounding all the time.
    let setup = Setup::new(Kind::Guitar, vec![30, 35, 40, 45, 50, 55, 59, 64]);
    let mut guitar = Guitar::new(&setup, RATE);
    let seconds = 10;
    let count = seconds * RATE as usize / BLOCK;
    let mut out = vec![0.0f32; BLOCK];
    let mut events = Vec::with_capacity(8);
    let timing = timed_blocks(count, |i| {
        events.clear();
        // Re-pluck all eight strings every half second.
        if (i * BLOCK) % (RATE as usize / 2) < BLOCK {
            for string in 0..8u8 {
                events.push(Event {
                    frame: 0,
                    string,
                    action: Action::Pluck {
                        pitch: f32::from(setup.tuning[usize::from(string)] + 3),
                        velocity: 0.8,
                        attack: Attack::Pick,
                        mute: Mute::Open,
                        harmonic: 1,
                        upstroke: false,
                        touch: Touch::default(),
                    },
                });
            }
        }
        guitar.process(&events, &mut out);
    });
    println!("guitar engine, 8 strings always sounding:");
    report("engine", &timing);
    let per_string = timing.median_percent() / 8.0;
    println!("  ≈ {per_string:.2} % of a block per sounding string");

    // NAM models on the étude's DI.
    let di = etude_di()?;
    let mut nam_median = None;
    let engines: &[Engine] = if Engine::best() == Engine::NamCore {
        &[Engine::NamCore, Engine::NamRs]
    } else {
        &[Engine::NamRs]
    };
    for path in models {
        println!("NAM {} ({:?}):", path.display(), file_architecture(path));
        let mut outputs = Vec::new();
        for &engine in engines {
            // Loading: reading and parsing the file, building the network, settling it.
            let loading = Instant::now();
            let amp = load_amp(path, 0.0, engine)?;
            let load_time = loading.elapsed();
            let mut chain = Chain {
                amp: Some(amp),
                cabinet: None,
            };
            let (out, timing) = run_chain(&mut chain, &di);
            report(
                &format!(
                    "{} (load {:.1} ms)",
                    engine.name(),
                    load_time.as_secs_f64() * 1e3
                ),
                &timing,
            );
            nam_median.get_or_insert(timing.median_percent());
            outputs.push(out);
        }
        if let [core, rust] = &outputs[..] {
            // After the first second; the engines differ by NAM core's fast tanh only.
            let skip = RATE as usize;
            let (mut err, mut sig) = (0.0f64, 0.0f64);
            for (a, b) in core.iter().zip(rust).skip(skip) {
                err += f64::from(a - b).powi(2);
                sig += f64::from(*a).powi(2);
            }
            println!(
                "  difference between the engines: {:.1} dB below the signal",
                10.0 * (sig / err.max(1e-30)).log10()
            );
        }
    }

    // Cabinets: the stand-in (40 ms) and a long room-like IR (500 ms).
    for (name, ir) in [
        ("stand-in cabinet, 40 ms", amp::stand_in_cabinet(RATE)),
        ("impulse response, 500 ms", noise_ir(RATE as usize / 2)),
    ] {
        let mut chain = Chain {
            amp: None,
            cabinet: Some(Convolver::new(&ir, BLOCK)?),
        };
        let (_, timing) = run_chain(&mut chain, &di);
        println!(
            "{name} ({} partitions):",
            chain.cabinet.as_ref().map_or(0, Convolver::partitions)
        );
        report("convolution", &timing);
    }

    if let Some(nam) = nam_median {
        let track = etude.median_percent() + nam + 0.5;
        println!(
            "one guitar track (étude engine + first model on {} + cabinet) ≈ {track:.1} % of a core \
             → about {:.0} such tracks per core at {BLOCK} frames",
            Engine::best().name(),
            (100.0 / track).floor()
        );
    }
    Ok(())
}

fn file_architecture(path: &Path) -> String {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| {
            let i = text.find("\"architecture\"")?;
            let rest = &text[i + 14..];
            let start = rest.find('"')? + 1;
            let end = start + rest[start..].find('"')?;
            Some(rest[start..end].to_string())
        })
        .unwrap_or_default()
}

/// Exponentially decaying noise, as a stand-in for a long impulse response.
fn noise_ir(len: usize) -> Vec<f32> {
    let mut rng = guitar::dsp::Rng::new(7);
    (0..len)
        .map(|i| rng.bipolar() * (-6.9 * i as f32 / len as f32).exp() * 0.05)
        .collect()
}

/// Strength of frequency `f` in `x` (Hann-windowed DFT bin at exactly `f`).
fn magnitude(x: &[f32], f: f64) -> f64 {
    use std::f64::consts::PI;
    let n = x.len() as f64;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, &s) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * PI * i as f64 / n).cos();
        let phase = 2.0 * PI * f * i as f64 / f64::from(RATE);
        re += f64::from(s) * w * phase.cos();
        im += f64::from(s) * w * phase.sin();
    }
    (re * re + im * im).sqrt()
}

/// Cents between `expected` and the strongest frequency within ±60 cents of it.
fn cents_off(x: &[f32], expected: f64) -> f64 {
    let at = |c: f64| magnitude(x, expected * (c / 1200.0).exp2());
    let best = |centre: f64, step: f64, n: i32| {
        (-n..=n)
            .map(|i| centre + f64::from(i) * step)
            .max_by(|a, b| at(*a).total_cmp(&at(*b)))
            .unwrap_or(centre)
    };
    let coarse = best(0.0, 4.0, 15);
    let fine = best(coarse, 0.25, 16);
    best(fine, 0.02, 13)
}

/// Eight snapshots, an eighth of a period apart, of a plucked string's shape: the model's
/// (rebuilt from its loop) over the ideal plucked string's (d'Alembert: the released triangle
/// as two waves travelling in opposite directions), matched in phase at the first snapshot.
fn shape(out: &Path, string: u8) -> Result<()> {
    let setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
    let specs = setup.strings();
    if !(1..=6).contains(&string) {
        bail!("--string must be 1 (high E) to 6 (low E)");
    }
    let spec = specs[6 - usize::from(string)];
    let fs = f64::from(RATE);
    let mut voice = StringVoice::new(spec, fs, 1);
    voice.pluck(
        spec.open_pitch,
        0.9,
        Attack::Pick,
        Mute::Open,
        1,
        false,
        Touch::default(),
    );
    let period = fs / (440.0 * ((spec.open_pitch - 69.0) / 12.0).exp2());
    let beta = spec.pluck_position / spec.scale;
    let points = 201;
    let mut buffer = vec![0.0f32; (2.0 * period).round() as usize];
    voice.render(&mut buffer);
    let mut shapes = Vec::new();
    for _ in 0..8 {
        shapes.push(voice.shape(points));
        let mut buffer = vec![0.0f32; (period / 8.0).round() as usize];
        voice.render(&mut buffer);
    }
    let ideal = |phase: f64| -> Vec<f64> {
        let triangle = |x: f64| {
            if x <= beta {
                x / beta
            } else {
                (1.0 - x) / (1.0 - beta)
            }
        };
        let odd = |x: f64| {
            let x = x.rem_euclid(2.0);
            if x < 1.0 {
                triangle(x)
            } else {
                -triangle(2.0 - x)
            }
        };
        (0..points)
            .map(|p| {
                let x = p as f64 / (points - 1) as f64;
                0.5 * (odd(x - 2.0 * phase) + odd(x + 2.0 * phase))
            })
            .collect()
    };
    let correlation = |a: &[f32], b: &[f64]| {
        let dot: f64 = a.iter().zip(b).map(|(x, y)| f64::from(*x) * y).sum();
        let na = a.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>().sqrt();
        let nb = b.iter().map(|y| y * y).sum::<f64>().sqrt();
        dot / (na * nb).max(1e-30)
    };
    // The phase whose sequence of eight shapes fits best.
    let start = (0..400)
        .map(|k| f64::from(k) / 400.0)
        .max_by(|&a, &b| {
            let fit = |start: f64| {
                shapes
                    .iter()
                    .enumerate()
                    .map(|(i, s)| correlation(s, &ideal(start + i as f64 / 8.0)))
                    .sum::<f64>()
            };
            fit(a).total_cmp(&fit(b))
        })
        .unwrap_or(0.0);

    let (w, h, pad) = (360.0, 110.0, 14.0);
    let mut svg = String::new();
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" \
         font-family=\"sans-serif\" font-size=\"11\">\n<rect width=\"100%\" height=\"100%\" \
         fill=\"white\"/>\n",
        2.0 * w,
        4.0 * h + 40.0
    ));
    svg.push_str(&format!(
        "<text x=\"{pad}\" y=\"20\">String {string} ({:.0} Hz), plucked {:.0} mm from the \
         bridge (left). Grey: ideal plucked string. Black: model.</text>\n",
        fs / period,
        spec.pluck_position * 1000.0
    ));
    for (i, model) in shapes.iter().enumerate() {
        let (x0, y0) = ((i % 2) as f64 * w, 30.0 + (i / 2) as f64 * h);
        let reference = ideal(start + i as f64 / 8.0);
        let peak = model.iter().fold(0.0f32, |m, y| m.max(y.abs())).max(1e-9);
        let scale = |values: Vec<f64>| -> String {
            values
                .iter()
                .enumerate()
                .map(|(p, y)| {
                    format!(
                        "{:.1},{:.1}",
                        x0 + pad + p as f64 / (points - 1) as f64 * (w - 2.0 * pad),
                        y0 + h / 2.0 - y * (h / 2.0 - pad)
                    )
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let fit = correlation(model, &reference);
        // The ideal string at the model's size (least squares).
        let gain = model
            .iter()
            .zip(&reference)
            .map(|(m, r)| f64::from(*m) * r)
            .sum::<f64>()
            / reference.iter().map(|r| r * r).sum::<f64>().max(1e-30);
        svg.push_str(&format!(
            "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#ddd\"/>\n\
             <polyline fill=\"none\" stroke=\"#aaa\" stroke-width=\"4\" points=\"{}\"/>\n\
             <polyline fill=\"none\" stroke=\"black\" stroke-width=\"1.2\" points=\"{}\"/>\n\
             <text x=\"{:.1}\" y=\"{:.1}\">t = {}/8 period, correlation {fit:.3}</text>\n",
            x0 + pad,
            y0 + h / 2.0,
            x0 + w - pad,
            y0 + h / 2.0,
            scale(
                reference
                    .iter()
                    .map(|r| r * gain / f64::from(peak))
                    .collect()
            ),
            scale(model.iter().map(|y| f64::from(*y / peak)).collect()),
            x0 + pad,
            y0 + 12.0,
            i
        ));
    }
    svg.push_str("</svg>\n");
    std::fs::write(out, svg).with_context(|| format!("writing {}", out.display()))?;
    println!("wrote {}", out.display());
    Ok(())
}

fn tuning() -> Result<()> {
    let setups = [
        (
            "6-string guitar",
            Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]),
        ),
        (
            "8-string guitar",
            Setup::new(Kind::Guitar, vec![30, 35, 40, 45, 50, 55, 59, 64]),
        ),
        (
            "5-string bass",
            Setup::new(Kind::Bass, vec![23, 28, 33, 38, 43]),
        ),
    ];
    println!("Pitch of the fundamental 0.2–0.7 s after the pluck, cents from equal temperament:");
    let mut worst: f64 = 0.0;
    for (name, setup) in &setups {
        println!("{name}:");
        for (string, &open) in setup.tuning.iter().enumerate() {
            let mut cells = Vec::new();
            for fret in [0u8, 5, 12, 17, 24] {
                let pitch = f64::from(open + fret);
                let mut guitar = Guitar::new(setup, RATE);
                let mut out = vec![0.0f32; (0.7 * f64::from(RATE)) as usize];
                let pluck = [Event {
                    frame: 0,
                    string: string as u8,
                    action: Action::Pluck {
                        pitch: pitch as f32,
                        velocity: 0.8,
                        attack: Attack::Pick,
                        mute: Mute::Open,
                        harmonic: 1,
                        upstroke: false,
                        touch: Touch::default(),
                    },
                }];
                for (i, chunk) in out.chunks_mut(BLOCK).enumerate() {
                    guitar.process(if i == 0 { &pluck } else { &[] }, chunk);
                }
                let hz = 440.0 * ((pitch - 69.0) / 12.0).exp2();
                let off = cents_off(&out[(0.2 * f64::from(RATE)) as usize..], hz);
                worst = worst.max(off.abs());
                cells.push(format!("{fret:>2}: {off:+5.2}"));
            }
            println!(
                "  string {} (MIDI {open:>2})  {}",
                string + 1,
                cells.join("   ")
            );
        }
    }
    println!("largest error: {worst:.2} cents");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pitch measurement used by `tuning` finds a known detuning (so its zeros mean
    /// something).
    #[test]
    fn cents_off_finds_a_detuned_sine() {
        let hz = 110.0;
        for cents in [-23.0, 0.0, 17.5] {
            let f = hz * (cents / 1200.0f64).exp2();
            let x: Vec<f32> = (0..RATE / 2)
                .map(|i| {
                    (2.0 * std::f64::consts::PI * f * f64::from(i) / f64::from(RATE)).sin() as f32
                })
                .collect();
            let found = cents_off(&x, hz);
            assert!((found - cents).abs() < 0.1, "{cents}: {found}");
        }
    }
}

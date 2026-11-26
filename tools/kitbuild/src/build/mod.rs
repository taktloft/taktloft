// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The build: mix the microphones to stereo, pick hits into velocity layers and round robins,
//! trim, level, dither, encode FLAC and write the SFZ kit as a reproducible zip.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Context, Result, anyhow, bail};

use crate::drumgizmo::{self, Instrument};
use crate::recipe::{MixChannel, Recipe, Select};

/// A decoded multi-channel recording.
pub struct Wav {
    pub channels: usize,
    pub rate: u32,
    pub frames: usize,
    /// Interleaved.
    pub data: Vec<f32>,
}

/// Where the source kit's files come from (a zip on disk; memory in tests).
pub trait Source: Sync {
    /// A text file, relative to the kit folder.
    fn text(&self, path: &str) -> Result<String>;
    /// Frames of a WAV file, from its header.
    fn frames(&self, path: &str) -> Result<usize>;
    /// The first `max_frames` frames of a WAV file.
    fn read(&self, path: &str, max_frames: usize) -> Result<Wav>;
}

pub struct Options {
    pub threads: usize,
    /// Also write every sample as a WAV file here, for listening.
    pub wav_dir: Option<PathBuf>,
}

/// What one instrument contributed.
#[derive(Clone, Debug)]
pub struct PieceStats {
    pub instrument: String,
    pub hits: usize,
    pub seconds: f64,
    pub flac_bytes: usize,
}

pub struct Built {
    pub zip: Vec<u8>,
    pub stats: Vec<PieceStats>,
    /// The factor applied to the whole kit to reach the recipe's peak level.
    pub gain_db: f32,
}

/// The rate every sample has (the source kit's).
const RATE: u32 = 44100;

// ---- Mixing ----

/// (channel in the WAV, gain left, gain right) per mixed microphone.
pub type MixTable = Vec<(usize, f32, f32)>;

pub fn resolve_mix(mix: &[MixChannel], channels: &HashMap<String, usize>) -> Result<MixTable> {
    mix.iter()
        .map(|m| {
            let index = *channels
                .get(m.name)
                .ok_or_else(|| anyhow!("the kit has no channel {}", m.name))?;
            let gain = 10f32.powf(m.gain_db / 20.0) * if m.invert { -1.0 } else { 1.0 };
            let angle = (m.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
            Ok((index, gain * angle.cos(), gain * angle.sin()))
        })
        .collect()
}

/// Sums the microphones into an interleaved stereo signal.
pub fn mix_down(wav: &Wav, table: &MixTable) -> Vec<f32> {
    let mut out = vec![0.0f32; wav.frames * 2];
    for (frame, pair) in wav
        .data
        .chunks_exact(wav.channels)
        .zip(out.as_chunks_mut::<2>().0.iter_mut())
    {
        for &(index, gl, gr) in table {
            let v = frame[index];
            pair[0] += v * gl;
            pair[1] += v * gr;
        }
    }
    out
}

// ---- Trimming ----

/// Cuts the silence before the onset and after the tail, and fades the end.
///
/// The onset is the first frame above -40 dB of the peak (1 ms is kept before it). The tail ends
/// where the 10 ms RMS falls below -60 dB of the peak, or `max_len` seconds after the onset;
/// the last `fade` seconds get a cosine fade.
pub fn trim(stereo: &[f32], rate: u32, max_len: f32, fade: f32) -> Vec<f32> {
    let frames = stereo.len() / 2;
    let peak = stereo.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if peak == 0.0 {
        return Vec::new();
    }
    let onset_level = peak * 10f32.powf(-40.0 / 20.0);
    let onset = stereo
        .as_chunks::<2>()
        .0
        .iter()
        .position(|p| p[0].abs().max(p[1].abs()) > onset_level)
        .unwrap_or(0);
    let start = onset.saturating_sub((rate / 1000) as usize);

    let window = (rate / 100) as usize;
    let floor = peak * 10f32.powf(-60.0 / 20.0);
    let mut end = start;
    let mut at = start;
    while at < frames {
        let stop = (at + window).min(frames);
        let power: f32 =
            stereo[at * 2..stop * 2].iter().map(|v| v * v).sum::<f32>() / ((stop - at) * 2) as f32;
        if power.sqrt() >= floor {
            end = stop;
        }
        at = stop;
    }
    end = end
        .min(onset + (max_len * rate as f32) as usize)
        .min(frames);
    if end <= start {
        return Vec::new();
    }
    let mut out = stereo[start * 2..end * 2].to_vec();
    let fade_frames = ((fade * rate as f32) as usize).min(end - start);
    let total = end - start;
    for i in 0..fade_frames {
        let t = (i + 1) as f32 / fade_frames as f32;
        let gain = 0.5 * (1.0 + (std::f32::consts::PI * t).cos());
        let frame = total - fade_frames + i;
        out[frame * 2] *= gain;
        out[frame * 2 + 1] *= gain;
    }
    out
}

// ---- Layers ----

/// A velocity layer: the range it plays and the hits (indices into the instrument's hits, in
/// order of velocity) that alternate in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub lovel: u8,
    pub hivel: u8,
    pub hits: Vec<usize>,
}

/// Velocity 0-127 of each hit from its power.
pub fn velocities(powers: &[f32], exponent: f32) -> Vec<f32> {
    let max = powers.iter().fold(0.0f32, |m, p| m.max(*p));
    powers
        .iter()
        .map(|p| {
            if max > 0.0 {
                127.0 * (p / max).powf(exponent)
            } else {
                0.0
            }
        })
        .collect()
}

/// Splits hits into `layers` bins of equal velocity width; each non-empty bin keeps the
/// `round_robins` hits nearest its centre. Empty bins are absorbed: the ranges of the
/// non-empty layers meet halfway, so every velocity from 1 to 127 plays something.
pub fn make_layers(vels: &[f32], layers: usize, round_robins: usize) -> Vec<Layer> {
    let width = 127.0 / layers as f32;
    let mut bins: Vec<Vec<usize>> = vec![Vec::new(); layers];
    for (i, v) in vels.iter().enumerate() {
        bins[((v / width) as usize).min(layers - 1)].push(i);
    }
    let kept: Vec<(usize, Vec<usize>)> = bins
        .into_iter()
        .enumerate()
        .filter(|(_, b)| !b.is_empty())
        .map(|(bin, mut hits)| {
            let centre = (bin as f32 + 0.5) * width;
            hits.sort_by(|a, b| {
                (vels[*a] - centre)
                    .abs()
                    .total_cmp(&(vels[*b] - centre).abs())
                    .then(a.cmp(b))
            });
            hits.truncate(round_robins);
            hits.sort_by(|a, b| vels[*a].total_cmp(&vels[*b]).then(a.cmp(b)));
            (bin, hits)
        })
        .collect();
    let mut out = Vec::new();
    for (n, (bin, hits)) in kept.iter().enumerate() {
        let lo = if n == 0 {
            1.0
        } else {
            let prev_hi = (kept[n - 1].0 + 1) as f32 * width;
            ((prev_hi + *bin as f32 * width) / 2.0).floor() + 1.0
        };
        let hi = match kept.get(n + 1) {
            None => 127.0,
            Some((next, _)) => ((bin + 1) as f32 * width + *next as f32 * width) / 2.0,
        };
        let hi = hi.floor().clamp(lo, 127.0);
        out.push(Layer {
            lovel: lo as u8,
            hivel: hi as u8,
            hits: hits.clone(),
        });
    }
    out
}

// ---- Output ----

/// 16 bit with TPDF dither (two uniform numbers of one LSB, from a seeded generator).
pub fn quantize(samples: &[f32], gain: f32, seed: u64) -> Vec<i16> {
    let mut state = seed | 1;
    let mut next = move || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
    };
    samples
        .iter()
        .map(|s| {
            let dither = next() - next();
            (s * gain * 32768.0 + dither)
                .round()
                .clamp(-32768.0, 32767.0) as i16
        })
        .collect()
}

pub fn encode_flac(samples: &[i16], rate: u32) -> Result<Vec<u8>> {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;
    let pcm: Vec<i32> = samples.iter().map(|&s| i32::from(s)).collect();
    let mut config = flacenc::config::Encoder::default();
    config.multithread = false;
    config.subframe_coding.qlpc.lpc_order = 12;
    let config = config
        .into_verified()
        .map_err(|e| anyhow!("FLAC encoder settings: {e:?}"))?;
    let source = flacenc::source::MemSource::from_samples(&pcm, 2, 16, rate as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|e| anyhow!("FLAC encoding: {e:?}"))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|e| anyhow!("FLAC output: {e:?}"))?;
    Ok(sink.as_slice().to_vec())
}

/// Runs `f` on every item on `threads` threads; results are in the order of `items`.
fn par_map<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    f: impl Fn(&T) -> Result<R> + Sync,
) -> Result<Vec<R>> {
    let next = AtomicUsize::new(0);
    let mut slots: Vec<Option<Result<R>>> = items.iter().map(|_| None).collect();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.clamp(1, items.len().max(1)))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else { break };
                        done.push((i, f(item)));
                    }
                    done
                })
            })
            .collect();
        for w in workers {
            for (i, r) in w.join().expect("worker thread panicked") {
                slots[i] = Some(r);
            }
        }
    });
    slots
        .into_iter()
        .map(|r| r.expect("every item is processed"))
        .collect()
}

/// A source instrument with the hits that were kept.
struct Plan {
    instrument: Instrument,
    layers: Vec<Layer>,
    /// Index into `Recipe::sources`.
    spec: usize,
}

fn file_name(instrument: &str, layer: usize, rr: usize) -> String {
    format!("samples/{instrument}-v{}-r{}.flac", layer + 1, rr + 1)
}

/// Builds the kit.
pub fn build(source: &dyn Source, recipe: &Recipe, options: &Options) -> Result<Built> {
    let kit = drumgizmo::parse_kit(&source.text(recipe.kit_xml)?)?;

    // Choose the hits.
    let mut plans: BTreeMap<&str, Plan> = BTreeMap::new();
    for (spec_index, spec) in recipe.sources.iter().enumerate() {
        let (_, file) = kit
            .iter()
            .find(|(n, _)| n == spec.instrument)
            .ok_or_else(|| anyhow!("the kit has no instrument {}", spec.instrument))?;
        let dir = file.rfind('/').map_or("", |i| &file[..=i]);
        let mut instrument = drumgizmo::parse_instrument(&source.text(file)?, dir)?;
        // Skip hits that are (nearly) empty.
        let min_frames = (recipe.min_hit * RATE as f32) as usize;
        let mut keep = Vec::new();
        for hit in std::mem::take(&mut instrument.hits) {
            if source.frames(&hit.file)? >= min_frames {
                keep.push(hit);
            }
        }
        instrument.hits = keep;
        let powers: Vec<f32> = instrument.hits.iter().map(|h| h.power).collect();
        let vels = velocities(&powers, recipe.exponent);
        let layers = make_layers(&vels, spec.layers, spec.round_robins);
        if layers.is_empty() {
            bail!("{} has no usable hits", spec.instrument);
        }
        plans.insert(
            spec.instrument,
            Plan {
                instrument,
                layers,
                spec: spec_index,
            },
        );
    }

    // Mix and trim every kept hit.
    let mut jobs: Vec<(&str, usize, usize, usize)> = Vec::new(); // (instrument, layer, rr, hit)
    for (name, plan) in &plans {
        for (l, layer) in plan.layers.iter().enumerate() {
            for (r, &hit) in layer.hits.iter().enumerate() {
                jobs.push((name, l, r, hit));
            }
        }
    }
    let trimmed: Vec<Vec<f32>> = par_map(&jobs, options.threads, |&(name, _, _, hit)| {
        let plan = &plans[name];
        let spec = &recipe.sources[plan.spec];
        let table = resolve_mix(recipe.mix, &plan.instrument.channels)?;
        let file = &plan.instrument.hits[hit].file;
        let frames = ((spec.max_len + 1.0) * RATE as f32) as usize;
        let wav = source.read(file, frames).with_context(|| file.clone())?;
        if wav.rate != RATE {
            bail!("{file}: {} Hz, expected {RATE}", wav.rate);
        }
        let out = trim(&mix_down(&wav, &table), wav.rate, spec.max_len, spec.fade);
        if out.is_empty() {
            bail!("{file}: silent");
        }
        Ok(out)
    })?;

    // One gain for the whole kit.
    let peak = trimmed
        .iter()
        .flat_map(|t| t.iter())
        .fold(0.0f32, |m, v| m.max(v.abs()));
    let gain = 10f32.powf(recipe.peak_db / 20.0) / peak;

    let encoded: Vec<(Vec<i16>, Vec<u8>)> = par_map(
        &trimmed.iter().enumerate().collect::<Vec<_>>(),
        options.threads,
        |&(i, t)| {
            let pcm = quantize(
                t,
                gain,
                0x1234_5678_9ABC_DEF0 ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9),
            );
            let flac = encode_flac(&pcm, RATE)?;
            Ok((pcm, flac))
        },
    )?;

    // Files and statistics.
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut per_piece: BTreeMap<&str, PieceStats> = BTreeMap::new();
    for (job, (pcm, flac)) in jobs.iter().zip(&encoded) {
        let (name, l, r, _) = *job;
        let path = file_name(name, l, r);
        if let Some(dir) = &options.wav_dir {
            write_wav(dir, &path, pcm)?;
        }
        let stats = per_piece.entry(name).or_insert_with(|| PieceStats {
            instrument: name.to_string(),
            hits: 0,
            seconds: 0.0,
            flac_bytes: 0,
        });
        stats.hits += 1;
        stats.seconds += pcm.len() as f64 / 2.0 / f64::from(RATE);
        stats.flac_bytes += flac.len();
        files.insert(path, flac.clone());
    }

    let sfz_name = format!("{}.sfz", recipe.name.replace(' ', "_"));
    files.insert(sfz_name, sfz_text(recipe, &plans)?.into_bytes());
    files.insert("CREDITS.md".into(), credits(recipe).into_bytes());
    files.insert("KEYMAP.md".into(), keymap(recipe).into_bytes());

    Ok(Built {
        zip: write_zip(&files)?,
        stats: per_piece.into_values().collect(),
        gain_db: 20.0 * gain.log10(),
    })
}

fn write_wav(dir: &std::path::Path, path: &str, pcm: &[i16]) -> Result<()> {
    let file = dir.join(path.replace(".flac", ".wav"));
    std::fs::create_dir_all(file.parent().unwrap_or(dir))?;
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&file, spec)?;
    for &s in pcm {
        w.write_sample(s)?;
    }
    w.finalize()?;
    Ok(())
}

/// A stored zip with sorted entries and fixed timestamps: the same input gives the same bytes.
fn write_zip(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .last_modified_time(
            zip::DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0).map_err(|_| anyhow!("date"))?,
        )
        .unix_permissions(0o644);
    for (name, bytes) in files {
        zip.start_file(name.as_str(), options)?;
        zip.write_all(bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}

// ---- Texts ----

fn sfz_text(recipe: &Recipe, plans: &BTreeMap<&str, Plan>) -> Result<String> {
    let mut s = String::new();
    writeln!(
        s,
        "// {}: built by Taktloft's kitbuild from MuldjordKit3 (CC BY 4.0), see CREDITS.md.",
        recipe.name
    )?;
    writeln!(
        s,
        "// Keys are Guitar Pro 7's articulation numbers, see KEYMAP.md.\n"
    )?;
    writeln!(
        s,
        "<control>\ndefault_path=\n\n<global>\n{}\n",
        recipe.global
    )?;
    for mapping in recipe.mappings {
        let plan = plans
            .get(mapping.instrument)
            .ok_or_else(|| anyhow!("mapping for {} without a source", mapping.instrument))?;
        // (file, lovel, hivel) of every sample the mapping uses, in round-robin order.
        let n = plan.layers.len();
        let chosen: Vec<usize> = match mapping.select {
            Select::All => (0..n).collect(),
            Select::Top(k) => (n.saturating_sub(k)..n).collect(),
            Select::Softest(k) => (0..k.min(n)).collect(),
        };
        let spans_all = mapping.select != Select::All;
        let mut entries: Vec<Vec<(String, u8, u8)>> = Vec::new();
        if spans_all {
            let mut all = Vec::new();
            for &l in &chosen {
                for r in 0..plan.layers[l].hits.len() {
                    all.push((file_name(mapping.instrument, l, r), 1, 127));
                }
            }
            entries.push(all);
        } else {
            for &l in &chosen {
                let layer = &plan.layers[l];
                entries.push(
                    (0..layer.hits.len())
                        .map(|r| {
                            (
                                file_name(mapping.instrument, l, r),
                                layer.lovel,
                                layer.hivel,
                            )
                        })
                        .collect(),
                );
            }
        }
        for &(key, gm, label) in mapping.keys {
            writeln!(
                s,
                "<group> // {key}: {label} (General MIDI {gm})\nkey={key} {}",
                mapping.extra
            )?;
            for set in &entries {
                for (i, (file, lo, hi)) in set.iter().enumerate() {
                    write!(s, "<region> sample={file} lovel={lo} hivel={hi}")?;
                    if set.len() > 1 {
                        write!(s, " seq_length={} seq_position={}", set.len(), i + 1)?;
                    }
                    writeln!(s)?;
                }
            }
            writeln!(s)?;
        }
    }
    for c in recipe.chokes {
        writeln!(
            s,
            "<group> // {}: {} (General MIDI {})\nkey={} group={}\n<region> sample=*silence\n",
            c.key, c.label, c.gm, c.key, c.group
        )?;
    }
    Ok(s)
}

fn credits(recipe: &Recipe) -> String {
    format!(
        "# {name}: credits\n\n\
         Drum samples provided by DrumGizmo.org.\n\n\
         This kit is made from **MuldjordKit3** by Lars Muldjord (www.muldjord.com), version 3.0 of\n\
         2018-08-07, released under the Creative Commons Attribution 4.0 International License\n\
         (CC BY 4.0): https://creativecommons.org/licenses/by/4.0/\n\n\
         ## Changes\n\n\
         The kit was changed by Taktloft's `kitbuild` tool:\n\n\
         - the 16 microphone channels were mixed to stereo (the snare's bottom microphone with\n  \
           inverted polarity, the kick trigger channel left out);\n\
         - a selection of hits per instrument was kept, sorted into velocity layers and round robins;\n\
         - hits were trimmed at the start and the end, long tails were cut and faded out;\n\
         - the whole kit was set to one level and converted to 16 bit FLAC with dither;\n\
         - some keys play other hits of the kit, or the same hits changed in pitch or length, where\n  \
           the original has no sample (see KEYMAP.md).\n\n\
         The result is distributed under the same licence (CC BY 4.0).\n",
        name = recipe.name
    )
}

fn keymap(recipe: &Recipe) -> String {
    let mut rows: Vec<(u8, u8, &str, &str)> = Vec::new();
    for m in recipe.mappings {
        for &(key, gm, label) in m.keys {
            rows.push((key, gm, label, m.instrument));
        }
    }
    for c in recipe.chokes {
        rows.push((c.key, c.gm, c.label, "(choke, no sound)"));
    }
    rows.sort();
    let mut s = String::from(
        "# Keymap\n\nThe kit's keys are Guitar Pro 7's articulation numbers (a superset of General MIDI).\n\n\
         | Key | General MIDI note | Piece | Samples of |\n|---|---|---|---|\n",
    );
    for (key, gm, label, from) in rows {
        let _ = writeln!(s, "| {key} | {gm} | {label} | {from} |");
    }
    s
}

#[cfg(test)]
mod tests;

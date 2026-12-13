// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two tracks playing the same part: their sum must not be one guitar comb-filtered.

use std::f64::consts::PI;

use crate::score::{Options, seed};
use crate::testkit::compile;
use crate::{Guitar, Setup, etude};

const FS: u32 = 48000;

/// The étude's palm-muted riff played by a track with `seed` (instrument and player), the
/// instrument's own seed replaced by `instrument` if given.
fn riff(seed: u32, instrument: Option<u32>) -> Vec<f32> {
    let score = etude::score();
    let phrase = etude::phrases()
        .into_iter()
        .find(|p| p.name == "palm-muted-riff")
        .unwrap();
    let options = Options {
        humanize: true,
        seed,
        tail: 0.5,
    };
    let perf = compile(&score, phrase.track, phrase.bars, FS, &options).unwrap();
    let mut setup = perf.setup.clone();
    setup.seed = instrument.unwrap_or(seed);
    let mut guitar = Guitar::new(&setup, FS);
    let mut out = vec![0.0f32; perf.frames as usize];
    let (mut cursor, mut scratch) = (0, Vec::with_capacity(512));
    for (b, chunk) in out.chunks_mut(128).enumerate() {
        perf.render_block(
            &mut guitar,
            &mut cursor,
            (b * 128) as u64,
            chunk,
            &mut scratch,
        );
    }
    out
}

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let step = -2.0 * PI / len as f64;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (step * k as f64).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * c - im[b] * s;
                let ti = re[b] * s + im[b] * c;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

/// Magnitude-squared coherence of `a` and `b` between `lo` and `hi` Hz, estimated over
/// groups of 12 overlapping 2048-sample frames (about 130 ms, a short note) and weighted by
/// energy: how steady the two signals' phase relation stays within a note. Near 1, their sum
/// is one signal through a fixed comb filter (phasing); a fixed delay or phase shift of one
/// of them changes where the notches are, not this.
fn note_coherence(a: &[f32], b: &[f32], lo: f64, hi: f64) -> f64 {
    const N: usize = 2048;
    const HOP: usize = 512;
    const SPAN: usize = 12;
    let window: Vec<f64> = (0..N)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / N as f64).cos())
        .collect();
    let spectrum = |x: &[f32], start: usize| {
        let mut re: Vec<f64> = (0..N)
            .map(|i| f64::from(x[start + i]) * window[i])
            .collect();
        let mut im = vec![0.0; N];
        fft(&mut re, &mut im);
        (re, im)
    };
    let n = a.len().min(b.len());
    let frames: Vec<_> = (0..)
        .map(|f| f * HOP)
        .take_while(|start| start + N <= n)
        .map(|start| (spectrum(a, start), spectrum(b, start)))
        .collect();
    let bins = (lo * N as f64 / f64::from(FS)) as usize..(hi * N as f64 / f64::from(FS)) as usize;
    let (mut num, mut den) = (0.0, 0.0);
    for group in frames.windows(SPAN).step_by(SPAN / 2) {
        for k in bins.clone() {
            let (mut saa, mut sbb, mut sre, mut sim) = (0.0, 0.0, 0.0, 0.0);
            for ((ar, ai), (br, bi)) in group {
                saa += ar[k] * ar[k] + ai[k] * ai[k];
                sbb += br[k] * br[k] + bi[k] * bi[k];
                sre += ar[k] * br[k] + ai[k] * bi[k];
                sim += ai[k] * br[k] - ar[k] * bi[k];
            }
            if saa * sbb > 0.0 {
                let energy = (saa * sbb).sqrt();
                num += energy * (sre * sre + sim * sim) / (saa * sbb);
                den += energy;
            }
        }
    }
    num / den
}

#[test]
fn two_tracks_of_one_part_are_two_guitars() {
    // Two players on the same reference instrument: near-copies above 2 kHz.
    let same = note_coherence(&riff(11, Some(0)), &riff(22, Some(0)), 2000.0, 8000.0);
    // Two players on two instruments of their own, as each track gets.
    let own = note_coherence(&riff(11, None), &riff(22, None), 2000.0, 8000.0);
    assert!(own < 0.6, "two instruments: coherence {own:.2}");
    assert!(
        own < same - 0.1,
        "two instruments {own:.2}, one instrument {same:.2}"
    );
}

#[test]
fn a_track_sounds_the_same_every_time() {
    let a = riff(5, None);
    assert_eq!(a, riff(5, None));
    assert_ne!(a, riff(6, None));
}

#[test]
fn the_seed_follows_the_track_not_its_place() {
    let score = etude::score();
    let seeds: Vec<u32> = score.tracks.iter().map(seed).collect();
    assert!(seeds.iter().all(|&s| s != 0));
    assert!(seeds.windows(2).all(|w| w[0] != w[1]));
    // Moving a track doesn't change it.
    let mut moved = score.clone();
    moved.tracks.reverse();
    assert_eq!(seed(&moved.tracks[0]), seeds[seeds.len() - 1]);
    // The setup of a track carries it; the reference instrument has none.
    let setup = crate::score::setup(&score.tracks[0]).unwrap();
    assert_eq!(setup.seed, seeds[0]);
    assert_eq!(Setup::new(setup.kind, setup.tuning.clone()).seed, 0);
}

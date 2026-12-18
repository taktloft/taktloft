---
updated: 2026-12-18
area: sounds, audio, rust
---

# NAM inference: libraries, conventions, cost

**Summary:** Three implementations run `.nam` models and produce the same output (within
~1e-10 error-to-signal of each other): NAM's C++ core, `nam-rs` 0.4 (MIT, safe Rust, in use
since S4) and `NeuralAmpModeler-rs` 2.0. On our VM a standard WaveNet capture costs, per
128-frame block: `nam-rs` ~19–21 %, C++ core 7 % with the fast tanh the NAM plugin always
uses (3.7 % with AVX2), `NeuralAmpModeler-rs` 2.8 %, which however doesn't compile for
Windows. Models expect a fixed sample rate (usually 48 kHz); the DC blocker and loudness
normalization are the host's job.

**Used by:** [ADR 0005](../docs/adr/0005-guitar-sound.md), `docs/PLAN.md` §12.6 (amp),
§20 (risk: NAM cost), `crates/amp`

**Related:** [sound-content-licences](sound-content-licences.md) (NAM licences, which models
may be shipped), [plugin-formats-and-free-plugins](plugin-formats-and-free-plugins.md) (the
NAM plugin), [rust-crates](rust-crates.md) (crates in use),
[guitar-physical-model](guitar-physical-model.md) (the DI signal that feeds the amp),
[open-source-licences](open-source-licences.md) (NAM core MIT), [neural-guitar-synthesis](neural-guitar-synthesis.md) (a learned DI in front of the amp; dropped, #294)

## Findings

### Implementations

- **`nam-rs`** 0.4.0 (2026-07-27; first release 2026-05-30), `OpenSauce/nam-rs`, MIT,
  MSRV 1.74 (README says 1.71); depends on serde, serde_json, thiserror. ~12k downloads on
  2026-11-11. **verified**: crates.io API, 2026-11-11
- `nam-rs` supports WaveNet (A1 and A2 single models), LSTM and SlimmableContainer (A2), with
  A2's FiLM, gating, bottleneck, grouped convs, heads and `condition_dsp`; it rejects
  multi-channel input and exotic activations with an error. It contains no `unsafe` and no
  SIMD intrinsics. **verified**: crate docs and source (`grep unsafe`), 2026-11-11
- `nam-rs` claims output within 1e-5 per sample of the Python and C++ implementations after
  warm-up, tested with committed fixtures, and ≈ 1.9 µs per sample for a standard WaveNet
  (`process_buffer`, release + LTO, "one x86-64 desktop core"). **reported**: its README,
  2026-11-11 (the fixtures aren't in the published crate; not rechecked)
- `nam-rs` API: `NamModel::from_file` / `from_json_str` (parse), `Model::from_nam` (build),
  `process_buffer(&mut [f32])` in place, `receptive_field()` samples of warm-up for WaveNet
  (0 for LSTM), `reset()`; metadata via `metadata_typed()` (name, gear, `loudness` in dBFS
  RMS, `input_level_dbu`, `output_level_dbu`, `includes_cab()`). It does not resample.
  **verified**: crate docs and source, 2026-11-11
- **`NeuralAmpModeler-rs`** 2.0.0 (2026-11-03), `fabiohl/NeuralAmpModeler-rs`, Apache-2.0,
  MSRV 1.99. Claims hand-vectorized AVX2/NEON kernels, parity with NAM core at 110–150 dB SNR,
  and "WaveNet Standard ≈ 41.8 µs per 64-sample block" on a Ryzen 7 5700U (≈ 0.65 µs per
  sample). **reported**: its README, 2026-11-11
- `NeuralAmpModeler-rs` limits: x86-64 requires the `x86-64-v3` baseline (AVX2, FMA…) at
  compile time with no scalar fallback; "Windows support is not currently claimed"; on Linux
  it needs kernel ≥ 6.3 (`memfd_create` with `MFD_NOEXEC_SEAL`); its build script forces libm
  symbols local with a linker version script after a symbol-interposition hang; depends on
  `loom` as a normal dependency, plus libc, sha2, rtrb, log, anyhow. **verified**: its README,
  `Cargo.toml` and `build.rs` (crate 2.0.0), 2026-11-11
- `valverig-nam` 0.0.1 (2026-09-05, MIT): another pure-Rust NAM port, 54 downloads, single
  release. **verified**: crates.io API, 2026-11-11
- **NAM C++ core** (`sdatkinson/NeuralAmpModelerCore`): MIT, latest release v0.6.0
  (2026-10-01), ~1,000 GitHub stars, active (pushed 2026-11-11). **verified**: GitHub API,
  2026-11-11. ~10.5k lines in `NAM/`; dependencies as git submodules: Eigen (commit
  `bc3b398`, 22 MB, "primarily MPL2", some files BSD/Apache/MINPACK; one LGPL-derived sparse
  solver NAM doesn't use), nlohmann/json, AudioDSPTools (only for its tools). C++20; CMake
  builds tools only (`benchmodel`, `render`, `loadmodel`), no library target; compiles with
  plain g++ given `-I. -isystem Dependencies/eigen -I Dependencies/nlohmann` and all
  `NAM/*.cpp NAM/*/*.cpp`, `-DNAM_ENABLE_A2_FAST`. **verified**: own build and the licence
  files, 2026-11-11
- NAM core API: `nam::get_dsp(path)` → `std::unique_ptr<nam::DSP>`;
  `Reset(sampleRate, maxBufferSize)` prewarms; `process(NAM_SAMPLE** in, NAM_SAMPLE** out,
  frames)` (per-channel pointers; `NAM_SAMPLE` is double unless `NAM_SAMPLE_FLOAT`);
  `nam::activations::Activation::enable_fast_tanh()` is a global switch. **verified**: headers
  and `tools/benchmodel.cpp`, 2026-11-11
- The NAM plugin calls `enable_fast_tanh()` unconditionally in its constructor, so what NAM
  users hear is the fast tanh. **verified**: `NeuralAmpModeler/NeuralAmpModeler.cpp` line 84,
  `sdatkinson/NeuralAmpModelerPlugin` main (commit `7704e68e16`), 2026-11-11
- `NeuralAmpModeler-rs` 2.0.0 does **not compile for `x86_64-pc-windows-msvc`** (uses
  `libc::mmap`/`munmap`/`sysconf` for mirror buffers and `SCHED_FIFO`); 165k lines of Rust
  with 2,729 `unsafe`. `nam-rs`: 7.3k lines, no `unsafe`. **verified**: `cargo check
  --target x86_64-pc-windows-msvc`, line and `grep -w unsafe` counts, 2026-11-11
- NAM core's `example_models/` (v0.6.0): `wavenet_a1_standard.nam` and `my_model.nam`
  (407 KB, standard WaveNet, no metadata), `wavenet.nam` and `lstm.nam` (tiny test captures,
  48 kHz, metadata "Darkglass Microtubes 900 v2", "Steve"), `A2.nam` (SlimmableContainer,
  48 kHz, 666 KB), `slimmable_*.nam`, `wavenet_a2_feature_test.nam`,
  `wavenet_condition_dsp.nam`. **verified**: the files, 2026-11-11

### Conventions

- A model expects audio at its capture rate (`sample_rate`, 48 kHz if missing); a mismatch
  gives wrong output silently. **reported**: nam-rs docs, 2026-11-11
- `input_level_dbu` is the analog level that was 0 dBFS during capture; `loudness` the model's
  output loudness in dBFS RMS (not LUFS). The NAM plugin applies a DC blocker and optional
  loudness normalization after the model. **reported**: nam-rs docs, 2026-11-11

### Our measurements (2026-11-11)

KVM VM, 4 vCPUs of a Ryzen 7 3800X, rustc 1.99.1, 128-frame blocks at 48 kHz, one thread,
input: the étude's DI (`tonecheck bench`). **verified**: own measurement

Median share of a 128-frame block (p99 in brackets where measured), same 42.8 s input for
all. Builds: `nam-rs` in `tonecheck` (release) and in a scratch crate (LTO, `x86-64-v3`); NAM
core v0.6.0 with g++ 16.2 `-O3 -DNDEBUG` (± `-march=x86-64-v3`), own 128-frame benchmark;
`NeuralAmpModeler-rs` 2.0.0 with LTO and `x86-64-v3`. Difference = error-to-signal ratio
against NAM core with exact tanh, after the first second. **verified**: own measurement

| Implementation, build | Standard WaveNet | A2 container | Load (WaveNet) | Difference (WaveNet) |
|---|---|---|---|---|
| `nam-rs`, release | 21 % (30 %) | 15 % (21 %) | 31 ms | – |
| `nam-rs`, LTO + AVX2 | 18.7 % (29 %) | 12.2 % (17 %) | 24 ms | 2.6e-10 |
| NAM core, `-O3`, exact tanh | 11.1 % (16 %) | 6.2 % | 15 ms | reference |
| NAM core, `-O3`, fast tanh | 7.0 % (13 %) | 6.1 % | 11 ms | 5.4e-5 (−43 dB) |
| NAM core, AVX2, exact tanh | 8.4 % (17 %) | 3.7 % | 12 ms | 3.4e-11 |
| NAM core, AVX2, fast tanh | 3.7 % (6.6 %) | 3.7 % | 9 ms | 5.4e-5 |
| `NeuralAmpModeler-rs`, LTO + AVX2 | 2.8 % (4.6 %) | 1.4 % (2.8 %) | 1.5 ms | 7.9e-10 |
| tiny test models (`lstm.nam`, `wavenet.nam`), `nam-rs` | 0.5–0.7 % | – | 9 ms | – |

- Built into `crates/amp` (vendored v0.6.0, `cc` crate, `-O3`, baseline x86-64, fast tanh):
  standard WaveNet 7.1 % (nam-rs in the same run 22.6 %), A2 7.0 % (nam-rs 15.8 %), load
  13 ms; the two engines differ by −42.5 dB on the WaveNet, −117 dB on A2. **verified**: own
  measurement (`tonecheck bench`), 2026-11-11
- NAM core allocates nothing per block: with an `LD_PRELOAD` counter of `malloc`/`calloc`/
  `realloc`/`posix_memalign`/`aligned_alloc`, a whole `tonecheck amp` run makes 1,103
  allocation calls for 10 s and for 40 s of input alike (nam-rs: 1,030 both). **verified**:
  own measurement, 2026-11-11
- NAM core registers its architectures (WaveNet, LSTM, …) from static initializers in files
  nothing else references: linked as a static library they are dropped ("No config parser
  registered for architecture: WaveNet") unless the archive is linked whole (Rust:
  `+whole-archive`). Linear models need Eigen's `unsupported/Eigen/FFT` (kissfft fallback).
  **verified**: own build, 2026-11-11
- On `A2.nam` all builds are within 2e-12 of the reference (fast tanh makes no difference
  there). **verified**: own measurement
- 21 % of a block is ≈ 4.4 µs per sample (3.7 µs with LTO + AVX2), about twice `nam-rs`'s
  own figure (different CPU, a VM). No allocation on the processing thread in any `nam-rs`
  run (counting allocator in `tonecheck`). **verified**: own measurement

- Windows test machine (Windows 11, Ryzen 7 3800X, CI release build of `tonecheck`, so the
  CI's MSVC build of NAM core, no AVX2), three real A2 `SlimmableContainer` captures from
  TONE3000 (a high-gain, a clean and a bass amp, "amp only", 48 kHz, ~295 KB each): NAM core
  median 8.5–10.0 %, p99 12.7–17.4 % of a 128-frame block, load 27–28 ms; `nam-rs` 14.8–15.4 %
  with spikes to 78–103 %; the engines differ by 111–117 dB. One amped track (engine + model
  + 500 ms IR) ≈ 9.4 % of a core. **verified**: own measurement (`tonecheck bench`),
  2026-11-13
- These captures are model config version 0.7.0, which the NAM plugin's last release with a
  Windows build (0.7.13) refuses; see
  [plugin-formats-and-free-plugins](plugin-formats-and-free-plugins.md). **verified**:
  2026-11-13

## Dead ends

- Cloning NAM core and building scratch benchmarks were first refused by Claude Code's
  auto-mode permission check ("code from external"); they ran after the owner's go, the same
  day (2026-11-11). Scratch code lived in `/tmp/s4` (not kept).
- NAM core has no CMake library target and CMake isn't installed on the dev VM; building with
  g++ directly works (flags above). In zsh, `$VAR` holding several flags is passed as one
  argument: run such builds from a bash script (2026-11-11).

## Open questions

- Why do real A2 captures cost 8.5–10 % on Windows against 7.0 % for the A2 fixture on the
  VM: the captures, or MSVC's code? (Run the fixture on Windows, or a capture on Linux.)
- Is the fast tanh's −43 dB difference audible? (Only matters for the web build on `nam-rs`.)
- Do "lite" and "feather" captures cost proportionally less?
- Which models may be shipped (licences, own captures: plan §12.6).

## Changelog

- 2026-11-11: created in spike S4 (choice of NAM implementation, CPU measurements)
- 2026-11-11: NAM core and NeuralAmpModeler-rs built and measured with the owner's go; parity of all three; the plugin's fast tanh; NeuralAmpModeler-rs fails on Windows
- 2026-11-11: NAM core vendored and built into crates/amp; allocation check; static registration pitfall
- 2026-11-13: real A2 captures on Windows (NAM core and nam-rs)
- 2026-12-18: marked the link to the learned-DI note as dropped (#294)

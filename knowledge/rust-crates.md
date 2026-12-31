---
updated: 2026-12-24
area: rust
---

# Rust crates in use and considered

**Summary:** The workspace (spike S0) depends on `roxmltree` 0.21 (XML), `zip` 9.5 (ZIP,
DEFLATE only), `thiserror` 2, `anyhow` 1 and `clap` 4.6; all are MIT and/or Apache-2.0 and pass
our `cargo-deny` policy. `roxmltree` parses the 1.3 MB benchmark score in about 9 ms. The crate
name `time` is taken by a widely used crates.io crate, so our time crate is called `timing`.
Audio export (#157) writes WAV with `hound`, FLAC with `flacenc` (both pure Rust), MP3 with
`mp3lame-encoder` (bundled LAME, LGPL) and Ogg Vorbis with `vorbis_rs` (aoTuV libvorbis, BSD-3);
as of 2026-12-03 there is no mature pure-Rust MP3 or Vorbis encoder, so those two need a C
compiler and a WebAssembly-only build would export WAV and FLAC only.

**Used by:** [ADR 0001](../docs/adr/0001-gp-import.md) (S0 crate choices),
[ADR 0002](../docs/adr/0002-audio-and-plugins.md) (S3 crate choices),
[ADR 0003](../docs/adr/0003-document-store.md) (S1: Loro),
[ADR 0004](../docs/adr/0004-layout-and-rendering.md) (S2: Tauri, fdsm),
[ADR 0005](../docs/adr/0005-guitar-sound.md) (S4: nam-rs, realfft), `docs/adr/0006` (M2: claxon, hound, flacenc),
`crates/io-audio` (audio export, #157), `docs/PLAN.md` §8 (licence policy), §19 (crate names),
`deny.toml` (licence clarifications for the LAME crates; third-party fences, #374),
[ADR 0009](../docs/adr/0009-architecture-rules.md) (fences), #376 (ts-rs: the UI's API types)

**Related:** [gp-file-format](gp-file-format.md) (what we parse with these crates),
[plugin-hosting](plugin-hosting.md) and [audio-devices-and-latency](audio-devices-and-latency.md)
(what the S3 crates do), [soundfont-sf3](soundfont-sf3.md) (rustysynth and SF3),
[loro-crdt](loro-crdt.md) (the CRDT library: API facts, costs, limits),
[open-source-licences](open-source-licences.md) (which licences are compatible),
[rust-typescript-types](rust-typescript-types.md) (ts-rs vs specta for the UI's types),
[tauri-webview](tauri-webview.md) (Tauri and its crates), [msdf-glyph-atlas](msdf-glyph-atlas.md)
(fdsm and the atlas build), [nam-inference](nam-inference.md) (nam-rs and alternatives),
[save-dialogs](save-dialogs.md) (rfd: who adds a file's ending)

## Findings

### Crates in the workspace (versions as resolved on 2026-11-09)

| Crate | Version | Licence | Use |
|---|---|---|---|
| roxmltree | 0.21.2 | MIT OR Apache-2.0 | GPIF XML, read-only DOM with byte ranges per node |
| zip | 9.5.0 | MIT | `.gp` container; repository zip-rs/zip2; needs Rust 1.88 |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | error types in libraries |
| anyhow | 1.0.104 | MIT OR Apache-2.0 | errors in binaries |
| clap | 4.6.7 | MIT OR Apache-2.0 | `gpstat` command line |

**verified**: `cargo search`, `cargo info` and `cargo deny list` against crates.io, 2026-11-09

- `zip`'s default features are aes-crypto, bzip2, deflate64, deflate (= zopfli + flate2 with
  zlib-rs), lzma, ppmd, time, zstd, xz. `default-features = false` with
  `deflate-flate2-zlib-rs` reads and writes DEFLATE with a pure-Rust backend. Even then it pulls
  in `getrandom` (and through it `js-sys`, `nix` and others). **verified**: `cargo info zip@9.5.0`,
  `cargo tree -i getrandom`, 2026-11-09
- `roxmltree`'s default features are `std` and `positions`; `positions` gives each node its
  byte range in the source, which the monster generator uses to copy elements verbatim.
  **verified**: `cargo info roxmltree`, 2026-11-09
- Considered and not used: `quick-xml` 0.42.0 (MIT; streaming reader and writer, faster but
  more code for a reader that looks up children by name); `flate2` 1.1.11 directly (would need
  our own ZIP directory parsing). **verified** (versions): `cargo search`, 2026-11-09
- A crates.io crate named `time` exists and is widely depended on; a workspace package with
  the same name would make `cargo tree -p time` and dependency specs ambiguous. **verified**:
  `cargo search` lists it; Tauri depends on it (`time` 0.3.55 via `cookie`): **verified**,
  `cargo tree -i time`, 2026-11-16

### Audio and plugin crates (spike S3, versions as resolved on 2026-11-10)

| Crate | Version | Licence | Use |
|---|---|---|---|
| cpal | 0.18.2 | Apache-2.0 | audio output; ALSA on Linux (via `alsa` 0.11, `alsa-sys` 0.4: MIT/Apache), WASAPI/ASIO on Windows |
| wasapi | 0.28.0 | MIT | WASAPI's exclusive mode on Windows (`audio`, #203); safe wrappers over `windows` |
| rtrb | 0.4.1 | MIT OR Apache-2.0 | wait-free single-producer queues between main and audio thread |
| rustysynth | 1.3.8 | MIT | SoundFont synthesizer (SF2 only); vendored in `crates/synth/vendor` with a patch that applies velocity- and key-driven modulators (#505, ADR 0010) |
| lewton | 0.10.2 | MIT OR Apache-2.0 | Ogg Vorbis decoding for SF3 (pulls `ogg` 0.8, BSD-3-Clause) |
| clack-host, clack-extensions | 0.2.0 | MIT OR Apache-2.0 | CLAP hosting (on `clap-sys` 0.5, MIT/Apache) |
| vst3 | 0.3.0 | MIT OR Apache-2.0 | VST3 bindings (on `com-scrape-types` 0.1.1) |
| libloading | 0.8.9 | ISC | loading VST3 modules (0.9 exists; 0.8 is what clack-host uses) |
| x11rb | 0.14.0 | MIT OR Apache-2.0 | X11 editor windows, pure-Rust connection |
| rustix | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | `poll()` for the Linux main loop |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 | Win32 editor windows |

**verified**: `cargo info`, `cargo deny list`, `cargo deny check` (passes), 2026-11-10

- cpal's feature list: `asio`, `jack`, `pipewire`, `pulseaudio`, `realtime`,
  `realtime-dbus`, `audioworklet`, `wasm-bindgen`, `custom`; no default features.
  **verified**: `cargo info cpal`, 2026-11-10
- `clack-extensions` 0.2 has one feature per CLAP extension plus `clack-host` and
  `clack-plugin`, which enable the host- and plugin-side traits. **verified**: its
  `Cargo.toml`, 2026-11-10
- rustysynth renders without allocating: 0 allocations on the audio thread in every S3 run,
  counted with our counting allocator. **verified**: own measurement, 2026-11-10
- Considered and not used: `oxisynth` 0.1.0 (LGPL-2.1, FluidSynth port with SF3 support),
  `ringbuf` 0.6 (rtrb is smaller and wait-free), `vst3-sys` (no longer on crates.io),
  `winit` (the clack example host uses it; we need only bare windows and our own poll loop),
  `assert_no_alloc` 1.1.2 (BSD-1-Clause, not in our allow-list; we wrote a counting
  allocator instead). **verified**: `cargo info`, 2026-11-10
- `<[T]>::as_chunks` (stable since Rust 1.88) is what clippy now suggests instead of
  `chunks_exact` with a constant size. **verified**: clippy 1.99, 2026-11-10

### Document store (spike S1, versions as resolved on 2026-11-10)

| Crate | Version | Licence | Use |
|---|---|---|---|
| loro | 1.18.0 | MIT | CRDT store of the document (`crates/document`); built with `default-features = false` (no counter container) |

**verified**: `cargo info loro`, `cargo deny check` (passes with the exceptions below),
2026-11-10. Everything else about Loro is in [loro-crdt](loro-crdt.md).

- Loro brings about 140 crates into the build of `crates/document` (`loro-internal`,
  `loro-common`, `loro-kv-store`, `loro-delta`, `loro-rle`, `generic-btree`, `im`, `postcard`,
  `serde_columnar`, `lz4_flex`, `rand`, `tracing`, …). All under licences on our allow-list;
  `im`, `bitmaps` and `sized-chunks` are MPL-2.0+. **verified**: `cargo tree -p document`,
  `cargo deny list`, 2026-11-10
- RustSec "unmaintained" advisories (no vulnerabilities) for four of them: `im`
  (RUSTSEC-2026-0248), `bitmaps` (RUSTSEC-2026-0247), `sized-chunks` (RUSTSEC-2026-0251),
  `atomic-polyfill` (RUSTSEC-2023-0089, via `heapless` 0.7 ← `postcard`). **verified**:
  `cargo deny check advisories`, 2026-11-10. Since Loro 1.18 (2026-11-19, below) only
  `atomic-polyfill` is left and ignored in `deny.toml`.
- Considered and not used: `automerge` (MIT; `cargo info` showed 0.7.0 as the newest that
  fits our Rust version setting, 0.12.0 as the latest), `yrs` 0.28.1 (MIT, the Rust port of
  Yjs). Neither was measured. **verified** (versions and licences only): `cargo info`,
  2026-11-10
- `unsigned::is_multiple_of` is what clippy 1.99 suggests instead of `x % n == 0`.
  **verified**: clippy 1.99, 2026-11-10

### Layout and the desktop app (spike S2, versions as resolved on 2026-11-11)

| Crate | Version | Licence | Use |
|---|---|---|---|
| tauri | 2.12.5 | MIT OR Apache-2.0 | desktop shell (`apps/desktop`), Rust ≥ 1.90; about 440 crates with its tree |
| tauri-build | 2.7.4 | MIT OR Apache-2.0 | build script of the desktop app |
| serde | 1.0.229 | MIT OR Apache-2.0 | the app's small JSON config for the UI (already in Tauri's tree) |
| fdsm | 0.8.0 | MIT | MSDF glyph atlas, build dependency of `crates/layout` |
| fdsm-ttf-parser | 0.2.0 | MIT | glyph outlines for fdsm, build dependency |
| ttf-parser | 0.25.1 | MIT OR Apache-2.0 | font metrics, build dependency |
| image | 0.25 (no default features) | MIT OR Apache-2.0 | pixel buffers for fdsm, build dependency |
| nalgebra | 0.34.2 | Apache-2.0 | transformations for fdsm, build dependency |

- New "unmaintained" advisories, all ignored in `deny.toml` with reasons: `ttf-parser`
  (RUSTSEC-2026-0192) and `paste` (RUSTSEC-2024-0436, via `simba`/`nalgebra`), both build
  dependencies only; `proc-macro-error` (RUSTSEC-2024-0370) through `glib-macros` 0.18, the
  GTK 3 bindings Tauri uses on Linux. Licences, bans and sources pass for the whole tree.
  **verified**: `cargo deny check`, 2026-11-11
- No new runtime dependency in `layout` or `engine`: both use only our crates and
  `thiserror`. **verified**: `Cargo.toml`, 2026-11-11

### The guitar sound (spike S4, versions as resolved on 2026-11-11)

| Crate | Version | Licence | Use |
|---|---|---|---|
| nam-rs | 0.4.0 | MIT | NAM amp model inference (`crates/amp`); depends on serde, serde_json, thiserror only |
| realfft | 3.5.1 | MIT | real FFTs for the cabinet convolution and the listening test's alignment |
| rustfft | 6.4.1 | MIT OR Apache-2.0 | under realfft (with primal-check, strength_reduce, transpose: MIT OR Apache-2.0) |

**verified**: crates.io API and the crates' `Cargo.toml`, 2026-11-11; `cargo deny check`
passes. Details on NAM implementations, including the ones not chosen:
[nam-inference](nam-inference.md). `crates/guitar` has no third-party dependencies.

### M1 additions (2026-11-16)

| Crate | Version | Licence | Use |
|---|---|---|---|
| audio_thread_priority | 0.38.0 | MPL-2.0 | real-time priority for the audio worker threads (`crates/audio`, M1); `default-features = false` (no D-Bus); [audio-devices-and-latency](audio-devices-and-latency.md) |
| serde_json | 1 | MIT OR Apache-2.0 | `tools/docgen` reads the app's message catalogs (already in the tree through Tauri) |

**verified**: `cargo info`, `cargo deny check` (passes), 2026-11-16


- `cargo-deny` 0.20.2 (installed locally): `[licenses] unused-allowed-license = "allow"`
  silences warnings for allowed licences no dependency uses; `[bans] allow-wildcard-paths =
  true` permits version-less path dependencies between unpublished workspace crates.
  **verified**: ran `cargo deny check` with this configuration, 2026-11-09
- `cargo-deny` 0.21.0 (released 2026-11-16) passes `main` unchanged, also in Claude Code cloud
  sessions, whose HTTPS proxy it gets through. 0.18.9 does not: it can't fetch the advisory
  database there, and it reports "unsound" advisories for transitive dependencies (heapless
  0.7/0.8, glib 0.18), which 0.19+ shows only for workspace crates (`[advisories] unsound`,
  default `workspace`, PR#826). `advisories.git-fetch-with-cli` is deprecated in 0.21 and has
  done nothing since PR#830; with it, 0.21 rejects the config. **verified**: own runs and the
  [changelog](https://github.com/EmbarkStudios/cargo-deny/blob/0.21.0/CHANGELOG.md),
  2026-11-19. `scripts/cloud-setup.sh` installs 0.21.0.
- `cargo-deny` 0.21.0 can fence a third-party crate to the workspace crates allowed to use it:
  `[bans] deny = [{ crate = "loro", wrappers = ["document"] }]`. Any other direct parent fails
  `cargo deny check bans` (`error[banned]`, plus `warning[unmatched-wrapper]` naming the
  parent); a listed wrapper that no longer uses it gives `warning[unused-wrapper]`. Today each
  of loro (`document`), cpal (`audio`), clack-host and vst3 (`plugins`), rustysynth (`synth`),
  nam-rs (`amp`) and tauri (`desktop`) has exactly one workspace user. **Third-party parents
  count too**: `clack-extensions` uses `clack-host`, and `tauri-plugin-dialog`, `-fs` and
  `-single-instance` use `tauri` (`-fs` only through `-dialog`), so each must be listed as a
  wrapper and gets its own fence; a wrapper missing from the graph gives
  `warning[unused-wrapper]` and fails too. In `deny.toml` since #374. **verified**: own runs
  with cargo-deny 0.21.0, 2026-12-03 and 2026-12-04 (`layout` given `loro` fails with
  `error[banned]`)
- Loro 1.18.0 is adopted (2026-11-19): it replaces `im` (and with it `bitmaps`,
  `sized-chunks`) by `imbl`; their three exceptions are gone from `deny.toml`, only
  `atomic-polyfill` (via `heapless` 0.7 / `postcard`) is left. **verified**: `cargo update -p
  loro`, `cargo tree -i`, `cargo deny check`, own test run, 2026-11-19
- `[profile.dev.package."*"] opt-level = 2` in the workspace `Cargo.toml` optimizes all
  dependencies (not our crates) in debug and test builds: one longer first build, then the
  document tests on the corpus take 6 s instead of 60 s. **verified**: own measurement,
  2026-11-10
- Installed rustup targets on the development VM: `x86_64-unknown-linux-gnu`,
  `x86_64-pc-windows-msvc`, and since 2026-11-10 `wasm32-unknown-unknown` (added to check
  that `crates/document` builds for the web). **verified**: `rustup target list --installed`
- Toolchain on the development VM: rustc and cargo 1.99.1 (stable), via rustup in
  `~/.cargo`; zsh doesn't source `~/.cargo/env` (only `~/.profile` does), so non-login shells
  need `source ~/.cargo/env`. **verified**: own check, 2026-11-09. The WSL2 machine (Ryzen 7
  3800X) has rustc 1.100.0 in `/usr/local/cargo`, target `x86_64-unknown-linux-gnu`
  only. **verified**: `rustc --version`, 2026-11-16

### M2 additions: the kit sampler (2026-11-19)

| Crate | Version | Licence | Use |
|---|---|---|---|
| claxon | 0.4.3 | Apache-2.0 | FLAC decoding in `crates/sampler` (pure Rust, 16 and 24 bit, stereo samples come out interleaved) |
| hound | 3.5.1 | Apache-2.0 | WAV reading in `crates/sampler` (16/24/32-bit integer, 32-bit float) and in `tools/kitbuild` |
| flacenc | 0.5.1 | Apache-2.0 | FLAC encoding: sampler test fixtures and `tools/kitbuild`; pure Rust, builds on stable (a stand-in for `portable_simd`), pulls in `crc`, `heapless`, `md-5`, `seq-macro`, `serde` |
| sha2 | 0.10.9 | MIT OR Apache-2.0 | `tools/kitbuild` checks the kit zip's SHA-256 (already in the tree through other crates) |

**verified**: `cargo metadata` licence fields and `cargo deny check` (licenses ok), 2026-11-19.
Dead end: none of the three FLAC/WAV crates was in the local registry cache; all came from
crates.io through the proxy without trouble.

### Audio export encoders (#157, checked 2026-12-03)

| Crate | Version | Licence | Use |
|---|---|---|---|
| hound | 3.5.1 | Apache-2.0 | WAV export (pure Rust; also the sampler's WAV reader, above) |
| flacenc | 0.5.1 | Apache-2.0 | FLAC export (pure Rust; last release 2025-12-18). Its `to_bytes` is test-only, so the stream is written through `BitRepr::write` |
| mp3lame-encoder | 0.3.0 | LGPL (see below) | MP3 export, on `mp3lame-sys` 0.2.0 ([repository](https://github.com/DoumanAsh/mp3lame-encoder)); last release 2026-11-03, about 300k recent downloads |
| vorbis_rs | 0.5.6 | BSD-3-Clause | Ogg Vorbis export with `default-features = false` ([repository](https://github.com/ComunidadAylas/vorbis-rs)); last release 2026-07-30, about 168k recent downloads |

**verified** unless marked: crates.io API and the crates' sources, 2026-12-03; resolved
versions in `Cargo.lock` (`aotuv_lancer_vorbis_sys` 0.1.6, `ogg_next_sys` 0.1.5), 2026-12-04.

- `mp3lame-sys` bundles the LAME 4.0 C sources and compiles them with `cc`. Its README calls
  LAME 4.0 the "latest as of 2026/07" (**reported**). The bundled LAME sources are
  LGPL-2.0-or-later, but the crates.io licence field of both crates says "LGPL-3.0", which
  cargo-deny rejects as not an SPDX expression; `deny.toml` clarifies both crates (check the
  field again on every update).
- `vorbis_rs` uses the aoTuV-tuned libvorbis (`aotuv_lancer_vorbis_sys`) and `ogg_next_sys`,
  both compiled with `cc`.
- So MP3 and Ogg need a C compiler at build time; a WebAssembly-only build without one would
  get WAV and FLAC only.
- Guitar Pro's "OGG" export is Vorbis, so Opus (`opus` 0.4.0) isn't needed.
- Dead ends (2026-12-03): `shine-rs` 0.1.6 (LGPL-2.0, a port of the shine encoder, lower
  quality than LAME); `rusty_mp3` 1.2.2 and `rusty_vorbis` 0.1.5 (Apache-2.0, both created
  2026-07-29); `vorbis-enc` 0.1.1 (BSD-3, created 2026-11-21); `oxivorbis` 0.1.0 (2026-11-28)
  and `chelys-mp3` 0.0.2 (2026-11-29), too new to trust; `audio2mp3-core` 0.2.0 (constant bit
  rate only); `vorbis-encoder` 0.1.4 (2016) and `lame` 0.1.3 (2017), unmaintained. None is a
  mature pure-Rust MP3 or Vorbis encoder.

### The UI's API types (#376, checked 2026-12-05)

- `ts-rs` 12.0.1 (MIT) derives TypeScript declarations for the engine's API types; with
  features `serde-compat`, `serde-json-impl`, `no-serde-warnings` (no defaults) it adds about
  20 crates, all within our licence policy, and is fenced to `engine` in `deny.toml`. Why
  ts-rs and not specta or our own generator: [rust-typescript-types](rust-typescript-types.md).
  **verified**: `cargo deny check`, 2026-12-05

### Measurements

- `roxmltree::Document::parse` on the 1.3 MB benchmark score: ≈ 9 ms (≈ 145 MB/s); on the
  4.2 MB monster score: ≈ 29 ms. Release build, KVM VM with 4 vCPUs of a Ryzen 7 3800X.
  **verified**: own measurement, `gpstat stats --repeat 50`, 2026-11-09

## Open questions

- How much faster would a `quick-xml` streaming reader be on the same file? Only worth
  measuring if the import becomes a bottleneck (ADR 0001).

## Changelog

- 2026-12-31: linked [save-dialogs](save-dialogs.md) (`rfd`); the note itself was not changed.
- 2026-11-09: created during spike S0 (crate choices for the Guitar Pro importer)
- 2026-11-10: audio and plugin crates of spike S3
- 2026-11-10: Loro for spike S1, its dependency footprint and advisories; dev-profile
  optimization of dependencies; wasm target
- 2026-11-11: Tauri, fdsm and the build-time atlas crates of spike S2; three new advisory
  exceptions
- 2026-11-11: nam-rs and realfft for spike S4
- 2026-11-16: audio_thread_priority (M1 worker priority), serde_json in docgen; confirmed
  Tauri depends on `time`; WSL2 machine's toolchain
- 2026-11-19: cargo-deny 0.21.0 (cloud sessions, unsound defaults, deprecated
  git-fetch-with-cli); Loro 1.18 drops `im`
- 2026-11-19: M2 kit sampler: claxon, hound, flacenc (and sha2 for kitbuild)
- 2026-12-03: cargo-deny `wrappers` to fence a crate to its one workspace user (architecture
  check); changelog put in date order
- 2026-12-24: linked [printing-and-pdf](printing-and-pdf.md) (`pdf-writer`, `subsetter`); the note itself was not changed.
- 2026-12-24: `wasapi` for exclusive mode (#203)
- 2026-12-05: ts-rs for the UI's generated API types (#376)
- 2026-12-04: audio export encoders of #157 (hound, flacenc, mp3lame-encoder, vorbis_rs) and
  the encoders not chosen; reviewed the whole note, nothing outdated found
- 2026-12-04: cargo-deny fences count third-party parents (clack-extensions, the Tauri
  plugins), now in `deny.toml` (#374); corrected the S1 advisory bullet (only atomic-polyfill
  is still ignored)

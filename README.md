<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Taktloft

A tab-first notation editor for bands: fast to open, no input lag, real plugins, songs shared
with the band. Nothing usable yet: the project is in Phase 0 (technical spikes).

- Plan, decisions and open questions: [`docs/PLAN.md`](docs/PLAN.md)
- Architecture decision records: [`docs/adr/`](docs/adr/README.md)
- Research notes: [`knowledge/`](knowledge/README.md)

## Building

Needs a current stable Rust toolchain. On Linux also the ALSA development package
(`libasound2-dev` on Debian, Ubuntu and Kali; `alsa-lib-devel` on Fedora).

```sh
cargo build --release
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check          # licence policy and security advisories (deny.toml)
```

## Layout

| Path | What |
|---|---|
| `crates/timing` | Exact musical time: rationals, time signatures |
| `crates/model` | Domain types of a score (plan §9): IDs, tracks to notes, meter regions (polymeter) |
| `crates/document` | The score as a collaborative document: CRDT store (Loro), editing operations, undo, sync, read model |
| `crates/io-gp` | Guitar Pro 7/8 import |
| `crates/audio` | Audio engine: device output (cpal), processing graph, transport, load statistics |
| `crates/synth` | Built-in sound sources: SoundFont (SF2/SF3) player |
| `crates/plugins` | CLAP and VST3 hosting and plugin editor windows |
| `tools/gpstat` | Statistics, import timing and the monster benchmark generator ([README](tools/gpstat/README.md)) |
| `tools/audiocheck` | Audio devices, SoundFont playback, plugin loading and DSP load ([README](tools/audiocheck/README.md)) |
| `tools/docbench` | Times the document store on real songs: import, save, open, edit, undo, paste, sync ([README](tools/docbench/README.md)) |
| `bench/corpus` | Private test songs: git-ignored, never commit them |

## Licence

GPL-3.0-or-later (plan §4.2); full text in [`LICENSES/`](LICENSES/GPL-3.0-or-later.txt).
The repository is private for now.

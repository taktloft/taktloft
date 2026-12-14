<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Architecture decision records

One record per significant technical decision, mostly one per spike (plan §17). A record
states the context, the decision and why, the measured results and the open points. Records
are not rewritten when a decision changes; a new record replaces the old one and says so.

| ADR | Decision | Status |
|---|---|---|
| [0001](0001-gp-import.md) | Guitar Pro 7/8 import (spike S0): roxmltree DOM, two-pass expansion of shared beats and notes, exact rationals; 14.5 ms for the benchmark file | accepted, 2026-11-09 |
| [0002](0002-audio-and-plugins.md) | Audio output and plugin hosting (spike S3): cpal (ASIO for 128 frames on Windows), rustysynth + own SF3 decoding, clack-host for CLAP, pure-Rust VST3 host on the `vst3` bindings, own editor windows | accepted for the stack, 2026-11-10; set A passed on Linux, Windows session and set B open |
| [0003](0003-document-store.md) | The document store (spike S1): Loro with one value per beat in named root containers, our own `(origin, counter)` IDs, the plain `Score` as read model, our own undo by inverse operations (Loro's is too slow), meter regions; 46 ms to import and 17 ms to open the benchmark song, 10 µs per edit | accepted, 2026-11-10; Windows measurements open |
| [0004](0004-layout-and-rendering.md) | Layout and rendering (spike S2): horizontal view in columns per master bar, time-aligned spacing, GPU-ready binary display lists sorted by staff, raw-byte IPC, WebGL2 with a build-time MSDF atlas (Bravura, Noto Sans), shortcuts on `key`; keystroke to frame drawn 5–6 ms p99 on WebKitGTK | accepted, 2026-11-11; Windows session open |
| [0005](0005-guitar-sound.md) | The built-in guitar sound (spike S4): a waveguide string model per string with pickup comb and resonance, guitar events instead of MIDI, a score compiler for techniques, own partitioned convolution; NAM's C++ core vendored and built with `cc` for the desktop (3–5× faster than `nam-rs`, same output), `nam-rs` for the web; in tune to 0.02 cents, 0.14 % of a 128-frame block per part | built, 2026-11-11; go/no-go (blind listening test) open |
| [0006](0006-virtual-instruments.md) | Virtual instruments (M2): our own SFZ-subset sampler for drum kits (16-bit in memory, cubic interpolation, 128 voices, no allocation), the default kit built from MuldjordKit3 (CC-BY-4.0), Guitar Pro articulation numbers as kit keys, instrument plugins as a track's sound; Surge XT not bundled | steps 1 and 2 built, 2026-11-19 |
| [0007](0007-native-file-format.md) | The native file format (M2): a ZIP with manifest, Loro snapshot and content-addressed blobs; the mixer, inserts and sound choices in the document; a minimum-level rule for format evolution; autosave journal written by a worker thread from a shadow store; session restore; extension `.tlft` | built, 2026-11-20 |
| [0008](0008-automation-lanes.md) | Automation lanes (M3-7): volume and pan lanes (master volume, track volume, track pan) with four curve shapes, one stored value per lane anchored to bar IDs, the tempo stays in the tempo map (step and linear only), lanes compiled to straight-line knots in seconds, evaluated per block into the gain ramps, imported from GPIF automations and GP5 mix tables; format level 3 | part A built, 2026-11-21 |
| [0009](0009-architecture-rules.md) | Architecture rules enforced by the build (M04): crate layers (host → composition → cores → score services / sound sources → infrastructure / foundation) with allowed dependencies and named exceptions (`guitar` → `playback`), `engine` limited to score and foundation for WASM, `workspace` uses `document` and `io-native` only through `engine`, third-party crates fenced to one user with cargo-deny; checked in `./build.sh check`, no separate model | accepted, 2026-12-04 |
| [0010](0010-soundfont-modulators.md) | SoundFont modulators (#505): RustySynth 1.3.8 vendored with a patch that applies the modulators driven by velocity and key number at note-on (it discards them); fixes the grand piano, which played 28 dB too quiet and damp because MuseScore General builds it on them | built, 2026-12-11; not judged by ear |
| [0011](0011-in-app-updates.md) | In-app updates (#252): Tauri's updater plugin from Rust with our own UI; a release is official or a pre-release by its tag (`v1.2.3` / `v1.2.3-rc.1`) and an update once it has the signed manifest `latest.json`; a separate update key (not code signing) signs the installers in its own workflow job; one click downloads, asks about unsaved changes, installs and restarts; pre-release channel as a setting | built, 2026-12-14; the real install is not tried yet |

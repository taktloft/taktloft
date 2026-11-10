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

<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0010: SoundFont modulators through a patched RustySynth (#505)

- **Status:** built, 2026-12-11.
- **Code:** `crates/synth/vendor/rustysynth` ([what the patch changes](../../crates/synth/vendor/rustysynth/TAKTLOFT.md)),
  `crates/synth/src/modulator_tests.rs`
- **Vault:** [soundfont-sf3](../../knowledge/soundfont-sf3.md)
- **Issue:** [#505](https://github.com/strassan/taktloft/issues/505)
- **Builds on:** [ADR 0002](0002-audio-and-plugins.md) (rustysynth plays the SoundFont)

## Context

The owner found the SoundFont's grand piano hardly audible and damp (2026-12-11). Measured:
a C major chord at mf through the piano peaked at -47 dBFS, every other program at -17 to
-23 dBFS, and the piano's level over the velocity was not even monotonic (velocity 70 at -35,
velocity 80 at -51). MuseScore General builds its pianos on SoundFont modulators: the
instrument puts the low-pass filter at 300 Hz, the louder velocity layers close it to about
77 Hz (`modEnvToFilterFc` -2350 cents at preset level), and modulators (note-on velocity to
`modEnvToFilterFc`, +6500 to +12000 cents; key number and velocity to the release times; a
softer velocity curve for the attenuation) open it again. RustySynth 1.3.8 (the newest) reads
the `pmod` and `imod` chunks and discards them.

## Decision

Vendor RustySynth 1.3.8 into `crates/synth/vendor/rustysynth` and apply the modulators whose
sources are the note-on velocity and the key number when a note starts: the sum per
generator is added to the generators the voice reads (`RegionPair`). Controller-driven
modulators stay with the synthesizer's own defaults. The workspace depends on the vendored
copy (`path`), excludes it from the workspace (our lints don't apply to it), and the size
check exempts it. The patch is small and marked; `TAKTLOFT.md` lists it and says how to
update or drop it.

**Alternatives.** (1) Bake the modulators into the SF2 that the SF3 conversion writes: the
velocity dependence would need one zone per velocity step, and the key dependence one per
key range. (2) A gain per preset: it would fix the level but not the closed filter and the
short release. (3) Another synthesizer crate: none reads SF3 or applies modulators in a form
we could check against the same font; FluidSynth is C and LGPL. (4) Wait for upstream: the
fix is the owner's request now; an upstream pull request can follow and would let us delete
the copy.

## Consequences

- The pianos (programs 0, 1 and 3) go from -40…-47 dBFS to -17 dBFS for the test chord, the
  median of all 128 programs; no program is louder than -10 dBFS or quieter than -25 dBFS.
  The others change by 3.5 dB at most (lead 87: -3.5 dB). Modulators are now applied to
  every preset that has them, so Taktloft's SoundFont sound follows the font's own design
  more closely than before.
- Not applied: modulators driven by controllers, linked modulators, and the SF2 default
  "velocity to filter cutoff" (-2400 cents) that FluidSynth applies and RustySynth doesn't.
  MuseScore General's pianos override it; whether the other instruments would sound better
  with it is not judged.
- One more crate we maintain a copy of (MIT, `LICENSE.txt` kept).
- Not judged by ear yet; the numbers say the level and brightness are right.

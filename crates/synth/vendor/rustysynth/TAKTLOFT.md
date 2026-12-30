<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# RustySynth 1.3.8 with SoundFont modulators (#505, ADR 0010)

A copy of [RustySynth](https://github.com/sinshu/rustysynth) 1.3.8 (MIT, `LICENSE.txt`,
Nobuaki Tanaka) from crates.io, **with two patches**. The first: SoundFont 2 modulators whose sources are
the note-on velocity and the key number are applied when a note starts. Upstream reads the
modulator chunks (`pmod`, `imod`) but throws them away.

Why: MuseScore General builds its pianos on them. The instrument sets the filter at 300 Hz,
some preset zones close it further, and modulators (velocity to modulation-envelope filter
depth, key and velocity to release time) open it again. Without them the grand piano plays
28 dB too quiet and damp. Measurements in `knowledge/soundfont-sf3.md`.

The second (#695): the synthesizer can render each drum (*lane*) apart, so that the mixer's
drum bus has a strip per drum with a SoundFont kit as it does with the sampled kit. Without
`split_lanes` nothing changes.

## What the patch changes

Every changed place is marked `Taktloft patch`.

| File | Change |
|---|---|
| `src/modulator.rs` (new) | The record, the reader of the chunk, the source curves of SF2.04 §8.2 and the sum per generator for a note (`offsets`); unit tests |
| `src/zone.rs`, `src/soundfont_parameters.rs` | Read `pmod` and `imod` and give each zone its modulators (only those that can be evaluated at note-on: `Modulator::is_static`) |
| `src/preset_region.rs`, `src/instrument_region.rs` | A region keeps the modulators of its global zone plus its own; an identical local one replaces the global one |
| `src/region_pair.rs` | Evaluates both lists for the note's key and velocity; every generator getter adds the result. The attenuation's share is kept apart (`get_attenuation_modulation`) |
| `src/voice.rs` | The attenuation modulators' output is added in decibels without the 40 % scaling that generators get; the filter resonance is held at 0 dB or more, below which the filter is unstable (#734) |
| `src/synthesizer.rs`, `src/lib.rs` | Pass key and velocity to `RegionPair::new`; `mod modulator` |
| `src/synthesizer.rs`, `src/voice.rs` | Lanes: `split_lanes`, `note_on_lane`, `note_off_lane`, `sounding_lanes`, `set_lane_send`, `render_lanes`; a voice knows its lane |

Left out on purpose: modulators driven by controllers (mod wheel, pitch wheel, pressure, CCs)
— the synthesizer has its own for the default ones — linked modulators, and the SF2 default
modulator "velocity to filter cutoff" (-2400 cents), which upstream doesn't apply either.
The default velocity-to-attenuation modulator stays built in; an `imod` with its source
replaces it, which the patch accounts for.

Behaviour tests are in `crates/synth/src/modulator_tests.rs` (a SoundFont built in the test,
and the bundled one where it is present).

## Updating or dropping it

Upstream's tree is otherwise unchanged. To move to a newer RustySynth, copy its `src/` over
this one, re-apply the rows above (`git diff` of this folder against the upstream version
shows exactly them) and run `cargo test -p synth`. If upstream ever applies modulators,
delete this folder, point `rustysynth` in the workspace `Cargo.toml` back at the registry and
remove `crates/synth/vendor/` from the workspace `exclude` and from `size-limits.toml`.

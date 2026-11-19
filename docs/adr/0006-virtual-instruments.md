<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0006: Virtual instruments (M2)

- **Status:** steps 1 and 2 built, 2026-11-19 (the sampler and the kit build); drums on the
  kit, instrument plugins as a track's sound and the inspector come in later steps and update
  this record.
- **Code:** `crates/sampler`, `tools/kitbuild` ([README](../../tools/kitbuild/README.md))
- **Vault:** [virtual-instruments](../../knowledge/virtual-instruments.md),
  [sound-content-licences](../../knowledge/sound-content-licences.md),
  [rust-crates](../../knowledge/rust-crates.md)

## Context

The owner's requirement (2026-11-19): drums and synths are played by virtual instruments.
What may ship goes into the installer; for the rest, users install it, with a how-to in the
handbook. Today drums play on the SoundFont's General MIDI kit, and a plugin can only be an
insert.

There is no maintained open drum player we could bundle: sfizz, the usual SFZ engine, was
archived on 2026-06-21; DrumGizmo has no VST3 or CLAP build; Drumlabooh has one maintainer
(vault note). Drum kits under CC-BY exist (DrumGizmo's MuldjordKit).

## Decisions

1. **Our own SFZ-subset player**, `crates/sampler`: the opcodes listed in the crate docs, all
   samples decoded to 16-bit at load and kept in memory, cubic Hermite interpolation, 128
   fixed voices per instrument, no allocation on the audio thread. A kit is shared between
   instruments as `Arc<Kit>`.
2. **The default kit is built from MuldjordKit3** by `tools/kitbuild` (step 2): a stereo
   mix of its 16 microphone channels, selected hits, trimmed and encoded as FLAC, written as
   one SFZ kit in a stored zip.
3. **Kit keys are Guitar Pro 7's articulation numbers**, a superset of General MIDI (rimshot
   91, half-open hi-hat 92, ride edge 93, chokes 94–98 and 29, …), so the kit can tell a
   choke from a hit (step 3).
4. **Instrument plugins can be a track's sound**, sharing the plugin host thread (step 4).
5. **Surge XT is not bundled**: its content licence and the use of its name are unverified.

## The SFZ subset

Headers `<control>`, `<global>`, `<master>`, `<group>`, `<region>`; opcodes `default_path`,
`sample` (and `*silence`), `key`, `lokey`, `hikey`, `lovel`, `hivel`, `lorand`, `hirand`,
`seq_length`, `seq_position`, `group`, `off_by`, `off_mode`, `polyphony`, `note_polyphony`,
`amp_veltrack`, `volume`, `pan`, `tune`, `transpose`, `pitch_keycenter`, `pitch_keytrack`,
`ampeg_attack`, `ampeg_hold`, `ampeg_decay`, `ampeg_sustain`, `ampeg_release`, `offset`, `end`,
`loop_mode` (`no_loop`, `one_shot`) and `trigger=attack`. Other headers and opcodes are
skipped with one warning each; regions with `trigger=release`/`first`/`legato` are dropped.
Behaviours that differ from or go beyond the plain SFZ text:

- **Round robins count per velocity layer**, not per key: regions with the same key range,
  velocity range, random range and `seq_length` share one counter that steps once per note
  reaching the layer. A counter per key skips positions when a key alternates between layers
  (a drummer's accents), so a snare with 4 round robins would repeat after 2.
- **Random numbers** (`lorand`/`hirand`) come from a fixed-seed xorshift: renders are
  reproducible.
- **Gain:** `amp_veltrack` gives `1 − t + t·(v/127)²` (t = veltrack/100). Pan is constant
  power, scaled to 1.0 in the middle; for stereo samples it acts as a balance.
- **Choke:** starting a voice in group G switches off every voice whose `off_by` is G, by
  `off_mode`: `fast` is a 6 ms linear fade, `normal` the region's `ampeg_release`. `*silence`
  regions start no voice but still choke.
- **Envelopes** are linear for the attack and exponential (−90 dB over the stated time) for
  decay and release. A release time of 0 is a 6 ms fade, never a click.
- **Voice limits:** `polyphony` (per group) and `note_polyphony` (per key and group) fade the
  oldest voice that isn't already fading. When all 128 voices are busy, the oldest fading
  voice, else the oldest voice, is replaced at once (a rare click).
- **`AllNotesOff`** fades every voice over 30 ms. Known limitation: a re-cue after an edit
  while playing therefore cuts ringing cymbals.
- **Loops** are not supported (warned, played as `no_loop`); no filters, LFOs, CC, crossfades.

## Results

Filled in by step 2 (below) and the later steps.

## Later

Multi-mic outputs (a mixer channel per piece, as in EZdrummer); pitch bend, CC and note
expressions for plugins; velocity crossfades (`xfin_*`); user SFZ kits per track; more kits
downloaded on demand.

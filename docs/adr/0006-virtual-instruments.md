<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0006: Virtual instruments (M2)

- **Status:** steps 1 to 5 built, 2026-11-19 and 2026-11-20 (the sampler, the kit build and
  shipping the kit, drums on the kit, instrument plugins as a track's sound, the inspector's
  Sound section). Not yet judged by ear.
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
   *Superseded 2026-11-29 (#339, #383):* Surge XT is not bundled but **downloaded for the user**
   from the Surge team's own release into Taktloft's private plugin folder, so we don't
   redistribute it; its code is GPL-3.0 and its factory content comes from the same repository.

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

Measured 2026-11-19 (Linux, 4 cores shared with other work, release build, 48 kHz, blocks of
128 frames); figures and method in [virtual-instruments](../../knowledge/virtual-instruments.md).

**Sampler (step 1).** 22 unit tests and a counting-allocator test (2,000 blocks of dense
random note-ons, chokes, note-offs, stealing and `AllNotesOff`: no allocation). Pitch to
0.1 %, layers, round robins per layer, random ranges, chokes within 6 ms, polyphony,
envelopes, FLAC and WAV decoding, loading from a folder, an .sfz and a zip. Cost: 9.8-12.4 ns
per voice-frame at 40-140 voices (budget 15; fixed-point positions made it 10 instead of 15);
64 voices take about 3.8 % of a 128-frame block.

**The kit (step 2).** `tools/kitbuild` builds the Taktloft Rock Kit from the pinned
MuldjordKit3 zip: 303 regions, 182 samples (16 instruments), 390.9 s of audio, a **15.6 MB**
zip (limit 60 MB; the plan's estimate was 53 MB), **69.0 MB** decoded, loaded in 0.43-0.59 s on
4 cores (limit 1.0 s), built in ~10 s, byte-identical on every build and thread count
(SHA-256 `668b5cfc…134ef`, pinned in `fetch-sounds.sh`). The dense test pattern (200 bpm 16th
double kick and ride, crash every bar, fills; 29 voices at most) costs 1.1 % median and
2.3-2.6 % p99 of a block (budgets 3 % and 10 %), peaks at -1.7 dBFS. The mix: gains, pans and
the inverted snare bottom microphone in `tools/kitbuild/src/recipe.rs`; the kit is levelled so
its loudest hit peaks at -3 dBFS (the plan said -1: the +2 dB stand-ins need headroom).

Deviations from the plan: the SnareRest hits are not used (measured: snare-like, not a side
stick; the side-stick keys use the softest snare layers at -6 dB instead, the plan's own
fallback); round robins count per velocity layer; the kit holds less audio than estimated, so
cymbal tails could be longer; the app loads the kit (`Session::load_kit`, `--kit`,
`--check-sounds`) and drums play it from step 3. Not yet done by ear: the mix values, the
stand-ins (rim shot, side stick, pedal and half-open hi-hat, ride edge, splash).

**Drums on the kit (step 3).** `playback::drums::drum_key` turns a drum piece into a kit key
(Guitar Pro 7's articulation number) from its General MIDI note and the technique in its name
("Hi-Hat (half)" is 92); `PlayedNote::articulation` carries it, `key` stays the General MIDI
note. A drum track plays the kit when it is loaded and has the sounds of at least 90 % of the
track's notes, else the SoundFont, which also gets the plain notes without chokes
(`playback::drums::is_choke`). `model::drums::gm_kit` named key 51 "Ride (edge)"; it is "Ride
(middle)" (the edge is 93). `KIT_GAIN` is 0.33: the demo's drums measure -38.2 LUFS on the kit
and on the SoundFont's drums. The kit track costs 0.9-1.1 % median and 1.5-1.8 % p99 of a block.
Known limitation: the key comes from the name, which Guitar Pro localizes; the document model
should carry the articulation number itself (`DrumPiece::articulation`) once the native format
stores it.

**Instrument plugins (step 4).** A track's sound is a `SoundChoice` (automatic, SoundFont,
guitar, clean guitar, kit, plugin by catalog key), saved with the song as `sound` lines
(`player::saved`), resolved per plan by `player::sounds::resolve`. An instrument plugin lives on
the plugin host thread beside the inserts (same id space; editor and state requests unchanged),
is parked in `Inserts` between graphs and taken out of a stopping graph by
`Graph::take_instruments`. Notes go to the plugin on channel 1 (pitched) or channel 10 with
General MIDI keys and no chokes (drums). Surge XT 1.3.4 plays a demo track as CLAP and as VST3
through the player with 0 allocations on the audio thread (vault note). Switching sound while
the music plays restarts it at the current bar. API: `Session::sounds_json`, `set_track_sound`,
`set_sound_editor`; `sounds`, `set_sound`, `sound_editor` in the desktop app and
`/api/sounds*` in the devserver.

**No "automatic" in the UI (#482, 2026-12-10).** A track without a stored choice plays its
default (`player::sounds::default_choice`): Taktloft DI for guitars and basses, the kit for drums
(the SoundFont where the loaded kit covers less than `KIT_COVERAGE`), else the SoundFont. The
default is judged whenever the sounds are asked for, not stored, so old songs and imports play
as before and opening a song doesn't change it; `sounds_json` reports it as the `choice`. The
saved format still reads `auto` as "no choice"; the API no longer takes it.

**The DI is for guitars and basses by instrument, not by staff (#512, 2026-12-11).** Guitar Pro
gives pianos, strings, synths and voices a string tuning, so "has strings" (the importer's
`Fretted`) doesn't make a guitar. `player::sounds::guitar_setup` allows the DI only for General
MIDI programs 24–39, as the instrument catalogue (#483) does; the other tracks neither offer
nor play it, and a stored `guitar` on them plays and shows their default. Acoustic guitars and
the acoustic bass (programs 24, 25, 32) can play the DI but default to the SoundFont (owner,
#512), which also makes Guitar Pro's default steel-string tracks play the SoundFont, as in
Guitar Pro.

**The inspector (step 5).** `ui/src/widgets/sound.tsx` replaces the placeholder "Sound"
section; handbook how-tos "Choose a sound for a track" and "Install free instruments".

## Later

Multi-mic outputs (a mixer channel per piece, as in EZdrummer); pitch bend, CC and note
expressions for plugins; velocity crossfades (`xfin_*`); user SFZ kits per track; more kits
downloaded on demand.

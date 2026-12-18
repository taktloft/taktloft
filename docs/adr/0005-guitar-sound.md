<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0005: The built-in guitar sound (spike S4)

- **Status:** done by the owner's decision, 2026-11-16 ([Decision](#decision-2026-11-16)): the
  physical model is the default guitar and bass sound; its remaining tuning is #213. Five blind
  tests ran between 2026-11-13 and 11-16 ([Blind tests](#blind-tests)). NAM's C++ core is in
  `crates/amp` for the desktop app, `nam-rs` stays for the web (decision 4, owner's OK
  2026-11-11). The built-in DSP amp is described under [Built-in amp](#built-in-amp-2026-11-16).
  Condensed 2026-12-05 (#405): per-excerpt rating tables are in git history.
- **Spike:** S4 (plan §17)
- **Code:** `crates/guitar`, `crates/amp`, `tools/tonecheck`
  ([README](../../tools/tonecheck/README.md))

## Context

Plan §12.3 makes a built-in guitar and bass engine the "core sound bet": a physical model of
the strings, because a tab already holds what such a model needs (string, fret, bends, slides,
legato, mutes), followed by a NAM amp model and a cabinet impulse response (§12.6). Guitar
sound is the top complaint about Guitar Pro
([`guitar-pro-user-complaints`](../../knowledge/guitar-pro-user-complaints.md)). S4's exit
criterion was a go/no-go on the model from a blind A/B against Guitar Pro 8 (GP8) and a sampled
DI; on the way it compared `nam-rs` (pure Rust) with NAM's C++ core. Claude can't listen; the
spike shows without ears that the model plays everything a tab asks for, in tune, at a cost
that fits many tracks.

Facts: [`nam-inference`](../../knowledge/nam-inference.md),
[`guitar-physical-model`](../../knowledge/guitar-physical-model.md),
[`string-synthesis-research`](../../knowledge/string-synthesis-research.md),
[`gp-rse-sound`](../../knowledge/gp-rse-sound.md),
[`rust-crates`](../../knowledge/rust-crates.md).

## Decisions

1. **The string model** (`crates/guitar/src/string.rs`): one single-delay-loop waveguide per
   string (extended Karplus–Strong). Lagrange interpolation (fifth order since #344's follow-up;
   third before) lets the length glide (bends, slides, vibrato) without clicks; the loss filter
   is solved from two decay times (fundamental, treble; a one-pole lowpass, for guitars a
   shelf since #344, knowledge/guitar-snarl.md); an allpass cascade gives inharmonicity
   (two first-order allpasses until #344), designed per fret at load time;
   the loop delay subtracts the filters' phase delay, so notes are in tune to 0.02 cents. A pluck injects a pulse as wide as the pick's distance from the
   bridge (the comb spectrum of a plucked string), smoothed by pick hardness, plus a little
   pick noise; a new pluck first damps the old vibration. The output is what a magnetic pickup
   sees: the loop signal minus a copy delayed by the pickup's distance from the bridge (two
   coils for a humbucker), a resonant lowpass for pickup against cable, a DC blocker. A string
   is monophonic; a silent string costs nothing.
2. **Our own instruments get guitar events, not MIDI** (`guitar::Action`): pluck (pitch,
   velocity, pick/finger/tap, open/palm/dead, harmonic, direction), legato (hammer-on,
   pull-off, slide arrival), glide (bends, slides), vibrato, release. This is §12.2's
   performance event for the built-in engine; MIDI stays the translation for third-party
   instruments.
3. **A score compiler for fretted tracks** (`guitar::score`; now part of the playback
   compiler): ties, legato, slides, bend curves, vibrato, palm mute, dead and ghost notes,
   accents, harmonics, tapping, let ring, grace notes. Chords are strummed
   ([Humanizing](#humanizing-and-strumming-2026-11-15)).
4. **NAM: the C++ core for the desktop app, `nam-rs` for the web.** All three implementations
   compared compute the same thing (against the C++ core, `nam-rs` and `NeuralAmpModeler-rs`
   differ by ~1e-10 ESR). They differ in cost and risk:
   - **NAM core** (C++, MIT, with Eigen, MPL-2.0; 10.5k lines) is the reference, the NAM plugin
     ships on it, and with the fast tanh the plugin always uses it costs a third (SSE2) to a
     fifth (AVX2) of `nam-rs`. Cost: a C++ build (`cc` crate, MSVC on Windows), Eigen's 22 MB
     of headers, an FFI boundary. The rule set before measuring ("embed it if at least twice
     as fast") is met.
   - **`nam-rs`** 0.4 (MIT, 7k lines of safe Rust) stays: it compiles to WebAssembly and needs
     no C++ toolchain. It uses the exact tanh, so it differs from the plugin by −43 dB on the
     standard WaveNet (audibility untested).
   - **`NeuralAmpModeler-rs`** 2.0 (Apache-2.0) is the fastest (2.8 %) but out: it doesn't
     compile for Windows (POSIX `mmap`), requires AVX2 with no fallback, and is 165k lines
     with 2,729 `unsafe` from one author (first release July 2026).

   **Build:** NAM core v0.6.0, Eigen 3.5 (plus FFT module) and nlohmann/json are vendored
   unchanged in `crates/amp/vendor/` (9.7 MB; origins and update steps in its README).
   `build.rs` compiles them with a small bridge (`cpp/nam_bridge.cpp`, `extern "C"`
   load/process/free on JSON text) through `cc`, always at `-O3` (unoptimized Eigen is unusable
   even in tests), and links the archive whole (NAM core registers architectures from static
   initializers). The bridge catches every C++ exception and enables the fast tanh. `unsafe`
   is confined to `crates/amp/src/nam_core.rs` (plan §8). Without the `nam-core` feature
   (default on), `nam-rs` runs the model, as in the WebAssembly build.
5. **Cabinet: our own convolution** (`amp::Convolver`): uniformly partitioned overlap-save on
   `realfft`, 128-sample partitions, so 128 samples (2.7 ms) of latency, reported for delay
   compensation. Real impulse responses are our own captures (§12.6) or the user's.
6. **Levels:** our DI treats 0 dBFS as +12 dBu (a hard strum peaks near −10 dBFS, single notes
   near −18). A model that records its capture level (`input_level_dbu`) is fed at that level
   and its output normalized to −18 dB with its recorded loudness, as the NAM plugin does.
7. **The listening test** (`tonecheck abtest` + `abtest.html`): excerpts of the owner's songs
   from several sources (Taktloft; GP8 with its own amp; GP8's sampled DI through *our* amp and
   cabinet), also as DI only. Aligned, cut, mono, matched to −20 LUFS, played blind in random
   order; listeners rate realism 0–100 and pick the most real one.

## Go/no-go rule

Decided before anyone listens, on mean ratings over listeners and excerpts:

- **Go:** Taktloft's amped versions at least GP8's minus 5 points, and its DI at least GP8's DI
  minus 10.
- **Iterate:** amped between −5 and −15: up to a week of tuning by ear with the owner, then one
  more test, which must reach "go".
- **No-go:** below −15, or when the retest fails. Then the default guitar becomes a sampled DI
  on our SFZ player (§12.3) through the same NAM chain; the model may still serve for bass and
  the web.

The thresholds are a judgement: few listeners can't resolve small differences.

## Results

Measured 2026-11-11 on the machine of ADR 0001 (KVM VM, 4 vCPUs of a Ryzen 7 3800X, rustc
1.99.1), release build, one thread, 128-frame blocks at 48 kHz. Load = processing time ÷
duration of the audio. Commands: `tonecheck tuning`, `tonecheck bench --amp …`, `tonecheck etude`.

| Check | Result |
|---|---|
| Tuning, 6- and 8-string guitar, 5-string bass, frets 0–24 | largest error **0.02 cents** |
| Engine, étude (seven phrases) | median **0.14 %**, p99 0.9 %, max 3.7 % of a block |
| Engine, 8 strings sounding all the time | median **1.0 %** (≈ 0.12 % per sounding string) |
| NAM `nam-rs`, standard WaveNet | median **21 %**, p99 30 %, max 78 % |
| Cabinet, 500 ms IR | median 0.5 % |
| Allocations on the audio thread | **0** in Rust (counting allocator); NAM core: none per block |
| NAM core built into `crates/amp`, standard WaveNet / A2 | median **7.1 %** / 7.0 % (`nam-rs` in the same run 22.6 % / 15.8 %) |
| WebAssembly (`opt-level = "s"`, LTO) | engine + compiler + étude **135 KB**; with `nam-rs` and the convolver 526 KB (197 KB gzipped) |

The physical model is cheap; **the amp model limits the track count.** NAM implementations,
same 42.8 s input, median share of a block (scratch builds; "difference" is the error-to-signal
ratio against the C++ core with exact tanh):

| Implementation, build | Standard WaveNet | A2 container | Difference (WaveNet) |
|---|---|---|---|
| `nam-rs`, release | 21 % | 15 % | – |
| `nam-rs`, LTO + AVX2 | 18.7 % | 12.2 % | 2.6e-10 |
| NAM core, `-O3`, exact tanh | 11.1 % | 6.2 % | reference |
| NAM core, `-O3`, fast tanh (as the plugin) | **7.0 %** | 6.1 % | 5.4e-5 (43 dB below) |
| NAM core, `-O3` AVX2, fast tanh | **3.7 %** | 3.7 % | 5.4e-5 |
| `NeuralAmpModeler-rs`, LTO + AVX2 | 2.8 % | 1.4 % | 7.9e-10 |

Amped guitar tracks per core at 128 frames (amp + engine + cabinet): about 4 with `nam-rs`, 12
with NAM core (SSE2), 20 with NAM core (AVX2).

**Windows (2026-11-13)**, Ryzen 7 3800X, CI release build (no AVX2): tuning and engine as on
Linux. NAM core with three real A2 captures (TONE3000): median 8.5–10.0 %, p99 12.7–17.4 %
(`nam-rs` 14.8–15.4 %, spikes to 103 %). One amped guitar track ≈ 9.4 % of a core: **about 10
tracks per core**. Real captures cost 20–40 % more than the A2 test model did on Linux
(captures or compiler flags, unknown).

## Blind tests

One listener (the owner), five 8-bar excerpts of the band's own songs (clean, palm-muted riff,
lead with bends and slides, bass, natural harmonics), each as DI and amped (three NAM captures,
the owner's cabinet IRs, GP8's DI trimmed to our DI's loudness). Mean ratings, 0–100; the gap
is Taktloft minus GP8:

| Test | Amped Taktloft / GP8 | Gap | DI Taktloft / GP8 | Gap | By the rule |
|---|---|---|---|---|---|
| 1, 2026-11-13 | 12.2 / 54.2 | **−42** | 3.8 / 36.6 | **−33** | no-go (two bugs) |
| 2, retest, same evening | 31.4 / 50.8 | **−19.4** | 42.0 / 61.8 | **−19.8** | no-go |
| 3, 2026-11-14 | 43.8 / 52.4 | **−8.6** | 51.2 / 52.2 | **−1.0** | iterate; DI part of "go" met |
| 4, 2026-11-15 | against GP8's DI through our amp: 61.6 / 67.8 | −6.2 | 53.2 / 56.2 | −3.0 | not judged (no GP8 amp) |
| 5, 2026-11-16, clean part only | Strat 49 / GP8 DI 62 | −13 | 62 / 69 | −7 | not judged |

- **Test 1 measured two bugs, not the model** (listener: "a lot of notes that almost produce no
  sound at all"). (a) A note's `Release` was scheduled at its written end but the next note's
  start was jittered ±1.5 ms; a release landing after the next pluck switched the *new* note
  to released damping (T60 80 ms), cutting about half of all repeated notes on a string to a
  click (ours more than 25 dB below GP8's in 20–35 % of 20 ms windows). The étude and unit
  tests never repeated a note without a rest. (b) A palm mute moved the *pick* to 3.5 cm from
  the bridge (narrow pulse, mostly highs) and then damped the highs within 50 ms: nearly
  silent. On a guitar the pick stays and the palm damps the string: short and dark, not quiet.
- **Fixes (2026-11-13):** a release and a vibrato's end come at the next note's actual start
  on the string when that is earlier; a palm mute keeps the pick position. Tests: no release
  within 10 ms after a pluck on its string (all étude phrases, 20 seeds); a palm-muted note
  starts within 10 dB of an open one. `tonecheck` writes 32-bit float WAVs; `abtest` takes a
  known start per source (`label=file.wav@SECONDS`). A per-note comparison tool
  (`tonecheck compare`) is still to build; it would have found both bugs without a listener.
- **Test 2:** with the bugs gone, the DI of plain picked notes was within 9–15 points of GP8's
  sampled guitar; weak spots: palm mute decays too fast, harmonics "like an 8-bit video game".
  GP8's own DI rated 37 in test 1 and 62 here, so the scale moves between sessions; only gaps
  within a session count.
- **Test 3** followed the iteration below. Taktloft was rated most real for the first time
  (riff and lead as DI). Weak: clean (−15 amped), bass (−18), riff (−11).
- **Test 4** put humanizing against the old model: **no audible difference** (DI means equal,
  amped −1.8). The clean part was the biggest gap (−10 DI, −21 amped, "too dark"; the listener
  thought GP8 used the bridge pickup). The unchanged old model's amped mean went 44 → 63
  between tests 3 and 4, so only same-test gaps mean anything.
- **Test 5** compared four sources on the clean part: previous sound 45 DI / 42 amped, neck
  humbucker with the new resonance 44 / 30, **Strat bridge + middle 62 / 49**, GP8 DI 69 / 62.
  **The pickup matters, the resonance alone does not** (+17 DI, +7 amped for the Strat).
  Listener: the Strat sounds a lot better but "snarls"; GP8 is "truly a clean sound". The
  model has no fret buzz; candidates for the snarl: the 10–17 dB excess at 1–1.6 kHz, the
  pick's attack noise, the higher-Q resonance. Fix it as DI first (#213).

### Iteration after the retest (2026-11-13, night)

After research ([`string-synthesis-research`](../../knowledge/string-synthesis-research.md):
Paté et al. 2014, Biral et al. 2014) a scratch lab measured our DI against GP8's aligned DI
(third-octave spectrum; per note attack level and decay rate in three bands). Each change was
kept only if it moved the numbers towards GP8:

- Pick contact as a share of the string (6–2.5 % of its length, soft to hard), so the attack's
  lowpass sits at f0/(π·share) instead of a fixed 1.2–10 kHz; ±15 % per stroke (attack top band
  was 10–20 dB too bright). Pick position 9 → 11 cm, ±10 % per stroke; upstrokes 10 % softer.
- Pickup resonance: humbucker 3 kHz Q 1.6 → 3.2 kHz Q 0.8, single coil 4.5 kHz Q 2.2 → 3.5 kHz
  Q 1.5, bass 2.5 → 1.2 kHz (a 1–4 kHz hump of +10–20 dB).
- Decay at 4 kHz 0.35/0.9 s (wound/plain) → 0.7/1.5 s, bass 0.25 → 0.15 s; fundamental
  10 s·(f/82 Hz)^−0.6 → 12 s·(f/82 Hz)^−0.4 (our top band decayed twice as fast as GP8's).
- Palm mute: a damper 3 cm from the bridge as a lowpass shelf in the loop at c/(8x) taking 42 %
  of the treble per period, base decay 4 s / 0.4 s (the low band had fallen at −206 dB/s
  against GP8's −26).
- Harmonics: a normal pluck on the full string plus a finger at the node for 40 ms (a comb
  averaging the loop over n shifts, 70 % per period) ("8-bit"; low band was 12 dB short).

Result before → after (against GP8's DI): attack in the top band +10…+15 → ~0 dB, top-band
decay −37…−52 → −22…−24 dB/s (GP8 −21…−27), spectrum deviation 100 Hz–5 kHz 4.8–8.4 →
3.5–6.2 dB (the bass stays brighter at 0.5–1 kHz; GP8's is very dark). Not done: second
polarization (beating), pickup nonlinearity, pick and string noise above 5 kHz (10–20 dB below
GP8).

### Humanizing and strumming (2026-11-15)

On the owner's request: check the string moves like a real one and make playing less
mechanical.

**How the string moves.** A plucked string's shape is made of straight segments (Helmholtz
motion); the waveguide is exactly that. A test
(`a_plucked_string_moves_as_two_travelling_kinks`) compares `StringVoice::shape` with the ideal
plucked string: correlation 0.980–0.999 (0.981–0.998 with stiffness and losses). It found one
flaw, fixed: the excitation had a net slope (the string's end moving), a step whenever the next
pluck damped the old vibration.

**The hand** (`crates/guitar/src/hand.rs`). Each stroke draws timing, strength, where the pick
meets the string, its angle and depth, and the palm's position and pressure; each as slow drift
(a smooth random curve over seconds) plus scatter per stroke, handed to the string as a `Touch`
with every pluck. An average `Touch` reproduces test 3's sound. Note ends (±8 ms), vibrato
(depth ±20 %, rate ±10 %) vary too; the bar's first beat gets +5 % and other beats +2 %
(off-beat upstrokes −4 %).

**Strumming.** A strum is one movement: all strings share one draw; the pick reaches each
string after a time proportional to its distance from the first (about 4.5 ms per string, at
most 30 % of the time to the next stroke) and loses strength on the way (8 % down, 20 % up).
Unmarked strums start 30 % of their length ahead of the beat. Guitar Pro's marks are imported
(`model::Stroke`): pick direction, brush, arpeggio (40 ms per string). Unmarked chords are
strummed on pick parts and plucked by separate fingers (±4 ms) on fingerstyle parts (bass,
nylon guitar, chords that mostly skip strings); picking direction follows the bar's grid: down
on even steps, up between. All sizes are judgement: no study we found measures strum timing
([`guitar-physical-model`](../../knowledge/guitar-physical-model.md), "Humanizing").

**Per track (#569):** `Setup::seed` (track `Id`): own guitar, own hand.

### Brightness (2026-11-15)

On the clean excerpt's DI, ours was 10–20 dB weaker than GP8's from 3 to 6.4 kHz and 20–25 dB
weaker above; partials 3–6 of low notes 15–24 dB weaker (a comb notch where the neck
humbucker's two coils and the pick position cancel).

**Cause 1: which pickup sounds.** Each track of a `.gp` file names its RSE sound bank and
pickup setting (`SoundbankPatch`, `Pickups/OverloudPosition`;
[gp-rse-sound](../../knowledge/gp-rse-sound.md)). GP8's clean track plays "Strat-Guitar"
setting 3; riff and lead "Classic-Guitar" setting 2. The listener heard the riff as the bridge
pickup, so settings likely count from the neck (an inference, not documented): the clean track
is a Strat's **bridge and middle single coils together**, riff and lead the bridge humbucker.
Our tests had used the neck humbucker for clean, lead and harmonics.

**Cause 2: pickup resonance.** Our values (humbucker 3.2 kHz Q 0.8, single coil 3.5 kHz Q 1.5)
suited a long cable into an amp. A DI over a short cable has far less capacitance: a Strat coil
of ~2.5 H against ~270 pF resonates near 6 kHz, Q 2–3; two coils in parallel halve the
inductance (×√2 in frequency).

| Change | Effect, clean excerpt vs GP8 (3–6 / 6–12 kHz) |
|---|---|
| Five Strat-style pickup settings (`bridge-single`, `bridge-middle`, `middle-single`, `neck-middle`, `neck-single`; coils at 0.04, 0.10, 0.16 m) | neck humbucker −12.6 / −23.4 dB → bridge + middle at the old resonance −4 / −15 dB |
| Single-coil resonance 3.5 kHz Q 1.5 → **6 kHz Q 2**; two in parallel **8.5 kHz Q 1.5** | bridge + middle **−0.5 / +1.4 dB** |
| Humbucker 3.2 kHz Q 0.8 → **4.5 kHz Q 1** | neck humbucker −7.0 / −16.5 dB; riff above 4 kHz −4…−15 → +1…−7 dB |

Rejected: a longer treble decay (`t60_high` × 1.6) made the lead's attack 6–9 dB too bright;
the pick's contact width barely moved the spectrum above 3 kHz. Open: the clean excerpt is
10–17 dB stronger than GP8 at 1–1.6 kHz with every pickup (perhaps GP8's own guitar).

## Decision (2026-11-16)

The owner declared S4 done after test 5, without the one more test under the rule. The DI part
of "go" was met on 2026-11-14 (−1.0) and the remaining gaps have known causes being worked on
(clean part: −7 DI, −13 amped after the pickup change).

- The physical model is the default guitar and bass sound in M1.
- The remaining tuning moved to M5, now M07 (#213): the clean sound's "snarl" (measure first,
  as DI), the amped gap, sampled pick excitation.
- The pickup comes from the file's RSE sound instead of a fixed default (done 2026-11-16): the
  importers map Guitar Pro's pickup setting to `model::Pickup` (a Strat's five settings, a
  two-humbucker guitar's neck or bridge; ADR 0001), and `score::compile` plays the track's
  pickup. Acoustic sound banks, single-pickup basses and "both humbuckers" keep the default.
- The sampled DI (§12.3) stays the fallback if the model doesn't hold up with users.

## Built-in amp (2026-11-16)

M1 ships our own DSP amp (plan §12.6) so distorted parts don't play clean while no amp capture
may ship. Code: `crates/amp/src/builtin`; `BuiltinAmp`, `Preset` (Clean, Crunch, HighGain,
Bass), `preset_for`.

**Design.** Mono DI scaled to volts, oversampled (4× clean and bass, 8× crunch and high gain at
44.1/48 kHz, half at 88.2/96 kHz), an optional screamer, one to three 12AX7 stages (Koren
triode with grid current, tabulated at start-up, cathode bypass and Miller lowpass, coupling
highpass), a Yeh/Smith tone stack (Fender-style after stage one, Marshall-style after the last),
a push-pull power stage with presence and depth, downsampling, DC blocker, output gain
calibrated to −23 LUFS on the étude, then a cabinet (128 samples latency). Construction
allocates; `process` allocates nothing and takes no locks (allocation-counter test).
`preset_for(effect ids, GM program)` maps RSE ids (A01/A02 Clean, A05 Crunch, A06 HighGain,
A10 Bass; a drive pedal before a clean amp pushes one step up) with a GM fallback (26–28, 31
clean; 29 crunch; 30 high gain; 33–39 bass; acoustic and nylon none).

**Provenance.** Tube stage and tone stack values follow Guitarix (GPL-2.0-or-later, © Hermann
Meyer, James Warden, Andreas Degert, Pete Shorthose), the tone stack maths is Yeh and Smith
(DAFx-06); combined under GPL-3.0-or-later with copyright lines in the source headers. Cabinets:
three Guitarix IRs (`crates/amp/cabinets/README.md`); the CC0 BG412S 4x12 IR needs a login for
its lossless file, so it isn't shipped. Details: `knowledge/dsp-amp-modelling.md`.

**Measurements** (`tonecheck ampcheck`, 48 kHz, étude, release build):

| Preset | LUFS | 1–5 kHz share | 5–10 kHz share | CPU per 128 frames (median) |
|---|---|---|---|---|
| clean | −23.7 | −7.6 dB | −36.1 dB | 1.2 % |
| crunch | −23.0 | −4.3 dB | −19.9 dB | 3.2 % |
| high-gain | −25.4 | −3.1 dB | −16.8 dB | 4.1 % |
| bass | −23.0 | −15.7 dB | −48.8 dB | 1.3 % |

No NaN, DC below 1e-9, no denormals. Aliasing (sine at −12 dBFS, no cabinet): clean −64…−100 dB
at 4×; crunch −79…−97 dB at 8×; high-gain −53…−57 dB at 8× (shipped, −31…−36 at 4×): masked,
not absent; 16× or a softer clipper is the next step.

**In the player.** Since 2026-12-03 (#382, owner's reading A in #339) the amp is an **insert**,
`player::ampinsert` ("Taktloft Amp", plugin key `builtin:amp`), first in the chain of a guitar
or bass with the `preset_for` preset; `GuitarInstrument` plays the DI only. The insert sums its
input to mono and writes both channels; Gain, Volume and the tone stack's Bass, Middle and
Treble change live through smoothed atomics, a new preset is a prebuilt amp handed over a ring
and crossfaded, so neither rebuilds the graph. The song stores the amp's settings as structured
values (ADR 0007). Kept from the first wiring:

- **Latency:** the amp reports 162 samples (cabinet 128 + oversampling filters 34; 3.4 ms at
  48 kHz). The compensation shifts the track's guitar events that much earlier
  (`player::guitar::sequence`'s `lead`) instead of delaying every other track; events within
  `lead` of the start play at frame 0, and in a loop they repeat at the end of the previous
  pass. What remains is an envelope lag of 46 frames (1 ms).
- **Reset:** after a stop or seek the amp's state is cleared once the sound has died away.
- **Levels:** the fixtures' guitar tracks came out 5.4 dB (clean), 13.0 (crunch), 9.7–11.1
  (high gain) and 10.9 dB (bass) louder than the clean DI; `player::guitar::amp_gain` trims
  each preset to the DI's loudness; afterwards amped and clean tracks are within 0.5 LUFS.
- **Cost** (release, 128 frames, 12-core container): one crunch track 4.4 % of a block; eight
  on one thread 34 % median, 64 % p99; with helper threads 14 % median, but isolated blocks
  went over budget in this busy container, to recheck on Windows.

## Exit criteria

Physical-model prototype: **done** (every étude technique on 4–8 strings, in tune). NAM
`nam-rs` vs C++ core: **done** 2026-11-11 (same results to ~1e-10; the C++ core is 3–5× faster
with the plugin's fast tanh and the default engine). Blind A/B against GP8 → go/no-go: no-go
twice on 2026-11-13, iterate on 11-14, then done by the owner's decision on 11-16.

## Consequences and open points

- **NAM's cost** decides how many amped tracks play live: ~4 per core with `nam-rs`, ~12 with
  NAM core (SSE2), ~20 with AVX2. Next: parallel track processing (§12.1), freezing, lighter
  models (A2's width dial) for laptops. AVX2: build the C++ core twice and choose at run time,
  or require AVX2; decide with Windows numbers.
- **The C++ build** adds about 20 s to a clean 4-core build and needs a C++20 compiler (MSVC,
  g++ or clang). Vendored code is updated by hand (`crates/amp/vendor/README.md`).
- **Model parameters are informed guesses**, listed in
  [`guitar-physical-model`](../../knowledge/guitar-physical-model.md).
- **Not modelled:** sampled pick excitation (needs recorded plucks), second polarization,
  neck and body resonances, fret buzz, slide noise, sympathetic strings, whammy bar, pickup
  nonlinearity, hum, double-tracking, stereo.
- **Shipping content:** the tests use the owner's private amp captures and cabinets (§12.6,
  `knowledge/sound-content-licences.md`).

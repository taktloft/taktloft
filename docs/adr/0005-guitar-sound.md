<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0005: The built-in guitar sound (spike S4)

- **Status:** built and measured on Linux, 2026-11-11. **Listening test 2026-11-13: no-go by
  the rule** (amped −42 points, DI −33 against GP8), confounded by a score compiler bug that
  silenced about half of all repeated notes on a string, and nearly inaudible palm mutes (see
  [Listening test](#listening-test-2026-11-13)). **Retest the same evening with both fixed:
  amped −19, DI −20**, still below the rule's −15 ([Retest](#retest-2026-11-13-evening)). The
  owner decided to keep iterating on the model and to judge it again by a blind test
  (2026-11-13). **Third blind test 2026-11-14, after a research-backed iteration: amped −8.6,
  DI −1.0: "iterate" by the rule** ([Third blind test](#third-blind-test-2026-11-14)); the DI
  part of "go" is met, the amped part (−5) is not yet. Fourth and fifth tests 2026-11-15/16
  (not judged by the rule). **2026-11-16: S4 done by the owner's decision**
  ([Decision](#decision-2026-11-16)): the physical model is the default sound; the rest of
  its tuning moves to M5 (Sound v2).
  NAM implementations compared the same
  day (owner's go to build them); NAM's C++ core is in `crates/amp` for the desktop app,
  `nam-rs` stays for the web (decision 4, the C++ build accepted by the owner on 2026-11-11).
- **Spike:** S4 (plan §17)
- **Code:** `crates/guitar`, `crates/amp`, `tools/tonecheck`
  ([README](../../tools/tonecheck/README.md))

## Context

Plan §12.3 makes a built-in guitar and bass engine the "core sound bet": a physical model of
the strings, because a tab already holds what such a model needs (string, fret, bends,
slides, legato, mutes), followed by a NAM amp model and a cabinet impulse response (§12.6).
Guitar sound is the top complaint about Guitar Pro
([`knowledge/guitar-pro-user-complaints.md`](../../knowledge/guitar-pro-user-complaints.md)).
S4's exit criterion is a go/no-go on the physical model, from a blind A/B against Guitar Pro 8
and a sampled DI; on the way it compares `nam-rs` (pure Rust) with embedding NAM's C++ core.

Whether something sounds real can only be judged by listening. Claude can't listen; what this
spike can show without ears is that the model plays everything a tab asks for, in tune, at a
cost that fits many tracks, without breaking the audio thread's rules, and it can build a
listening test fair enough to decide the question.

Facts used here, with sources: [`knowledge/nam-inference.md`](../../knowledge/nam-inference.md),
[`knowledge/guitar-physical-model.md`](../../knowledge/guitar-physical-model.md),
[`knowledge/gp-file-format.md`](../../knowledge/gp-file-format.md) (bend, slide and accent
encoding), [`knowledge/rust-crates.md`](../../knowledge/rust-crates.md).

## Decisions

1. **The string model** (`crates/guitar/src/string.rs`): one single-delay-loop waveguide per
   string (extended Karplus–Strong). The loop is a delay line read with third-order Lagrange
   interpolation, so its length can glide (bends, slides, vibrato) without clicks; a one-pole
   loss filter whose two parameters are solved from two decay times (fundamental and 4 kHz);
   two first-order allpasses for a stiff string's inharmonicity, fitted per fret at load time;
   the loop delay subtracts the filters' phase delay at the fundamental, so notes are in tune
   to within 0.02 cents. A pluck injects a pulse as wide as the pick's distance from the
   bridge (this gives the comb spectrum of a plucked string), smoothed by the pick's hardness
   (velocity) or a soft fingertip, plus a little pick noise; a new pluck first damps the old
   vibration as the pick touches the string. The output is what a magnetic pickup sees: the
   loop signal minus a copy delayed by the pickup's distance from the bridge (two coils for a
   humbucker), then the pickup's resonance against the cable (a resonant lowpass) and a DC
   blocker. A string is monophonic, like a real one; a silent string costs nothing.
2. **Our own instruments get guitar events, not MIDI** (`guitar::Action`): pluck (pitch,
   velocity, pick/finger/tap, open/palm/dead, harmonic, up- or downstroke), legato (hammer-on,
   pull-off, slide arrival), glide (bends, slides; fret by fret for slides), vibrato, release.
   This is §12.2's performance event for the built-in engine; MIDI stays the translation for
   third-party instruments.
3. **A score compiler for fretted tracks** (`guitar::score`), the spike's stand-in for the
   playback compiler: ties, hammer-ons and pull-offs, shift and legato slides, slides in and
   out, bend curves, vibrato, palm mute, dead and ghost notes, accents and staccato, natural and
   artificial harmonics (node → harmonic number), tapping, let ring, grace notes; chords are
   strummed, down on the rhythm grid and up between, which also alternate-picks single notes,
   and every stroke is humanized (2026-11-15, see
   [Humanizing and strumming](#humanizing-and-strumming-2026-11-15); until then 1.2 ms per
   string, ±1.5 ms and ±5 %). Like `audiocheck`: no repeats, no tempo ramps, first staff,
   meter regions ignored.
4. **NAM: the C++ core for the desktop app, `nam-rs` for the web.** Three
   implementations were compared on the same model and input (results below). All three
   compute the same thing: against the C++ core, `nam-rs` and `NeuralAmpModeler-rs` differ by
   ~1e-10 (ESR, > 90 dB below the signal). They differ in cost and risk:
   - **NAM core** (C++, MIT, with Eigen, MPL-2.0; 10.5k lines) is the reference everyone else
     follows, runs on Windows (the NAM plugin ships on it), and with the fast tanh the NAM
     plugin always uses it costs a third of `nam-rs` (SSE2) to a fifth (AVX2). It brings a C++
     build (the `cc` crate, MSVC on Windows), Eigen's 22 MB of headers and an FFI boundary.
     The rule set before measuring was "embed it if it is at least twice as fast": met.
   - **`nam-rs`** 0.4 (MIT, 7k lines of safe Rust, no `unsafe`) stays: it compiles to
     WebAssembly, needs no C++ toolchain, and remains the fallback until the C++ build has
     passed CI on Windows. It uses the exact tanh, so its output differs very slightly from
     the NAM plugin's (−43 dB on the standard WaveNet; whether that is audible is untested).
   - **`NeuralAmpModeler-rs`** 2.0 (Apache-2.0) is the fastest (2.8 %) but out: it doesn't
     compile for Windows (POSIX `mmap` mirror buffers), requires AVX2 with no fallback, and is
     165k lines with 2,729 `unsafe`, from one author (first release July 2026, 2.0 on
     2026-11-03).

   **How it is built** (owner's OK, 2026-11-11): NAM core v0.6.0's `NAM/` sources, Eigen
   3.5's headers (plus its FFT module) and nlohmann/json are vendored unchanged in
   `crates/amp/vendor/` (9.7 MB; origins and update steps in its README). `build.rs` compiles
   them with a small bridge (`cpp/nam_bridge.cpp`, an `extern "C"` load/process/free on JSON
   text) through the `cc` crate, always at `-O3` (unoptimized Eigen is unusable even in
   tests), and links the archive whole: NAM core registers its architectures from static
   initializers that the linker would otherwise drop. The bridge catches every C++ exception,
   enables the fast tanh like the plugin, and uses NAM core's default double samples (the
   configuration it is tested with), converting to and from our f32. The `unsafe` is confined
   to `crates/amp/src/nam_core.rs` (plan §8). The `nam-core` cargo feature (default) can be
   turned off; then `nam-rs` runs the model, which is what the WebAssembly build does.
   `amp::Engine` picks either at load time; `tonecheck --engine` and `tonecheck bench`
   compare them.
5. **Cabinet: our own convolution** (`amp::Convolver`): uniformly partitioned overlap-save on
   `realfft` (MIT), 128-sample partitions, so 128 samples (2.7 ms) of latency. The spike ships
   only a stand-in cabinet (a filter chain shaped like a 4×12); real impulse responses are our
   own captures later (§12.6), or whatever the user loads.
6. **Levels**: our DI treats 0 dBFS as +12 dBu, so a hard strum peaks near −10 dBFS and single
   notes near −18 dBFS, like a humbucker into an interface. A model that records its capture
   level (`input_level_dbu`) is fed at the matching level, and its output is normalized with
   its recorded loudness to −18 dB, as the NAM plugin does.
7. **The listening test** (`tonecheck abtest` + `abtest.html`): excerpts from the owner's own
   songs (and the built-in étude where a technique is missing), each from several sources:
   Taktloft, GP8 with its own amp, GP8's sampled guitar with its amp off run through *our*
   amp and cabinet, and optionally the owner's own guitar recorded DI and run through the same
   chain. Each excerpt also as DI only (no amp), the hardest case for the model. Sources are
   aligned automatically, cut, mixed to mono, matched to −20 LUFS and played blind in random
   order with seamless switching; listeners rate realism 0–100 and pick the most real one.

## Go/no-go rule

Decided before anyone listens. Over all listeners and excerpts, with mean ratings on the
0–100 scale:

- **Go** when Taktloft's amped versions score at least GP8's minus 5 points, and Taktloft's DI
  versions at least GP8's DI minus 10 points.
- **Iterate** when the amped difference is between −5 and −15 points: up to a week of tuning
  by ear with the owner (decay times, pick and finger excitation, pickup resonance; then the
  sampled pick excitation of §12.3), then one more test, which must reach "go".
- **No-go** below −15 points, or when the retest fails. Then the default guitar becomes a
  sampled DI played by our SFZ player (tier 3, §12.3) through the same NAM chain; the model may
  still serve where samples are weak (bass, the web), decided then.

The thresholds are a judgement, not measured: a few excerpts and listeners can't resolve
small differences reliably, so a small gap shouldn't decide; and dropping the model for a
whole other tier of work is only worth it for a clear one. A `real` source, where recorded, shows how far both are from the
ceiling and is reported, but doesn't change the rule.

## Results

Measured on 2026-11-11 on the machine of ADR 0001 (KVM VM, 4 vCPUs of a Ryzen 7 3800X, Kali
Linux, rustc 1.99.1), release build unless stated, one thread, blocks of 128 frames at
48 kHz. Load = processing time ÷ duration of the audio produced. Commands: `tonecheck tuning`,
`tonecheck bench --amp …`, `tonecheck etude`.

| Check | Result |
|---|---|
| Tuning, 6- and 8-string guitar, 5-string bass, frets 0/5/12/17/24 | largest error **0.02 cents** (estimator checked against sines detuned by known amounts) |
| Engine, étude (all seven phrases) | median **0.14 %**, p99 0.9 %, max 3.7 % of a block |
| Engine, 8 strings sounding all the time | median **1.0 %** (≈ 0.12 % per sounding string), max 4.9 % |
| NAM, `nam-rs`, standard WaveNet (A1, `wavenet_a1_standard.nam`) | median **21 %**, p99 30 %, max 78 %; load 31 ms (see the NAM table below) |
| NAM small test models (LSTM, small WaveNet), `nam-rs` | 0.5–0.7 % (not representative of real captures) |
| Cabinet, 40 ms / 500 ms impulse response | median 0.07 % / 0.5 % |
| One amped guitar track (engine + standard WaveNet + cabinet) | ≈ 22 % of a core: **about 4 tracks per core** at 128 frames |
| Allocations on the audio thread, every run | **0** in Rust (counting allocator); NAM core in our build: the number of C-level allocation calls of a whole `tonecheck amp` run is the same for 10 s and 40 s of input (1,103 both), so none per block |
| NAM core built into `crates/amp`, standard WaveNet / A2 | median **7.1 %** / 7.0 % of a block (nam-rs in the same run: 22.6 % / 15.8 %); load 13 ms; the two engines differ by −42.5 dB (fast tanh) / −117 dB |
| WebAssembly (`wasm32`, `opt-level = "s"`, LTO) | engine + compiler + étude **135 KB** (59 KB gzipped); with `nam-rs` and the convolver 526 KB (197 KB gzipped) |
| Étude renders | no clicks (no sample-to-sample jump above 6× the local level), no DC, DI peaks −11 dBFS (strum) to −23 dBFS (harmonics) |
| Listening-test pipeline | an excerpt found in a 44.1 kHz whole-song file at the exact offset (20.400 s); the page plays, switches seamlessly, gates "Next" until all is rated, reveals and downloads results (driven in Chromium) |

The physical model is cheap; **the amp model is what limits track count**.

**NAM implementations** on the same 42.8 s input (the étude's DI phrases), 128-frame blocks,
median share of a block, same VM. Scratch builds outside the repository (`/tmp/s4`): NAM core
v0.6.0 with g++ 16.2 `-O3` (and `-march=x86-64-v3` for AVX2), `NeuralAmpModeler-rs` 2.0.0 and
`nam-rs` 0.4.0 with LTO and `x86-64-v3`. "Difference" is the error-to-signal ratio against
the C++ core with exact tanh, after the first second.

| Implementation, build | Standard WaveNet | A2 container | Load (WaveNet) | Difference (WaveNet) |
|---|---|---|---|---|
| `nam-rs`, release | 21 % | 15 % | 31 ms | – |
| `nam-rs`, LTO + AVX2 | 18.7 % | 12.2 % | 24 ms | 2.6e-10 (96 dB below) |
| NAM core, `-O3`, exact tanh | 11.1 % | 6.2 % | 15 ms | reference |
| NAM core, `-O3`, fast tanh (as the NAM plugin) | **7.0 %** | 6.1 % | 11 ms | 5.4e-5 (43 dB below) |
| NAM core, `-O3` AVX2, exact tanh | 8.4 % | 3.7 % | 12 ms | 3.4e-11 |
| NAM core, `-O3` AVX2, fast tanh | **3.7 %** | 3.7 % | 9 ms | 5.4e-5 |
| `NeuralAmpModeler-rs`, LTO + AVX2 | 2.8 % | 1.4 % | 1.5 ms | 7.9e-10 (91 dB below) |

On the A2 model every implementation is within 2e-12 of the reference. Amped guitar tracks
per core at 128 frames (amp + engine + cabinet): about 4 with `nam-rs`, 12 with NAM core
(SSE2, fast tanh), 20 with NAM core (AVX2, fast tanh). `nam-rs`'s README reports ~1.9 µs per
sample for its standard fixture; we measure 3.7–4.4 µs here.

### Windows (2026-11-13)

Windows 11, Ryzen 7 3800X (the same CPU the Linux VM runs on, all 8 cores), the CI release
build of `tonecheck` (no AVX2). Commands as in part 4 of the
[Windows test session](../windows-test-session.md).

| Check | Result |
|---|---|
| Tuning | largest error **0.02 cents**, as on Linux |
| Engine, étude / 8 strings | median **0.14 %** / **0.98 %**, as on Linux |
| NAM core, three real A2 (`SlimmableContainer`) captures from TONE3000 (high-gain, clean, bass amp) | median **8.5–10.0 %**, p99 12.7–17.4 %; `nam-rs` 14.8–15.4 % with spikes to 103 %; the two engines differ by 111–117 dB |
| Cabinet, 500 ms IR | 0.47 % |
| One amped guitar track | ≈ 9.4 % of a core: **about 10 tracks per core** at 128 frames |

The real captures cost 20–40 % more than the A2 test model did on Linux (7.0 %); whether that
is the captures or the Windows build's compiler flags is not known yet.

### Listening test (2026-11-13)

One listener (the owner), five excerpts of 8 bars from the band's own songs: a clean part, a
palm-muted riff, a lead line (bends, hammer-ons, slides), a bass line and natural harmonics,
each as an amped comparison (Taktloft, GP8 with its own amp, GP8's DI through our amp) and a
DI comparison (Taktloft, GP8's DI). Three NAM captures (a high-gain amp for riff, lead and
harmonics, a clean amp, a bass amp), the owner's cabinet IRs, GP8's DI trimmed by 14.6–20.4 dB
to our DI's loudness so both drive the amps equally. Mean ratings, 0–100:

| Excerpt | Amped: Taktloft / GP8 / GP8 DI + our amp | DI: Taktloft / GP8 |
|---|---|---|
| clean | 9 / 61 / 68 | 19 / 49 |
| riff (palm-muted) | 0 / 66 / 41 | 0 / 13 |
| lead | 0 / 51 / 27 | 0 / 50 |
| bass | 11 / 42 / 77 | 0 / 20 |
| natural harmonics | 41 / 51 / 62 | 0 / 51 |
| **Mean** | **12.2 / 54.2 / 55.0** | **3.8 / 36.6** |

By the rule: amped **−42** points against GP8 (−43 against GP8's DI through our amp), DI
**−33**: **no-go**. The listener's notes: "a lot of notes that almost produce no sound at all",
"palm mutes produce almost no sound", "missing lots of sounds again", "super fake" (harmonics,
DI). Taktloft was never rated the most real.

**Why notes go missing** (found after the test from the renders and the code; not yet fixed):

1. **A note's release kills the next note on the same string.** The score compiler schedules
   `Release` at a note's written end (`score.rs`, `push(note.end, …, Release)`) but jitters the
   next note's start by ±1.5 ms (`beat_jitter`). When the next note comes early, the release
   lands after its pluck, and because a release isn't tied to a note, it switches the *new* note
   to the released damping (T60 80 ms). About half of all notes that follow another on the
   same string are cut to a click: in the aligned, loudness-matched DI files ours is more than
   25 dB below GP8's in 20–35 % of the 20 ms windows of the riff, lead and bass, and in none of
   the clean part (arpeggios across strings) or the harmonics. The étude and the unit tests
   never repeat a note on a string without a rest, so they missed it.
2. **Palm mutes are nearly silent.** A palm mute moves the *pick* to 3.5 cm from the bridge
   (`string.rs`, `excite`), which makes the excitation pulse very narrow (mostly highs), and the
   palm damping then removes the highs within 50 ms (T60 0.05 s above 4 kHz). On a guitar the
   pick stays where it is and the palm damps the string near the bridge: the note is short and
   dark, not quiet. 52 of the riff's 124 notes are palm-muted.

So three of the five excerpts (riff, lead, bass) measured these bugs more than the model. The
other two don't clear the bar either: the clean part rates 9 against 61–68 amped and 19 against
49 as DI, and the harmonics 0 against 51 as DI. Even without the bugs the model is far from
GP8's sampled guitar; how far, only a retest can say.

### Retest (2026-11-13, evening)

The same listener, excerpts, GP8 exports, amp models and cabinets; our renders from the fixed
engine (commit 2bb2487), GP8's DI re-matched to our new DI level (trims −13.8 to −20.4 dB),
every file cut at its known position. Before the test, the near-silent stretches were gone:
our DI more than 25 dB below GP8's in 0 % of 20 ms windows (lead, bass), 1 % (riff; was
20–35 %). Mean ratings, 0–100:

| Excerpt | Amped: Taktloft / GP8 / GP8 DI + our amp | DI: Taktloft / GP8 |
|---|---|---|
| clean | 24 / 56 / 69 | 47 / 62 |
| riff (palm-muted) | 32 / 64 / 68 | 47 / 61 |
| lead | 20 / 29 / 47 | 44 / 53 |
| bass | 48 / 54 / 71 | 63 / 76 |
| natural harmonics | 33 / 51 / 44 | 9 / 57 |
| **Mean** | **31.4 / 50.8 / 59.8** | **42.0 / 61.8** |

Against GP8: amped **−19.4** (was −42), DI **−19.8** (was −33). By the rule still a no-go
(below −15); without the harmonics, whose amped comparison was unfair (below), amped −20 and
DI −13. Single-listener caveat: GP8's own DI rated 37 in the first test and 62 here, so the
scale moved between sessions; the gaps within a session are what the rule uses.

The listener's notes: palm mutes "much better, but still decay too fast"; the harmonics as DI
"not like a string instrument at all, more like an 8-bit video game sound"; the harmonics
excerpt's amped versions (ours and GP8's DI) went through the high-gain amp while the part is
clean in GP8, so that comparison was about the amp.

What this says about the model: with the bugs gone, the DI of plain picked notes (bass,
lead, riff, clean) is within 9–15 points of a sampled guitar; the remaining weak spots named
by ear are the palm mute (too short; it should damp only a little and keep a chuggy sustain)
and the harmonics (too pure). Amped, the gap is larger than as DI for the clean part and the
riff, so the attack and spectrum that the amp exaggerates matter.

### Plan to make it sound real

In this order; each step ends with numbers or a listening check, so the next step starts
from what was learned. The owner's ears are the measure (Claude can't listen); 15 minutes of
A/B per step is enough.

1. **Fix the two bugs, with tests that would have caught them** (days). A release carries the
   note it ends (or the compiler drops a release that falls after the next pluck on the
   string); jitter applies to start and end alike. Palm mute keeps the pick position and damps
   the string instead: the fundamental decays in ~0.15–0.3 s, the highs faster, the level
   stays. Tests: repeated notes on one string keep their level (each within a few dB of the
   first); a palm-muted note's first 50 ms within ~6 dB of an open note's.
2. **An objective check before the ears: `tonecheck compare`** (days). Per-note level and
   spectral centroid of our render against an aligned reference (GP8's DI, or a recorded DI):
   lists notes more than 10 dB quieter, or much brighter or duller. It would have found both
   bugs without a listener. Run it on every excerpt before each listening round.
3. **Fix the test tools** (a day): `tonecheck render`/`amp` clip their 24-bit output at
   0 dBFS (the session had to lower the IRs by 15–30 dB), and `abtest`'s envelope search
   misplaces amped high-gain audio by 0.3–4 s (the session had to cut the GP8 files and give
   positions by hand). Write float WAVs or scale; accept a fixed offset per source
   (`--source label=file@0.204`) and search only a window around it.
4. **Retest the same excerpts** (an hour, plus listeners). Same files from GP8, same amps and
   IRs, the bug-fixed renders. This decides between "iterate" and "no-go" (the owner decides
   whether the rule applies to this retest).
5. **If it is close (−5 to −15 amped): tune by ear**, a week at most, as the rule allows, on
   what the listener names: pick attack (the synthesized pulse and noise against a recorded
   pick; the plan's sampled pick excitation of §12.3 needs a few dozen recorded DI plucks),
   decay times per string and fret, the pickup's resonance, the bass's finger attack, the
   harmonics (now nearly a sine: a real harmonic keeps some of the other partials and the pick
   noise). Missing physics, in order of likely audibility: the second polarization (beating in
   long notes), fret and finger noise, body resonance for clean parts, sympathetic strings.
   Also playing, not physics: every note of the test was *mf* with ±5 % velocity; real players
   accent beats and vary the pick strength, which a performance layer can add.
6. **If it stays far (below −15): build the sampled DI** (tier 3 of §12.3) as the default
   guitar, through the same NAM chain, and keep the model where samples are weak (bass,
   extended-range strings, the web) if a retest there says so.

**Progress.** Steps 1 and 3 done (2026-11-13): a note's release and the end of its vibrato
come at the next note's actual start on the string when that is earlier than the written
end; a palm mute keeps the pick position; tests check both (no release within 10 ms after a
pluck on its string, over all étude phrases and 20 random seeds; a palm-muted note starts
within 10 dB of an open one and is gone half a second later). `tonecheck` writes 32-bit
float WAVs, and `abtest` takes a known start per source (`label=file.wav@SECONDS`). Step 2's
per-note comparison was done by hand for the retest (20 ms levels of the aligned DI files);
the tool is still to build.

### Iteration after the retest (2026-11-13, night)

Research first ([`knowledge/string-synthesis-research.md`](../../knowledge/string-synthesis-research.md)):
measured decay of solid-body guitar strings (Paté et al. 2014), a palm-muting study (Biral et
al. 2014), flageolet and dual-polarization models. Then a local lab (scratch code, not in the
repository) rendered the five excerpts' DI with the engine and measured them against GP8's DI
(a sampled guitar, aligned): the third-octave spectrum, and per note the attack level and
decay rate in three bands (60–300 Hz, 0.3–1.5 kHz, 1.5–6 kHz). Changes, each kept only if it
moved the numbers towards GP8:

| Change | Why |
|---|---|
| Pick contact as a share of the string (6–2.5 % of the length, softer to harder), so the attack's lowpass sits at f0/(π·share) instead of a fixed 1.2–10 kHz; ±15 % per stroke | the attack's top band was 10–20 dB brighter than GP8's on every excerpt, worst on low notes |
| Pickup resonance humbucker 3 kHz Q 1.6 → 3.2 kHz Q 0.8, single coil 4.5 kHz Q 2.2 → 3.5 kHz Q 1.5, bass 2.5 kHz → 1.2 kHz | a 1–4 kHz hump of +10–20 dB |
| Decay at 4 kHz 0.35/0.9 s (wound/plain) → 0.7/1.5 s; bass 0.25 → 0.15 s; fundamental 10 s·(f/82 Hz)^−0.6 → 12 s·(f/82 Hz)^−0.4 | our top band decayed twice as fast as GP8's (−37…−52 vs −21…−27 dB/s); Paté's damping model gives ~1.3 s at 4 kHz for a plain string |
| Palm mute: a damper 3 cm from the bridge, as a lowpass shelf in the loop at c/(8x) taking 42 % of the treble per period, on a base decay of 4 s / 0.4 s; phase delay compensated | our palm-muted notes lost their low band at −206 dB/s against GP8's −26 |
| Natural and artificial harmonics: the normal pluck on the full string plus a finger at the node for 40 ms (a comb averaging the loop over n equal shifts, 70 % per period), so non-node partials die and a residual fundamental remains on low strings | "8-bit"; the harmonics' low band was 12 dB short |
| Pick position 9 → 11 cm, ±10 % per stroke; upstrokes 10 % softer | Paté's typical 12 cm; identical repeated notes |

Measured against GP8's DI (same lab, before → after; pickups as a guitarist would choose:
bridge humbucker for the riff, neck humbucker for the clean part, lead and harmonics):

| Excerpt | Spectrum deviation 100 Hz–5 kHz | Attack, top band vs GP8 | Top-band decay, ours vs GP8 |
|---|---|---|---|
| clean | 8.4 → 6.2 dB | +14.3 → +0.4 dB | −43 → −22 vs −21 dB/s |
| riff, open notes | 4.9 → 3.5 dB | +11.5 → +0.1 dB | −52 → −24 vs −27 dB/s |
| riff, palm-muted | | +20.2 → +4.6 dB | low band −206 → −41 vs −26 dB/s; level at the note's end +0.9 dB (low), +6.5 (mid), −6.6 (top) vs GP8 |
| lead | 4.8 → 3.5 dB | +10.0 → −0.8 dB | −37 → −23 vs −23 dB/s |
| bass | 7.1 → 6.7 dB | +15.6 → +5.9 dB | mid band −12 → −15 vs −26 dB/s |
| natural harmonics | 7.7 → 7.5 dB | +9.3 → −2.9 dB; low band −12.1 → +1.0 dB | −40 → −12 vs −25 dB/s |

The bass stays brighter than GP8's in 0.5–1 kHz; GP8's bass is very dark and we didn't chase
one reference further.

The third blind test (prepared 2026-11-13 with the CI build of commit d20e32f) uses the same
excerpts, GP8 exports and cabinets; our renders with the pickups above; the clean Marshall
capture "Clean Glass" instead of the high-gain one for the harmonics (the listener's note: the
part is clean); GP8's DI trimmed by 9.8–18.2 dB to our DI's loudness; every file cut at its
known position. No 20 ms window of our DI is more than 25 dB below GP8's in any excerpt. Not done in this round: the second polarization (beating, two-stage
decay), pickup nonlinearity, pick and string noise above 5 kHz (ours is still 10–20 dB below
GP8 there).

### Third blind test (2026-11-14)

The same listener, five excerpts, GP8 exports and cabinets, with the setup above (renders of
commit d20e32f). Mean ratings, 0–100:

| Excerpt | Amped: Taktloft / GP8 / GP8 DI + our amp | DI: Taktloft / GP8 |
|---|---|---|
| clean | 45 / 60 / 66 | 41 / 59 |
| riff (palm-muted) | 33 / 44 / 51 | **47** / 38 |
| lead | 43 / 51 / 55 | **56** / 42 |
| bass | 49 / 67 / 62 | 67 / 70 |
| natural harmonics | **49** / 40 / 56 | 45 / 52 |
| **Mean** | **43.8 / 52.4 / 58.0** | **51.2 / 52.2** |

Against GP8: amped **−8.6** (was −19.4, first −42), DI **−1.0** (was −19.8, first −33).
Against GP8's DI through our amp, amped −14.2. By the rule: **iterate** (amped between −5 and
−15); the DI condition of "go" (at least −10) is met. Taktloft was rated the most real for the
first time, in two excerpts (riff and lead as DI), and beat GP8's own amp on the harmonics.

The listener's notes, both on our harmonics: "very little sustain [in part], loud pick sound,
and too quick decay" (DI), "very loud pick sound" (amped).

Where the gap is now: amped, the clean part (−15), the bass (−18) and the riff (−11); as DI,
the clean part (−18). The harmonics need less pick and more sustain. By the rule, the next
step is up to a week of tuning by ear, then one more test, which must reach "go".

Steps 1–3 are worth doing whatever the outcome: the bass and the web player use the model in
every plan, and the test tools are needed for any sound decision.

### Humanizing and strumming (2026-11-15)

Part of the tuning step, on the owner's request (2026-11-15): check that the string moves
like a real one, and make the playing less mechanical: vary everything a player varies, and
strum chords string by string.

**How the string moves.** A plucked string doesn't swing as one sine-shaped arc: the corners
of the released triangle run along the string in opposite directions and reflect at bridge
and fret, so its shape is always made of straight segments (Helmholtz motion; d'Alembert's
travelling-wave solution; [`string-synthesis-research`](../../knowledge/string-synthesis-research.md)).
The waveguide is exactly this: its loop carries one round trip of the travelling wave. To
check it rather than assume it, `StringVoice::shape` rebuilds the string's shape from the
loop, and a test compares it, an eighth of a period at a time, with the ideal plucked string
(`a_plucked_string_moves_as_two_travelling_kinks`): correlation 0.980–0.999 for each string
of a guitar without stiffness and losses, 0.981–0.998 with them (the corners round off, as on
a real string). `tonecheck shape` draws it. One flaw turned up: the excitation had a net
slope (its pulse had no negative part), which means the string's end moving; harmless in the
DI (the pickup comb removes it) but wrong, and a step whenever the next pluck damped the old
vibration. The excitation now has none.

**The hand** (`crates/guitar/src/hand.rs`). Each stroke draws timing, strength, where the pick
meets the string, its angle and depth, and the palm's position and pressure for a palm mute;
each as slow drift (a smooth random curve over seconds, so the hand wanders) plus scatter per
stroke. The string takes them as a `Touch` with every pluck: position moves the pluck's comb,
angle widens the contact (darker) and adds scrape, depth makes the pluck louder and brighter
and damps more of the old vibration, the palm's position moves the palm shelf and its pressure
sets how much it takes and how fast the note dies. An average `Touch` reproduces the
calibrated sound of the third blind test. Note ends (±8 ms) and vibrato (depth ±20 %, rate
±10 %) vary too, and the bar's first beat and the other beats get a light accent (+5 %, +2 %;
off-beat upstrokes −4 %).

**Strumming.** A strum is one movement of the hand, so all its strings share one draw; the
pick reaches each string after a time proportional to its distance from the first (about
4.5 ms per string, faster when harder, at most 30 % of the time to the next stroke), and
loses a little strength on the way (8 % down, 20 % up). Unmarked strums start 30 % of their
length ahead of the beat. Guitar Pro's marks are now imported (`model::Stroke`): pick
direction (PickStroke), brush with its length (Brush, played as long as written, from the
beat) and arpeggio (40 ms per string). Unmarked chords are strummed on pick parts and plucked
by separate fingers (together, ±4 ms each) when the part is fingerstyle: a bass, a
nylon-string guitar, or a guitar part whose chords mostly skip strings (octave shapes don't
count). The picking direction follows the bar's grid: down on even steps of eighths, or of
sixteenths or triplets when the bar has them, up between. The étude has two new phrases for
this, "fingerstyle" and "stroke-marks".

All sizes are judgement, not measurement: no study we found measures strum timing or
picking variation ([`guitar-physical-model`](../../knowledge/guitar-physical-model.md),
"Humanizing"). The ears decide: the next blind test.

### Fourth blind test: humanizing (2026-11-15)

The same listener and five excerpts, three sources each: **new** (the model with humanizing and
strumming, commit 9d59029), **old** (the third test's model; its DI bit-identical to that
test's) and GP8's DI. GP8's own amped sound was left out, so the amped test puts all three DIs
through our amp. All DIs were matched to the new model's loudness first. Mean ratings, 0–100:

| Excerpt | DI: new / old / GP8 DI | Amped: new / old / GP8 DI |
|---|---|---|
| clean | 52 / 54 / **62** | 57 / 55 / **78** |
| riff | 49 / 51 / **57** | 55 / 57 / **63** |
| lead | 51 / **54** / 48 | 54 / 61 / **62** |
| bass | 53 / 46 / **55** | 66 / 73 / **81** |
| natural harmonics | **61** / 61 / 59 | **76** / 71 / 55 |
| **Mean** | **53.2 / 53.2 / 56.2** | **61.6 / 63.4 / 67.8** |

- **Humanizing made no audible difference.** New and old have the same DI mean, and amped
  the new model is 1.8 points lower. With one listener, that is within the noise.
- Against GP8's DI through the same amp, our model is −6.2 (new) and −4.4 (old). In the third
  test that gap was −14.2. GP8's own amped sound wasn't in this test, so the go/no-go rule
  (against GP8's amp) can't be applied. Absolute ratings also moved between the tests: the
  old model's unchanged DI went from 51 to 53, and amped from 44 to 63. That shows how much
  the anchor and the set of sources shape the numbers.
- The harmonics are now the model's strength (rated most real in both tests, 76 amped). The
  clean part is the biggest gap: −10 as DI, **−21** amped.
- The listener's notes. On the riff (DI): "It sounds a bit like A and B [ours] use the neck
  pickup while C [GP8] uses the bridge. I think that might be what makes C most realistic."
  The same held for the clean part, where GP8 sounded like the bridge pickup. On the clean
  part (amped): ours sound "too dark"; GP8 "has a very nice and bright sound, as the steel
  strings of an electric guitar usually produce."

### Brightness (2026-11-15)

Measured on the clean excerpt's DI against GP8's (third-octave bands, our render minus GP8,
after loudness matching): ours was 10–20 dB weaker from 3 to 6.4 kHz and 20–25 dB weaker
above. Per note, partials 3–6 of the low notes were 15–24 dB weaker: a deep comb notch
where the neck humbucker's two coils and the pick position cancel.

The main cause is **which pickup is sounding**. Each track of a `.gp` file names its RSE
sound bank and pickup setting (`SoundbankPatch`, `Pickups/OverloudPosition`;
[gp-file-format](../../knowledge/gp-file-format.md)). GP8's clean track plays
**"Strat-Guitar", setting 3**; the riff and the lead play "Classic-Guitar", setting 2;
the harmonics play "Classic-Guitar", setting 0. The listener heard GP8's riff as the bridge
pickup, so the settings likely count from the neck. That makes the clean track a Strat's
**bridge and middle single coils together** (switch position 4), and the riff and lead the
bridge humbucker. Our tests had rendered the clean part, the lead and the harmonics on the
neck humbucker. The pickup settings' order is an inference, not documented.

The second cause is the **pickup resonance**. We had a humbucker at 3.2 kHz (Q 0.8) and a
single coil at 3.5 kHz (Q 1.5): values for a long cable into an amp. A DI into an
interface over a short cable has much less capacitance. A Strat-type coil of ~2.5 H
against ~270 pF resonates near 6 kHz, with Q 2–3 into a high-impedance input. Two coils in
parallel halve the inductance, so the resonance goes up by √2
([guitar-physical-model](../../knowledge/guitar-physical-model.md)).

Changes (lab sweeps on the clean, riff and lead excerpts; scratch code, not in the
repository):

| Change | Effect, clean excerpt vs GP8 (3–6 kHz / 6–12 kHz) |
|---|---|
| Pickups: the five Strat-style settings (`bridge-single`, `bridge-middle`, `middle-single`, `neck-middle`, `neck-single`; coils at 0.04, 0.10 and 0.16 m) | neck humbucker −12.6 / −23.4 dB → bridge + middle at the old resonance −4 / −15 dB |
| Single-coil resonance 3.5 kHz Q 1.5 → **6 kHz Q 2**; two in parallel **8.5 kHz Q 1.5** | bridge + middle **−0.5 / +1.4 dB** |
| Humbucker resonance 3.2 kHz Q 0.8 → **4.5 kHz Q 1** | neck humbucker −7.0 / −16.5 dB; riff (bridge humbucker) above 4 kHz from −4 to −15 dB → +1 to −7 dB |

Not changed: a longer treble decay (`t60_high` × 1.6) brightened the riff's sustain a little
but made the lead's attack 6–9 dB too bright. The pick's contact width barely moved the
spectrum above 3 kHz. Still open: the clean excerpt is 10–17 dB stronger than GP8 at
1–1.6 kHz (partials 7–11 of the low notes) with every pickup we tried. This could be GP8's
particular guitar rather than our model.

A fifth, short blind test (the clean excerpt only, DI and amped) compares four versions: the
fourth test's sound, the neck humbucker with the new resonance, the Strat bridge + middle,
and GP8's DI. It shows whether the pickup or the resonance matters to the ear.

### Fifth blind test: brightness (2026-11-16)

The same listener, the clean excerpt only, four sources (all DIs loudness-matched, then the
same amp): **humanize** (the fourth test's sound: neck humbucker, old resonance), **neckhb**
(neck humbucker, new 4.5 kHz resonance), **strat** (Strat bridge + middle, 8.5 kHz) and GP8's
DI. Ratings, 0–100:

| Source | DI | Amped |
|---|---|---|
| humanize | 45 | 42 |
| neckhb | 44 | 30 |
| strat | 62 | 49 |
| GP8 DI | **69** | **62** |

- **The pickup matters, the resonance alone does not.** The Strat bridge + middle is the
  clear step forward: +17 (DI) and +7 (amped) over the fourth test's sound. The neck
  humbucker with the brighter resonance is no better as DI (−1) and worse amped (−12).
- GP8's DI is still the most real in both. Against it, the Strat is **−7 as DI** and
  **−13 amped**; the fourth test's sound is −24 and −20 in this test (−10 and −21 there).
- The listener's notes name the next problem. DI: the Strat "sounds a lot better, but [GP8]
  is still the best sound. I now feel like [in the Strat] the strings snarl against the
  guitar's neck while swinging. Even though it's just DI there's already a lot of noise /
  drive in the sound, which should not be the case." Amped: GP8 "is truly a clean sound.
  Everything else sounds super snarly", the Strat included.
- The model has no fret-buzz or string–fret contact, so the "snarl" must come from somewhere
  else. Candidates, not yet measured: the 10–17 dB excess at 1–1.6 kHz noted above (partials
  7–11 of the low notes, made more audible now that the treble is right), the pick's attack
  noise, and the higher-Q pickup resonance. The amp's clean channel makes a rough DI
  rougher, so fixing it as DI comes first.

Next: find the snarl's source by measurement (spectrogram of the sustained notes against
GP8, band by band) and by ear, keep the Strat pickups for the clean part, and take the pickup
from the file's RSE sound (M1).

## Decision (2026-11-16)

The owner declared S4 done after the fifth test, without the one more test under the rule
that the third test's "iterate" asked for. The DI part of "go" was met on 2026-11-14 (−1.0),
and the gaps that remained have known causes being worked on (the clean part: −7 as DI, −13
amped after the pickup change).

- The physical model is the default guitar and bass sound in M1.
- The remaining tuning moves to M5 (Sound v2, plan §17): the "snarl" of the clean sound
  (measure first, as DI), the amped gap, sampled pick excitation.
- M1 takes the pickup from the file's RSE sound instead of a fixed default. Done
  2026-11-16: the importers map Guitar Pro's pickup setting to `model::Pickup` (a Strat's
  five settings, a two-humbucker guitar's neck or bridge; ADR 0001), and `score::compile`
  plays the track's pickup. Acoustic sound banks, single-pickup basses and "both
  humbuckers" keep the engine's default.
- The sampled DI (tier 3, §12.3) stays the fallback if the model doesn't hold up with users.

## Built-in amp (2026-11-16)

M1 ships our own DSP amp (plan §12.6, "Starting M1" step 8) so distorted parts don't play
clean while no amp capture may ship. Code: `crates/amp/src/builtin`, API `BuiltinAmp`,
`Preset` (Clean, Crunch, HighGain, Bass) and `preset_for`.

**Design.** Mono DI, scaled to volts, oversampled (4x clean and bass, 8x crunch and high
gain at 44.1/48 kHz, half at 88.2/96 kHz), then an optional screamer, one to three 12AX7
stages (Koren triode with grid current, tabulated at start-up, cathode bypass and Miller
lowpass, coupling highpass), a Yeh/Smith tone stack (Fender-style after stage one, Marshall
style after the last), a push-pull power stage with presence and depth, downsampling, DC
blocker, output gain calibrated to -23 LUFS on the étude, and a cabinet (partitioned
convolution, 128 samples latency). Construction allocates; `process` allocates nothing,
takes no locks and costs the same every block (tested with the allocation counter).
`preset_for(effect ids in chain order, GM program)` maps RSE ids (A01/A02 Clean, A05
Crunch, A06 HighGain, A10 Bass; a drive pedal before a clean amp pushes one step up) with a
GM fallback (26-28 and 31 clean, 29 crunch, 30 high gain, 33-39 bass, acoustic and nylon
none).

**Provenance.** The tube stage and tone stack component values follow Guitarix
(GPL-2.0-or-later, (c) Hermann Meyer, James Warden, Andreas Degert, Pete Shorthose), the tone
stack maths is Yeh and Smith (DAFx-06); combined under GPL-3.0-or-later, copyright lines in
the source headers. Cabinets: three Guitarix IRs (`crates/amp/cabinets/README.md`, with
SHA-256). The CC0 Freesound BG412S 4x12 IR is licence-checked but its lossless file needs a
login, so it isn't shipped yet. Details: `knowledge/dsp-amp-modelling.md`.

**Measurements** (`tonecheck ampcheck`, 48 kHz, étude, release build, own machine):

| Preset | LUFS | 1-5 kHz share | 5-10 kHz share | 20 dB softer input loses | CPU/128 frames (median, as shipped) |
|---|---|---|---|---|---|
| clean | -23.7 | -7.6 dB | -36.1 dB | 2.7 dB | 1.2 % |
| crunch | -23.0 | -4.3 dB | -19.9 dB | 12.6 dB | 3.2 % |
| high-gain | -25.4 | -3.1 dB | -16.8 dB | 19.5 dB | 4.1 % |
| bass | -23.0 | -15.7 dB | -48.8 dB | 2.4 dB | 1.3 % |

No NaN, DC below 1e-9, silence after playing costs the same as playing (no denormals), the
cabinet rolls off above 5-6 kHz. Aliasing (non-harmonic energy relative to harmonics, sine
at -12 dBFS, no cabinet): clean -64 to -100 dB at 4x; crunch -46 to -80 dB at 4x and -79 to
-97 dB at 8x; high-gain -31 to -36 dB at 4x, -53 to -57 dB at 8x (shipped), so the
high-gain preset's aliasing is masked, not absent: 16x or a softer clipper is the next step.
Loudness levels are within 2.4 dB of each other; high-gain sits low on purpose.

**In the player (2026-11-16).** Wired as follows; the old recipe is kept below.

- *Superseded 2026-12-03 (#382, owner's reading A in #339): the amp is now an insert,
  `player::ampinsert` ("Taktloft Amp", plugin key `builtin:amp`), first in the chain of a
  guitar or bass with the `preset_for` preset; `GuitarInstrument` plays the DI only. It still
  runs on the mono DI (the insert sums its input to mono and writes both channels); Gain,
  Volume and the tone stack's Bass, Middle and Treble change live through atomics, smoothed,
  and a new preset is a prebuilt amp handed over a ring and crossfaded, so neither rebuilds
  the graph. The level trims (`amp_trim`) move with the amp, so levels are unchanged. Its
  latency is compensated as below, summed over the track's amp inserts. The song stores the
  amp's settings as structured values (ADR 0007).* Before:
  the amp lives inside `player::guitar::GuitarInstrument`, on the mono DI before it is spread
  to both channels (half the cost of `process_stereo`), so the track's insert slots stay free
  for plugins. Built off the audio thread when the engine starts; changing the preset or
  the sample rate rebuilds the graph. `preset_for` gets the track's RSE chain
  (`Instrument::gp_sound.effects`) and GM program; `Settings::no_amp_tracks` (per track, like
  `soundfont_tracks`) leaves the DI clean.
- Latency: the amp reports `latency()` (cabinet 128 + oversampling filters 34 = 162 samples,
  3.4 ms at 48 kHz). The compensation shifts the track's guitar events that much earlier
  (`player::guitar::sequence`'s `lead`), instead of delaying every other track: the events
  are scheduled, so it costs nothing and adds no delay line. Events within `lead` of the
  start play at frame 0; in a loop, the events of the loop's first `lead` frames are repeated
  at the end of the previous pass and the damping at the loop's end moves up, so the loop's
  first beat sounds in every pass. What remains is the filters' group delay, measured as
  an envelope lag of 46 frames (1 ms) on a crunch riff, below what a player notices.
- Reset: after a stop or a seek (all-notes-off) the amp's state is cleared once the sound
  has died away, so nothing leaks into what plays next.
- Levels: the presets are calibrated on the étude (-23 LUFS), but the fixtures' guitar tracks
  came out 5.4 dB (clean), 13.0 (crunch), 9.7 to 11.1 (high gain) and 10.9 dB (bass) louder
  than the clean DI. `player::guitar::amp_gain` trims each preset to the DI's loudness (and
  with it the SoundFont guitars', which `GUITAR_GAIN` matched); afterwards amped and clean
  tracks are within 0.5 LUFS, no clipping (`audiocheck transport --offline` reports LUFS,
  `--no-amp` for the comparison).
- Cost (release build, 48 kHz, blocks of 128, 12-core container): one crunch track 4.4 % of
  a block's time (median), eight crunch tracks on one thread 34 % median and 64 % at the 99th
  percentile; no allocation on the audio thread. With helper threads the median falls to
  14 %, but isolated blocks over budget appeared in this busy container, to recheck on
  Windows.

**Recipe used:** build one `BuiltinAmp::new(preset_for(chain_ids, program)?,
rate)` per guitar track off the audio thread (it allocates), call `process(&mut [f32])`
per block on the track's DI (or `process_stereo`), subtract `latency()` samples from the
track's delay compensation, `reset()` on seek/stop, and rebuild when the preset or the
sample rate changes.

## Exit criteria

| Criterion | Status |
|---|---|
| Physical-model prototype | **done**: plays every technique of the étude on 4–8 strings, in tune |
| NAM: `nam-rs` vs C++ core | **done** (2026-11-11): same results to ~1e-10; the C++ core is 3–5× faster with the plugin's fast tanh; built into `crates/amp` as the default engine |
| Blind A/B against GP8 and a sampled DI → go/no-go | **no-go by the rule** twice on 2026-11-13 (−42 with two bugs, −19 amped / −20 DI after fixing them); after an iteration, **"iterate"** on 2026-11-14 (−8.6 amped, −1.0 DI): tuning by ear, then one more test that must reach "go". Fourth test (2026-11-15, without GP8's own amp, so not judged by the rule): −6.2 amped against GP8's DI through our amp (was −14.2), −3.0 as DI; humanizing made no audible difference; the clean part's darkness traced to the pickup choice and resonance. Fifth test (2026-11-16, clean part only): the Strat bridge + middle pickup closes the clean gap to −7 as DI and −13 amped (from −24 and −20); the listener now hears the model as "snarly". **Done by the owner's decision (2026-11-16)**; tuning continues in M5 |

## Consequences and open points

- **NAM's cost** decides how many amped tracks play live: ~4 per core with `nam-rs`, ~12
  with NAM core as built now (baseline x86-64, no AVX2), ~20 with AVX2. Next: parallel track
  processing (§12.1), freezing, and lighter models (A2's width dial) for laptops. AVX2: build
  the C++ core twice (SSE2 and AVX2) and choose at run time, or require AVX2; decide with the
  Windows numbers.
- **The C++ build** adds about 20 s to a clean build on 4 cores (70 s of CPU: Eigen at
  `-O3`) and needs a C++20
  compiler (MSVC on Windows, g++ or clang on Linux). Vendored code is updated by hand
  (`crates/amp/vendor/README.md`).
- **Fast tanh**: the NAM plugin always uses it, so captures are judged with it; we follow the
  plugin. `nam-rs` (web) differs from that by −43 dB on a standard WaveNet; inaudible as far as
  we know, not tested.
- **Model parameters are informed guesses** (decay times, inharmonicity, pick and pickup
  positions, pickup resonance, excitation smoothing), listed in
  [`knowledge/guitar-physical-model.md`](../../knowledge/guitar-physical-model.md). The
  listening test will show which matter.
- **Not modelled yet**: the plan's sampled pick excitation (needs recordings; the excitation
  is synthesized), the string's second polarization (beating), neck and body resonances, fret
  buzz, finger and pick noise on slides, sympathetic strings, whammy bar, pickup
  nonlinearity, hum and noise floor, double-tracking and stereo.
- **Wired into the audio engine** (2026-11-16): sequences carry an action table next to their
  events; `player::guitar::GuitarInstrument` wraps `Guitar` as a `Processor` (mono DI to both
  channels, no allocation) and the player compiles each guitar or bass track on the playback
  timeline. Still to do: the built-in amp and cabinet after the DI (plan M1 step 8).
- **The cabinet's 128 samples of latency** must be reported for delay compensation, or the
  first partition done directly (zero latency) when it matters.
- **Score compiler gaps** (M1 playback compiler): repeats, tempo ramps, meter regions, second
  staves, beat-level vibrato (whammy), rasgueado, trills, tremolo picking; slide and grace
  timings are guesses. (Pick-stroke, brush and arpeggio marks are read since 2026-11-15.)
- **Shipping content**: no amp model or cabinet is shippable yet; the test uses the owner's
  private ones (§12.6, `knowledge/sound-content-licences.md`).

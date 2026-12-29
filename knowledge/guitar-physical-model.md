---
updated: 2026-12-29
area: sounds, audio
---

# Guitar physical model: parameters and measurements

**Summary:** What the built-in string model (spike S4, `crates/guitar`) assumes about real
guitars and basses (acoustic guitars' bodies: [acoustic-guitar-body](acoustic-guitar-body.md)), and what we measured about it. The physical values (decay times,
inharmonicity, pick and pickup positions, pickup resonance, DI level) are informed guesses
from textbook physics, not measured on instruments; the blind listening test (ADR 0005) is
where they get checked. Measured: tuning within 0.02 cents (the reference instrument; since
#569 each track's guitar is a few cents off on purpose, see "Doubled parts"), ~0.27 % of a 128-frame block per
sounding string (0.12 % before the high-order dispersion filter of 2026-12-17), 135 KB as WebAssembly.

**Used by:** [ADR 0005](../docs/adr/0005-guitar-sound.md), `docs/PLAN.md` §12.3,
`crates/guitar/src/lib.rs` (`Setup::strings`), `crates/guitar/src/string.rs`, `crates/guitar/src/hand.rs`

**Related:** [nam-inference](nam-inference.md) (the amp after the DI), [acoustic-guitar-body](acoustic-guitar-body.md) (steel-string and nylon guitars), [string-synthesis-research](string-synthesis-research.md) (literature and measured data behind the values),
[gp-file-format](gp-file-format.md) (how techniques are encoded in the scores we play),
[gp-rse-sound](gp-rse-sound.md) (the pickup settings and sound banks of GP files),
[guitar-snarl](guitar-snarl.md) (the snarl: decay shape, stiffness and interpolator measured against sampled guitars),
[neural-guitar-synthesis](neural-guitar-synthesis.md) (the learned alternative; this engine can render synthetic training pairs)

## Findings

### Instrument values

Since 2026-11-13 the decays are anchored on measurements (Paté et al. 2014, in
[string-synthesis-research](string-synthesis-research.md)) and the tone was matched against
a sampled guitar's DI (GP8's, aligned; ADR 0005, "Iteration after the retest"): **reported**
as a calibration, not a measurement of a real instrument. The rest is reasoning
(**unverified**).

| Value | Guitar | Bass |
|---|---|---|
| Scale length | 0.648 m (25.5"); 0.686 m for 8 strings | 0.864 m (34") |
| Fundamental decay to −60 dB, open string | 12 s at E2, ∝ f^−0.4 across strings (≈ 8.4 s at G3; Paté: ≈ 15 s for an open G3 on a Les Paul); fretted notes ∝ f^−0.6 within a string | 14 s at E1, ∝ f^−0.6 |
| Treble decay | level above a shelf at 1.5 kHz: 1.0 s wound (below G3), 1.4 s plain (until 2026-12-18 a one-pole lowpass: 0.7 / 1.5 s at 4 kHz, much longer in the upper mids, much shorter above 6 kHz; see [guitar-snarl](guitar-snarl.md)) | 0.15 s at 4 kHz, one-pole |
| Inharmonicity B, open string, ∝ 1/length² when fretted | 1.0e-4 wound; plain E 1.3e-5, B 4e-5, G 1.1e-4 (until 2026-12-18 1.5e-5 for every plain string) | 1.7e-4 |
| Pluck position from the bridge | 0.11 m (pick), also when palm-muted; varied per stroke by the hand (below) | 0.12 m (finger) |
| Pick / finger contact width, as a share of the vibrating length | pick 6 % (soft) to 2.5 % (hard), scaled by the stroke's depth and angle: a lowpass at f0/(π·share) | finger 8 % to 6 % |
| Pickup position(s) | bridge humbucker 0.032 + 0.050 m, neck humbucker 0.145 + 0.163 m; Strat-style single coils bridge 0.04, middle 0.10, neck 0.16 m, and the in-between settings bridge + middle, middle + neck (two readouts averaged, as two coils in parallel). Strat distances are the common layout from memory, **unverified** | 0.125 m (neck), 0.04 m (bridge) |
| Pickup + cable resonance (lowpass) | as a DI over a short cable: humbucker 4.5 kHz Q 1.0; single coil 6 kHz Q 2; two single coils in parallel 8.5 kHz Q 1.5. Physics and fit below | 1.2 kHz Q 0.8 |
| Palm mute | a damper 0.03 m from the bridge: lowpass shelf in the loop at c/(8·0.03 m) (≈ 300 Hz on a low A, 450 Hz on a low E), treble loses 42 % per period; base decay 4 s / 0.4 s (fundamental / 4 kHz). At an average palm; since 2026-11-15 the palm's position and pressure vary (below): pressure 0–1 scales the share 25–58 % and the decays ×1.5–0.5 | same |
| Natural harmonic | normal pluck plus a finger at the node for 40 ms, taking 70 % of the non-node partials per period | same |
| Release / dead note decay | 0.08 s / 0.025 s (fundamental) | same |
| Upstroke | 10 % softer than a downstroke | same |
| DI level | hard strum ≈ −10 dBFS peak, single note ≈ −18 dBFS, 0 dBFS = +12 dBu | same |

- B from `B = π³·E·d⁴ / (64·T·L²)` with steel (E ≈ 2·10¹¹ Pa), L = 0.648 m: plain 0.010"
  at 72 N ≈ 1.3·10⁻⁵, 0.013" at 68.5 N ≈ 4·10⁻⁵, 0.017" at 73.8 N ≈ 1.1·10⁻⁴ (own computation;
  the D'Addario EXL110 tensions 16.2 / 15.4 / 16.6 lb are **reported** by a retailer's listing,
  [zzounds](https://www.zzounds.com/item--DADEXL1107), 2026-12-18; the formula is
  **verified** in [Murray, USC](https://dornsife.usc.edu/sergey-lototsky/wp-content/uploads/sites/211/2023/06/Musical-string-inharmonicity-Chris-Murray.pdf)).
  A wound low E (core ≈ 0.43 mm, ~77 N) ≈ 1·10⁻⁴; a bass E (core ≈ 0.7 mm, ~180 N)
  ≈ 1.7·10⁻⁴ (**unverified**: core sizes from memory). No measured B per guitar string found
  (search 2026-12-18).
- An ideal plucked string, seen by a velocity-sensing (magnetic) pickup, gives a pulse pair
  per period with flat stretches between: the displacement at a point is a trapezoid. The
  model's DI waveforms look like that. **unverified**: textbook physics from memory
- The model's string moves like the ideal plucked string (two kinks travelling in opposite
  directions, Helmholtz motion): its shape, rebuilt from the waveguide loop, correlates
  0.980–0.999 with d'Alembert's solution at every eighth of a period, for each string of a
  guitar (0.981–0.998 with stiffness and losses, which round the corners). The excitation
  had a net slope (a moving string end) until 2026-11-15; now it has none. **verified**: own
  measurement, test `a_plucked_string_moves_as_two_travelling_kinks`, `tonecheck shape`,
  2026-11-15

### Pickups and brightness (2026-11-15)

- A pickup is a coil (inductance L) loaded by its own capacitance, the cable's and the
  input's: a resonant lowpass at 1/(2π√(LC)), falling 12 dB per octave above it. Elliott
  measured a Strat-type middle single coil at 6.0 kΩ, 2.4–2.6 H, 122 pF (another 180 pF),
  and humbuckers at 8.2–15.2 kΩ, 2.2–7.9 H, 30–47 pF. Cable adds 50–150 pF per metre. The
  resonance's Q is "at least 2–3 with a high impedance load"; with 1 MΩ loading a single
  coil's resonance "is very pronounced". **verified**: [Elliott, "Guitar Pickups", ESP,
  Sept. 2025](https://sound-au.com/articles/pickups.htm), read 2026-11-15
- From those values (own arithmetic, **unverified**): Strat coil with a 600 pF lead ≈ 3.7 kHz,
  with a short lead into a DI (~270 pF in all) ≈ 6 kHz; two coils in parallel halve L, so the
  resonance is √2 higher; humbuckers ≈ 2.2–4.3 kHz with a 600 pF lead, higher on a short one
- "The resonant frequency of a typical pickup lies in the 2.5 to 4.5 kHz region"; humbuckers'
  two coils in series give more inductance and "a warmer, less treble-heavy sound"; a pickup
  nearer the bridge stresses the high harmonics; a narrow pickup (as on a Strat) senses a
  short stretch of string and so has a more extended treble; two close sensing points (a
  humbucker's coils) cancel high harmonics. **reported**: [White, "Guitar Technology: Guide to
  Magnetic Pickups", Sound On Sound, Sept. 2008](https://www.soundonsound.com/techniques/guitar-technology),
  read 2026-11-15. A calculator page gives single coils 4–5 kHz, humbuckers 2–3 kHz
  ([diy-fever](https://diy-fever.com/software/pickup-resonant-peak-calculator/), illustrative,
  **reported**, 2026-11-15)
- Own measurement (clean excerpt of the S4 tests, DI vs GP8's DI, third-octave bands,
  loudness-matched; files kept on the owner's machine): neck humbucker at the
  old resonance −12.6 dB at 3–6 kHz and −23.4 dB at 6–12 kHz; the same humbucker at 4.5 kHz
  −7.0 / −16.5; Strat bridge + middle at 8.5 kHz −0.5 / +1.4. Partials 3–6 of low notes were
  15–24 dB weaker with the neck humbucker (its comb notch near the 4th partial); GP8's fall
  smoothly. Riff (bridge humbucker), above 4 kHz: −4 to −15 dB → +1 to −7 dB at 4.5 kHz.
  **verified**: own measurement, 2026-11-15
- GP8's tracks of the test excerpts: clean "Strat-Guitar" pickup setting 3; riff and lead
  "Classic-Guitar" setting 2; harmonics "Classic-Guitar" setting 0; bass "Sting-Bass" 2
  ([gp-rse-sound](gp-rse-sound.md)). That the settings count from the neck (so 3 =
  bridge + middle, 2 of a 3-way = bridge) is inferred from the listener hearing GP8's riff
  as the bridge pickup and from the fit above. **unverified**
- Open: the clean excerpt stays 10–17 dB above GP8 at 1–1.6 kHz with every pickup tried;
  a longer treble decay (× 1.6) overshoots the lead's attack by 6–9 dB.

### Acoustic guitars

Steel-string and nylon guitars (#344): the body, the string values and their sources are in
[acoustic-guitar-body](acoustic-guitar-body.md).

### Snarl

Why the model sounded "snarly" (like a clipping mic) and what fixed it, measured against
sampled guitars: [guitar-snarl](guitar-snarl.md).

### Humanizing (since 2026-11-15; all values judgement, **unverified**)

`crates/guitar/src/hand.rs`: each stroke of the picking hand is drawn once (shared by every
string of a strum) as slow drift (a smooth random curve: timing over 2.5 s, strength over 4 s,
pick and palm position over 3 s, angle, depth and palm pressure over 5 s) plus scatter per
stroke (triangular distribution). No study measures these for guitarists
([string-synthesis-research](string-synthesis-research.md), dead ends); the sizes aimed at a
tight, practised player and are for the ears to judge. Since 2026-12-13 (#586, the owner's
choice after listening, #570) the timing is 2.9× looser and each track's player sits at a
constant offset, so doubled parts are ~5 ms apart at 100 %; each track's humanize amount
(0–100 %, default 50 %; #606, first a song-wide setting, #586) scales every row below, and
the values are those at 100 %. Every other instrument has a smaller humanizer with the same
timing and strength sizes, plus chord strum or roll and note length
(`crates/playback/src/humanize.rs`; same status: judgement, unverified).

| What | Drift | Per stroke | Effect in the string |
|---|---|---|---|
| Timing | ±8.7 ms (was ±3 ms) | ±4.35 ms (was ±1.5 ms) | when the note starts |
| Where the player sits (#586) | constant per track, ±7.5 ms evenly: two tracks 5 ms apart on average | | when the note starts |
| Strength | ±4 % | ±6 % | velocity |
| Pick position | ±7 % | ±6 % | the pluck's comb (pulse width) |
| Pick angle (from square) | 10° ± 6° | ±5° | contact width ×(1 + 0.8 sin), level ×(1 − 0.25 sin), scrape ×(1 + 3 sin), relative to 10° |
| Pick depth (0–1) | 0.5 + 0.6 (v − 0.65), ±0.1 | ±0.12 | level ×(0.75 + 0.5 d), contact width ×(1.2 − 0.4 d), old vibration kept 0.12 (1.5 − d) |
| Palm position | ±12 % | ±8 % | the palm shelf's corner c/(8x) |
| Palm pressure (0–1) | 0.5 ± 0.12 | ±0.1 | shelf share and palm decay (above) |
| Note end | | ±8 ms (at most 10 % of the note) | release |
| Vibrato | | depth ±20 %, rate ±10 % | 0.3 semitones, 5.5 Hz on average |
| Accent | | | bar's first beat +5 %, other beats +2 %, off-beat upstrokes −4 % |
| Fretting pressure (since 2026-12-13, #569) | | 0–4 cents sharp, 2 on average; fretted notes only, keyed to the note's time | pitch |

Strums: about 4.5 ms per string crossed (÷ (0.6 + 0.6 v), and ÷ the stroke's speed factor,
±15 %), at most 30 % of the time to the next stroke on the grid; strength falls 8 % across a
downstroke, 20 % across an upstroke; unmarked strums start 30 % of their length before the
beat. Marked brushes last as written (Guitar Pro stores the length in ticks,
[gp-file-format](gp-file-format.md)); arpeggio marks 40 ms per string. Fingerstyle chords:
each finger ±11.6 ms (was ±4 ms), ±6 % strength, ±8 % position, ±0.1 depth around the beat's draw.

### Model techniques (sources from memory, **unverified**)

- Single-delay-loop waveguide / extended Karplus–Strong (Jaffe & Smith 1983; Karjalainen,
  Välimäki & Tolonen 1998): loss filter in the loop, fractional delay for tuning, pluck and
  pickup position as comb filters.
- Dispersion: since 2026-12-17 a cascade of second-order allpasses designed from the stiff
  string's group delay, one section per 2π of phase, up to 7 kHz (Abel & Smith, "Robust design
  of very high-order allpass dispersion filters", DAFx-06: a pole-zero pair in allpass form
  adds exactly 2π to the integral of group delay, so the band is split into sections, giving a
  cascaded-biquad filter; **verified** that the paper and the principle exist:
  [DAFx archive](https://dafx.de/paper-archive/details/FxpIAYIVGkUKoqVYzYCHQg),
  [PASP, Dispersion filter design](https://ccrma.stanford.edu/~jos/pasp/Dispersion_Filter_Design.html),
  search 2026-12-17; the section bandwidths are our own choice). A wound low E needs ~18
  sections, plain trebles 0–3. Before: two first-order allpasses fitted near 2.5 kHz, which
  left the partials above ~3 kHz nearly harmonic: see [guitar-snarl](guitar-snarl.md).
- Lagrange interpolation (5th order since 2026-12-18) for time-varying delays (smooth under
  modulation, unlike a Thiran allpass, which has transients when its delay changes).

### Golpe and pick scrape (golpe 2026-12-25, #185: judgement, **unverified** by ear; pick scrape 2026-12-29, #825: chosen by ear)

- **Golpe:** filtered noise that dies in 12 to 20 ms plus two decaying resonances of the top: 98 and
  187 Hz for the thumb, 196 and 410 Hz for a finger. Peak 0.16 at full velocity.
- **Pick scrape:** a clean burst per winding with noise on top sounds like a sine wave or a finger
  on the string, not like a pick (owner, by ear, 2026-12-29, #825). What real ones look like (own
  measurement, 2026-12-29, **verified** for these recordings: Freesound
  [161082](https://freesound.org/s/161082/), [334085](https://freesound.org/s/334085/),
  [699014](https://freesound.org/s/699014/), previews, only measured, not used in Taktloft):
  - a glide with many harmonics whose lines are grainy and broken up, at about 1 to 1.5 kHz for the
    lowest; in 334085 a second, faint line at the bottom goes the other way. That fits the piece of
    string on the bridge's side of the pick and the one on the nut's side (**our reading**);
  - dense noise between the lines up to 5–7 kHz; 300–2000 Hz holds as much energy as 2–4 kHz;
    spectral flatness from 0.8 to 6 kHz is −8 to −10 dB (the old sound: −11 to −13).
  - Finger noise on wound strings: harmonics and level proportional to the speed, plus steady
    lines from the string's longitudinal modes (Pakarinen, Penttinen, Bank, JASA 2007,
    [abstract](https://research.aalto.fi/en/publications/analysis-of-handling-noises-on-wound-strings/),
    2026-12-29, **reported**; full text not read).
  - **Built (the owner's choice of three, by ear):** about 260 clicks of noise a second at uneven times
    (±65 %) and strengths, a hand that moves unevenly, and rubbing at 0.35 of a light to middling click;
    all of it rings in a delay line (0.91 left each time round) tuned from 3.5 to 17.5 times the open
    string's pitch. The clearer version (less rubbing) and the dirtier one were not taken. The glide
    stands 17 dB (clean) and 13 dB (distorted) out of the noise. Louder noise over the old clean
    bursts, up to +9 dB, was a dead end.

### Measurements (own, 2026-11-11; `tonecheck tuning`, `tonecheck bench`, ADR 0005)

- Tuning, 6/8-string guitar and 5-string bass, frets 0–24: largest error 0.02 cents, because
  the loop delay subtracts the loss filter's and allpasses' phase delay at the fundamental.
  **verified**: own measurement (the estimator finds sines detuned by −23 and +17.5 cents to
  within 0.1)
- Cost: median 0.14 % of a 128-frame block for the étude's parts; 1.0 % with all 8 strings of
  an 8-string sounding (≈ 0.12 % per string); 0 allocations. **verified**: own measurement.
  With the high-order dispersion filter (2026-12-17): median 0.43 %, 1.95 % with 8 strings
  (≈ 0.24 % per string), 0 allocations; with the shelf loss and 5th-order Lagrange
  (2026-12-18) median 0.47 %, ≈ 0.27 % per string; tuning still within 0.02 cents.
  **verified**: own measurement, single runs on a shared container
- WebAssembly (`opt-level = "s"`, LTO, stripped): engine + score compiler + étude 135 KB
  (59 KB gzipped). **verified**: own measurement
- Loudness for the listening test: ITU-R BS.1770 K-weighting at 48 kHz with the standard's
  biquad coefficients, 400 ms blocks, −70 LUFS absolute and −10 LU relative gates; a 997 Hz
  full-scale sine in one channel reads −3.01 LUFS. **verified**: own test against the
  standard's reference value (coefficients from memory, confirmed by that test)

### First listening test (own, 2026-11-13; ADR 0005)

- One listener, five 8-bar excerpts, blind against GP8: mean realism
  12 (amped) and 4 (DI) out of 100 for the model, 54–55 and 37 for GP8. Notes: many notes
  "almost produce no sound", palm mutes inaudible, harmonics "super fake". **verified**: the
  listener's results file, 2026-11-13
- Measured on the aligned, loudness-matched DI files: our DI is more than 25 dB below GP8's
  in 20–35 % of 20 ms windows in the riff, lead and bass excerpts, in none of the clean part
  or the harmonics. **verified**: own measurement, 2026-11-13
- Causes found in the code (not yet fixed): (1) a note's release, scheduled at its written
  end, lands after the next note's jittered start on the same string and damps the new note
  (T60 80 ms); (2) palm mutes move the excitation to 3.5 cm from the bridge, which makes it
  mostly highs, and the palm damping (T60 0.05 s above 4 kHz) removes them. **verified**: code
  reading and the measurement above, 2026-11-13
- The clean excerpt, which neither bug touches, still rated 9 (amped) and 19 (DI) against
  61–68 and 49: the model is far from a sampled guitar there too. **verified**: results file

### Retest after the fixes (own, 2026-11-13 evening; ADR 0005)

- Same listener and excerpts, release and palm-mute bugs fixed: model 31 (amped) and 42 (DI)
  against GP8's 51 and 62. DI per excerpt: clean 47/62, riff 47/61, lead 44/53, bass 63/76,
  harmonics 9/57. **verified**: the listener's results file
- Listener's notes: palm mutes "still decay too fast" (should damp a little and keep a chuggy
  sustain); harmonics "like an 8-bit video game sound". **verified**: results file

### Fourth listening test: humanizing (own, 2026-11-15; ADR 0005)

- Same listener, five excerpts; new (humanized) / old / GP8 DI. DI means 53.2 / 53.2 / 56.2,
  amped (all through our amp) 61.6 / 63.4 / 67.8. Humanizing: no audible difference. Clean
  amped 57 / 55 / 78, the largest gap. **verified**: the listener's results files
- Notes: ours sound like the neck pickup, GP8 like the bridge; clean "too dark", GP8 "bright
  … as the steel strings of an electric guitar usually produce". **verified**: results files

### In the player (2026-11-16)

- Guitars and basses play on `GuitarInstrument` (`crates/player/src/guitar.rs`), mono DI to
  both channels, with `GUITAR_GAIN` 0.78 so the DI's RMS lands within about 1 dB of the same
  riff on the SoundFont (repeat-close test file: -38.7 vs -37.8 dBFS RMS with the gain at
  1.0 before the change; one file, a rough match, to adjust by ear). **verified**: `audiocheck
  transport --offline`, 2026-11-16
- Render cost: 16 guitar tracks on 7 workers, 128-frame blocks: median 3.3 %, 99 % 7.6 % of
  real time; worst block 190 % in one run (scheduling jitter on a shared 4-core container;
  not reproduced as an engine cost; recheck on the target machines). 0 allocations on the
  audio thread. **verified**: same tool
- Timing: guitar events and SoundFont notes come from the same performance, so they agree
  within a frame (tests in `crates/player/src/tests.rs`: repeats, speed, tempo ramps, loop).

### Doubled parts: two tracks playing the same riff (2026-12-13, #569, #570)

Measured on the étude's riffs rendered as two tracks (`crates/guitar/src/doubling.rs` keeps the
regression test; the measuring harness was a throwaway). **verified** (own measurement):
- Before #569, every track was the same instrument (exact equal temperament, same string
  values, same pick-noise sequence, seeded by string number) and only the humanizer seed
  differed. Two tracks' notes started 1.5–1.9 ms apart on average, at most ~4 ms.
- Magnitude-squared coherence within a note (12 frames of 2048 at 48 kHz, ≈ 130 ms) was
  0.9–0.99 from 60 Hz to 8 kHz: the sum is one guitar through a comb filter (first notch at
  1/(2τ) ≈ 280 Hz for τ ≈ 1.8 ms), re-placed on every note: heard as phasing.
- A constant delay (4.7 ms) or allpass on one track leaves coherence unchanged (as it must:
  coherence is invariant under a linear time-invariant filter of one signal). Dead end for
  "a random phase shift per track".
- Fixes, palm-muted riff, 2–8 kHz: own pick noise alone changes nothing (the noise is too
  quiet); per-track instrument variation (±3 cents per string, decay ±12 %, treble decay
  ±15 %, inharmonicity ±15 %, pick position habit ±8 %) plus fretting pressure: 0.82 → 0.19–0.55
  over six seed pairs (one instrument played twice: 0.60–0.70). The 0.4–2 kHz mids stay
  ≈ 0.8: even ±10 cents (out of tune) leaves 0.85 there, because a short note doesn't last
  long enough for a detune to drift; what's left is set by the timing (#570).
- Variation amounts are judgement (a tuner's accuracy and a guitar's intonation), **unverified**.

From outside (searched 2026-12-13):
- Delays under ~10–15 ms summed with the original are heard as flanging or comb colouring;
  chorus ~8–40 ms; electronic doubling ~0–35 ms, many prefer 20–30 ms; it is the notches
  moving that makes flanging audible; doubled parts summed to mono flange almost whatever the
  delay. **reported**: [Sweetwater InSync, ADT and doubling articles](https://www.sweetwater.com/insync/realistic-vintage-adt-effect-with-plug-ins/),
  [Logic Pro manual, Modulation Delay](https://help.apple.com/logicpro/mac/10.4/en.lproj/lgsic0d2cc54.html),
  [Sound On Sound, plug-in delay effects](https://www.soundonsound.com/techniques/using-your-plugin-delay-effects),
  [Wikipedia, Flanger](https://wikipedia.com/wiki/Flanger)
- Musicians playing one part together are 24–49 ms apart (SD of onset asynchrony; string
  trio 49 ms at 79 bpm, wind trio 32 ms at 88 bpm; string quartets 24–28 ms at 157 bpm; less
  at faster tempi). **reported**: [Wing et al. 2014, Frontiers in Psychology](https://www.frontiersin.org/journals/psychology/articles/10.3389/fpsyg.2014.01115/pdf),
  citing Rasch 1979
- Dead end: no measurement of the timing between double-tracked guitar takes found.
- Listening (owner, 2026-12-13, #570): examples with the two tracks on average 5, 10, 25 and
  40 ms apart (the humanizer's timing scaled 2.9, 5.8, 14.4 and 23.1×; maxima 9.1, 18.3,
  45.7, 73.1 ms) and a constant 10 ms offset. Chosen: 5 ms of humanized timing plus a 5 ms
  constant offset (#586). Judgement, **unverified** beyond one listener.

## Open questions

- Which of the guesses above matter to the ear? (retest after the two fixes, then tuning by
  ear: plan in ADR 0005)
- Sampled pick excitation (plan §12.3): needs recordings of pick attacks.
- Not modelled: second polarization (beating), neck resonance and an electric's body, fret buzz, finger and
  pick noise on slides, sympathetic strings, whammy bar, pickup nonlinearity, hum and noise.

## Changelog

- 2026-11-11: created in spike S4
- 2026-11-13: first listening test; the palm-mute pluck position marked wrong; two bugs
- 2026-11-13: retest results; values recalibrated (decays from Paté et al., tone against a sampled DI), palm damper, harmonic touch, contact width, per-stroke variation
- 2026-11-15: string motion checked against the ideal plucked string; excitation without
  net slope; per-stroke variation moved from the string to the hand (humanizing table)
- 2026-11-15: fourth listening test; pickups and brightness (Strat-style pickups, DI-like
  resonances; Elliott and Sound On Sound as sources)
- 2026-11-16: wired into the player (guitar tracks play on the guitar engine); level and render cost measured
- 2026-12-13: doubled parts (#569): coherence of two tracks measured, per-track instrument variation and fretting pressure, timing research for #570
- 2026-12-13: humanizing looser by default and scaled by the song's humanize amount (#586): timing ×2.9, a constant offset per track; humanizing table updated
- 2026-12-14: humanize amount per track, default 50 %, for every instrument (#606): the guitar rows above are unchanged at 100 %; other instruments humanize timing, strength, strum or roll and length with the same drift and scatter sizes
- 2026-12-17: acoustic guitars (#344) moved to their own note, [acoustic-guitar-body](acoustic-guitar-body.md); "Not modelled" corrected (acoustic bodies are)
- 2026-12-17: snarl measured and explained (treble locked to the fundamental); dispersion filter replaced by a high-order design (Abel & Smith); cost updated
- 2026-12-18: snarl stage 2: shelf-shaped loss filter (decay times measured against sampled guitars), 5th-order Lagrange, plain strings' stiffness per gauge; dispersion design limit and its cost measured; Snarl section moved to [guitar-snarl](guitar-snarl.md)
- 2026-12-25: golpe and pick scrape added (#185)
- 2026-12-29: pick scrape: the first sound judged wrong by ear, real recordings measured, a new one chosen (#825)

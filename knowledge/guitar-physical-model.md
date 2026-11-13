---
updated: 2026-11-13
area: sounds, audio
---

# Guitar physical model: parameters and measurements

**Summary:** What the built-in string model (spike S4, `crates/guitar`) assumes about real
guitars and basses, and what we measured about it. The physical values (decay times,
inharmonicity, pick and pickup positions, pickup resonance, DI level) are informed guesses
from textbook physics, not measured on instruments; the blind listening test (ADR 0005) is
where they get checked. Measured: tuning within 0.02 cents, ~0.12 % of a 128-frame block per
sounding string, 135 KB as WebAssembly.

**Used by:** [ADR 0005](../docs/adr/0005-guitar-sound.md), `docs/PLAN.md` §12.3,
`crates/guitar/src/lib.rs` (`Setup::strings`), `crates/guitar/src/string.rs`

**Related:** [nam-inference](nam-inference.md) (the amp after the DI),
[gp-file-format](gp-file-format.md) (how techniques are encoded in the scores we play)

## Findings

### Assumed instrument values (all **unverified**: chosen by reasoning, to be tuned by ear)

| Value | Guitar | Bass |
|---|---|---|
| Scale length | 0.648 m (25.5"); 0.686 m for 8 strings | 0.864 m (34") |
| Fundamental decay to −60 dB, open string | 10 s at E2, ∝ f^−0.6 (≈ 2.2 s at 1 kHz) | 14 s at E1, ∝ f^−0.6 |
| Decay at 4 kHz | 0.35 s wound (below G3), 0.9 s plain | 0.25 s (roundwound) |
| Inharmonicity B, open string, ∝ 1/length² when fretted | 1.0e-4 wound, 1.5e-5 plain | 1.7e-4 |
| Pluck position from the bridge | 0.09 m (pick), also when palm-muted (until 2026-11-13 a palm mute moved it to 0.035 m, which made palm mutes nearly silent) | 0.12 m (finger) |
| Pickup position(s) | bridge humbucker 0.032 + 0.050 m, neck humbucker 0.145 + 0.163 m, single coils 0.04 / 0.16 m | 0.125 m (neck), 0.04 m (bridge) |
| Pickup + cable resonance (lowpass) | humbucker 3.0 kHz Q 1.6; single coil 4.5 kHz Q 2.2 | 2.5 kHz Q 1.2 |
| Palm mute / release / dead note decay | 0.3 s / 0.08 s / 0.025 s (fundamental) | same |
| DI level | hard strum ≈ −10 dBFS peak, single note ≈ −18 dBFS, 0 dBFS = +12 dBu | same |

- B from `B = π³·E·d⁴ / (64·T·L²)` with steel (E ≈ 2·10¹¹ Pa), a 0.010" plain string at
  ~72 N gives ≈ 1.3·10⁻⁵; a wound low E (core ≈ 0.43 mm, ~77 N) ≈ 1·10⁻⁴; a bass E (core
  ≈ 0.7 mm, ~180 N) ≈ 1.7·10⁻⁴. **unverified**: formula and string data from memory, not
  looked up
- An ideal plucked string, seen by a velocity-sensing (magnetic) pickup, gives a pulse pair
  per period with flat stretches between: the displacement at a point is a trapezoid. The
  model's DI waveforms look like that. **unverified**: textbook physics from memory

### Model techniques (sources from memory, **unverified**)

- Single-delay-loop waveguide / extended Karplus–Strong (Jaffe & Smith 1983; Karjalainen,
  Välimäki & Tolonen 1998): loss filter in the loop, fractional delay for tuning, pluck and
  pickup position as comb filters.
- Dispersion with a cascade of first-order allpasses (the "tunable dispersion filter" idea of
  Rauhala & Välimäki); we fit the coefficient numerically per fret instead of using their
  closed-form design.
- Lagrange interpolation for time-varying delays (smooth under modulation, unlike a Thiran
  allpass, which has transients when its delay changes).

### Measurements (own, 2026-11-11; `tonecheck tuning`, `tonecheck bench`, ADR 0005)

- Tuning, 6/8-string guitar and 5-string bass, frets 0–24: largest error 0.02 cents, because
  the loop delay subtracts the loss filter's and allpasses' phase delay at the fundamental.
  **verified**: own measurement (the estimator finds sines detuned by −23 and +17.5 cents to
  within 0.1)
- Cost: median 0.14 % of a 128-frame block for the étude's parts; 1.0 % with all 8 strings of
  an 8-string sounding (≈ 0.12 % per string); 0 allocations. **verified**: own measurement
- WebAssembly (`opt-level = "s"`, LTO, stripped): engine + score compiler + étude 135 KB
  (59 KB gzipped). **verified**: own measurement
- Loudness for the listening test: ITU-R BS.1770 K-weighting at 48 kHz with the standard's
  biquad coefficients, 400 ms blocks, −70 LUFS absolute and −10 LU relative gates; a 997 Hz
  full-scale sine in one channel reads −3.01 LUFS. **verified**: own test against the
  standard's reference value (coefficients from memory, confirmed by that test)

### First listening test (own, 2026-11-13; ADR 0005)

- One listener, five 8-bar excerpts from the band's songs, blind against GP8: mean realism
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

## Open questions

- Which of the guesses above matter to the ear? (retest after the two fixes, then tuning by
  ear: plan in ADR 0005)
- Sampled pick excitation (plan §12.3): needs recordings of pick attacks.
- Not modelled: second polarization (beating), neck and body resonance, fret buzz, finger and
  pick noise on slides, sympathetic strings, whammy bar, pickup nonlinearity, hum and noise.

## Changelog

- 2026-11-11: created in spike S4
- 2026-11-13: first listening test; the palm-mute pluck position marked wrong; two bugs

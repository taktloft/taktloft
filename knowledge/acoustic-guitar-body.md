---
updated: 2026-12-18
area: sounds, audio
---

# Acoustic guitar body: modes, method and string values

**Summary:** A guitar body's sound below ~1 kHz is a few modes: the air mode A0 near 100 Hz
and the top's first mode T(1,1) near 190–230 Hz (coupled, both strong), then plate modes to
~800 Hz (measured on a steel-string folk guitar: 103, 188, 203, 262, 315, 385, 481, 749 Hz).
Taktloft's acoustic guitars (#344) read the strings at the bridge and run them through a
filter bank at those frequencies; Qs, gains and the bronze and nylon string values are
judgement, for the owner's ears. No measured body Qs or string decay times were found.

**Used by:** [`docs/plan/sound.md`](../docs/plan/sound.md) §12.3, `crates/guitar/src/body.rs`,
`crates/guitar/src/lib.rs` (`acoustic_string`)

**Related:** [guitar-physical-model](guitar-physical-model.md) (the string model and the
electric guitar's values), [string-synthesis-research](string-synthesis-research.md),
[sound-content-licences](sound-content-licences.md) (why no recorded body response),
[guitar-snarl](guitar-snarl.md) (decay shape and stiffness measured against sampled guitars)

## Findings

### From outside

- Steel-string folk guitar (Gibson Hummingbird, strings at tension), modes: 59 Hz (bending,
  radiates little), 103 (breathing: plates coupled to the Helmholtz air mode), 188 and 202/203
  (top and sound-hole air in phase; the page gives both 202 and 203), 223 (second bending), 231,
  262 (0,1), 315 (1,0), 385 (back (0,2)), 481 (back (1,1)), 749 Hz ((1,2) top + (1,3) back).
  Modes up to ~203 Hz "contribute very strongly" to radiation, 223–315 "significantly", higher
  "much less". No Qs given. **verified**: [Russell, modal analysis of an acoustic folk
  guitar](https://www.acs.psu.edu/drussell/guitars/hummingbird.html) (page dated 1998), read
  2026-12-17
- Guitars generally: the first two sound-pressure resonances come from the top's first mode
  coupled to the cavity's Helmholtz resonance, typically 90–120 Hz and 170–250 Hz; one guitar
  103 and 198 Hz with an antiresonance near 126.5 Hz between them in the bridge mobility.
  Richardson et al. measured the air cavity splitting the top resonance into peaks near 100 and
  230 Hz; a Spanish guitar's A0 near 98 Hz, its T(1,1) near 200 Hz; a second top mode around
  240–300 Hz. "Most guitars tend to have three strong resonances in the 100–200 Hz region";
  higher modes radiate less but "add spectral features ('colour')". **reported**: search
  summaries of [Richardson, Johnson, Joslin, Perry, "Mode placement in guitars revisited"
  (IOA)](https://www.ioa.org.uk/system/files/proceedings/be_richardson_hr_johnson_ad_joslin_ia_perry_mode_placement_in_guitars_revisited.pdf),
  [Perry, PhD thesis, Cardiff 2015](https://orca.cardiff.ac.uk/id/eprint/70916/1/2015PerryIAphd.pdf)
  and a DAGA 2021 paper; [UNSW, Resonant guitar modes](https://www.phys.unsw.edu.au/music/guitaracoustics/modes.html)
  read 2026-12-17
- Modal synthesis (a sum of second-order resonators) suits a body with few long-ringing modes
  and gets costly mode by mode; commuted synthesis swaps string and body (both near linear)
  and puts the body's response into the excitation; the least-damped modes can be kept as
  separate resonators. Rau & Smith (ISMA 2019) fitted a resonator guitar's bridge admittance
  with a parallel bank of second-order modal filters for a waveguide string. **reported**:
  [Smith, PASP, Commuted synthesis](https://ccrma.stanford.edu/~jos/pasp05/Commuted_Synthesis_Strings.html),
  [Body resonators](https://ccrma.stanford.edu/~jos/jnmr/Body_Resonators.html),
  [Rau & Smith 2019](https://ccrma.stanford.edu/~mrau/papers/ISMA2019_Rau_Smith.pdf), search
  summaries 2026-12-17
- Nylon, gut and other polymer strings damp strongly (viscoelastic); fluorocarbon strings
  decay slower than nylon at the same loss modulus because of higher tension and density and
  a smaller diameter. Nylon's Young's modulus rises about 3× from unstressed to stressed.
  **reported**: search summaries of an Acoustical Science and Technology paper (J-STAGE
  ast 44(3) E2244) and string patents, 2026-12-17


### Decay against a sampled guitar (own measurement, 2026-12-17, **verified**)

One strummed open G chord, model vs MuseScore General's steel-string guitar (GM 25), band
levels relative to their peak. Before the change the model's 6–16 kHz band was −19 dB at
150 ms and −34 dB at 300 ms against the sample's −7 and −14: the "spike that dies fast" the
owner heard on every strum. Two causes: a treble decay given at 4 kHz, below which a one-pole
loss filter falls ever steeper, and the loop's Lagrange interpolator, which loses up to
0.23 dB at 8 kHz and 1.1 dB at 12 kHz per period (own computation; it is a lowpass strongest
at half-sample fractions), i.e. up to ~75 dB/s at 8 kHz on a high E. The acoustic strings now
give their treble decay at 8 kHz and the loss filter makes up for the interpolator there
(the electric DI keeps both, as tuned by ear; its output is unchanged, checked bit for bit).
After: 6–16 kHz −9 / −15 / −28 dB at 150 / 300 / 600 ms (sample −7 / −14 / −28); 3–6 kHz
a little longer than the sample (−9 vs −11 dB at 300 ms).

### Our model

`crates/guitar/src/body.rs`: steel-string and nylon guitars read each string at the bridge (its
slope there, i.e. the force on the bridge) instead of through a pickup, and the strings' sum
goes through a body filter: a chain of resonant peaks at mode frequencies, a highpass below
the air mode, broad treble bands and a lowpass. Chosen over a convolved body response (needs a
recorded body, i.e. licensed content) and commuted synthesis (folds the body into the
excitation, which our parametric pick doesn't have).

Above ~900 Hz most of the force (70 %) goes through a **dense part** instead of straight
through: a small feedback delay network (eight lines of 1.3–5.4 ms, Hadamard mix, damping to
T60 60 ms at low and 20 ms at high frequencies), a statistical stand-in for the hundreds of
overlapping body modes there. Reasoning: a body mode with Q ≈ 40 rings T60 ≈ 2.2·Q/(π·f), about
45 ms at 2 kHz and 15–20 ms at 6 kHz (own arithmetic, **unverified** Q). Without it the click a
plain string's corner makes at the bridge each period reached the output unblurred, one cause
of the "snarl" (measurements in [guitar-physical-model](guitar-physical-model.md), "Snarl").
Cost: tiny next to the strings.

Our values (judgement, **unverified**, for the owner's ears):

| Value | Steel-string | Nylon |
|---|---|---|
| Scale | 0.645 m | 0.650 m |
| Fundamental T60, open E2, ∝ f^−0.4 across strings | 10 s (was 7 s until the owner heard the decay as too fast, 2026-12-17; electric 12 s) | 7 s (was 5 s) |
| Treble T60, level above a loss shelf at 2.5 kHz ([guitar-snarl](guitar-snarl.md), 2026-12-18; before: given at 8 kHz with a one-pole loss, which kept 1.5–3 kHz ringing 4–7 s) | 0.6 s wound, 1.0 s plain | 0.65 s (was 0.4 s at 8 kHz) |
| Inharmonicity B | 1.2e-4 wound E, A, D; 3e-5 wound G; plain B 6e-5, E 2e-5 (12–53 set, own computation from gauge and tension) | 2e-5 wound (soft core); plain G 8e-5, B 4e-5, E 2e-5 (E ≈ 4 GPa, **unverified**) |
| Pluck position | 0.12 m | 0.14 m, fingers with nails (narrower contact, a little click) |
| Body peaks (Hz, Q, dB) | 102/18/+9, 190/22/+10, 225/26/+5, 262, 315, 385, 481, 580, 749 (Q 24–30, +2–4 dB); broad 1.2 kHz +4, 2.7 kHz +10 (Q 1), 5 kHz +7; air shelf +6 dB at 8 kHz | 98/16/+9, 200/20/+9, 245/22/+4, 290, 390, 460, 540, 680, 850 (Q 18–24, +1.5–3 dB); broad 1.4 kHz +3, 2.8 kHz +6, 4.5 kHz +5; air shelf +4 dB at 7 kHz |
| Highpass, lowpass | 80 Hz, 18 kHz | 75 Hz, 13 kHz |
| Level | RMS of the demo equal to the same notes on the electric DI (gain 0.55) | within 0.3 dB (gain 0.71) |

Own measurement (`tonecheck acoustic`, third-octave long-term spectra relative to the loudest
band, **verified**): after the loss shelf (2026-12-18) the demos had lost 2–5 dB at 1–5 kHz,
and the owner asked for a "crystal clear", present treble. Since then the steel-string demo
is −12 dB at 2 kHz, −9 at 2.5 kHz, −16 at 4 kHz, −30 at 8 kHz, −36 at 12.5 kHz (the 2026-12-17
version: −13, −10, −18, −37, −45); the nylon demo −17, −14, −18, −34, −39 (was −16, −15, −23,
−44, −55). The brightness is judgement, set to the owner's ears.

## Dead ends

- No table of steel-string T(1,1) across instruments, no Q values for body modes and no
  measured decay times of bronze or nylon strings found (searches 2026-12-17).
- WebFetch of the UNSW modes page gives notation and qualitative statements only, no
  frequencies (2026-12-17).

## Open questions

- Do the body Qs and gains, the shorter decays and the nylon treble sound right? The owner's
  listening against Guitar Pro 8's acoustic guitars decides (#344).
- Not modelled: the second string polarization, sympathetic strings through the bridge, the
  sound-hole's directivity, a microphone's distance and room.

## Changelog

- 2026-12-18: brighter on the owner's request (presence bands, air shelf, higher lowpass); spectra re-measured
- 2026-12-18: loss shelf at 2.5 kHz with level treble decay, per-string stiffness of the plain strings (owner still heard a little snarl; [guitar-snarl](guitar-snarl.md))
- 2026-12-17: longer decays, treble decay at 8 kHz, interpolator loss made up for, brighter (owner: strums spike and die too fast); decay measured against a sampled guitar
- 2026-12-17: dense part of the body (FDN above 900 Hz) after the owner heard a "snarl"
- 2026-12-17: created for #344 (body modes, method, string values; split from
  guitar-physical-model)

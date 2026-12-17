---
updated: 2026-12-17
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
[sound-content-licences](sound-content-licences.md) (why no recorded body response)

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
| Fundamental T60, open E2, ∝ f^−0.4 across strings | 7 s (the body takes energy; electric 12 s) | 5 s |
| T60 at 4 kHz | 0.45 s wound, 0.9 s plain | 0.18 s wound, 0.14 s plain |
| Inharmonicity B | 1.2e-4 wound, 2e-5 plain (12–53 set: heavier, tighter) | 2e-5 wound (soft core), 4e-5 plain (thick trebles) |
| Pluck position | 0.12 m | 0.14 m, fingers with nails (narrower contact, a little click) |
| Body peaks (Hz, Q, dB) | 102/18/+9, 190/22/+10, 225/26/+5, 262, 315, 385, 481, 580, 749 (Q 24–30, +2–4 dB); broad 1.2 kHz +3, 2.5 kHz +6, 4.5 kHz +5 | 98/16/+9, 200/20/+9, 245/22/+4, 290, 390, 460, 540, 680, 850 (Q 18–24, +1.5–3 dB); broad 1.4 kHz +2, 2.6 kHz +3 |
| Highpass, lowpass | 80 Hz, 11 kHz | 75 Hz, 7 kHz |
| Level | RMS of a demo equal to the same notes on the electric DI (±0.1 dB; gain 0.77) | same (gain 0.98) |

Own measurement (`tonecheck acoustic`, third-octave long-term spectra, 2026-12-17,
**verified**): relative to its loudest band, the steel-string demo is −13 dB at 2–2.5 kHz and
−22 dB at 4 kHz (electric DI of the same notes −9.5 and −23); the nylon demo −20 to −22 dB at
2–2.5 kHz and −31 dB at 4 kHz.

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

- 2026-12-17: dense part of the body (FDN above 900 Hz) after the owner heard a "snarl"
- 2026-12-17: created for #344 (body modes, method, string values; split from
  guitar-physical-model)

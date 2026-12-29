---
updated: 2026-12-29
area: sounds
---

# Pick scrape: what real ones look like, and ours

**Summary:** A real pick scrape is a grainy, broken-up glide with many harmonics in dense noise up to
5–7 kHz. Ours makes uneven clicks of noise ring in a short delay line tuned to the piece of string
between the pick and the bridge; the owner chose it by ear out of three (#825).

**Used by:** `crates/guitar/src/noises.rs` (`Scrape`)

**Related:** [guitar-physical-model](guitar-physical-model.md) (the strings and the golpe),
[gpif-notation-marks](gpif-notation-marks.md) (how Guitar Pro stores it; it doesn't play it)

## Findings

- Three real scrapes (Freesound [161082](https://freesound.org/s/161082/),
  [334085](https://freesound.org/s/334085/), [699014](https://freesound.org/s/699014/); previews, only
  measured, not used in Taktloft). **verified** for these: own measurement, 2026-12-29
  - The glide has many harmonics, whose lines are grainy and broken up, the lowest at about 1 to
    1.5 kHz. In 334085 a second, faint line at the bottom goes the other way. That fits the piece of
    string on the bridge's side of the pick and the one on the nut's side (**our reading**).
  - Dense noise between the lines up to 5–7 kHz; 300–2000 Hz holds as much energy as 2–4 kHz;
    spectral flatness from 0.8 to 6 kHz is −8 to −10 dB.
- Finger noise on wound strings: harmonics and level proportional to the speed, plus steady lines from
  the string's longitudinal modes. **reported**: Pakarinen, Penttinen, Bank, JASA 2007,
  [abstract](https://research.aalto.fi/en/publications/analysis-of-handling-noises-on-wound-strings/),
  2026-12-29 (full text not read)

## What we built (2026-12-29, #825; chosen by ear)

- About 260 clicks of noise a second at uneven times (±65 %) and strengths, from a hand that moves
  unevenly, and rubbing between them (0.35; clicks go from 0.25 to 2).
- All of it rings in a delay line (0.91 left each time round) tuned from 3.5 to 17.5 times the open
  string's pitch.
- The glide stands 17 dB (clean) and 13 dB (distorted) out of the noise. The two versions not taken: a
  clearer one (21 and 15 dB) and a dirtier one (12 and 10 dB).

## Dead ends

- A clean burst per winding with noise on top (flatness −11 to −13 dB): sounds like a sine wave or a
  finger on the string, not like a pick; also with the noise up to 9 dB louder.
- Noise alone, without an audible pitch.

## Changelog

- 2026-12-29: created; the section was in [guitar-physical-model](guitar-physical-model.md)

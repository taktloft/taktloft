---
updated: 2026-12-18
area: sounds, audio
---

# Guitar model: the snarl

**Summary:** The owner heard the string model (electric DI and acoustics) as "snarly", like
an acoustic recorded through a clipping mic (#344, #213). Measured against sampled guitars it
had two causes: the treble pulsed once per period (partials above ~3 kHz nearly harmonic;
fixed 2026-12-17 by a high-order dispersion filter), and the upper mids rang on for 4–8 s
while the top died in 0.3 s, where real strings decay in about 1–3 s from ~1.5 kHz up (fixed
2026-12-18 by a shelf-shaped loss filter, 5th-order interpolation and per-gauge stiffness of
the plain strings). Left: the electric high E still bursts a little.

**Used by:** `crates/guitar/src/dsp.rs` (`shelf_loss`, `DelayLine::read_lagrange`),
`crates/guitar/src/dispersion.rs`, `crates/guitar/src/lib.rs` (string values)

**Related:** [guitar-physical-model](guitar-physical-model.md) (the model's values),
[acoustic-guitar-body](acoustic-guitar-body.md) (the body's dense part),
[string-synthesis-research](string-synthesis-research.md) (decay physics, polarizations)

## Findings

Own measurements against MuseScore General's steel-string (GM 25), nylon (24) and clean
electric (27) guitars: single notes, the model rendered with the same pitches; **verified**
unless marked; decay times fitted over 0.05–0.45 s. Decay time per partial doesn't depend on EQ, amp or microphone, so the
sampled guitars are a fair reference for it even though they are not DIs.

- Stage 1, 2026-12-17: the treble came in bursts once per period (2–8 kHz kurtosis, low E:
  177 vs the sample's 7.7): the two first-order dispersion allpasses left the partials above
  ~3 kHz nearly harmonic. Fixed by the high-order dispersion filter
  ([guitar-physical-model](guitar-physical-model.md), "Model techniques"); the acoustic
  body's dense part smears the plain strings.
- Stage 2, 2026-12-18 (owner: "better, but still a little"): decay time per partial. Samples: falls from 5–20 s at the low partials to
  1.3–3 s at 1.5–3 kHz and stays about level, 0.5–1 s (acoustics) or 1–3 s (electric), up to
  11 kHz. Model (one-pole loss): 4–8 s at 1.5–3 kHz but 0.3–0.4 s at 8–11 kHz, so the upper
  mids rang on like a compressed, overdriven signal while the air died. Fixed by a shelf-shaped
  loss filter (`dsp::shelf_loss`; corner 2.5 kHz acoustic, 1.5 kHz electric), now within
  about ×1.5 of the samples. Also: 3rd-order Lagrange lost 0.23 dB per period at 8 kHz
  (caps a high E's 8 kHz ring at 0.8 s); 5th order loses 0.05 dB. And every plain string
  had the high E's stiffness; the plain G's real B (~7× more) smears its click (electric G3,
  2–8 kHz burst kurtosis 4–5 → 2.6; smooth noise ≈ 2.5–3).
- Left: the high E (B ≈ 1.3·10⁻⁵, below one dispersion section up to 16 kHz) still bursts a
  little in the electric DI (kurtosis 4–5 at 2–12 kHz; the clean-electric sample 2–3, but
  through an amp and mic). A second polarization would decorrelate it (not modelled).
- Design limit of the dispersion filter (own measurement, 2026-12-18): up to 12 kHz instead
  of 7 smooths the electric G's 8–12 kHz (kurtosis 5.4 → 2.5) at 1.7× the cost (0.46 % per
  string); 16 kHz 2× (0.55 %), no gain on the high E. Kept at 7 kHz: the pickup damps the DI
  above ~6–8 kHz anyway.

## Dead ends

- Band-energy modulation at f0 as a burst measure: the model has no noise floor, so the
  ratio is meaningless; envelope-normalised kurtosis (smooth noise ≈ 2.5–3) works (2026-12-18).
- Band envelopes after ~0.8 s: the samples loop and fade with one volume envelope, so only
  fits up to ~0.5 s compare decay shapes (2026-12-18).
- Compensating the interpolator's loss on high notes would need a treble boost in the loss
  filter, which isn't stable under pitch changes; met the string's own decay there instead.

## Open questions

- Does the owner still hear it after stage 2 (#344)? If so: a second polarization (string
  coupling, [string-synthesis-research](string-synthesis-research.md)).

## Changelog

- 2026-12-18: created from the "Snarl" section of guitar-physical-model (size); stage 2 added

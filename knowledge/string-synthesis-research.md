---
updated: 2026-11-15
area: sounds, audio
---

# Plucked-string synthesis: what the literature says

**Summary:** Research for making the built-in guitar (ADR 0005) sound real. Measured data on
solid-body electric guitars (Paté et al. 2014): an open G string's fundamental rings with
T30 ≈ 7.7 s (T60 ≈ 15 s), high notes T30 ≈ 2 s; the string's own Q rises from ~1,800 at 200 Hz
to ~3,400 at 1 kHz; the pickup adds no damping, hears mostly the out-of-plane polarization,
and 95 % of its energy is below 2.5 kHz. Palm muting shortens notes, lowers the level and
removes highs, and the hand's distance from the bridge matters more than its force
(Biral et al. 2014). Natural harmonics are modelled as a damper at the node (Pakarinen), not
as a pure overtone. Two polarizations give beating and two-stage decay (Smith, PASP).

**Used by:** [ADR 0005](../docs/adr/0005-guitar-sound.md) (plan to make it sound real),
`crates/guitar/src/string.rs`, `crates/guitar/src/score.rs`

**Related:** [guitar-physical-model](guitar-physical-model.md) (our model's values and
listening tests), [nam-inference](nam-inference.md) (the amp after the DI),
[neural-guitar-synthesis](neural-guitar-synthesis.md) (learned synthesis from tabs),
[tuner-pitch-detection](tuner-pitch-detection.md) (hearing strings)

## Findings

### Decay of electric guitar strings (Paté, Le Carrou, Fabre, JASA 135(5) 3045–3055, 2014)

Source: [PDF at lam.jussieu.fr](https://www.lam.jussieu.fr/Membres/LeCarrou/Articles/A8_Pate_PredictingDecayTime.pdf),
DOI 10.1121/1.4871360, read 2026-11-13. All **verified** (read in the paper).

- Guitar: Les Paul Junior replica, one P-90 at 4 cm from the bridge; plucked with a pick at
  "a typical distance of 12 cm from the bridge". D'Addario EXL110 G3 string: d = 0.432 mm,
  L = 0.629 m, ρL = 1.1e-3 kg/m, T = 69.4 N, c = 246 m/s, f0 = 196 Hz.
- 95 % of the pickup output's energy is below 2.5 kHz (all notes played in a row).
- Isolated string Q (Fig. 5): about 1,700–1,900 at 200 Hz rising to about 3,400 at 1 kHz;
  air friction dominates for the guitar string. Damping model: Q⁻¹ = Q⁻¹(air) + Q⁻¹(visco/
  thermoelastic) + Q⁻¹(dislocation), with Q⁻¹(air) = R_L/(2π ρL f), R_L = 2πη + 2πd√(πηρ_air f),
  Q⁻¹(VE/TE) = 4π²EI/(T²c)·δ·f², Q_disl = 5,500 (fitted), δ = 1e-3, η = 1.8e-5, ρ_air = 1.2.
  Amplitude decays as exp(−π f t / Q), so T60 = 6.91·Q/(π f) ≈ 2.2·Q/f (our conversion).
- Mounted on the guitar, T30 of each note on the G string (Fig. 12): ≈ 7.7 s open (196 Hz),
  ≈ 6 s around 260–300 Hz, ≈ 3 s around 450–500 Hz, ≈ 2 s at 600–700 Hz; a dead spot (neck
  resonance) at fret 12 drops to ≈ 2 s. T60 ≈ 2·T30.
- "The electromagnetic pickup is shown to not provide any additional damping to the string."
- "The pickup is also shown to be far more sensitive to the out-of-plane polarization": the
  in-plane component is ~10× weaker in the pickup signal; the two polarizations have very
  slightly different frequencies and can differ in damping.
- Wound strings have an extra damping term (friction between turns); no value given.

### Palm muting (Biral, d'Alessandro, Freed, ICMC/SMC 2014)

Source: [proceedings PDF](http://www.icmc14-smc14.net/images/proceedings/PS4-B10-TowardsaDynamicModel.pdf),
read 2026-11-13. **verified** unless marked.

- Palm muting "can have a strong effect on the timbre and dynamics"; its effects are
  "shorter duration of the guitar note, attenuation of the global energy in the spectrum and
  less higher frequencies".
- The palm presses on the strings between the bridge saddles and the bridge pickup, over
  "the first few centimeters of each string"; "the distance of the hand from the bridge is
  more important than the applied force".
- Fig. 10 (palm-muted open E2, Les Paul, piezo saddle pickup): the RMS envelope falls from
  its peak to roughly a tenth within ~0.1–0.2 s, then keeps a low tail until the next pick.
  **reported** (read off the figure, not a stated number).
- No damping values, no synthesis model.

### Physics of a damper near the bridge (our derivation, **unverified**)

A point damper (resistance R) at distance x from one end of a string of length L adds to
mode n a decay rate σn ≈ R·sin²(nπx/L)/(ρL·L) (modal damping of a point dashpot, light
damping). For x ≪ L the low modes barely move at x, so they are barely damped (σ ∝ n² for
small n), while modes with an antinode near x are damped hard. With x ≈ 2–4 cm on a 65 cm
string, the fundamental is damped ~100× less than modes around n ≈ 10–16. This is the
"chug": a palm mute keeps its body and loses its highs. Standard textbook result; not checked
in a source this session.

### Natural harmonics (flageolet tones)

- "Flageolet tones are generated when a player gently damps the vibrating string at a certain
  location, so that only those modes that have a nodal point at the damping location remain
  ringing." Modelled as "a wave digital resistor connected to a digital waveguide string",
  also as a commuted version, "with both static and time-varying damping parameters".
  **verified** (abstract only): J. Pakarinen,
  [abstract page](https://www.ee.bilkent.edu.tr/~signal/defevent/html/abstract/a1264.htm),
  2026-11-13. The full paper link (cr1264.pdf) is 404.
- So a real natural harmonic keeps the full string's pluck spectrum at the multiples of n·f0
  (pick position, pickup position and all), not a sine; the other partials die while the
  finger touches. Our inference from the above.
- Other approaches named in search results (not read): a "ripple filter" (FIR comb in the
  delay line) in a guqin model; touch junctions in Evangelista & Eckerholm (below).
  **reported**: search summaries, 2026-11-13

### Two polarizations and coupling (J. O. Smith, PASP, "String Coupling Effects")

Source: [dsprelated.com](https://www.dsprelated.com/freebooks/pasp/String_Coupling_Effects.html),
read 2026-11-13. **verified**.

- Two orthogonal transverse planes, coupled at the bridge by a 2×2 reflection matrix; the
  eigenmodes decay at different rates ("two-stage amplitude envelope") and their slightly
  different tuning gives beating. Summing two slightly detuned strings gives beating but
  "does not provide a true two-stage decay". No typical values given.
- For an electric guitar the pickup hears mainly one plane (Paté above), so the second
  polarization matters mostly as a slight beating and a slower second stage.

### How a plucked string moves (Helmholtz motion)

- A string plucked at one point starts as a triangle of two straight segments; its motion is
  the sum of two half-size copies of that triangle travelling in opposite directions (and
  reflected, inverted, at the ends), which gives the same motion as the sum of the Fourier
  modes. **verified**: D. Russell,
  [Penn State acoustics animations](https://www.acs.psu.edu/drussell/Demos/Pluck-Fourier/Pluck-Fourier.html);
  J. O. Smith, PASP,
  ["D'Alembert Derived"](https://ccrma.stanford.edu/~jos/pasp/D_Alembert_Derived.html)
  (search summaries, 2026-11-15)
- Plucking in the middle gives two kinks moving apart with a flat segment between them; this
  is Helmholtz motion as for a bowed string, but with two kinks instead of one. **reported**:
  University of Zaragoza paper ([zaguan record 76939](https://zaguan.unizar.es/record/76939/files/texto_completo.pdf)),
  search summary, 2026-11-15
- minutephysics, "Strings Don't Vibrate The Way You Think"
  ([YouTube sYdXa_yp0fc](https://www.youtube.com/watch?v=sYdXa_yp0fc)), the video the owner
  pointed to (2026-11-15): title from YouTube's oEmbed, content not watched by us.
  **verified** (title only), 2026-11-15
- Waveguide models of the plucked string are d'Alembert's solution computed directly
  (Kartofelev, [DAFx 2017](https://www.tud.ttu.ee/web/dmitri.kartofelev/publications/DAFx17_Kartofelev.pdf),
  citing Rank & Kubin, Evangelista & Eckerholm). **reported**: search summary, 2026-11-15
- Our model checked against it: the string's shape rebuilt from the waveguide loop matches
  the ideal plucked string at every eighth of a period, correlation 0.980–0.999 per string
  (ADR 0005, "Humanizing and strumming"; test `a_plucked_string_moves_as_two_travelling_kinks`;
  `tonecheck shape`). **verified**: own measurement, 2026-11-15

### Pick and pluck

- A thick (2 mm) plectrum gives a considerably larger amplitude than a thin (0.46 mm) one;
  its spectral centroid starts higher, after about 1 s the thin one's is higher. "Plucking
  with a sharp object such as a plectrum accentuates the higher harmonics" compared with a
  finger; plucking at 1/k of the length removes harmonics k, 2k, …; "plucking closer to the
  bridge produces a brighter tone". At larger amplitude the spectrum is richer (nonlinear
  effects). **verified**: Carral,
  [ASA lay paper](https://acoustics.org/pressroom/httpdocs/160th/carral.html), 2026-11-13
- Pluck force as a sin² pulse of duration Δ (shorter for a pick than a finger), spread over a
  plucking width; typical forces: gentle finger 0.5–1.0 N, moderate pick 1.5–2.0 N, aggressive
  pick up to 3.2–3.5 N. **reported** (a high-school journal paper, simulation after Bilbao et
  al. DAFx 2024; treat as weak evidence): Angra,
  [J. High School Science 9(4) 2025](https://jhss.scholasticahq.com/article/146009.pdf),
  2026-11-13
- Evangelista & Eckerholm (IEEE TASLP 18(4) 822–832, 2010, DOI 10.1109/TASL.2009.2038822):
  scattering junctions inserted along a waveguide for the player's touch, plucking and
  collisions with frets; Evangelista & Smith (DAFx 2010): structurally passive pluck
  junctions. They need waveguide sections on both sides of the touch point, not a single
  delay loop. **reported**: abstracts and search summaries, 2026-11-13
- Pluck angle changes the spectrum: in simulations a pluck perpendicular to the top gives a
  strong but quickly decaying tone (Carral, ASA lay paper above); Woodhouse's modelling found
  plucking angle shifts the spectrum of the body's response. A thinner contact tip gives more
  high harmonics. **reported**: search summaries of the ASA paper and a harp-plucking paper
  ([Chadefaux et al. 2012](https://www.institut-langevin.espci.fr/IMG/pdf/2012_experimentally_based_description_of_harp_plucking.pdf)),
  2026-11-15. A harp study describes the string at release as a mix of displacement, velocity
  and some rotation ([Chadefaux et al., JASA 2011](https://www.lam.jussieu.fr/Membres/LeCarrou/Articles/A5_Chadefaux_HarpPluckingDescription.pdf)).
  **reported**, 2026-11-15
- A robotic plucker found sub-millimetre changes of the pick's path audible in level, pitch
  and spectrum, with six pick materials and three thicknesses
  ([Vibrations in Physical Systems 36(2) 2025](https://vibsys.put.poznan.pl/_journal/2025-36-2/articles/vps_2025205.pdf)).
  **reported**: search summary, not read, 2026-11-15
- Dynamics in guitar synthesis are modelled from recordings at several levels: level and
  spectral tilt change together (Laurson, Erkut, Välimäki, Kuuskankare, CMJ 25(3) 2001; Erkut
  et al. 2000). **reported**: search summaries, 2026-11-13

### Pickups

- Paiva, Pakarinen, Välimäki, "Acoustics and Modeling of Pickups", JAES 60(10) 768–782, 2012:
  pickup position, sensing width, mixing two pickups, a linear resonant filter, and a static
  nonlinearity from the distance-dependent magnetic flux. **reported**: search summaries,
  2026-11-13
- Measured pickup values, resonance and the effect of cable and position: in
  [guitar-physical-model](guitar-physical-model.md), "Pickups and brightness" (Elliott 2025,
  Sound On Sound 2008; 2026-11-15)
- No measured centre-to-saddle distances of Strat pickups found (search 2026-11-15: Fender
  product pages give only the 648 mm scale; a Warmoth thread puts a bridge pickup near the
  "48th fret", L/16 ≈ 40 mm from the saddle). **reported**

### Other projects

- "Guitar AG" (github.com/ArneGleason/guitar-ag): a physically modelled electric guitar VST3,
  PolyForm Noncommercial 1.0.0 ("source-available noncommercial software, not OSI-approved
  open source"), so its code can't be used in Taktloft. Its log: started as Karplus–Strong,
  moved to a modal bank; palm mute as added modal damping with pick contact kept; harmonics
  as a "modal excitation mask at note start"; pick position 0.24 → 0.13 of the length and
  contact width 0.105 → 0.020 as velocity rises; humbucker as two summed readouts with a wider
  aperture; a pickup/cable resonance near 3.1 kHz. Its author found early renders had "far
  less upper-harmonic energy" than DI references. **reported**: README and dsp-notes via a
  fetch agent, 2026-11-13

## Dead ends

- WebFetch can't read most paper PDFs (compressed text); reading the saved copy with Claude's
  Read tool works. core.ac.uk download 83938784 answers 403; HAL (hal.archives-ouvertes.fr)
  shows an Anubis bot wall; typeset.io/scispace returns 202 with an empty body; the full
  flageolet paper (bilkent cr1264.pdf) is 404. (2026-11-13)
- The Perng/Smith/Rossing DAFx 2010 "plectrum" paper is about a harpsichord jack, not a
  guitar pick (PDF metadata). (2026-11-13)
- No study found that measures palm-muted decay times or spectra numerically. (2026-11-13)
- No study found that measures the time between strings in a human strum (searched
  2026-11-15: "strumming timing between strings milliseconds"; results were patents with
  design values, e.g. per-string delays of 15 ms steps or 2.2 % of the strum period, and a
  NIME 2017 study of delayed auditory feedback). Matsushita's wrist-sensor studies (2013,
  2019) measure strumming and down-picking rhythm with gyroscopes but their numbers weren't
  found. **reported**: search summaries, 2026-11-15
- Timing spread of musicians: ensemble onset asynchronies are tens of milliseconds (string
  quartet SD 24–28 ms at 157 BPM, Wing et al. 2014; trio 49 ms), and experts often play
  nominally simultaneous notes deliberately apart; no figure for a single guitarist.
  **reported**: search summaries ([Frontiers 2014](https://www.frontiersin.org/journals/psychology/articles/10.3389/fpsyg.2014.01115/full)),
  2026-11-15

## Open questions

- Damping of wound strings (the friction term) and of bass strings: no numbers yet.
- Woodhouse 2004 "On the synthesis of guitar plucks" and "Plucked guitar transients" (Acta
  Acustica 90) are the standard references for pluck synthesis; not read.
- Bilbao et al., "Real-time guitar synthesis", DAFx 2024: frets, fingers and collisions in
  real time; not read.

## Changelog

- 2026-11-13: created for the guitar-sound iteration after the second listening test
- 2026-11-15: Helmholtz motion and d'Alembert (our model checked against it), pluck angle,
  strum-timing dead ends

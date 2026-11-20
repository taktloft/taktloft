---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: The drum kit
description: What the Taktloft Rock Kit plays, which Guitar Pro drum sounds it knows and how chokes and stand-ins work.
---

Drum tracks play the *Taktloft Rock Kit*: a sampled acoustic rock kit, mixed to stereo from
the microphones of *MuldjordKit3* by Lars Muldjord (CC BY 4.0, see [Credits and
licences](/reference/credits/)). Every drum has several strengths and alternating hits.

A drum track plays the kit when the kit is loaded and has the drums the track uses (at least
90 % of its notes). Tracks with many other percussion sounds (congas, cowbells, shakers…) keep
the General MIDI sounds of the SoundFont, as do all drums if the kit isn't installed.

## Guitar Pro articulations

Guitar Pro 7 has more drum sounds than General MIDI has notes: a rim shot, a half-open hi-hat,
a choked cymbal. Taktloft reads them from the name of the drum in the song ("Snare (rim shot)",
"Hi-Hat (half)", "Ride (choke)"). The kit plays each; sounds that only General MIDI knows
(SoundFonts and instrument plugins) get the plain note, and chokes are left out there.

| Guitar Pro drum | Kit key | General MIDI note | In the kit |
|---|---|---|---|
| Kick | 35, 36 | 35, 36 | the two bass drum samples |
| Snare (hit) | 38 | 38 | snare |
| Snare (rim shot) | 91 | 38 | stand-in: the loudest snare hits |
| Snare (side stick) | 37, 31 | 37, 40 | stand-in: the softest snare hits |
| Hi-Hat (closed) | 42 | 42 | closed hi-hat |
| Pedal Hi-Hat | 44 | 44 | stand-in: the softest closed hits |
| Hi-Hat (open) | 46 | 46 | open hi-hat |
| Hi-Hat (half) | 92 | 46 | stand-in: the open hi-hat, shorter |
| Toms | 41, 43, 45, 47, 48, 50 | the same | four toms; the highest and the lowest of Guitar Pro's six are the same drums pitched up |
| Ride (middle) | 51 | 51 | ride |
| Ride (edge) | 93 | 51 | stand-in: the loudest ride hits |
| Ride (bell) | 53 | 53 | ride bell |
| Second ride (edge, middle, bell) | 59, 126, 127 | 59 | the second ride and its bell |
| Crash high, crash medium, China | 49, 57, 52 | the same | crash and China cymbals |
| Splash | 55 | 55 | stand-in: the high crash, higher and shorter |
| Cymbal (choke) | 94 (ride), 95 (splash), 96 (China), 97 (crash high), 98 (crash medium), 29 (second ride) | 51, 55, 52, 49, 57, 59 | stops the cymbal's ringing |

A *stand-in* is a sound the kit's recording doesn't have, made from the nearest one; it is
good for practice, not a studio replacement.

## Chokes

A choke note (a hand grabbing the cymbal) makes no sound itself; it stops the cymbal that is
ringing. The hi-hat does the same: a closed hit ends an open hi-hat.

## Editing while the song plays

A change you make while the song plays swaps in the new notes at the play position, and the
ringing notes are faded out over a short moment. A long cymbal that rings at that moment is
therefore cut short.

## Using another drum plugin

Taktloft sends General MIDI drum notes on channel 10 to instrument plugins; the table above
lists them (the "General MIDI note" column).

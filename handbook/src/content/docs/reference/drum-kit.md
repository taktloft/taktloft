---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: The drum kit
description: Which sounds the Taktloft Rock Kit has, and how it plays drums from Guitar Pro files.
---

Drum tracks play the **Taktloft Rock Kit**, recordings of a real rock kit. Each drum was recorded several times, soft and loud, so
repeated hits don't all sound the same. See [who recorded it](/reference/credits/).

If a track uses many other sounds, such as congas or shakers, it plays the **SoundFont** instead, a collection of recorded
instruments. This happens when the kit has less than 90 % of the notes. You can also [choose the sound
yourself](/how-to/choose-a-sound/).

## Sounds from Guitar Pro

Guitar Pro has some drum sounds that General MIDI, the usual list of drum sounds, doesn't have. The kit plays them too. For some
there is no recording, so the kit uses a similar sound.

| Guitar Pro drum | Key in the kit | General MIDI note | What you hear |
|---|---|---|---|
| Kick | 35, 36 | 35, 36 | Bass drum |
| Snare (hit) | 38 | 38 | Snare |
| Snare (rim shot) | 91 | 38 | Similar: the loudest snare |
| Snare (side stick) | 37, 31 | 37, 40 | Similar: the softest snare |
| Hi-Hat (closed) | 42 | 42 | Closed hi-hat |
| Pedal Hi-Hat | 44 | 44 | Similar: the softest closed hi-hat |
| Hi-Hat (open) | 46 | 46 | Open hi-hat |
| Hi-Hat (half) | 92 | 46 | Similar: a shorter open hi-hat |
| Toms | 41, 43, 45, 47, 48, 50 | The same | Four toms. The highest and the lowest are the same drums with a higher pitch |
| Ride (middle) | 51 | 51 | Ride |
| Ride (edge) | 93 | 51 | Similar: the loudest ride |
| Ride (bell) | 53 | 53 | Bell of the ride |
| Second ride (edge, middle, bell) | 59, 126, 127 | 59 | Second ride and its bell |
| Crash high, crash medium, China | 49, 57, 52 | The same | Crash and China cymbals |
| Splash | 55 | 55 | Similar: a higher, shorter crash |
| Ride (choke) | 94 | 51 | Stops the ride |
| Splash (choke) | 95 | 55 | Stops the splash |
| China (choke) | 96 | 52 | Stops the China |
| Crash high (choke) | 97 | 49 | Stops the high crash |
| Crash medium (choke) | 98 | 57 | Stops the medium crash |
| Second ride (choke) | 29 | 59 | Stops the second ride |

The SoundFont and [drum plugins](/how-to/instrument-plugins/#drum-plugins) (drums you install yourself) get the General MIDI note,
on channel 10. They don't play chokes.

## Chokes

A **choke** is a hand that grabs a cymbal. It makes no sound, but stops the cymbal. In the same way, a closed hi-hat stops an
open one.

## If you change notes while the song plays

Cymbals that still ring may stop early when you change a note. This happens only while you edit.

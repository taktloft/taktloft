---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Humanize a track
description: Make a track play like a person, not a machine, with a Humanize amount for each track.
---

A machine plays every note exactly where it is written and exactly as hard as it is written. A
person never does: they rush a little, drag a little, hit one note harder than the next and
spread a chord instead of striking all of its notes at once. **Humanizing** adds that variation
back when the song *plays*. It changes how the song sounds, not how it is written: the notes
stay where you put them, and the score never shows it.

Every track has its own **Humanize** amount, from **0 %** (exactly as written) to **100 %** (the
loosest). A new track starts at **50 %**. Songs from older versions open with every track at
50 %.

## Set the amount

1. Choose the track: click it in the **Song** tab's list, its name at the left of the score or
   its name tape in the mixer.
2. Open the **Track** tab ([The Track tab](/getting-started/inspector/#the-track-tab)) and drag
   the **Humanize** slider in its **Track** section, or type a number. You can also press
   <kbd>Ctrl</kbd>+<kbd>K</kbd> and search for "humanize".

Each change is one undo step, and the song's file keeps the amount with the track.

## What it changes

What varies depends on the instrument, because what a person can vary does. All of these scale
with the amount: at 50 %, they are half of what they are at 100 %.

| Instrument | What varies |
| --- | --- |
| Every instrument | **Timing:** where the player sits against the beat for the whole song (up to about 7 ms ahead or behind at 100 %), how they rush and drag over a phrase, and how far each note lands from where it should. **Strength:** it drifts over a phrase and varies from note to note. |
| Guitars, harp, banjo, sitar, koto and other plucked instruments on the SoundFont | **Strumming:** the notes of a chord sound one after the other, a few milliseconds apart, low to high on most strokes and back on some. **Length:** where each note is let go. |
| Piano and keyboards | **Chord roll:** the notes of a chord spread by a few milliseconds, as a hand rolls over the keys. **Length**, except for the organ, which ignores how hard a key is struck. |
| Drums and percussion | **Timing** and **strength**. Every piece of the kit sits a little differently, as a drummer's hands and feet do: kick, snare and hi-hat are a few milliseconds apart from one another. Drum hits have no length to vary. |
| Bowed strings, sections and choirs, brass, woodwinds, synths | **Timing** (sections are looser than a single player), **strength** and **length**: where the bow or the breath stops. They don't strum. |
| Guitar and bass on Taktloft DI | Everything a player's picking hand does: timing and strength as above, and also where and how the pick or the fingers hit the string (position, angle, depth), the palm mute, how fast a strum crosses the strings, and how hard the fretting finger presses. Strums themselves are always natural; **Humanize** changes how much each one varies. |
| Sound effects | Nothing: nobody plays a seashore. |

The sizes are judgement, not measurement: they aim at a good, practised player, not at a beginner.

## Why it matters for doubled parts

Two tracks that play the same notes at the same moment can sound like one thing heard twice, or
like a flanger when their notes land within a few milliseconds of one another. Every track is its
own player with its own place against the beat, so two tracks playing the same part are two
players a few milliseconds apart: the more humanized they are, the further apart. At 0 % they are
exactly together, as if one track were copied.

## It sounds the same every time

A track's variation comes from the track itself, not from chance at every play. It sounds the
same on every play, from any start position or inside a loop, in every export, and when other
tracks are added, removed or moved. Two tracks differ from each other. Change the amount and the
same performance becomes tighter or looser, rather than a new one.

## When to use 0 %

- To hear exactly what you wrote, for instance to check the entry of a part.
- For parts a machine plays: a drum machine, a sequenced synth line, a click-like pattern.

Next: [Choose a sound for a track](/how-to/choose-a-sound/) for the sounds that play it, and
[Export audio](/how-to/export-audio/), which includes the humanizing.

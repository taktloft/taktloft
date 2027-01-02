---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Make a track sound human
description: Let a track play a little looser or tighter.
---

Nobody plays exactly on the beat, and nobody plays all notes equally loud. **Humanize** adds these small differences
when the song plays. The notes in the score stay as they are.

1. Click the name of the track.
2. On the **Track** tab of the **Edit** panel (<kbd>Shift</kbd>+<kbd>F3</kbd>), drag **Humanize (%)**.

At 0 %, the track plays exactly what is written. At 100 %, it plays very loosely. New tracks have 50 %.

Choose 0 % for parts that a machine plays, such as a drum machine or a synth sequence.

## What changes

| Instrument | What varies |
|---|---|
| All instruments | Timing and loudness |
| Guitars and other plucked instruments | Also how long notes last, and how fast a chord is strummed |
| **Taktloft Guitar** and **Taktloft Bass** | Also how the pick or the finger hits the string, and the palm mute |
| Piano and other keyboards | Also how long notes last, and the notes of a chord are not exactly together |
| Drums | Each drum has its own small differences in timing |
| Strings, brass, woodwinds, choirs and synths | Also how long notes last |
| Sound effects | Nothing |

## Doubled guitars

If two tracks play the same part, they sound like two players, a few milliseconds apart. With a higher **Humanize**, they
are further apart. At 0 %, they can sound like one guitar.

## The same each time

A track varies in the same way each time you play the song, and also when you [export it](/how-to/export-audio/). If you
change the amount, the track plays the same differences, but smaller or larger.

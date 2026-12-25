---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Pickup bars
description: Start a song with a part of a bar (a pickup, or anacrusis).
---

Write the notes that come before the first full bar into bar 1, then tick **Pickup bar** in the
Edit panel's **Bar** tab. The bar becomes as long as its notes, and the bar after it is bar 1.

## What the tick does

- The rests that only filled the bar up go away. A rest you want in the pickup, for example
  before an offbeat, can be typed again.
- The bar is as long as its longest voice, in any track. Add or delete notes and it grows or
  shrinks, up to the length its time signature says.
- Bar numbers count from the first full bar; the pickup bar is bar 0 in the status bar, the
  transport and the panels, and has no number in the score.
- Untick it, and rests fill the bar up at its start again. Each is one undo step.

Only the first bar of a song can be a pickup bar.

## How it is played

The pickup is the end of a bar: with one quarter before a 4/4 song the metronome clicks it as
beat 4, and the count-in is "1 2 3 4 1 2 3". Beams, swing and grooves count the same way. A
repeat back to the start of the song plays the pickup again; put a **Repeat start** on the bar
after it if it shouldn't.

## Other programs

Pickup bars come along from Guitar Pro 7 and 8, MuseScore and MusicXML files, and are written to
Guitar Pro and MusicXML files. MIDI files have no sign for them: Taktloft writes the pickup as a
short bar, and reads a first bar with notes that is shorter than the second one as a pickup.

A file of single tracks has the pickup of the whole song: a track with nothing in it gets rests
there.

---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Fermatas
description: Let the whole band hold a note, for a short, medium or long time.
---

Put the cursor on the beat where the music holds and press <kbd>Shift</kbd>+<kbd>H</kbd>, or
click the fermata under **Marks** in the Edit panel's **Note** tab. Press it again to take
the fermata away.

There are three; the short and the long one are behind **▾** in the same group:

| Sign | How long the notes last |
| --- | --- |
| **Short**, a triangle | one and a half times as long as written |
| **Medium**, the round sign | twice as long |
| **Long**, a square | three times as long |

## All tracks hold together

A fermata belongs to the place in the bar, not to one track: every staff shows it, and all
tracks wait there. The music holds until the next beat starts in any track or voice. So if one
track plays eighths under another's half note, only the eighth under the fermata gets longer; put
the fermata on the last beat before the pause.

With several beats selected, the fermata goes over the last one.

The metronome waits too, and a [repeat](/how-to/repeats-and-jumps/) plays the fermata each time.
A count-in keeps the tempo.

## Other programs

Fermatas come along from Guitar Pro 7 and 8, MuseScore and MusicXML files, and are written to
Guitar Pro and MusicXML files. In MusicXML a fermata stands over a note or a rest, so one where
no beat starts is left out. In a MIDI file the tempo is slower while a fermata holds. The length
that Guitar Pro stores with a fermata stays in the file, but Taktloft plays the lengths above.

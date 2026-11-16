---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Play a song
description: Listen to a song, with metronome, count-in and slower speeds.
sidebar:
  order: 3
---

## Start and stop

Press <kbd>Space</kbd> or the **Play** button. Taktloft plays from the bar the cursor is in;
without a cursor, from the first bar on screen. An orange line follows the music, and the
view scrolls along. <kbd>Space</kbd> again, or **Pause**, stops.

Taktloft plays the song as written: repeats, first and second endings, *D.C.*, *D.S.*,
*al Coda* and *al Fine* are followed, and tempo changes, including gradual ones, are heard.
The status bar at the bottom shows which bar is playing.

## Practise

Next to the **Play** button:

- **Speed:** choose from 25 % to 150 % of the written tempo. The pitch stays the same.
- **Metronome:** a click on every beat, louder on the first beat of each bar.
- **Count-in:** one bar of clicks before the music starts.

The settings apply from the next time you press **Play**.

## Sound

For now, every instrument plays with General MIDI sounds from the free *MuseScore General*
SoundFont, which comes with the installers. Guitars with their own sound and plugins come
later. If you built Taktloft from source, put the SoundFont in place first; see
[Install Taktloft](/getting-started/install/#sounds).

:::note
A note that started before the bar you play from stays silent until the next note: Taktloft
doesn't catch up held notes yet. Changes made while the song plays are heard from the next
**Play**.
:::

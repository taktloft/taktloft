---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Start with a pickup bar
description: Start a song with a few notes before the first full bar.
---

A **pickup** is a short bar before bar 1, such as three eighths that lead into the song.

1. Write the notes of the pickup into the first bar of the song.
2. On the **Bar** tab of the **Edit** panel (<kbd>Shift</kbd>+<kbd>F2</kbd>), check **Pickup bar**.

The bar is now as long as its notes, and the rests that filled it are gone. Taktloft counts from the first full bar.
The pickup is bar 0.

If you add or delete notes, the bar becomes longer or shorter. If the tracks have different lengths, the longest one
counts.

To make it a full bar again, clear **Pickup bar**.

## How it is played

The pickup is the end of a bar. In 4/4, a pickup of one quarter is beat 4, and the count-in is "1 2 3 4 1 2 3".

If the song repeats from the start, the pickup is played again. To leave it out, put a
[repeat start](/how-to/repeats-and-jumps/) in bar 1.

## Other programs

Taktloft reads pickup bars from Guitar Pro 7 and 8, MuseScore and MusicXML files, and writes them to Guitar Pro and
MusicXML files. In a MIDI file, the pickup is a short first bar.

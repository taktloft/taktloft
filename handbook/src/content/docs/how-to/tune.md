---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Tune your instrument
description: Tune your guitar or bass with the built-in tuner, one string at a time or with one strum.
---

The tuner listens to your guitar or bass and shows how far each string is off.

1. Click the tuning fork at the left edge (<kbd>F10</kbd> or <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>U</kbd>). The
   **Tuner** opens.
2. In the list beside the microphone, [choose the input](#choose-the-input) your instrument is plugged into.
3. Play one open string and let it ring for a second or two. The tuner finds out which string it is.
4. Tune the string until its row shows a green **✓**.

| The row shows | Your string is |
|---|---|
| **✓** | In tune, at most 5 cents off. A **cent** is a hundredth of a half step |
| **↑ up** | Too low. Tune it up |
| **↓ down** | Too high. Tune it down |

If the track has a capo, take yours off before you tune.

After you change strings, watch which row moves. If a string is far off, the tuner can take it for the string next to it.
Tune it close to the right note first, for example by ear.

## One string or all at once

At first, **One string** is on. The tuner then listens for one string at a time and ignores others that ring
along. This is the most reliable way, above all for low strings.

To check the whole instrument with one strum, switch **One string** off. If a string stays empty, it is too far off
or too hard to tell from the others. Switch **One string** on again for it.

In a very small window, **One string** is in the **…** menu. It is also in the
[settings](/getting-started/settings/#audio).

## Which strings it shows

The tuner shows the strings of the track you are working on, in the [tuning](/how-to/change-the-tuning/) of that
track. For drop D, for example, set the track to drop D first.

On a track without strings, such as drums, the tuner keeps the last strings. If the song has no guitar or bass,
it shows a guitar in standard tuning.

## Choose the input

The list beside the microphone has every input of your computer. If your audio interface has several sockets, each
has its own entry, and **input 1** is the first socket. Play a string: the bar beside the list moves if you
chose the right one.

Taktloft only listens while you can see the tuner.

| Problem | What to do |
|---|---|
| The bar doesn't move when you play | Choose another input, or check the cable and the gain of the interface |
| The device isn't connected | Plug it in. The tuner goes on by itself |
| Taktloft isn't allowed to listen | On Windows, open **Settings → Privacy & security → Microphone** and switch on **Let desktop apps access your microphone** |
| Another program is using the input | Close the input there, or choose another one |

## Tune to another concert pitch

The tuner uses A = 440 Hz. To change that, click **Change** below the strings and set **Concert pitch** to a value
from 415 to 466 Hz. This changes only the tuner, not the sound of the song.

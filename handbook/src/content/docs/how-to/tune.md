---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Tune your instrument
description: The tuner listens to your guitar or bass and shows for every string how far it is off, all at once after a strum.
---

Press <kbd>F10</kbd> to open the **Tuner**, choose the [input](#choose-the-input) your instrument
is plugged into, and strum all open strings once. Every string has a row that shows how many cents
it is off:

- **✓** and green: in tune, within 5 cents.
- **↑ up**: too low, tune the string up.
- **↓ down**: too high, tune it down.

You can also play one string at a time. The panel stays open, and listens, until you close it. The
tuning fork in the rail and the search (<kbd>Ctrl</kbd>+<kbd>K</kbd>) open it too.

## Which strings it shows

Those of the track the cursor is on, in its [tuning](/how-to/change-the-tuning/), the highest at the
top as in the tab. On a track without strings, such as drums, it keeps the last ones; in a song
without a guitar or a bass it shows a guitar in standard tuning.

If the track has a capo, take yours off to tune: the rows are the open strings.

## Read it well

- Let the strings ring for a second or two. When a string has faded, its last value stays for a few
  seconds, paler.
- A string that can't be told apart from the others stays empty. Play it alone.
- In a strum, a string is recognised up to about 80 cents from its note. If it is further off, play it
  alone and bring it closer first.
- The bar ends at 50 cents; the number goes on.

## Choose the input

The list beside the microphone has every input of the computer. An audio interface with several
sockets has one entry for each: **input 1** is its first socket. The bar beside the list moves when
sound comes in. The choice is also in the [settings](/getting-started/settings/#audio), under
*Audio*.

Taktloft opens the input only while the tuner can be seen.

| The panel says | What to do |
| --- | --- |
| Nothing heard yet | If the bar doesn't move when you play, choose another input, or check the cable and the interface's gain. |
| … isn't connected | Plug the device in; the tuner goes on by itself. |
| Taktloft isn't allowed to listen | On Windows: *Settings → Privacy & security → Microphone*, and switch on **Let desktop apps access your microphone**. |
| Another program is using … | Close the input in that program, or choose another one. |

## Another concert pitch

The tuner tunes to A = 440 Hz. **Change** below the strings leads to the setting: 415 to 466 Hz.
It changes only the tuner, not how the song sounds.

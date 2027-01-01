---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Add a track
description: Add a guitar, a bass, drums or any other instrument, and move or remove tracks.
---

1. In the [track overview](/getting-started/panels/#the-track-overview), click **+ Add track**.
2. Type a part of the instrument's name, such as *violin*. Or choose a family on the left and an
   instrument on the right.
3. Click **Add** (<kbd>Enter</kbd>). The track is at the end of the song, with the cursor on it.

You can choose from 128 instruments and the drum kit. To take the track away again, press
<kbd>Ctrl</kbd>+<kbd>Z</kbd>.

## Choose the sound and the name

Everything under the list is optional. You can change it later, too.

| Field | What it is for |
|---|---|
| **Variation** | Another sound of the same instrument, such as a slow violin. For drums it is called **Kit** |
| **Amp** | The [amp](/how-to/effect-plugins/#the-amp) of an electric guitar or bass, from **Clean** to **High gain** |
| **Name** | The name beside the score and in the mixer |
| **Short name** | The abbreviation in print, such as *E.Gtr.* |

Guitars, basses and drums start with Taktloft's own sounds. The acoustic bass and all other instruments
use the **SoundFont**, the built-in collection of sampled instruments. To change the sound later, see
[Choose a sound for a track](/how-to/choose-a-sound/).

The search also finds variations and kits. Type *jazz* to find the jazz drum kit, for example.

## Strings and tab for every instrument

In Taktloft you write every instrument except the drums as frets on strings, also a piano or a trumpet.
The strings only help you enter the notes. You still hear a piano or a trumpet.

| Instrument | Strings |
|---|---|
| Most instruments | Six, tuned like a guitar |
| Low instruments, such as trombone, tuba and timpani | Four, tuned like a bass |
| Violin, viola, cello, contrabass and banjo | Their own |
| Piano, organ and harp | Guitar strings for the right hand, bass strings for the left |

You can [change the tuning](/how-to/change-the-tuning/) of each track. To hide the tab or the standard
notation, use **Notation** on the [Track tab](/getting-started/inspector/#the-track-tab). Drums have a
grid instead, see [Enter drums](/how-to/enter-drums/).

Entering notes by pitch, without tab, is [not possible yet](https://github.com/taktloft/taktloft/issues/552).

## Move, insert and remove tracks

Right-click the name of a track in the [track overview](/getting-started/panels/#the-track-overview):

| To | Choose |
|---|---|
| Add a track at this place | **Add track below this track** or **Add track above this track** |
| Move the track by one place | **Move track up** or **Move track down** |
| Remove the track | **Remove track** |

A track keeps its sound, its volume and its effects when it moves. If the song is playing, it stops. Press
<kbd>Space</kbd> to play it again. The last track of a song can't be removed.

You can also press <kbd>Ctrl</kbd>+<kbd>K</kbd> and type the name of the command, such as *move track up*. It
then works on the track with the cursor. The commands have no keys, but you can set your own in the
[settings](/getting-started/settings/) under *Keyboard shortcuts*.

Next: [enter tab](/how-to/enter-tab/), or
[give a track another instrument](/how-to/change-the-instrument/).

---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Mix the tracks
description: Set how loud each track is and where it sits between left and right, and mute or solo tracks.
sidebar:
  order: 4
---

Press <kbd>F8</kbd> to open the **Mixer**. Each track has a strip with its controls, and the
**Master** on the right controls the whole song. You hear every change at once, also while the song
plays.

## Make a first mix

1. Press <kbd>Space</kbd> to play the song.
2. Drag the **fader** of a track up or down to make it louder or softer.
3. Drag the round **pan** knob up or down to move the track to the right or left.
4. Click **S** (solo) to hear a track alone. Click it again to hear all tracks.
5. Click **M** (mute) to silence a track.
6. Press <kbd>Ctrl</kbd>+<kbd>S</kbd>. The mix is saved with the song.

A Guitar Pro file opens with its own volume and pan. To keep your changes, save it as a Taktloft song.

If a number above a meter comes close to 0, lower the faders. Above that the sound can distort.

## A channel

Every strip in the mixer is a **channel**. The sound runs through it in this order:

| Part | What it does |
| --- | --- |
| **Input** | **Input trim** makes the track up to 18 dB louder or softer before its effects. **Ø Invert** flips the signal, which can help if two similar tracks sound thin together |
| **Inserts** | The [effects](/how-to/effect-plugins/) of the track, from top to bottom. Each one is an **insert** |
| Pan | The place between left and right |
| **M**, **S** | Mute and solo |
| Fader | The volume, from silence to +10 dB |
| **Sends**, **Output** | [Where else the sound goes](/how-to/buses-and-sends/) |

- You can solo several tracks. <kbd>Alt</kbd>+click on **S** solos only that one.
- A track that is muted and soloed plays.
- The metronome plays on during a solo.
- The **Master** has no pan, mute or solo.

## See all parts of a channel

A low panel shows small strips. Click the name of a channel to see its other parts in the column
beside them. If the column stays closed, click the button with the name of the channel at the top right
of the panel.

To see everything on every strip, drag the upper edge of the panel up until the strips change. To go back
to small strips in a tall panel, click **Full strips**. To fold a part away on all strips, click its name
at the left, such as **Sends**.

## Order, colours and names

- **Go to a track:** click its name.
- **Move a channel:** drag its name.
- **Select several channels:** hold <kbd>Ctrl</kbd> or <kbd>Shift</kbd> and click their names.
- **Change the colour:** click the icon of the channel.
- **Colour the notes too:** right-click the channel and choose **Colour tabs and notes**.

## Faders and pan knobs

You find the same controls beside the [track names](/getting-started/views/#track-names), in the
[track overview](/getting-started/panels/#the-track-overview) and in the
[Edit panel](/getting-started/inspector/#the-track-tab). The small volume sliders beside the track
names and in the track overview have no fine steps.

| To | Do |
| --- | --- |
| Change in fine steps | Hold <kbd>Shift</kbd> and drag |
| Go back to 0 dB or the centre | Double-click |
| Type a value | Click the number, or right-click the control. Type it and press <kbd>Enter</kbd> |
| Undo | <kbd>Ctrl</kbd>+<kbd>Z</kbd>, except for mute and solo |

Examples of values are `-6.5` or `-inf` (silence) for the volume, and `30 L`, `45 R` or `centre` for
pan.

With the keyboard, <kbd>Tab</kbd> goes from control to control and <kbd>Esc</kbd> back to the score:

| Key | Fader | Pan |
| --- | --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | 0.5 dB | 5 % |
| <kbd>Shift</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> | 0.1 dB | 1 % |
| <kbd>Page up</kbd> <kbd>Page down</kbd> | 3 dB | |
| <kbd>Home</kbd>, <kbd>End</kbd> | +10 dB, silence | |
| <kbd>←</kbd> <kbd>→</kbd> | | To the left or right |
| <kbd>Delete</kbd> | | Centre |

<kbd>Enter</kbd> presses the button you are on, such as **M** or **S**. On the number of a fader, it lets you type the
level.

An **A** on a control means that [automation](/how-to/automation/), a curve you draw over the
bars, changes it while the song plays. The fader then makes the whole track louder or softer on top of that. Automated pan replaces the position of
the knob.

## Level meters

The meter beside a fader shows how loud the track is after the fader. It is green up to −18 dB,
yellow up to −3 dB and red above. The number shows the loudest moment of the last 1.5 seconds.

If the light on top of the meter turns red, the track was too loud and may have distorted. Lower the
fader, then click the light to clear it.

Next: [add effects](/how-to/effect-plugins/) or [change how the score looks](/getting-started/views/).

---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Group tracks with buses and sends
description: Mix several tracks with one fader, share a reverb, mix single drums, and give a plugin's separate outputs strips of their own.
---

A **bus** is a channel that other channels play into, so one fader, one mute and one set of
effects work on all of them. An **FX channel** gets a copy of a signal, for a reverb that several
tracks share. Both are strips in the [mixer](/getting-started/mixer/).

## Group tracks on a bus

1. In the mixer click the first track's name, then <kbd>Shift</kbd>+click the last one
   (<kbd>Ctrl</kbd>+click adds single ones).
2. Right-click one of them, type a name for the bus and choose **Route to new bus**.

The tracks stand next to their bus, tinted in its colour. The arrow beside the bus's name (or a
double-click on the name or a free part of the strip) hides them and shows them again; they stay audible.

For a single track choose the bus under **Output**. A bus can play into another bus; a choice
that would make a loop can't be picked. **+ Bus** in the panel's header makes an empty bus.

**Solo** on a bus plays all of its tracks; solo on one of its tracks plays that one through the
bus, with the bus's effects.

## Share a reverb

1. Select the tracks as above, right-click one and choose **New FX channel with sends**.
2. Add the reverb to the FX channel's inserts, and set it to its wet signal only.
3. Set how much each track sends: the slider under **Sends**, in the channel's column.

The tracks keep their own way to the master. For another track click **+** under **Sends** and choose the FX
channel. **Post** sends what comes after the fader, so the reverb gets quieter with the track;
**Pre** sends the signal before the fader and pan. On a full strip **P** in front of the send
switches between the two; it is lit for **Pre**.

**Duck the bass under the kick:** put a compressor on the bass and send the kick to it; **+** under **Sends**
lists the plugins with a sidechain input too. On a Taktloft compressor choose **External** or
leave **Auto** on.

## Mix single drums

The arrow beside a drum track's name shows a strip for each lane of its
[drum grid](/how-to/enter-drums/): the same drums in the same order. A lane you add, move or
remove in the grid changes the strips too. Each has its own effects, sends, pan, fader and meter,
with the Taktloft Rock Kit and with the SoundFont, and all of them play into the drum track's
strip.

A drum plugin mixes its drums itself, or through its separate outputs.

## A plugin's separate outputs

Some instrument plugins have more than one audio output, for example one per drum. Right-click
the track's strip and choose **Use the separate outputs**: each gets a strip beside the track,
with its own effects, sends, fader and meter, and plays into the track's strip. So the track's
volume, mute and solo always work on the whole instrument, and mute also silences what these
strips send to other channels. **Leave the separate outputs out**
goes back to the main output alone, which many plugins play the full sound on.

If some of a plugin's drums are silent, it plays them on a separate output only: choose **Use the
separate outputs**.

Which sound goes to which output is set inside the plugin.

An output with effects that the next instrument doesn't have stays as a bus, so its effects
aren't lost.

## In an export

An [export of the mix](/how-to/export-audio/) has all of this in it. The files of single tracks
are taken before the buses.

There is room for 16 buses, 128 strips of drums and separate outputs, and 256 sends and outputs.

---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Group tracks with buses and sends
description: Control several tracks with one fader, share one reverb, and mix single drums.
---

A **bus** is a channel in the [mixer](/getting-started/mixer/) that several tracks play into. With one fader you
can then turn all guitars down, for example. An **FX channel** is a channel for an effect that several tracks
share, such as a reverb.

## Group tracks on a bus

1. Click the mixer button at the left edge (<kbd>F8</kbd>).
2. Click the name of the first track.
3. Hold <kbd>Ctrl</kbd> and click the names of the other tracks.
4. Right-click one of the names.
5. Under **Bus name**, type a name such as *Guitars*.
6. Click **Route to new bus**.

The fader, **M**, **S** and the effects of the bus now work on all its tracks. To hide the tracks in the mixer,
click the arrow beside the name of the bus. You still hear them.

To add a track later, or to take it off the bus, click its name and change its **Output**.

- **Solo:** **S** on the bus plays all its tracks. **S** on one of them plays only that track, with the effects of
  the bus.
- **An empty bus:** click **+ Bus** at the top of the mixer.
- **A bus into a bus:** click the name of the first bus and choose the second one as its **Output**.

## Share a reverb

One reverb for several tracks sounds like one room, and your computer has less to do. You need a reverb
as a [plugin](/how-to/effect-plugins/) (an extra effect you install yourself), because Taktloft has none of its own yet.

1. Select the tracks as above, right-click one of the names and click **New FX channel with sends**.
2. Click the name of the new channel, click **Add insert** and choose your reverb. Set the reverb to *wet* only, because the tracks
   already play the dry sound.
3. Click the name of a track. Under **Sends**, drag the slider to set how much reverb it gets.

A **send** is a copy of the track's sound that goes to the FX channel. To give another track reverb, click
**Add send** and choose the channel.

**Post** and **Pre** set where the copy is taken. With **Post**, a softer track also gets less reverb. With
**Pre**, the reverb stays the same when you move the fader.

## Lower the bass when the kick plays

You need a compressor [plugin](/how-to/effect-plugins/) with a sidechain input.

1. Add the compressor to the bass.
2. Click the name of the kick's channel. If you have one drum track, [open its drums](#mix-single-drums) first.
3. Under **Sends**, click **Add send** and choose the compressor of the bass.
4. In the compressor's window, switch on the external sidechain if it has a switch for it.

Every time the kick plays, the compressor now turns the bass down. This is called a **sidechain**.

## Mix single drums

Click the arrow beside the name of a drum track. Each drum of the [drum grid](/how-to/enter-drums/) gets its
own channel, with a fader, pan, effects and sends. This works with the sounds that come
with Taktloft: **Taktloft Rock Kit** and **SoundFont** (a collection of sampled instruments).

If a plugin plays the drums, mix them in the plugin's window or use its separate outputs.

## Use a plugin's separate outputs

Some drum plugins can send every drum to its own channel.

1. In the plugin's window, choose which drum goes to which output.
2. In the mixer, right-click the name of the track and click **Use the separate outputs**.

Each output now has its own channel. The fader, **M** and **S** of the track still work on all of them. To go
back to one channel, click **Leave the separate outputs out**.

If you don't hear some drums of a plugin, they may play only on a separate output. Follow the steps above.

## Limits

A song can have 16 buses, 128 channels for drums and separate outputs, and 256 sends and outputs.
When you [export each track as a file](/how-to/export-audio/#one-file-per-track), the buses are not in the files.

---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Add effects and set the amp
description: Use the built-in amp and your own VST3 and CLAP effect plugins on a track or the whole song.
---

Add a reverb, a compressor or another effect to a track in the [mixer](/getting-started/mixer/).
Electric guitars and basses that play [Taktloft's own guitar or bass sound](/how-to/choose-a-sound/)
already have an amp, **Taktloft Amp**.

Other effects are **plugins**: small programs by other makers that run inside Taktloft. It uses
plugins in the formats VST3 and CLAP. An effect on a track is called an **insert**.

## Add an effect

1. Open the **Mixer** (<kbd>F8</kbd>) and click the name of the track.
2. In the column at the left, under **Inserts**, click **Add insert**. In a tall mixer without the
   column, click **+** under **Inserts** on the strip of the track.
3. Type a part of the plugin's name and press <kbd>Enter</kbd>. The effect is on the track.
4. Click the plugin's name to open its window.

To put an effect on the whole song, add it to the **Master**. A channel has room for eight effects.

Synthesizers and drum plugins aren't effects. [Choose them as the sound of a track](/how-to/choose-a-sound/).

## Change the effects of a track

| To | Do |
| --- | --- |
| Switch an effect off for a moment | Click **⏻** in front of its name |
| Change the order | Drag it up or down, or press <kbd>Alt</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> |
| Copy it to another track | In a tall mixer, drag it to the strip of that track |
| Remove it | Click **×** |
| Undo | <kbd>Ctrl</kbd>+<kbd>Z</kbd>, also for a knob in the plugin's own window |

### Use the same effects in another song

1. Under **Inserts**, click **⋯** and choose **Save chain**. This saves all effects of the track in a file.
2. Open the other song and click the name of the track.
3. Click **⋯**, choose **Load chain** and open the file.

The effects are added to those already on the track. If the track now has two amps, remove one. Only load chains from people you trust.

## The amp

Click **Taktloft Amp** under **Inserts** to open its settings. Choose a **Preset** (clean, crunch,
high gain or bass), then adjust the knobs:

| Knob | What it does |
| --- | --- |
| **Gain** | More distortion |
| **Bass**, **Middle**, **Treble** | The tone |
| **Volume** | How loud the amp is |

Double-click a knob to go back to the value of the preset.

You can remove the amp, or add it to any other track with **Add insert**. To play through a different one,
see [Use your own amp plugin](/how-to/choose-a-sound/#use-your-own-amp-plugin-nam).

## If a plugin is missing from the list

After you install a plugin, click **Add insert** and then **Scan again**. Taktloft looks in these folders:

| System | Folders |
| --- | --- |
| Windows | `C:\Program Files\Common Files\VST3` and `…\CLAP`, `%LOCALAPPDATA%\Programs\Common\VST3` and `…\CLAP` |
| Linux | `~/.vst3`, `~/.clap`, and `vst3` and `clap` in `/usr/lib` and `/usr/local/lib` |

For other folders, set the environment variable `TAKTLOFT_PLUGIN_PATH`, or `CLAP_PATH` for CLAP.

## If a plugin doesn't work

- **A song needs a plugin you don't have:** Taktloft leaves it out and tells you. Its settings stay in
  the song, so it works again once you install it.
- **A plugin stops on Windows:** an effect lets the sound through unchanged, and an instrument goes
  silent. Remove it and add it again.
- **A plugin doesn't load on Windows:** Taktloft waits 12 seconds. Large instruments or a licence
  window can take longer, so try again.
- **You hear the song later than you press play:** on Windows each plugin adds about 21 ms. Exported
  audio has no such delay.
- **An echo is out of time:** switch on sync in the plugin. It then follows the tempo of the song.

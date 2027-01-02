---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Play an instrument plugin
description: Use a synthesizer, a piano or a drum plugin from another company as the sound of a track.
---

A **plugin** is a program that runs inside Taktloft, such as a synthesizer. Taktloft can use VST3 and CLAP
plugins that are installed on your computer. If you have none, [install a free
one](/how-to/install-free-instruments/) first.

1. Click the name of the track.
2. On the **Track** tab of the **Edit** panel (<kbd>Shift</kbd>+<kbd>F3</kbd>), go to **Sound**.
3. Click **Instrument plugin…**, type a part of the name and click the plugin.
4. Click **Show window** to choose a sound in the plugin.

If a plugin you installed isn't in the list, click **Scan again**.

If the song is playing when you choose a plugin, the music starts again from the same bar.

The plugin and its settings are saved with the song. If you open the song on a computer without the plugin,
the track plays its normal sound. The settings stay in the song.

## Drum plugins

Plugins such as EZdrummer, Superior Drummer or Addictive Drums work on a drum track. If you hear the wrong
drums:

1. In the plugin's window, open the list of MIDI maps. A map says which note plays which drum.
2. Choose the one called **General MIDI** or **GM**.
3. If some drums are still wrong, change their notes to those in
   [the drum kit list](/reference/drum-kit/).

The plugin plays a half-open hi-hat as a normal hi-hat and a rim shot as a normal snare. A choked
cymbal rings on.

## Bends, slides and swells

Taktloft sends these to the plugin, but not every plugin plays them:

- **Bends are too small:** set the plugin's pitch bend range to 12 semitones.
- **Crescendos on held notes and fades do nothing:** in the plugin, connect *expression* (MIDI CC 11) to the
  volume.

Special sounds for techniques, such as palm mutes, are
[not possible yet](https://github.com/taktloft/taktloft/issues/237).

## If a plugin crashes

On Windows, only this instrument goes silent. Choose the plugin again to load it. On other systems, a
crash can close Taktloft, so [save](/how-to/save-and-restore/) before you try a new plugin.

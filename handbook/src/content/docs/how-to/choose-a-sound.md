---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Choose a sound for a track
description: Play a track with Taktloft's own sounds or with an instrument plugin, and open the plugin's window.
---

Every track has a sound. Taktloft picks one when you open a song, and you can change it for
any track.

## Where

Choose the track (click it in the [Edit panel's](/getting-started/inspector/#the-song-tab) track list or its
name tape in the [mixer](/getting-started/play/#mix-the-tracks)), open the **Sound** section
in the Edit panel's **Track** tab, and pick one of the options. Which options you see depends on
the track:

- **Automatic** (the default) shows what it plays now. A guitar or bass plays Taktloft's own
  simulated guitar or bass, as from a DI box, into its amp, **Taktloft Amp**, the first of its
  inserts in the mixer ([The amp](/getting-started/play/#the-amp)). A drum track plays the *Taktloft Rock Kit*
  when the kit has the drums the track uses; percussion with congas, cowbells and the like
  stays on the General MIDI sound. Everything else plays the General MIDI sound.
- **Taktloft guitar (DI)**, for guitars and basses: the same simulated instrument. Its sound
  comes from the inserts after it, usually the amp.
- **Taktloft Rock Kit**, for drum tracks. If the kit lacks some of the track's drums, the
  section says how many it has; the others are silent.
- **General MIDI sound (MuseScore General)**, for every track: the way back if you prefer it
  or if another sound doesn't suit a track.
- **Instrument plugin…** opens a search over the VST3 and CLAP instruments on your computer.
  Type part of a name and press <kbd>Enter</kbd> for the first match, or pick one with the
  arrow keys or the mouse. On a drum track, drum plugins are listed first. If the list is
  empty, install an instrument first ([Install free instruments](/how-to/install-free-instruments/))
  and press **Scan again**. <kbd>Esc</kbd> closes the search.

## Use your own amp plugin (NAM)

A guitar or bass track plays its plain DI signal into its inserts, and its amp is the first
of them, **Taktloft Amp** ([The amp](/getting-started/play/#the-amp)). To use an amp plugin
instead, such as *Neural Amp Modeler* (NAM) with a capture of your amp, turn off the track's
**Taktloft Amp** in the mixer with its power button (or remove it with **×**) and add the
plugin to the track's **Inserts** (**+**, then type its name; [Add
plugins](/getting-started/play/#add-plugins-effects)). Open its window by clicking its name in
the rack to load a capture. The inserts are saved with the song.

## A plugin's window

A chosen plugin is listed under the options with **Show window**, which opens the plugin's own
window with its knobs and presets, and closes it again. Plugin windows open separately from
the Taktloft window, in front of it (on Windows also when you come back to Taktloft from
another app).

## What Taktloft remembers

The choice is saved in the song, like the mixer: open the saved song again and every
track plays what you chose. The plugin's own settings (the patch you made) are saved as well,
when you save the song ([save and restore](/how-to/save-and-restore/)).

If a song uses a plugin that is no longer installed, the section says so and the track plays
what Automatic would pick; Taktloft keeps the plugin's settings, so they are back when you
install it again.

If the music plays when you change a sound, it starts again from the bar it was in (the
instruments are built anew). Without music, the next **Play** uses the new sound.

## Drum plugins

Taktloft sends *General MIDI* drum notes on channel 10 to a drum plugin: kick on 35 and 36,
snare on 38, closed hi-hat on 42 and so on. Choose the plugin's General MIDI drum map (many
plugins call it "GM" or "General MIDI" in their MIDI map or preset menu). The notes are listed
in [The drum kit](/reference/drum-kit/). Half-open hi-hats and rim shots play as the plain
hi-hat and snare, and cymbal chokes are left out, because General MIDI has no notes for them.

If a drum plugin sounds wrong, check that its map matches General MIDI: a kit mapped
differently plays the wrong drums for the same notes. Load the plugin's General MIDI map, or
remap its pads to the notes in the table.

:::caution
Taktloft doesn't compensate for a plugin's delay yet, and plugins run inside Taktloft: a
plugin that crashes takes Taktloft down with it.
:::

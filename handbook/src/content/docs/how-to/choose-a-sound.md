---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Choose a sound for a track
description: Play a track with Taktloft's own sounds or with an instrument plugin, and open the plugin's window.
---

Every track has a sound, and you can change it for any track. Until you do, a track plays its
default, and the **Sound** section shows that default as the chosen option. Whatever more there
is to know about the chosen option (the SoundFont's variation list, the drum kit's credit, a
plugin's window) is shown directly under that option.

## Where

Choose the track (click it in the [Edit panel's](/getting-started/inspector/#the-song-tab) track list or its
name tape in the [mixer](/getting-started/play/#mix-the-tracks)), open the **Sound** section
in the Edit panel's **Track** tab, and pick one of the options. Which options you see depends on
the track:

- **Taktloft DI**, for guitars and basses, and the default of electric ones: Taktloft's own
  simulated guitar or bass, as from a DI box, into its amp, **Taktloft Amp**, the first of its
  inserts in the mixer ([The amp](/getting-started/play/#the-amp)). Its sound comes from the
  inserts after it, usually the amp. Every track is its own guitar, played by its own
  guitarist: its strings are tuned a few cents apart and ring a little differently from any
  other track's, and the fretting hand presses each note a little differently. Each guitarist
  also has their own timing: a few milliseconds ahead of or behind the beat for the whole song,
  and a little early or late from note to note, with strength, pick and palm varying too. So
  two tracks that play the same part sound like a part recorded twice, about 5 ms apart, not
  like one guitar copied. The track's **Humanize** amount, in the **Track** tab, scales all of
  the player's variation, down to 0 % for a machine-exact performance; each track's guitar stays
  its own ([Humanize a track](/how-to/humanize/), which also covers the other sounds). What
  makes a track different stays with the track: it sounds the same every time it plays, in
  every export, and when other tracks are added, removed or moved. Acoustic and nylon-string guitars and the acoustic bass
  can play it too, but start on the SoundFont. What counts is the instrument, not the staff:
  Guitar Pro gives pianos, strings and synths a tab staff too, and they still play the
  SoundFont and don't offer the DI.
- **Taktloft Rock Kit**, for drum tracks, and their default. If the kit lacks some of the
  track's drums, the section says how many it has; the others are silent. A drum track whose
  drums the kit mostly lacks (percussion with congas, cowbells and the like) defaults to the
  **SoundFont** instead. While the kit is still loading or isn't installed, the section says so
  and the track plays the SoundFont until it is there.
- **SoundFont**, for every track, and the default of every track that is neither an
  electric guitar, an electric bass nor drums: the track's General MIDI sound from the SoundFont that comes with
  Taktloft (MuseScore General). It is also the way back if another sound doesn't suit a track.
- **Instrument plugin…** opens a search over the VST3 and CLAP instruments on your computer.
  Type part of a name and press <kbd>Enter</kbd> for the first match, or pick one with the
  arrow keys or the mouse. On a drum track, drum plugins are listed first. If the list is
  empty, install an instrument first ([Install free instruments](/how-to/install-free-instruments/))
  and press **Scan again**. <kbd>Esc</kbd> closes the search.

## Variations and drum kits of the SoundFont

When a track plays the **SoundFont**, a list directly under the **SoundFont** option names the sound that plays, as
the SoundFont names it:

- **Variation**, on most tracks: the track's instrument and the variations of it that the
  SoundFont has, such as *Mellow Grand Piano* next to *Grand Piano*, *12-String Guitar* and
  *Mandolin* next to the steel-string guitar, or *Violins Tremolo* and *Celli Tremolo* next to
  the tremolo strings. Many instruments have no variation: the list then names just the one
  sound.
- **Kit**, on drum tracks: the SoundFont's 37 drum kits, among them *Standard*, *Room*,
  *Power*, *Electronic*, *TR-808*, *Jazz*, *Brush*, *Orchestra Kit* and the marching kits.
  A new or imported drum track plays *Standard*.

Pick another entry to hear it; if the music plays, it goes on, and the notes that already
sound end as they were. The choice is part of the song: <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes it
back, and it is saved with the song. To give a track another instrument altogether, such as a
piano for a synthesizer, use **Change instrument…** in the Track tab; its notes stay ([Change the
instrument of a
track](/how-to/add-a-track/#change-the-instrument-of-a-track)).

The SoundFont also has sounds called "… Expr.", made to be shaped while they play by a
controller (breath or expression). Taktloft can't shape them yet, so they would sound the same
as the plain instrument; they aren't in the list.

## Use your own amp plugin (NAM)

A guitar or bass track plays its plain DI signal into its inserts, and its amp is the first
of them, **Taktloft Amp** ([The amp](/getting-started/play/#the-amp)). To use an amp plugin
instead, such as *Neural Amp Modeler* (NAM) with a capture of your amp, turn off the track's
**Taktloft Amp** in the mixer with its power button (or remove it with **×**) and add the
plugin to the track's **Inserts** (**+**, then type its name; [Add
plugins](/getting-started/play/#add-plugins-effects)). Open its window by clicking its name in
the rack to load a capture. The inserts are saved with the song.

## A plugin's window

A chosen plugin is listed directly under its option with **Show window**, which opens the plugin's own
window with its knobs and presets, and closes it again. Plugin windows open separately from
the Taktloft window, in front of it (on Windows also when you come back to Taktloft from
another app).

## What Taktloft remembers

The choice is saved in the song, like the mixer: open the saved song again and every
track plays what you chose. A track you left on its default isn't saved with a choice, so
Guitar Pro files and songs from older versions of Taktloft sound as they did. The plugin's own settings (the patch you made) are saved as well,
when you save the song ([save and restore](/how-to/save-and-restore/)).

If a song uses a plugin that is no longer installed, the section says so and the track plays
its default meanwhile (Taktloft DI, the Rock Kit or the SoundFont); Taktloft keeps the plugin's settings, so they are back when you
install it again.

If the music plays when you change a sound, it starts again from the bar it was in (the
instruments are built anew). Without music, the next **Play** uses the new sound. A variation
or kit of the SoundFont is the exception: it takes over without stopping the music.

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
